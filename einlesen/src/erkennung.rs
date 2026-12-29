//! Texterkennung (Bilder, gescannte PDF-Seiten) und Abschrift (Audio, Video).
//!
//! Beides läuft in einem eigenen Prozess (`sentiment-erkennung`), weil Tesseract und whisper.cpp
//! C++-Bibliotheken sind: Stürzt eine davon an einer ungewöhnlichen Datei ab, bleibt die App
//! stehen. Hier stehen der Auftrag an diesen Prozess, seine Antwort und wie aus der Antwort Text
//! mit Hinweisen für den Nutzer wird. Den Prozess selbst startet die App über [`Erkenner`].
//!
//! Erkennung und Abschrift machen Fehler. Deshalb nennt jede so gelesene Quelle das Verfahren und
//! wie viele Wörter es selbst als unsicher einstuft; das Original bleibt zum Vergleich erhalten.

use crate::{fehler, pdf, text_aufraeumen, zahl, Eingelesen, Fehler};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Auftrag an den Erkennungsprozess.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "art")]
pub enum Auftrag {
    /// Text in einem Bild erkennen.
    Bild { datei: PathBuf },
    /// Text in Seiten einer PDF erkennen (Seitennummern ab 1).
    Pdf { datei: PathBuf, seiten: Vec<u32> },
    /// Eine Aufnahme (Audio oder Tonspur eines Videos) abschreiben.
    Abschrift { datei: PathBuf },
}

/// Eine Zeile JSON an den Prozess: der Auftrag und, für Abschriften, die Modelldatei.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Anfrage {
    pub auftrag: Auftrag,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abschriftmodell: Option<PathBuf>,
    /// Eigener Ordner der App für Hilfsdateien des Prozesses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ablage: Option<PathBuf>,
}

/// Eine Zeile JSON vom Prozess.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Meldung {
    /// Zwischenstand: Anteil (0 bis 1) und ein kurzer Text wie „Seite 2 von 5“.
    Fortschritt {
        anteil: f32,
        text: String,
    },
    Ergebnis(Erkannt),
    Fehler(String),
}

/// Ergebnis einer Erkennung oder Abschrift.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Erkannt {
    /// Programm und Modell, etwa „Tesseract 5.5.5, Modell deu (tessdata_best)“.
    pub verfahren: String,
    /// Seiten (Texterkennung) oder Absätze (Abschrift) in ihrer Reihenfolge.
    pub teile: Vec<Teil>,
    /// Von der Abschrift erkannte Sprache (ISO 639-1, etwa `de`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprache: Option<String>,
    /// Länge der Aufnahme in Sekunden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dauer: Option<f64>,
    /// Stellen, die nach typischen Fehlern der Abschrift aussehen (erfundene Sätze bei Stille).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub verdaechtig: Vec<String>,
}

/// Eine Seite oder ein Absatz.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Teil {
    /// Seitennummer (ab 1), bei Texterkennung in PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seite: Option<u32>,
    /// Beginn in der Aufnahme in Sekunden, bei Abschriften.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beginn: Option<f64>,
    /// Bei Abschriften: Hier beginnt ein neuer Absatz (nach einer Pause).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub absatz: bool,
    pub text: String,
    pub woerter: u32,
    /// Wörter, die das Verfahren selbst als unsicher einstuft.
    pub unsicher: u32,
}

/// Wie Text gewonnen wurde, der nicht als Text in der Datei stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// Bilder und gescannte PDF-Seiten.
    Texterkennung,
    /// Audio und Tonspuren von Videos.
    Abschrift,
}

/// Führt Aufträge aus (in der App: der Erkennungsprozess).
pub trait Erkenner {
    fn erkennen(&self, auftrag: &Auftrag) -> Result<Erkannt, Fehler>;

    /// Ordner für vorübergehende Dateien (Geholtes aus dem Netz, das der Prozess von der Platte
    /// liest). Ohne Angabe entsteht ein eigener Unterordner im Zwischenordner des Systems.
    fn ablage(&self) -> Option<&Path> {
        None
    }
}

/// Für Umgebungen ohne Erkennungsprozess: Jeder Auftrag scheitert mit einer klaren Meldung.
pub struct OhneErkennung;

