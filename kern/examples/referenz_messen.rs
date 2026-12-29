//! Referenzmessung des Sprachmodells an einem Datensatz mit Bewertungen von Menschen
//! (Entwicklerwerkzeug). Der Messplan steht in `docs/REFERENZMESSUNG.md`.
//!
//! Aufruf: `cargo run --release -p sentiment-kern --example referenz_messen -- \
//!   <sentiment-sprachmodell> <modell.gguf> <ausgabe.json> <daten.tsv>… [--datensatz germeval|potts|potts-meinungen]
//!   [--je-klasse n] [--nur-zaehlen]`
//!
//! - **GermEval 2017** (`--datensatz germeval`, Standard): <https://ltdata1.informatik.uni-hamburg.de/germeval2017/>
//!   (CC BY 4.0), Test- und Entwicklungsdaten in dieser Reihenfolge: `test_syn-2017-09-15.tsv`,
//!   `test_dia-2017-09-15.tsv`, `dev-2017-09-15.tsv`. Ergebnis: `kern/daten/referenz/<Modell>/germeval2017.json`.
//! - **PotTS** (`--datensatz potts`): <https://huggingface.co/datasets/Alienmaster/PotTS> in der
//!   Fassung `3ca0b711a41a7b0ab0ea895a81f2442119845913` (MIT), Entwicklungs- und Testdaten in dieser
//!   Reihenfolge: `dev/7.*.tsv`, `test/8.*.tsv`, `test/9.*.tsv`, jeweils nach Bytes sortiert
//!   (`LC_ALL=C`). Die Reihenfolge bestimmt die Ziehung mit und steht im Ergebnis unter `dateien`. Die
//!   Lerndaten (`train/`) bleiben für eine spätere Arbeit an der Anleitung. Ergebnis:
//!   `kern/daten/referenz/<Modell>/potts.json`.
//! - **PotTS (Meinungen)** (`--datensatz potts-meinungen`): dieselben Dateien, aber bewertet nach
//!   den Markierungen der Fachleute statt nach der Bewertung der Fassung (siehe [`meinung`]).
//!   Ergebnis: `kern/daten/referenz/<Modell>/potts-meinungen.json` (die Hauptmessung, die jedes
//!   Modell des Katalogs braucht).
//!
//! Die Prüfsummen der Dateien stehen im Ergebnis. Ins Repository kommen keine Texte, nur das Ergebnis.
//!
//! Zur Arbeit an der Anleitung, nur mit den Lerndaten: `--anleitung <datei>` misst mit einer
//! anderen Anleitung (das Ergebnis trägt dann die Kennung `entwurf` und gehört nicht ins
//! Repository), `--einzeln <datei.tsv>` schreibt je Text Bewertung, Antwort des Modells und Text
//! zur Fehlersuche (enthält Texte des Datensatzes, also nur in einen Ordner außerhalb des
//! Repositorys).
//!
//! Ablauf, damit die Messung zur App passt und sich wiederholen lässt:
//! 1. Texte mit der Bewertung positiv, neutral oder negativ, wie der Datensatz sie angibt. Bei
//!    GermEval nur Texte, die für die Deutsche Bahn relevant sind; bei PotTS nur Zeilen mit genau
//!    sieben Spalten (sonst steht ein Tabulator im Text und die Spalten sind verschoben).
//! 2. Nur Texte, die die App als einen Abschnitt liest (sonst bewertet die App etwas anderes als
//!    der Datensatz), und die das Modell überhaupt bekommt ([`vorab`]). Doppelte Texte zählen
//!    einmal; widersprechen sich ihre Bewertungen, fallen sie weg.
//! 3. Je Klasse zufällig `n` Texte (Standard 100) mit festem Startwert, geschichtet, damit die
//!    seltene Klasse „positiv“ genug Texte hat.
//! 4. Bewertet wird wie in der App: gleiche Anfrage, gleiche Auswertung mit Belegprüfung.

