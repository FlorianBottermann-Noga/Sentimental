//! Abschrift von Audio und Tonspuren: dekodieren (symphonia), auf 16 kHz Mono bringen (rubato),
//! abschreiben (whisper.cpp). Eine Spracherkennung (Silero VAD) überspringt Stille und Musik,
//! damit Whisper dort keine Sätze erfindet.

use crate::{fortschritt, Ergebnis};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};
use sentiment_einlesen::erkennung::{mit_datei, Erkannt, Teil, ABSCHRIFTMODELLE};
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaFehler;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext, WhisperVadContextParams, WhisperVadParams};

/// Whisper arbeitet mit 16 kHz.
const RATE: usize = 16_000;
/// Längere Aufnahmen werden nicht abgeschrieben (Speicher: etwa 230 MB je Stunde).
const STUNDEN_MAX: usize = 3;
/// Spracherkennung (Silero VAD 5.1.2, MIT); Herkunft und Prüfsumme in `daten/HERKUNFT.md`.
static VAD: &[u8] = include_bytes!("../daten/ggml-silero-v5.1.2.bin");
/// Wörter mit geringerer Wahrscheinlichkeit (von Whisper selbst geschätzt) gelten als unsicher.
const SICHER_AB: f32 = 0.5;
/// Nach so langer Pause beginnt ein neuer Absatz.
const PAUSE_ABSATZ: f64 = 2.0;
/// Absätze werden ab dieser Länge am nächsten Satzende geteilt.
const ABSATZ_ZEICHEN: usize = 600;
/// Zwischen zwei Sprachstücken bleibt so viel Stille wie in whisper.cpp (0,1 s).
const LUECKE: usize = RATE / 10;
/// Jedes Sprachstück reicht so weit über das Ende hinaus, das die Spracherkennung meldet (0,1 s).
const NACHLAUF: usize = RATE / 10;

/// `ablage`: eigener Ordner der App für Hilfsdateien.
pub fn abschreiben(datei: &Path, modell: &Path, ablage: Option<&Path>) -> Ergebnis<Erkannt> {
    fortschritt(0.0, "Ton wird gelesen");
    let ton = dekodieren(datei)?;
    let dauer = ton.len() as f64 / RATE as f64;
    if ton.len() < RATE / 2 {
        return Err("Die Aufnahme ist zu kurz oder enthält keinen Ton.".into());
    }
    fortschritt(0.05, "Sprache wird gesucht");
    let threads = num_cpus::get().clamp(1, 8) as i32;
    let bereiche = sprache_finden(&ton, threads, ablage)?;
    if bereiche.is_empty() {
        return Err("In der Aufnahme ist keine Sprache zu hören, nur Stille, Musik oder Geräusche.".into());
    }
    let (verdichtet, stuecke) = verdichten(&ton, &bereiche);
    fortschritt(0.1, "Abschrift beginnt");
    let segmente = whisper(&verdichtet, &stuecke, modell, threads)?;
    let mut erkannt = absaetze(&segmente.liste);
    erkannt.verfahren = verfahren(modell);
    erkannt.sprache = segmente.sprache;
    erkannt.dauer = Some(dauer);
    Ok(erkannt)
}

fn verfahren(modell: &Path) -> String {
    let datei = modell.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name = ABSCHRIFTMODELLE.iter().find(|m| m.datei == datei).map(|m| m.name.to_string()).unwrap_or(datei);
    format!("whisper.cpp, Modell „{name}“, Stille übersprungen mit Silero VAD")
}