impl Erkenner for OhneErkennung {
    fn erkennen(&self, auftrag: &Auftrag) -> Result<Erkannt, Fehler> {
        Err(fehler(match auftrag {
            Auftrag::Abschrift { .. } => "Die Abschrift ist hier nicht verfügbar.",
            _ => "Die Texterkennung ist hier nicht verfügbar.",
        }))
    }
}

/// Ein Abschriftmodell, das die App laden kann (feste Adresse, Größe und Prüfsumme).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abschriftmodell {
    pub kennung: &'static str,
    pub name: &'static str,
    pub beschreibung: &'static str,
    pub datei: &'static str,
    pub adresse: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    pub lizenz: &'static str,
}

/// Abschriftmodelle von whisper.cpp (Gewichte von OpenAI Whisper, MIT-Lizenz), auf einen festen
/// Stand des Modellarchivs festgelegt.
pub const ABSCHRIFTMODELLE: &[Abschriftmodell] = &[
    Abschriftmodell {
        kennung: "whisper-small-q5_1",
        name: "Whisper Small",
        beschreibung: "Schnell. Gut für klare Aufnahmen mit wenig Hintergrundgeräusch.",
        datei: "ggml-small-q5_1.bin",
        adresse: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin",
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        bytes: 190_085_487,
        lizenz: "MIT",
    },
    Abschriftmodell {
        kennung: "whisper-large-v3-turbo-q5_0",
        name: "Whisper Large v3 Turbo",
        beschreibung: "Deutlich genauer, auch bei Dialekt und Störgeräuschen, aber langsamer.",
        datei: "ggml-large-v3-turbo-q5_0.bin",
        adresse: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin",
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        bytes: 574_041_195,
        lizenz: "MIT",
    },
];

/// Ab diesem Anteil unsicherer Wörter warnt der Hinweis deutlich.
const VIELE_UNSICHER: f64 = 0.10;

/// Text aus der Texterkennung eines Bilds.
pub(crate) fn bild_eingelesen(e: Erkannt) -> Result<Eingelesen, Fehler> {
    let text = absaetze(e.teile.iter().map(|t| t.text.as_str()));
    if text.trim().is_empty() {
        return Err(fehler("Im Bild wurde kein Text erkannt. Die Texterkennung liest gedruckten Text, keine Handschrift."));
    }
    let (w, u) = zaehlen(&e.teile);
    let hinweise = vec![format!("Text per Texterkennung gelesen ({}). {} Bei wichtigen Belegen bitte mit dem Bild vergleichen.", e.verfahren, unsicher_satz(w, u))];
    Ok(Eingelesen { text, hinweise, erkennung: Some((Art::Texterkennung, e.verfahren)), ..Eingelesen::default() })
}

/// Fügt erkannte Seiten in den Text einer PDF ein. `seiten` ist der Text je Seite (leer, wo
/// erkannt werden musste). Der Hinweis fehlt, wenn auf keiner Seite Text erkannt wurde (leere
/// Seiten).
pub(crate) fn pdf_mischen(seiten: Vec<String>, e: Erkannt) -> (String, Option<String>) {
    let mut seiten = seiten;
    let mut erkannt = Vec::new();
    for t in &e.teile {
        let Some(nr) = t.seite else { continue };
        if let Some(s) = seiten.get_mut((nr as usize).wrapping_sub(1)) {
            *s = absaetze([t.text.as_str()].into_iter());
            if !s.is_empty() {
                erkannt.push(nr);
            }
        }
    }
    let text = seiten_verbinden(&seiten);
    if erkannt.is_empty() {
        return (text, None);
    }
    let (w, u) = zaehlen(&e.teile);
    let gesamt = seiten.len();
    let welche = if erkannt.len() == gesamt {
        if gesamt == 1 {
            "Die PDF ist gescannt; ihr Text".to_string()
        } else {
            format!("Alle {gesamt} Seiten sind gescannt; ihr Text")
        }
    } else if erkannt.len() == 1 {
        format!("Seite {} ist gescannt; ihr Text", erkannt[0])
    } else {
        format!("Die Seiten {} sind gescannt; ihr Text", seitenliste(&erkannt))
    };
    let hinweis = format!("{welche} stammt aus der Texterkennung ({}). {} Bei wichtigen Belegen bitte mit der PDF vergleichen.", e.verfahren, unsicher_satz(w, u));
    (text, Some(hinweis))
}