use sentiment_kern::abschnitte::zerlegen;
use sentiment_kern::guete::{guete, Zufall};
use sentiment_kern::referenz::{Datei, Referenzmessung, Verwechslung};
use sentiment_kern::sprachmodell::{anfrage, auswerten, verfahren_info, vorab, Meldung, FRUEHERE, KATALOG};
use sentiment_kern::Klasse;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const STARTWERT: u64 = 2017;
/// Wie viele Abschnitte die App in einer Anfrage schickt.
const JE_ANFRAGE: usize = 256;

#[derive(Clone, Copy, PartialEq)]
enum Datensatz {
    GermEval,
    /// PotTS mit der Bewertung, wie die Fassung des Datensatzes sie angibt.
    PotTS,
    /// PotTS mit der Bewertung aus den Markierungen der Fachleute: nur Meinungen mit Gegenstand.
    PotTSMeinungen,
}

/// Bewertung eines PotTS-Tweets aus den Markierungen (letzte Spalte): positiv oder negativ, wenn
/// Meinungen („Sentiment“, Gegenstand und wertender Ausdruck zusammen) in genau dieser Richtung
/// markiert sind; neutral, wenn gar nichts markiert ist. Sonst `None`: nur wertende Wörter oder
/// Emoticons ohne Meinung, Vergleiche oder beide Richtungen.
fn meinung(markierungen: &str) -> Option<&'static str> {
    let eintraege: Vec<&str> = markierungen.split([' ', '|']).collect();
    let richtungen: std::collections::BTreeSet<&str> =
        eintraege.iter().filter(|e| e.starts_with("Sentiment::")).filter_map(|e| e.split_once("::Polarity=").map(|(_, r)| r)).collect();
    let meinung = eintraege.iter().any(|e| e.starts_with("Sentiment::"));
    let wertend = eintraege.iter().any(|e| e.starts_with("EmoExpression::"));
    let richtungen: Vec<&str> = richtungen.into_iter().collect();
    match (meinung, &richtungen[..]) {
        (true, ["positive"]) => Some("positive"),
        (true, ["negative"]) => Some("negative"),
        (false, _) if !wertend => Some("neutral"),
        _ => None,
    }
}

struct Text {
    datei: usize,
    zeile: usize,
    text: String,
    klasse: Klasse,
}

fn lesen(dateien: &[String], datensatz: Datensatz) -> (Vec<Text>, Vec<Datei>) {
    let mut texte = Vec::new();
    let mut infos = Vec::new();
    for (d, pfad) in dateien.iter().enumerate() {
        let bytes = std::fs::read(pfad).expect("Datei lesbar");
        let pfad_ = std::path::Path::new(pfad);
        let datei = pfad_.file_name().unwrap().to_string_lossy();
        let name = match datensatz {
            // Bei PotTS gehört der Ordner (dev, test) zum Namen.
            Datensatz::PotTS | Datensatz::PotTSMeinungen => format!("{}/{datei}", pfad_.parent().and_then(|o| o.file_name()).unwrap_or_default().to_string_lossy()),
            Datensatz::GermEval => datei.into_owned(),
        };
        infos.push(Datei { name, sha256: hex::encode(Sha256::digest(&bytes)) });
        for (z, zeile) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            let spalten: Vec<&str> = zeile.split('\t').collect();
            let (text, relevant, stimmung) = match (datensatz, &spalten[..]) {
                (Datensatz::GermEval, [_, text, relevant, stimmung, ..]) => (*text, *relevant == "true", *stimmung),
                (Datensatz::PotTS, [_, stimmung, text, _, _, _, _]) => (*text, true, *stimmung),
                (Datensatz::PotTSMeinungen, [_, _, text, _, _, _, markierungen]) => match meinung(markierungen) {
                    Some(stimmung) => (*text, true, stimmung),
                    None => continue,
                },
                _ => continue,
            };
            let klasse = match stimmung {
                "positive" => Klasse::Positiv,
                "neutral" => Klasse::Neutral,
                "negative" => Klasse::Negativ,
                _ => continue,
            };
            if relevant {
                texte.push(Text { datei: d, zeile: z + 1, text: text.trim().to_string(), klasse });
            }
        }
    }
    (texte, infos)
}