/// Liest die erste Tonspur als 16-kHz-Mono.
pub fn dekodieren(datei: &Path) -> Ergebnis<Vec<f32>> {
    let f = std::fs::File::open(datei).map_err(|e| format!("Die Datei lässt sich nicht öffnen ({e})."))?;
    let quelle = MediaSourceStream::new(Box::new(f), Default::default());
    let mut hinweis = Hint::new();
    if let Some(e) = datei.extension().and_then(|e| e.to_str()) {
        hinweis.with_extension(e);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hinweis, quelle, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| "Das Format der Aufnahme wird nicht unterstützt oder die Datei ist beschädigt. Unterstützt sind MP3, M4A/AAC, WAV, FLAC, Ogg Vorbis, AIFF sowie MP4, MOV, MKV und WebM mit solchen Tonspuren.".to_string())?;
    let spur = format.default_track(TrackType::Audio).ok_or("Die Datei enthält keine Tonspur.")?;
    let spur_id = spur.id;
    let gesamt = spur.num_frames;
    let parameter = spur.codec_params.as_ref().and_then(|p| p.audio()).ok_or("Die Tonspur hat ein unbekanntes Format.")?;
    let mut dekoder = symphonia::default::get_codecs()
        .make_audio_decoder(parameter, &AudioDecoderOptions::default())
        .map_err(|_| "Die Tonspur ist in einem Format, das die App nicht lesen kann (etwa Opus). Bitte als MP3, M4A oder WAV speichern.".to_string())?;
    let mut umrechner: Option<Umrechner> = None;
    let mut ton: Vec<f32> = Vec::new();
    let mut verschachtelt: Vec<f32> = Vec::new();
    let mut gelesen: u64 = 0;
    let mut gemeldet = 0.0f32;
    loop {
        let paket = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(SymphoniaFehler::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(_) => return Err("Die Aufnahme ist beschädigt.".into()),
        };
        if paket.track_id != spur_id {
            continue;
        }
        let puffer = match dekoder.decode(&paket) {
            Ok(p) => p,
            // Einzelne kaputte Pakete überspringen, wie Abspielprogramme auch.
            Err(SymphoniaFehler::DecodeError(_)) => continue,
            Err(_) => return Err("Die Aufnahme lässt sich nicht dekodieren.".into()),
        };
        let kanaele = puffer.spec().channels().count().max(1);
        let rate = puffer.spec().rate() as usize;
        verschachtelt.resize(puffer.samples_interleaved(), 0.0);
        puffer.copy_to_slice_interleaved(&mut verschachtelt);
        gelesen += puffer.frames() as u64;
        let mono: Vec<f32> = verschachtelt.chunks_exact(kanaele).map(|f| f.iter().sum::<f32>() / kanaele as f32).collect();
        let u = match &mut umrechner {
            Some(u) => u,
            None => umrechner.insert(Umrechner::neu(rate)?),
        };
        u.hinzu(&mono, &mut ton)?;
        if ton.len() > STUNDEN_MAX * 3600 * RATE {
            return Err(format!("Die Aufnahme ist länger als {STUNDEN_MAX} Stunden. Bitte in Teile schneiden."));
        }
        if let Some(n) = gesamt.filter(|n| *n > 0) {
            let anteil = gelesen as f32 / n as f32;
            if anteil - gemeldet > 0.02 {
                gemeldet = anteil;
                fortschritt(0.05 * anteil, "Ton wird gelesen");
            }
        }
    }
    if let Some(u) = umrechner {
        u.ende(&mut ton)?;
    }
    Ok(ton)
}

/// Bringt Ton beliebiger Abtastrate stückweise auf 16 kHz.
struct Umrechner {
    fft: Option<Fft<f32>>,
    rate: usize,
    rest: Vec<f32>,
    eingang: usize,
    ausgang: usize,
    aus: Vec<f32>,
}

impl Umrechner {
    fn neu(rate: usize) -> Ergebnis<Umrechner> {
        if rate == 0 {
            return Err("Die Tonspur nennt keine Abtastrate.".into());
        }
        let fft =
            if rate == RATE { None } else { Some(Fft::<f32>::new(rate, RATE, 4096, 1, FixedSync::Input).map_err(|e| format!("Der Ton lässt sich nicht umrechnen ({e})."))?) };
        let aus = vec![0.0; fft.as_ref().map_or(0, |f| f.output_frames_max())];
        Ok(Umrechner { fft, rate, rest: Vec::new(), eingang: 0, ausgang: 0, aus })
    }