/// Verbindet Seiten zu einem Text. Bricht ein Satz am Seitenende ab, geht er auf der nächsten
/// Seite im selben Absatz weiter.
fn seiten_verbinden(seiten: &[String]) -> String {
    let mut text = String::new();
    for s in seiten.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Some(v) = text.lines().last() {
            // Kurze letzte Zeilen sind eher Überschriften oder Seitenzahlen als ein abgebrochener Satz.
            let erste = s.lines().next().unwrap_or_default();
            if v.chars().count() >= 30 && pdf::setzt_fort(v, erste) {
                let v = v.to_string();
                pdf::anhaengen(&mut text, &v, erste);
            } else {
                text.push('\n');
            }
        }
        text.push_str(s);
    }
    text
}

/// Text aus einer Abschrift: Absätze und ihr Beginn in der Aufnahme.
pub(crate) fn abschrift_eingelesen(e: Erkannt, video: bool) -> Result<Eingelesen, Fehler> {
    let mut text = String::new();
    let mut zeitmarken = Vec::new();
    for t in &e.teile {
        let stueck = absaetze([t.text.as_str()].into_iter()).replace('\n', " ");
        if stueck.trim().is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push(if t.absatz { '\n' } else { ' ' });
        }
        if let Some(b) = t.beginn {
            zeitmarken.push((text.len(), b));
        }
        text.push_str(stueck.trim());
    }
    if text.trim().is_empty() {
        return Err(fehler(if video { "In der Tonspur des Videos wurde keine Sprache erkannt." } else { "In der Aufnahme wurde keine Sprache erkannt." }));
    }
    let (w, u) = zaehlen(&e.teile);
    let laenge = e.dauer.map(|d| format!(", Länge {}", zeit(d))).unwrap_or_default();
    let mut hinweise = vec![format!(
        "Abschrift {} ({}{laenge}). Wer spricht, wird nicht unterschieden. {} Bei wichtigen Belegen bitte in der Aufnahme nachhören; die Zeit steht bei jeder Textstelle.",
        if video { "der Tonspur" } else { "der Aufnahme" },
        e.verfahren,
        unsicher_satz(w, u)
    )];
    if let Some(s) = e.sprache.as_deref().filter(|s| *s != "de") {
        hinweise.push(format!("Die Aufnahme ist laut Abschrift vermutlich {}. Die Analyse ist für deutsche Texte ausgelegt.", sprachname(s)));
    }
    for v in &e.verdaechtig {
        hinweise.push(format!("„{v}“ erfindet die Abschrift oft bei Stille oder Musik. Bitte prüfen, ob das wirklich gesagt wird."));
    }
    Ok(Eingelesen { text, hinweise, zeitmarken, erkennung: Some((Art::Abschrift, e.verfahren)), ..Eingelesen::default() })
}

/// Text mehrerer Teile: aufgeräumt, Zeilen zu Absätzen zusammengefügt.
fn absaetze<'a>(teile: impl Iterator<Item = &'a str>) -> String {
    teile.map(|t| pdf::zeilen_glaetten(&text_aufraeumen(t))).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

fn zaehlen(teile: &[Teil]) -> (u64, u64) {
    teile.iter().fold((0, 0), |(w, u), t| (w + u64::from(t.woerter), u + u64::from(t.unsicher)))
}

/// „Unsicher erkannt hat sie 12 von 340 Wörtern.“ – mit deutlicher Warnung, wenn es viele sind.
fn unsicher_satz(woerter: u64, unsicher: u64) -> String {
    if woerter == 0 {
        return String::new();
    }
    let anteil = unsicher as f64 / woerter as f64;
    let wort = if woerter == 1 { "Wort" } else { "Wörtern" };
    let grund = format!("Als unsicher eingestuft: {} von {} {wort}.", zahl(unsicher as usize), zahl(woerter as usize));
    if anteil >= VIELE_UNSICHER {
        format!("{grund} Das sind viele ({} %); die Analyse kann dadurch verfälscht sein.", (anteil * 100.0).round())
    } else {
        grund
    }
}

/// „2–4, 7 und 9“
fn seitenliste(seiten: &[u32]) -> String {
    let mut bereiche: Vec<(u32, u32)> = Vec::new();
    for &s in seiten {
        match bereiche.last_mut() {
            Some((_, bis)) if *bis + 1 == s => *bis = s,
            _ => bereiche.push((s, s)),
        }
    }
    let teile: Vec<String> = bereiche.iter().map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}–{b}") }).collect();
    match teile.split_last() {
        Some((letzter, rest)) if !rest.is_empty() => format!("{} und {letzter}", rest.join(", ")),
        _ => teile.join(""),
    }
}

