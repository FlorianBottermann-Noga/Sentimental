//! Misst ein lokales Sprachmodell an Beispielabschnitten (Entwicklerwerkzeug).
//!
//! Aufruf: `cargo run --release -p sentiment-kern --example sprachmodell_messen -- \
//!   <sentiment-sprachmodell> <modell.gguf> <abschnitte.txt> [--einzeln] [--threads n]`
//! Eine Zeile der Textdatei ist ein Abschnitt. Alle gehen in einer Anfrage an den Modellprozess,
//! mit `--einzeln` jeder für sich. Weitere Angaben gehen an den Prozess. Ausgegeben werden je
//! Abschnitt Klasse, Belege und Hinweise, am Ende die Gesamtzeit.

use sentiment_kern::sprachmodell::{anfrage, auswerten, Meldung};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let [_, programm, modell, datei, weitere @ ..] = &a[..] else {
        eprintln!("Aufruf: sprachmodell_messen <sentiment-sprachmodell> <modell.gguf> <abschnitte.txt> [--einzeln] [--threads n]");
        std::process::exit(2);
    };
    let einzeln = weitere.iter().any(|w| w == "--einzeln");
    let weitere: Vec<&String> = weitere.iter().filter(|w| *w != "--einzeln").collect();
    let abschnitte: Vec<String> = std::fs::read_to_string(datei).expect("Datei lesbar").lines().map(str::trim).filter(|z| !z.is_empty()).map(String::from).collect();
    let start = std::time::Instant::now();
    let mut kind = Command::new(programm).args(["--modell", modell]).args(weitere).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("startet");
    let mut ein = kind.stdin.take().unwrap();
    let mut aus = BufReader::new(kind.stdout.take().unwrap()).lines();
    let bereit: Meldung = serde_json::from_str(&aus.next().unwrap().unwrap()).unwrap();
    println!("{bereit:?} nach {} ms", start.elapsed().as_millis());
    let start = std::time::Instant::now();
    let stapel: Vec<Vec<(u64, &str)>> = if einzeln {
        abschnitte.iter().enumerate().map(|(i, t)| vec![(i as u64, t.as_str())]).collect()
    } else {
        vec![abschnitte.iter().enumerate().map(|(i, t)| (i as u64, t.as_str())).collect()]
    };
    let mut antworten = BTreeMap::new();
    for s in stapel {
        writeln!(ein, "{}", serde_json::to_string(&anfrage(s.iter().copied())).unwrap()).unwrap();
        ein.flush().unwrap();
        for _ in &s {
            match serde_json::from_str::<Meldung>(&aus.next().unwrap().unwrap()).unwrap() {
                Meldung::Antwort { id, text, token, ms, .. } => {
                    antworten.insert(id, (format!("{ms} ms, {token} Token"), text));
                }
                Meldung::Fehler { id, text } => {
                    antworten.insert(id.unwrap_or(u64::MAX), ("Fehler".into(), text));
                }
                andere => println!("{andere:?}"),
            }
        }
    }
    let gesamt = start.elapsed().as_millis();
    drop(ein);
    let _ = kind.wait();
    for (id, (zeit, text)) in &antworten {
        let t = &abschnitte[*id as usize];
        let b = auswerten(t, text);
        println!("\n[{id}] {t}\n    {zeit}: {text}\n    → {:?} {:?}", b.klasse, b.hinweise);
        for beleg in &b.belege {
            println!("      {:?} {:?}: «{}» ({}..{})", beleg.richtung, beleg.gegenstand, beleg.wort, beleg.von, beleg.bis);
        }
    }
    println!("\nGesamt: {gesamt} ms für {} Abschnitte, {} ms je Abschnitt", abschnitte.len(), gesamt / abschnitte.len().max(1) as u128);
}
