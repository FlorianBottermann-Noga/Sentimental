//! Schreibt einen Beispielbericht (HTML, Markdown, Typst, PDF, Kurzfassung als JPEG, Einzelbilder
//! als PNG, CSV und das Projekt als JSON) mit frei erfundenen Daten:
//! `cargo run -p sentiment-pdf --example beispielbericht -- ZIELORDNER [PROJEKT.json]`
//! Mit einer Projektdatei (etwa aus dem Beispiel `beispielprojekt`) entstehen die Berichte daraus.

use sentiment_kern::modell::{NeueZeile, TabellenInfo};
use sentiment_kern::{bericht, typst, DemoWortliste, Projekt, QuellenArt};

fn main() {
    let ziel = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&ziel).expect("Zielordner");
    let p: Projekt = match std::env::args().nth(2) {
        Some(datei) => serde_json::from_slice(&std::fs::read(datei).expect("Projektdatei")).expect("Projekt"),
        None => umfrage(),
    };
    let a = p.analyse.clone().unwrap_or_else(|| sentiment_kern::analysieren(&p, &DemoWortliste));
    schreiben(&p, &a, &ziel);
}

/// Eine frei erfundene Umfrage mit Datum und Standort je Antwort, dazu eine Webseite.
fn umfrage() -> Projekt {
    let mut p = Projekt::neu("Umfrage Mensa am Campus Beispiel").expect("Name");
    let antworten = [
        "Das Essen war hervorragend und frisch.",
        "Leider kalt und viel zu teuer.",
        "Freundliche Bedienung, gerne wieder.",
        "Die Wartezeit war lang. Das Personal war freundlich.",
        "Nichts Besonderes.",
        "Schlechte Auswahl für Vegetarier.",
        "Super Salatbar!",
        "Das Dessert war lecker, der Kaffee leider schlecht.",
    ];
    // 360 Antworten über zwölf Wochen; im Herbst werden die Antworten freundlicher.
    let beginn = chrono::NaiveDate::from_ymd_opt(2026, 9, 7).expect("Datum");
    let zeilen = (0..360)
        .map(|i| {
            let tag = i * 84 / 360;
            let verschiebung = if tag > 40 { 3 } else { 0 };
            NeueZeile {
                nr: i + 2,
                text: antworten[(i * 7 + i / 5 + verschiebung * (i % 2)) % antworten.len()].into(),
                datum: Some((beginn + chrono::Duration::days(tag as i64)).format("%Y-%m-%d").to_string()),
                gruppe: Some(["Nord", "Süd", "Mitte"][i % 3].into()),
            }
        })
        .collect();
    let info = TabellenInfo { blatt: Some("Antworten".into()), textspalte: "Antwort".into(), datumsspalte: Some("Datum".into()), gruppenspalte: Some("Standort".into()) };
    let q = p.tabelle_hinzufuegen(QuellenArt::Datei, "mensa-umfrage.xlsx", Some("mensa-umfrage.xlsx".into()), info, zeilen).expect("Tabelle");
    q.format = Some("xlsx".into());
    let w = p
        .quelle_hinzufuegen(
            QuellenArt::Adresse,
            "Neue Mensa eröffnet",
            "Die neue Mensa ist hell und freundlich. Die Preise sind leider hoch.",
            Some("https://example.org/mensa".into()),
        )
        .expect("Seite");
    w.format = Some("html".into());
    w.datum = Some("2026-10-14".into());
    p
}

fn schreiben(p: &Projekt, a: &sentiment_kern::Analyse, ziel: &std::path::Path) {
    let mut mit_analyse = p.clone();
    mit_analyse.analyse = Some(a.clone());
    std::fs::write(ziel.join("projekt.json"), serde_json::to_vec_pretty(&mit_analyse).expect("JSON")).expect("Projekt");
    let programm = concat!("Sentimental ", env!("CARGO_PKG_VERSION"));
    let quelltext = typst::bericht(p, a, programm);
    std::fs::write(ziel.join("bericht.html"), bericht::html(p, a, programm)).expect("HTML");
    std::fs::write(ziel.join("bericht.md"), bericht::markdown(p, a, programm)).expect("Markdown");
    std::fs::write(ziel.join("bericht.typ"), &quelltext).expect("Typst");
    std::fs::write(ziel.join("ergebnis.csv"), bericht::ergebnis_csv(p, a)).expect("CSV");
    match sentiment_pdf::setzen(&quelltext, (2026, 12, 15)) {
        Ok(pdf) => std::fs::write(ziel.join("bericht.pdf"), pdf).expect("PDF"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    match sentiment_pdf::jpeg(&typst::kurzfassung(p, a, programm), (2026, 12, 15), 1080) {
        Ok(jpg) => std::fs::write(ziel.join("kurzfassung.jpg"), jpg).expect("JPEG"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    // Die Einzelbilder wie unter „Weitere › Einzelbilder (PNG)“, im Unterordner „bilder“.
    let bilder = ziel.join("bilder");
    std::fs::create_dir_all(&bilder).expect("Bilderordner");
    for b in typst::bilder(p, a, programm) {
        match sentiment_pdf::bild(&b.quelltext, (2026, 12, 15), b.breite_px) {
            Ok(png) => std::fs::write(bilder.join(b.datei), png).expect("PNG"),
            Err(e) => {
                eprintln!("{}: {e}", b.datei);
                std::process::exit(1);
            }
        }
    }
}