/// „1:05“ oder „1:02:03“
pub fn zeit(sekunden: f64) -> String {
    let s = sekunden.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn sprachname(kennung: &str) -> String {
    match kennung {
        "en" => "englisch",
        "fr" => "französisch",
        "es" => "spanisch",
        "it" => "italienisch",
        "nl" => "niederländisch",
        "pl" => "polnisch",
        "tr" => "türkisch",
        "ru" => "russisch",
        "pt" => "portugiesisch",
        "uk" => "ukrainisch",
        "ar" => "arabisch",
        _ => return format!("nicht deutsch (Sprachkennung „{kennung}“)"),
    }
    .to_string()
}

/// Löscht beim Verlassen, auch nach einer Panik.
struct Aufraeumen {
    datei: PathBuf,
    ordner: Option<PathBuf>,
}

impl Drop for Aufraeumen {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.datei);
        if let Some(o) = &self.ordner {
            let _ = std::fs::remove_dir(o);
        }
    }
}

/// Legt einen Ordner an, in den nur der eigene Nutzer sehen darf. Ist er schon da, ist das ein
/// Fehler: Im gemeinsamen Zwischenordner könnte ihn jemand anderes angelegt haben.
fn eigener_ordner(pfad: &Path) -> std::io::Result<()> {
    let mut o = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut o, 0o700);
    o.create(pfad)
}

/// Legt eine neue Datei an, die nur der eigene Nutzer lesen darf; folgt keinem vorhandenen
/// Verweis und überschreibt nichts.
pub fn neue_datei(pfad: &Path) -> std::io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(pfad)
}

/// Ein Name, den niemand vorhersagen kann.
fn zufallsname() -> String {
    use std::hash::{BuildHasher, Hasher};
    let z = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("sentimental-{:016x}{:016x}", z(), z())
}