    fn hinzu(&mut self, mono: &[f32], ziel: &mut Vec<f32>) -> Ergebnis<()> {
        self.eingang += mono.len();
        let Some(fft) = &mut self.fft else {
            ziel.extend_from_slice(mono);
            return Ok(());
        };
        self.rest.extend_from_slice(mono);
        let mut genutzt = 0;
        while self.rest.len() - genutzt >= fft.input_frames_next() {
            let n = fft.input_frames_next();
            let ein = InterleavedSlice::new(&self.rest[genutzt..genutzt + n], 1, n).map_err(|e| e.to_string())?;
            let laenge = self.aus.len();
            let mut aus = InterleavedSlice::new_mut(&mut self.aus, 1, laenge).map_err(|e| e.to_string())?;
            let (rein, raus) = fft.process_into_buffer(&ein, &mut aus, None).map_err(|e| format!("Der Ton lässt sich nicht umrechnen ({e})."))?;
            genutzt += rein;
            // Die Verzögerung des Filters am Anfang überspringen.
            let ueberspringen = fft.output_delay().saturating_sub(self.ausgang).min(raus);
            ziel.extend_from_slice(&self.aus[ueberspringen..raus]);
            self.ausgang += raus;
        }
        self.rest.drain(..genutzt);
        Ok(())
    }

    /// Schiebt den Rest durch und schneidet auf die erwartete Länge.
    fn ende(mut self, ziel: &mut Vec<f32>) -> Ergebnis<()> {
        let Some(fft) = &self.fft else { return Ok(()) };
        let erwartet = (self.eingang as f64 * RATE as f64 / self.rate as f64).round() as usize;
        let fuellung = vec![0.0; fft.input_frames_max() * 2 + fft.output_delay() * 4];
        self.hinzu(&fuellung, ziel)?;
        ziel.truncate(erwartet.min(ziel.len()));
        Ok(())
    }
}

/// Ein Abschnitt, wie Whisper ihn liefert.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub beginn: f64,
    pub ende: f64,
    pub text: String,
    pub woerter: u32,
    pub unsicher: u32,
}

pub struct Segmente {
    pub liste: Vec<Segment>,
    pub sprache: Option<String>,
}

/// Sucht mit Silero VAD die Stellen, an denen gesprochen wird (Bereiche in Abtastwerten).
fn sprache_finden(ton: &[f32], threads: i32, ablage: Option<&Path>) -> Ergebnis<Vec<(usize, usize)>> {
    let mut p = WhisperVadContextParams::new();
    p.set_n_threads(threads);
    // whisper.cpp liest die eingebaute Spracherkennung nur von der Platte, dann aber ganz: Die
    // Datei ist neu, nur für den eigenen Nutzer lesbar und nach dem Laden wieder weg.
    let laden = |datei: &Path| {
        let datei = datei.to_str().ok_or("Der Pfad des Zwischenordners enthält ungültige Zeichen.")?;
        WhisperVadContext::new(datei, p).map_err(|e| format!("Die Spracherkennung lässt sich nicht laden ({e})."))
    };
    let mut vad = mit_datei(VAD, "bin", ablage, laden).map_err(|f| f.0)??;
    let segmente = vad.segments_from_samples(WhisperVadParams::default(), ton).map_err(|e| format!("Die Spracherkennung ist gescheitert ({e})."))?;
    // Zeiten kommen in Hundertstelsekunden.
    let roh: Vec<(usize, usize)> = segmente.map(|s| ((s.start.max(0.0) * (RATE / 100) as f32) as usize, (s.end.max(0.0) * (RATE / 100) as f32) as usize)).collect();
    Ok(bereiche_ordnen(&roh, ton.len()))
}

/// Verlängert jeden Bereich um den Nachlauf, ohne in den nächsten hineinzureichen, und verwirft leere.
fn bereiche_ordnen(roh: &[(usize, usize)], n: usize) -> Vec<(usize, usize)> {
    let roh: Vec<(usize, usize)> = roh.iter().copied().filter(|(von, bis)| bis > von).collect();
    let mut aus: Vec<(usize, usize)> = Vec::new();
    for (i, &(von, bis)) in roh.iter().enumerate() {
        let naechster = roh.get(i + 1).map_or(n, |r| r.0);
        let von = von.min(n).max(aus.last().map_or(0, |a| a.1));
        let bis = (bis + NACHLAUF).min(naechster).min(n);
        if bis > von {
            aus.push((von, bis));
        }
    }
    aus
}

