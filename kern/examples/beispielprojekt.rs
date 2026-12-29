//! Baut aus Textdateien ein analysiertes Projekt und gibt es als JSON aus.
//! Für Tests der Oberfläche und für Beispielberichte:
//!
//! ```text
//! cargo run -p sentiment-kern --example beispielprojekt -- "Name" a.txt@2026-05-14 b.txt@1863 \
//!     [--frage "Wie …?"] [--stichtag "Spieltag" 2026-05-16] [--html bericht.html] [--md bericht.md]
//! ```
//!
//! Hinter `@` steht das Datum der Quelle (Tag, Monat oder Jahr). Die Klassen kommen von der
//! Demo-Wortliste, die Zahlen sagen also nichts über die Texte.

use sentiment_kern::{analysieren, bericht, DemoWortliste, Projekt, QuellenArt};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let name = args.next().ok_or("Name des Projekts fehlt")?;
    let mut projekt = Projekt::neu(&name).map_err(|e| e.0)?;
    let (mut html, mut md) = (None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--html" => html = args.next(),
            "--md" => md = args.next(),
            "--frage" => projekt.frage_setzen(&args.next().unwrap_or_default()).map_err(|e| e.0)?,
            "--stichtag" => {
                let (name, datum) = (args.next().unwrap_or_default(), args.next().unwrap_or_default());
                projekt.stichtag_setzen(&name, &datum).map_err(|e| e.0)?;
            }
            angabe => {
                let (pfad, datum) = angabe.split_once('@').unwrap_or((angabe, ""));
                let text = std::fs::read_to_string(pfad)?;
                let titel = Path::new(pfad).file_stem().and_then(|s| s.to_str()).unwrap_or(pfad).to_string();
                projekt.quelle_hinzufuegen(QuellenArt::Datei, &titel, &text, Some(titel.clone())).map_err(|e| e.0)?;
                if !datum.is_empty() {
                    let id = projekt.quellen.last().map(|q| q.id.clone()).unwrap_or_default();
                    projekt.datum_setzen(&id, datum).map_err(|e| e.0)?;
                }
            }
        }
    }
    let analyse = analysieren(&projekt, &DemoWortliste);
    let programm = concat!("Sentimental ", env!("CARGO_PKG_VERSION"));
    if let Some(p) = html {
        std::fs::write(p, bericht::html(&projekt, &analyse, programm))?;
    }
    if let Some(p) = md {
        std::fs::write(p, bericht::markdown(&projekt, &analyse, programm))?;
    }
    projekt.analyse = Some(analyse);
    println!("{}", serde_json::to_string(&projekt)?);
    Ok(())
}