/// Liest die App den Text als genau einen Abschnitt, und bekommt das Modell ihn?
fn passt(text: &str) -> bool {
    zerlegen(text).iter().filter(|a| a.chars().any(char::is_alphabetic)).count() == 1 && vorab(text).is_none()
}

fn auswahl(texte: Vec<Text>, je_klasse: usize) -> (Vec<Text>, BTreeMap<Klasse, usize>) {
    // Doppelte Texte einmal; widersprüchlich bewertete gar nicht.
    let mut klassen: HashMap<String, Vec<Klasse>> = HashMap::new();
    for t in &texte {
        klassen.entry(t.text.clone()).or_default().push(t.klasse);
    }
    let mut gesehen = std::collections::HashSet::new();
    let mut kandidaten: BTreeMap<Klasse, Vec<Text>> = BTreeMap::new();
    for t in texte {
        let k = &klassen[&t.text];
        if k.iter().all(|x| *x == t.klasse) && passt(&t.text) && gesehen.insert(t.text.clone()) {
            kandidaten.entry(t.klasse).or_default().push(t);
        }
    }
    let verfuegbar = kandidaten.iter().map(|(k, v)| (*k, v.len())).collect();
    let mut z = Zufall::neu(STARTWERT);
    let mut aus = Vec::new();
    for (_, mut v) in kandidaten {
        v.sort_by_key(|t| (t.datei, t.zeile));
        for i in (1..v.len()).rev() {
            let j = z.bis(i + 1);
            v.swap(i, j);
        }
        v.truncate(je_klasse);
        v.sort_by_key(|t| (t.datei, t.zeile));
        aus.extend(v);
    }
    (aus, verfuegbar)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, programm, modell, ausgabe, weitere @ ..] = &a[..] else {
        eprintln!("Aufruf: referenz_messen <sentiment-sprachmodell> <modell.gguf> <ausgabe.json> <daten.tsv>… [--datensatz germeval|potts|potts-meinungen] [--je-klasse n] [--nur-zaehlen]");
        std::process::exit(2);
    };
    // Daten sind alle .tsv-Angaben, die nicht Wert eines Schalters sind (etwa `--einzeln x.tsv`).
    let tsv: Vec<String> = weitere.iter().enumerate().filter(|(i, w)| w.ends_with(".tsv") && !(*i > 0 && weitere[i - 1].starts_with("--"))).map(|(_, w)| w.clone()).collect();
    let datensatz = match weitere.iter().position(|w| w == "--datensatz").and_then(|i| weitere.get(i + 1)).map(String::as_str) {
        None | Some("germeval") => Datensatz::GermEval,
        Some("potts") => Datensatz::PotTS,
        Some("potts-meinungen") => Datensatz::PotTSMeinungen,
        Some(anderer) => {
            eprintln!("Unbekannter Datensatz: {anderer} (germeval, potts oder potts-meinungen)");
            std::process::exit(2);
        }
    };
    let je_klasse = weitere.iter().position(|w| w == "--je-klasse").and_then(|i| weitere.get(i + 1)?.parse().ok()).unwrap_or(100);
    let (texte, dateien) = lesen(&tsv, datensatz);
    let gelesen = texte.len();
    let (auswahl, verfuegbar) = auswahl(texte, je_klasse);
    println!("Gelesen: {gelesen}; passend je Klasse: {verfuegbar:?}; ausgewählt: {}", auswahl.len());
    if weitere.iter().any(|w| w == "--nur-zaehlen") {
        return;
    }

    let sha = hex::encode(Sha256::digest(std::fs::read(modell).expect("Modell lesbar")));
    // Ein anderes Modell lässt sich zum Vergleich messen; mitgeliefert wird nur die Messung des
    // Modells der App (der Test in `referenz.rs` prüft das).
    let name = if let Some(m) = KATALOG.iter().chain(&FRUEHERE).find(|m| m.sha256 == sha) {
        m.name.to_string()
    } else {
        eprintln!("Hinweis: kein Modell des Katalogs, nur zum Vergleich.");
        std::path::Path::new(modell).file_stem().map_or_else(|| "Modell".into(), |s| s.to_string_lossy().into_owned())
    };
    let mut info = verfahren_info(&name, &sha);
    let wert = |schalter: &str| weitere.iter().position(|w| w == schalter).and_then(|i| weitere.get(i + 1)).cloned();
    let anleitung = wert("--anleitung").map(|d| std::fs::read_to_string(d).expect("Anleitung lesbar"));
    if anleitung.is_some() {
        eprintln!("Hinweis: Entwurf einer Anleitung; das Ergebnis gehört nicht ins Repository.");
        info.kennung = "entwurf".into();
    }
    let mut antworten: HashMap<u64, String> = HashMap::new();
    let start = std::time::Instant::now();
    let mut kind = Command::new(programm).args(["--modell", modell]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("Modellprozess startet");
    let mut ein = kind.stdin.take().unwrap();
    let mut aus = BufReader::new(kind.stdout.take().unwrap()).lines();
    println!("{}", aus.next().unwrap().unwrap());
    let mut gesagt: HashMap<u64, Klasse> = HashMap::new();
    let mut fehler = 0;
    let ids: Vec<usize> = (0..auswahl.len()).collect();
    for teil in ids.chunks(JE_ANFRAGE) {
        let mut a = anfrage(teil.iter().map(|&i| (i as u64, auswahl[i].text.as_str())));
        if let Some(t) = &anleitung {
            a.anleitung.clone_from(t);
        }
        writeln!(ein, "{}", serde_json::to_string(&a).unwrap()).unwrap();
        ein.flush().unwrap();
        for _ in teil {
            match serde_json::from_str::<Meldung>(&aus.next().expect("Antwort").unwrap()).unwrap() {
                Meldung::Antwort { id, text, .. } => {
                    gesagt.insert(id, auswerten(&auswahl[id as usize].text, &text).klasse);
                    antworten.insert(id, text);
                }
                Meldung::Fehler { id: Some(id), text } => {
                    eprintln!("Fehler bei {id}: {text}");
                    fehler += 1;
                    gesagt.insert(id, Klasse::NichtBeurteilbar);
                }
                andere => panic!("unerwartet: {andere:?}"),
            }
            if gesagt.len().is_multiple_of(25) {
                eprintln!("{} von {} nach {} s", gesagt.len(), auswahl.len(), start.elapsed().as_secs());
            }
        }
    }
    drop(ein);
    let _ = kind.wait();
    println!("Bewertet in {} s, {fehler} Fehler", start.elapsed().as_secs());

    if let Some(pfad) = wert("--einzeln") {
        let mut f = std::fs::File::create(pfad).expect("Datei für Einzelergebnisse schreibbar");
        for (i, t) in auswahl.iter().enumerate() {
            let id = i as u64;
            let antwort = antworten.get(&id).map_or("", String::as_str).replace(['\t', '\n'], " ");
            writeln!(f, "{}\t{}\t{}\t{}", t.klasse.name(), gesagt[&id].name(), antwort, t.text.replace(['\t', '\n'], " ")).unwrap();
        }
    }
    let paare: Vec<(Klasse, Klasse)> = auswahl.iter().enumerate().map(|(i, t)| (t.klasse, gesagt[&(i as u64)])).collect();
    let mut verwechslung: BTreeMap<Klasse, BTreeMap<Klasse, usize>> = BTreeMap::new();
    for (h, v) in &paare {
        *verwechslung.entry(*h).or_default().entry(*v).or_default() += 1;
    }
    let zahl = |k: Klasse| verwechslung.get(&k).map_or(0, |v| v.values().sum::<usize>());
    let (p, n, m) = (zahl(Klasse::Positiv), zahl(Klasse::Neutral), zahl(Klasse::Negativ));
    let (datensatz, textsorte, urheber, lizenz, adresse, auswahl, einordnung) = match datensatz {
        Datensatz::GermEval => (
            "GermEval 2017",
            "Tweets und Beiträge aus sozialen Medien über die Deutsche Bahn",
            "Michael Wojatzki, Eugen Ruppert, Sarah Holschneider, Torsten Zesch, Chris Biemann",
            "CC BY 4.0",
            "https://ltdata1.informatik.uni-hamburg.de/germeval2017/",
            format!("Ausgewählt wurden aus den Test- und Entwicklungsdaten Texte, die der Datensatz als relevant für die Deutsche Bahn führt und die die App als einen einzigen Abschnitt liest, ohne doppelte; daraus zufällig mit festem Startwert {p} positive, {n} neutrale und {m} negative."),
            "GermEval bewertet, wie ein Text zur Deutschen Bahn steht, und zählt dabei auch sachliche Meldungen als positiv oder negativ; die App zählt nur ausdrückliche Wertungen. Deshalb dient diese Messung dem Vergleich und entscheidet nicht, ob das Verfahren belastbar ist.",
        ),
        Datensatz::PotTS => (
            "PotTS",
            "Tweets aus Alltag und Politik von 2013",
            "Uladzimir Sidarenka",
            "MIT",
            "https://huggingface.co/datasets/Alienmaster/PotTS/tree/3ca0b711a41a7b0ab0ea895a81f2442119845913",
            format!("Ausgewählt wurden aus den Entwicklungs- und Testdaten Tweets mit der Bewertung des Datensatzes, die die App als einen einzigen Abschnitt liest, ohne doppelte; daraus zufällig mit festem Startwert {p} positive, {n} neutrale und {m} negative."),
            "Die Fassung des Datensatzes zählt auch einzelne wertende Wörter, Emoticons und subjektive Tatsachen (etwa „Weißer Rauch“) als Bewertung, die App nicht; deshalb dient diese Messung dem Vergleich.",
        ),
        Datensatz::PotTSMeinungen => (
            "PotTS (Meinungen)",
            "Tweets aus Alltag und Politik von 2013",
            "Uladzimir Sidarenka",
            "MIT",
            "https://huggingface.co/datasets/Alienmaster/PotTS/tree/3ca0b711a41a7b0ab0ea895a81f2442119845913",
            format!("Bewertet nach den Markierungen der Fachleute: positiv oder negativ, wenn Meinungen mit Gegenstand in genau dieser Richtung markiert sind, neutral, wenn nichts markiert ist; Tweets mit nur wertenden Wörtern oder Emoticons und mit Vergleichen fallen weg. Daraus wurden aus den Entwicklungs- und Testdaten Tweets ausgewählt, die die App als einen einzigen Abschnitt liest, ohne doppelte, und zufällig mit festem Startwert {p} positive, {n} neutrale und {m} negative gezogen."),
            "So zählt nur, was die App bewertet: Meinungen mit Gegenstand und wertendem Ausdruck, von zwei Fachleuten markiert; deshalb ist diese Messung maßgeblich.",
        ),
    };
    let messung = Referenzmessung {
        verfahren: info.kennung,
        datensatz: datensatz.into(),
        textsorte: textsorte.into(),
        urheber: urheber.into(),
        lizenz: lizenz.into(),
        adresse: adresse.into(),
        dateien,
        auswahl,
        einordnung: einordnung.into(),
        gemessen_am: chrono::Local::now().format("%Y-%m-%d").to_string(),
        verwechslung: verwechslung.into_iter().map(|(klasse, gesagt)| Verwechslung { klasse, gesagt }).collect(),
        guete: guete(&paare).expect("Paare"),
        ohne_strittige: false,
    };
    let json = serde_json::to_string_pretty(&messung).unwrap() + "\n";
    std::fs::write(ausgabe, json).expect("Ausgabe schreibbar");
    println!("{}", sentiment_kern::referenz::satz(&messung, &[]));
}