/// Ein Sprachstück: wo es im verdichteten Ton beginnt, wo im Original und wie lang es ist
/// (alles in Abtastwerten).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stueck {
    pub verdichtet: usize,
    pub original: usize,
    pub laenge: usize,
}

/// Setzt die Sprachstücke mit kurzer Stille dazwischen hintereinander. Whisper bekommt so
/// lange Stille und Musik gar nicht erst zu hören.
pub fn verdichten(ton: &[f32], bereiche: &[(usize, usize)]) -> (Vec<f32>, Vec<Stueck>) {
    let mut aus = Vec::with_capacity(bereiche.iter().map(|b| b.1 - b.0 + LUECKE).sum());
    let mut stuecke = Vec::with_capacity(bereiche.len());
    for (i, &(von, bis)) in bereiche.iter().enumerate() {
        if i > 0 {
            aus.resize(aus.len() + LUECKE, 0.0);
        }
        stuecke.push(Stueck { verdichtet: aus.len(), original: von, laenge: bis - von });
        aus.extend_from_slice(&ton[von..bis]);
    }
    (aus, stuecke)
}

/// Rechnet eine Zeit im verdichteten Ton (Abtastwerte) in Sekunden der Originalaufnahme um.
/// Fällt sie in eine eingefügte Stille, zählt für einen Beginn das nächste Stück, sonst das
/// Ende des vorigen.
pub fn zurueck(t: usize, stuecke: &[Stueck], beginn: bool) -> f64 {
    let i = stuecke.partition_point(|s| s.verdichtet <= t).saturating_sub(1);
    let Some(s) = stuecke.get(i) else { return t as f64 / RATE as f64 };
    let original = if t < s.verdichtet {
        s.original
    } else if t <= s.verdichtet + s.laenge {
        s.original + (t - s.verdichtet)
    } else if beginn {
        stuecke.get(i + 1).map_or(s.original + s.laenge, |n| n.original)
    } else {
        s.original + s.laenge
    };
    original as f64 / RATE as f64
}

fn whisper(ton: &[f32], stuecke: &[Stueck], modell: &Path, threads: i32) -> Ergebnis<Segmente> {
    let pfad = modell.to_str().ok_or("Der Pfad des Modells enthält ungültige Zeichen.")?;
    let ctx = WhisperContext::new_with_params(pfad, WhisperContextParameters::default())
        .map_err(|e| format!("Das Abschriftmodell lässt sich nicht laden ({e}). Bitte das Modell neu laden."))?;
    let mut zustand = ctx.create_state().map_err(|e| format!("Die Abschrift lässt sich nicht starten ({e})."))?;
    let mut p = FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 });
    p.set_n_threads(threads);
    p.set_language(Some("auto"));
    p.set_translate(false);
    p.set_print_special(false);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    // Kein Rückgriff auf den vorigen Text: verhindert, dass sich erfundene Sätze fortsetzen.
    p.set_no_context(true);
    p.set_suppress_nst(true);
    p.set_progress_callback_safe(|prozent: i32| fortschritt(0.1 + 0.9 * prozent as f32 / 100.0, format!("Abschrift {prozent} %")));
    zustand.full(p, ton).map_err(|e| format!("Die Abschrift ist gescheitert ({e})."))?;
    let sprache = whisper_rs::get_lang_str(zustand.full_lang_id_from_state()).map(str::to_string);
    let mut liste = Vec::new();
    for seg in zustand.as_iter() {
        let mut text = String::new();
        let (mut woerter, mut unsicher) = (0u32, 0u32);
        let mut wort_p: Option<f32> = None;
        for i in 0..seg.n_tokens() {
            let Some(t) = seg.get_token(i) else { continue };
            let s = t.to_str_lossy().map(|s| s.into_owned()).unwrap_or_default();
            if s.starts_with("[_") || s.starts_with("<|") {
                continue;
            }
            let p = t.token_probability();
            let neues_wort = s.starts_with(' ') || wort_p.is_none();
            if neues_wort && s.chars().any(char::is_alphanumeric) {
                if let Some(w) = wort_p.take() {
                    woerter += 1;
                    unsicher += u32::from(w < SICHER_AB);
                }
                wort_p = Some(p);
            } else if let Some(w) = &mut wort_p {
                *w = w.min(p);
            }
            text.push_str(&s);
        }
        if let Some(w) = wort_p {
            woerter += 1;
            unsicher += u32::from(w < SICHER_AB);
        }
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        // Whisper zählt in Hundertstelsekunden des verdichteten Tons.
        let abtast = |cs: i64| cs.max(0) as usize * (RATE / 100);
        let beginn = zurueck(abtast(seg.start_timestamp()), stuecke, true);
        let ende = zurueck(abtast(seg.end_timestamp()), stuecke, false).max(beginn);
        liste.push(Segment { beginn, ende, text, woerter, unsicher });
    }
    Ok(Segmente { liste, sprache })
}

