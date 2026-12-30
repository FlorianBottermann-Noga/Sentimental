//! Schreibt die Zusammenfassung der Quellen mit echten Sprachmodellen (Entwicklerwerkzeug).
//!
//! ```text
//! cargo run --release -p sentiment-kern --example zusammenfassung_proben -- \
//!     <sentiment-sprachmodell> <erstes.gguf> <zweites.gguf | -> <antworten.jsonl> <projekt.json> \
//!     [--aus projekt-neu.json] [--html bericht.html]
//! ```
//!
//! Das Projekt kommt aus dem Beispiel `beispielprojekt`. Jede Antwort steht danach in
//! `antworten.jsonl`; ein zweiter Lauf fragt nur, was dort fehlt. Die Fehlerausgabe zeigt jede
//! Frage und Antwort, damit sich Anleitungen verbessern lassen.

use sentiment_kern::sprachmodell::{Anfrage, Meldung};
use sentiment_kern::zusammenfassung::{absatz, kontext, zusammenfassen, Arbeit, Modelle};
use sentiment_kern::{bericht, Abbruch, Projekt};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Prozess {
    modell: String,
    kind: Child,
    ein: ChildStdin,
    aus: std::io::Lines<BufReader<ChildStdout>>,
}

struct Echt {
    programm: String,
    modelle: [String; 2],
    kontext: u32,
    datei: String,
    bekannt: HashMap<String, String>,
    prozess: Option<Prozess>,
}

impl Echt {
    fn fragen(&mut self, modell: &str, anfrage: &Anfrage) -> Option<String> {
        if self.prozess.as_ref().is_some_and(|p| p.modell != modell) {
            if let Some(mut p) = self.prozess.take() {
                drop(p.ein);
                let _ = p.kind.wait();
            }
        }
        let p = self.prozess.get_or_insert_with(|| {
            let mut kind = Command::new(&self.programm)
                .args(["--modell", modell, "--plaetze", "1", "--kontext", &self.kontext.to_string()])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("Modellprozess startet");
            let ein = kind.stdin.take().unwrap();
            let mut aus = BufReader::new(kind.stdout.take().unwrap()).lines();
            eprintln!("{}", aus.next().unwrap().unwrap());
            Prozess { modell: modell.into(), kind, ein, aus }
        });
        writeln!(p.ein, "{}", serde_json::to_string(anfrage).unwrap()).unwrap();
        p.ein.flush().unwrap();
        match serde_json::from_str(&p.aus.next().unwrap().unwrap()).unwrap() {
            Meldung::Antwort { text, token, ms, .. } => {
                eprintln!("   ({token} Token, {} s)", ms / 1000);
                Some(text)
            }
            andere => {
                eprintln!("   {andere:?}");
                None
            }
        }
    }
}

impl Modelle for Echt {
    fn antworten(&mut self, arbeit: Arbeit, anfragen: &[Anfrage]) -> Result<Vec<Option<String>>, Abbruch> {
        let modell = self.modelle[usize::from(arbeit.zweites())].clone();
        let mut aus = Vec::new();
        for (i, a) in anfragen.iter().enumerate() {
            eprintln!("== {arbeit:?} {} von {}\n{}", i + 1, anfragen.len(), a.abschnitte[0].text);
            let schluessel = format!("{}|{}", modell.rsplit('/').next().unwrap_or_default(), serde_json::to_string(a).unwrap());
            let antwort = match self.bekannt.get(&schluessel) {
                Some(t) => Some(t.clone()),
                None => {
                    let t = self.fragen(&modell, a);
                    if let Some(t) = &t {
                        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.datei).unwrap();
                        writeln!(f, "{}", serde_json::to_string(&(&schluessel, t)).unwrap()).unwrap();
                    }
                    t
                }
            };
            eprintln!("-> {}\n", antwort.as_deref().unwrap_or("keine Antwort"));
            aus.push(antwort);
        }
        Ok(aus)
    }

    fn zwei(&self) -> bool {
        self.modelle[0] != self.modelle[1]
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [programm, erstes, zweites, datei, projekt, weitere @ ..] = &a[..] else {
        return Err(
            "Aufruf: zusammenfassung_proben <sentiment-sprachmodell> <erstes.gguf> <zweites.gguf | -> <antworten.jsonl> <projekt.json> [--aus neu.json] [--html bericht.html]"
                .into(),
        );
    };
    let wert = |name: &str| weitere.iter().position(|w| w == name).and_then(|i| weitere.get(i + 1));
    let mut p: Projekt = serde_json::from_str(&std::fs::read_to_string(projekt)?)?;
    let bekannt = std::fs::read_to_string(datei).unwrap_or_default().lines().filter_map(|z| serde_json::from_str(z).ok()).collect();
    let zweites = if zweites == "-" { erstes } else { zweites };
    let mut echt = Echt { programm: programm.clone(), modelle: [erstes.clone(), zweites.clone()], kontext: kontext(&p), datei: datei.clone(), bekannt, prozess: None };
    let beginn = std::time::Instant::now();
    let z = zusammenfassen(&p, &mut echt)?;
    if let Some(mut k) = echt.prozess.take() {
        drop(k.ein);
        k.kind.wait()?;
    }
    println!("Nach {} s:", beginn.elapsed().as_secs());
    match &z {
        None => println!("keine Zusammenfassung"),
        Some(z) => {
            println!("\n# {}\n\n{}\n", z.ueberschrift, absatz(&z.einstieg));
            for e in &z.eckdaten {
                println!("- {}: {}", e.was, e.wert);
            }
            for k in &z.kapitel {
                println!("\n## {}\n{}", k.titel, absatz(&k.saetze));
            }
            println!("\n## Was jede Quelle sagt");
            for k in &z.quellen {
                let titel = p.quellen.iter().find(|q| q.id == k.quelle_id).map(|q| q.titel.as_str()).unwrap_or_default();
                println!("- {titel}: {}", k.text);
            }
        }
    }
    p.zusammenfassung = z;
    if let Some(pfad) = wert("--aus") {
        std::fs::write(pfad, serde_json::to_string(&p)?)?;
    }
    if let (Some(pfad), Some(analyse)) = (wert("--html"), &p.analyse) {
        std::fs::write(pfad, bericht::html(&p, analyse, "Sentimental"))?;
    }
    Ok(())
}
