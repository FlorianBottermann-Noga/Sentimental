//! Ruft eine Adresse ab oder liest eine Datei und zeigt, was die App daraus übernehmen würde.
//!
//! `cargo run -p sentiment-einlesen --example abrufen -- https://example.org/artikel`
//! `cargo run -p sentiment-einlesen --example abrufen -- pfad/zur/datei.pdf`

fn main() {
    let Some(ziel) = std::env::args().nth(1) else {
        eprintln!("Aufruf: abrufen <Adresse oder Datei>");
        std::process::exit(2);
    };
    let ergebnis = if std::path::Path::new(&ziel).exists() {
        sentiment_einlesen::datei_lesen(std::path::Path::new(&ziel), &sentiment_einlesen::erkennung::OhneErkennung).map(|(f, e, _)| (ziel.clone(), f, e))
    } else {
        sentiment_einlesen::netz::Netz::neu().abrufen(&ziel).map(|a| (a.adresse, a.format, a.eingelesen))
    };
    match ergebnis {
        Ok((ort, format, e)) => {
            println!("Quelle:  {ort}\nFormat:  {}\nTitel:   {}\nDatum:   {}", format.kennung(), e.titel.unwrap_or_default(), e.datum.unwrap_or_default());
            for h in &e.hinweise {
                println!("Hinweis: {h}");
            }
            println!("Zeichen: {}\n---", e.text.chars().count());
            let zeichen: Vec<char> = e.text.chars().collect();
            println!("{}", zeichen.iter().take(1200).collect::<String>());
            if zeichen.len() > 1600 {
                println!("[…]\n{}", zeichen[zeichen.len() - 400..].iter().collect::<String>());
            }
        }
        Err(f) => {
            eprintln!("{f}");
            std::process::exit(1);
        }
    }
}