/// Sätze, die Whisper bei Stille oder Musik gern erfindet (aus Untertiteln der Trainingsdaten).
fn verdaechtig(text: &str) -> bool {
    let t = text.to_lowercase();
    ["untertitel", "amara.org", "copyright wdr", "swr 20", "ndr 20"].iter().any(|m| t.contains(m))
}

/// Jedes Segment wird ein Teil mit eigener Zeit. Ein neuer Absatz beginnt nach einer Pause oder,
/// bei langen Absätzen, am nächsten Satzende.
pub fn absaetze(segmente: &[Segment]) -> Erkannt {
    let mut teile: Vec<Teil> = Vec::new();
    let mut verdaechtige = Vec::new();
    let mut ende_vorher: Option<f64> = None;
    let mut absatz_zeichen = 0usize;
    for s in segmente {
        if verdaechtig(&s.text) {
            verdaechtige.push(s.text.clone());
        }
        let satzende = teile.last().is_some_and(|t| t.text.ends_with(['.', '!', '?', '…']));
        let neu = match ende_vorher {
            None => true,
            Some(e) => s.beginn - e >= PAUSE_ABSATZ || (absatz_zeichen >= ABSATZ_ZEICHEN && satzende),
        };
        if neu {
            absatz_zeichen = 0;
        }
        absatz_zeichen += s.text.chars().count() + 1;
        teile.push(Teil { beginn: Some(s.beginn), text: s.text.clone(), woerter: s.woerter, unsicher: s.unsicher, absatz: neu, ..Teil::default() });
        ende_vorher = Some(s.ende);
    }
    Erkannt { teile, verdaechtig: verdaechtige, ..Erkannt::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(beginn: f64, ende: f64, text: &str) -> Segment {
        Segment { beginn, ende, text: text.into(), woerter: text.split_whitespace().count() as u32, unsicher: 0 }
    }

    #[test]
    fn segmente_werden_absaetze() {
        let e = absaetze(&[seg(0.0, 2.0, "Guten Tag."), seg(2.1, 4.0, "Wie geht es?"), seg(7.5, 9.0, "Nach der Pause."), seg(9.0, 9.5, "Untertitel im Auftrag des ZDF, 2017")]);
        let absatz: Vec<(Option<f64>, bool)> = e.teile.iter().map(|t| (t.beginn, t.absatz)).collect();
        assert_eq!(absatz, vec![(Some(0.0), true), (Some(2.1), false), (Some(7.5), true), (Some(9.0), false)]);
        assert_eq!((e.teile[1].text.as_str(), e.teile[1].woerter), ("Wie geht es?", 3));
        assert_eq!(e.verdaechtig, vec!["Untertitel im Auftrag des ZDF, 2017".to_string()]);
        // Lange Absätze werden am Satzende geteilt.
        let lang = "Das ist ein langer Satz über das Wetter am See.".repeat(13);
        let e = absaetze(&[seg(0.0, 30.0, &lang), seg(30.0, 32.0, "Weiter"), seg(32.0, 33.0, "und weiter.")]);
        assert_eq!(e.teile.iter().map(|t| t.absatz).collect::<Vec<_>>(), vec![true, true, false]);
    }

    #[test]
    fn spracherkennung_laedt_und_hinterlaesst_nichts() {
        let ablage = std::env::temp_dir().join(format!("sentimental-pruefung-{}", std::process::id()));
        std::fs::create_dir_all(&ablage).unwrap();
        for a in [None, Some(ablage.as_path())] {
            assert_eq!(sprache_finden(&vec![0.0; RATE * 2], 1, a).unwrap(), Vec::new(), "in Stille spricht niemand");
        }
        // Der Ordner ist leer, sonst ließe er sich so nicht löschen.
        std::fs::remove_dir(&ablage).unwrap();
    }

    #[test]
    fn stille_wird_ausgelassen_und_zeiten_stimmen() {
        // Sprache bei 1–3 s und 10–12 s, dazwischen 7 s Stille.
        let ton: Vec<f32> = (0..RATE * 14).map(|i| i as f32).collect();
        let bereiche = bereiche_ordnen(&[(RATE, RATE * 3), (RATE * 10, RATE * 12)], ton.len());
        assert_eq!(bereiche, vec![(RATE, RATE * 3 + NACHLAUF), (RATE * 10, RATE * 12 + NACHLAUF)]);
        let (v, stuecke) = verdichten(&ton, &bereiche);
        assert_eq!(v.len(), 2 * (2 * RATE + NACHLAUF) + LUECKE);
        assert_eq!(v[0], RATE as f32);
        assert_eq!(stuecke[1].verdichtet, 2 * RATE + NACHLAUF + LUECKE);
        assert_eq!(v[stuecke[1].verdichtet], (RATE * 10) as f32);
        // Zeiten zurück in die Originalaufnahme.
        assert_eq!(zurueck(0, &stuecke, true), 1.0);
        assert_eq!(zurueck(RATE, &stuecke, true), 2.0);
        let in_luecke = stuecke[1].verdichtet - LUECKE / 2;
        assert_eq!(zurueck(in_luecke, &stuecke, true), 10.0);
        assert_eq!(zurueck(in_luecke, &stuecke, false), 3.1);
        assert_eq!(zurueck(stuecke[1].verdichtet + RATE / 2, &stuecke, false), 10.5);
        // Überlappende und leere Bereiche werden bereinigt, das Ende bleibt in der Aufnahme.
        assert_eq!(bereiche_ordnen(&[(10, 100), (50, 50), (60, 200)], 150), vec![(10, 60), (60, 150)]);
    }

    /// Ein Sinuston in WAV (44,1 kHz, Stereo) wird zu 16 kHz Mono mit gleicher Länge.
    #[test]
    fn ton_wird_umgerechnet() {
        let rate = 44_100u32;
        let frames = rate as usize * 3 / 2;
        let mut wav = Vec::new();
        let daten_bytes = (frames * 2 * 2) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + daten_bytes).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&rate.to_le_bytes());
        wav.extend_from_slice(&(rate * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&daten_bytes.to_le_bytes());
        for i in 0..frames {
            let w = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 16_000.0) as i16;
            wav.extend_from_slice(&w.to_le_bytes());
            wav.extend_from_slice(&w.to_le_bytes());
        }
        let pfad = std::env::temp_dir().join(format!("erkennung-ton-{}.wav", std::process::id()));
        std::fs::write(&pfad, &wav).unwrap();
        let ton = dekodieren(&pfad).unwrap();
        std::fs::remove_file(&pfad).unwrap();
        assert_eq!(ton.len(), RATE * 3 / 2);
        // Lautstärke bleibt erhalten (Effektivwert eines Sinus: Spitze / √2).
        let mitte = &ton[RATE / 2..RATE];
        let rms = (mitte.iter().map(|x| x * x).sum::<f32>() / mitte.len() as f32).sqrt();
        assert!((rms - 16_000.0 / 32_768.0 / 2f32.sqrt()).abs() < 0.02, "{rms}");
        assert!(dekodieren(Path::new("/gibt/es/nicht.mp3")).is_err());
    }
}