/// Schreibt Daten in eine vorübergehende Datei, ruft `f` mit ihrem Pfad auf und löscht sie
/// danach. `ablage`: siehe [`Erkenner::ablage`].
pub fn mit_datei<T>(daten: &[u8], endung: &str, ablage: Option<&Path>, f: impl FnOnce(&Path) -> T) -> Result<T, Fehler> {
    use std::io::Write;
    let gescheitert = |e: std::io::Error| fehler(format!("Die Datei lässt sich nicht für die Erkennung ablegen ({e})."));
    let ordner = match ablage {
        Some(a) => {
            if !a.is_dir() {
                eigener_ordner(a).or_else(|e| if a.is_dir() { Ok(()) } else { Err(e) }).map_err(gescheitert)?;
            }
            a.to_path_buf()
        }
        None => {
            let o = std::env::temp_dir().join(zufallsname());
            eigener_ordner(&o).map_err(gescheitert)?;
            o
        }
    };
    let datei = ordner.join(format!("{}.{endung}", zufallsname()));
    let weg = Aufraeumen { datei, ordner: ablage.is_none().then_some(ordner) };
    neue_datei(&weg.datei).and_then(|mut d| d.write_all(daten)).map_err(gescheitert)?;
    Ok(f(&weg.datei))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teil(text: &str, woerter: u32, unsicher: u32) -> Teil {
        Teil { text: text.into(), woerter, unsicher, ..Teil::default() }
    }

    #[test]
    fn anfrage_als_json() {
        let a = Anfrage { auftrag: Auftrag::Pdf { datei: "a.pdf".into(), seiten: vec![2, 3] }, abschriftmodell: None, ablage: None };
        let s = serde_json::to_string(&a).unwrap();
        assert_eq!(s, r#"{"auftrag":{"art":"pdf","datei":"a.pdf","seiten":[2,3]}}"#);
        assert_eq!(serde_json::from_str::<Anfrage>(&s).unwrap(), a);
        let m = Meldung::Fortschritt { anteil: 0.5, text: "Seite 1 von 2".into() };
        assert_eq!(serde_json::from_str::<Meldung>(&serde_json::to_string(&m).unwrap()).unwrap(), m);
    }

    #[test]
    fn bild_mit_hinweis() {
        let e = Erkannt { verfahren: "Tesseract 5.5.5".into(), teile: vec![teil("Das Hotel ist\nsehr schön.\n\nAlex Beispiel", 7, 1)], ..Erkannt::default() };
        let b = bild_eingelesen(e).unwrap();
        assert_eq!(b.text, "Das Hotel ist sehr schön.\nAlex Beispiel");
        assert!(b.hinweise[0].contains("Tesseract 5.5.5"), "{:?}", b.hinweise);
        assert_eq!(b.erkennung, Some((Art::Texterkennung, "Tesseract 5.5.5".to_string())));
        assert!(b.hinweise[0].contains("1 von 7 Wörtern") && b.hinweise[0].contains("viele (14 %)"), "{:?}", b.hinweise);
        let leer = Erkannt { teile: vec![teil("  \n", 0, 0)], ..Erkannt::default() };
        assert!(bild_eingelesen(leer).unwrap_err().0.contains("kein Text"));
    }

    #[test]
    fn pdf_seiten_werden_eingefuegt() {
        let seiten = vec!["Erste Seite.".to_string(), String::new(), String::new(), "Vierte Seite.".into(), String::new()];
        let e = Erkannt {
            verfahren: "T".into(),
            teile: [2, 3, 5].iter().map(|&s| Teil { seite: Some(s), ..teil(&format!("Seite {s} gescannt."), 3, 0) }).collect(),
            ..Erkannt::default()
        };
        let (text, hinweis) = pdf_mischen(seiten, e);
        let hinweis = hinweis.unwrap();
        assert_eq!(text, "Erste Seite.\nSeite 2 gescannt.\nSeite 3 gescannt.\nVierte Seite.\nSeite 5 gescannt.");
        assert!(hinweis.starts_with("Die Seiten 2–3 und 5 sind gescannt"), "{hinweis}");
        assert!(hinweis.contains("0 von 9 Wörtern") && !hinweis.contains("viele"), "{hinweis}");
        let (_, h) = pdf_mischen(vec![String::new()], Erkannt { teile: vec![Teil { seite: Some(1), ..teil("x", 1, 0) }], ..Erkannt::default() });
        assert!(h.unwrap().starts_with("Die PDF ist gescannt"));
        // Leere Seiten: kein Hinweis auf einen Scan, auch nicht bei unsinnigen Seitennummern.
        let leer = Erkannt { teile: vec![Teil { seite: Some(2), ..teil(" ", 0, 0) }, Teil { seite: Some(0), ..teil("x", 1, 0) }], ..Erkannt::default() };
        assert_eq!(pdf_mischen(vec!["Text.".into(), String::new()], leer), ("Text.".to_string(), None));
    }

    #[test]
    fn saetze_gehen_ueber_seiten_weiter() {
        let seiten = ["Die Zimmer waren groß und hell, aber das".to_string(), "Frühstück war kalt.\nNeuer Absatz.".into(), "Kurzer Titel".into(), "Zweiter Teil".into()];
        assert_eq!(seiten_verbinden(&seiten), "Die Zimmer waren groß und hell, aber das Frühstück war kalt.\nNeuer Absatz.\nKurzer Titel\nZweiter Teil");
        let getrennt = ["Die neue Bibliothek ist wirklich sehr hell und mo-".to_string(), "dern eingerichtet.".into()];
        assert_eq!(seiten_verbinden(&getrennt), "Die neue Bibliothek ist wirklich sehr hell und modern eingerichtet.");
    }

    #[test]
    fn abschrift_mit_zeitmarken() {
        let e = Erkannt {
            verfahren: "whisper.cpp".into(),
            teile: vec![
                Teil { beginn: Some(0.0), absatz: true, ..teil(" Guten Tag.", 2, 0) },
                Teil { beginn: Some(1.5), ..teil("Willkommen.", 1, 0) },
                Teil { beginn: Some(65.2), absatz: true, ..teil(" Das Essen war\nkalt.", 4, 0) },
            ],
            sprache: Some("en".into()),
            dauer: Some(3723.0),
            verdaechtig: vec!["Untertitel im Auftrag des ZDF".into()],
        };
        let a = abschrift_eingelesen(e, false).unwrap();
        assert_eq!(a.erkennung, Some((Art::Abschrift, "whisper.cpp".to_string())));
        assert_eq!(a.text, "Guten Tag. Willkommen.\nDas Essen war kalt.");
        assert_eq!(a.zeitmarken, vec![(0, 0.0), (11, 1.5), (23, 65.2)]);
        assert!(a.hinweise[0].contains("Länge 1:02:03") && a.hinweise[0].contains("nicht unterschieden"), "{:?}", a.hinweise);
        assert!(a.hinweise[1].contains("englisch"));
        assert!(a.hinweise[2].contains("ZDF"));
        assert!(abschrift_eingelesen(Erkannt::default(), true).unwrap_err().0.contains("Tonspur"));
    }

    #[test]
    fn hilfen() {
        assert_eq!(seitenliste(&[1, 2, 3, 7, 9, 10]), "1–3, 7 und 9–10");
        assert_eq!(seitenliste(&[4]), "4");
        assert_eq!((zeit(5.4), zeit(65.0), zeit(3600.0)), ("0:05".into(), "1:05".into(), "1:00:00".into()));
        assert_eq!(unsicher_satz(0, 0), "");
        assert_eq!(sprachname("xx"), "nicht deutsch (Sprachkennung „xx“)");
        assert!(OhneErkennung.erkennen(&Auftrag::Bild { datei: "x".into() }).is_err());
    }

    #[test]
    fn voruebergehende_dateien() {
        let d = tempfile::tempdir().unwrap();
        let ablage = d.path().join("zwischenablage");
        for a in [None, Some(ablage.as_path())] {
            let (pfad, inhalt) = mit_datei(b"abc", "txt", a, |p| (p.to_path_buf(), std::fs::read(p).unwrap())).unwrap();
            assert_eq!(inhalt, b"abc");
            assert!(!pfad.exists());
            assert_eq!(pfad.parent().unwrap().exists(), a.is_some(), "der eigene Unterordner im Zwischenordner verschwindet mit");
            #[cfg(unix)]
            mit_datei(b"abc", "txt", a, |p| {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(p.metadata().unwrap().permissions().mode() & 0o777, 0o600);
                assert_eq!(p.parent().unwrap().metadata().unwrap().permissions().mode() & 0o777, 0o700);
            })
            .unwrap();
            // Auch nach einer Panik bleibt nichts liegen.
            let gemerkt = std::sync::Mutex::new(None);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                mit_datei(b"abc", "txt", a, |p| {
                    *gemerkt.lock().unwrap() = Some(p.to_path_buf());
                    std::panic::resume_unwind(Box::new(()));
                })
            }));
            assert!(r.is_err() && !gemerkt.into_inner().unwrap().unwrap().exists());
        }
        // Vorhandenes wird nie überschrieben.
        std::fs::write(d.path().join("da"), "x").unwrap();
        assert!(neue_datei(&d.path().join("da")).is_err());
    }

    #[test]
    fn katalog_ist_vollstaendig() {
        for m in ABSCHRIFTMODELLE {
            assert!(m.adresse.starts_with(crate::netz::MODELL_HERKUNFT) && m.adresse.ends_with(m.datei), "{}", m.kennung);
            assert_eq!(m.sha256.len(), 64);
            assert!(m.bytes > 1_000_000);
        }
    }
}
