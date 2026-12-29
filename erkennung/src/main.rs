//! Erkennungsprozess der App: liest Text aus Bildern und gescannten PDF-Seiten (Tesseract) und
//! schreibt Aufnahmen ab (whisper.cpp).
//!
//! Ein Aufruf erledigt einen Auftrag. Er liest eine Zeile JSON ([`Anfrage`]) von der
//! Standardeingabe und schreibt Zeilen JSON ([`Meldung`]) auf die Standardausgabe: Fortschritt,
//! zuletzt das Ergebnis oder einen Fehler. Abgebrochen wird, indem die App den Prozess beendet.
//!
//! Die Dateien dekodiert der Prozess selbst (Bilder, PDF-Seiten, Ton in Rust); Tesseract und
//! whisper.cpp bekommen nur Pixel und Tonwerte.

mod abschrift;
mod bild;
mod pdf;
mod texterkennung;

use sentiment_einlesen::erkennung::{Anfrage, Auftrag, Erkannt, Meldung};
use std::io::{BufRead, Write};

/// Schreibt eine Meldung als eine Zeile auf die Standardausgabe.
pub fn melden(m: &Meldung) {
    let mut aus = std::io::stdout().lock();
    // Ist die App nicht mehr da (etwa nach einem Absturz), lohnt keine weitere Rechnung.
    let zeile = serde_json::to_string(m).expect("Meldung ist JSON");
    if writeln!(aus, "{zeile}").and_then(|()| aus.flush()).is_err() {
        std::process::exit(0);
    }
}

/// Meldet den Fortschritt (Anteil von 0 bis 1).
pub fn fortschritt(anteil: f32, text: impl Into<String>) {
    melden(&Meldung::Fortschritt { anteil: anteil.clamp(0.0, 1.0), text: text.into() });
}

/// Fehler mit einer Meldung für den Nutzer.
pub type Ergebnis<T> = Result<T, String>;

fn ausfuehren(anfrage: Anfrage) -> Ergebnis<Erkannt> {
    match anfrage.auftrag {
        Auftrag::Bild { datei } => bild::erkennen(&datei),
        Auftrag::Pdf { datei, seiten } => pdf::erkennen(&datei, &seiten),
        Auftrag::Abschrift { datei } => {
            let modell = anfrage.abschriftmodell.ok_or("Für die Abschrift fehlt das Modell.")?;
            abschrift::abschreiben(&datei, &modell, anfrage.ablage.as_deref())
        }
    }
}

/// Fehlt dem Prozessor, wofür whisper.cpp gebaut ist (siehe `.cargo/config.toml`)?
fn prozessor_fehlt() -> Option<String> {
    #[cfg(target_arch = "x86_64")]
    {
        let fehlt: Vec<&str> = [
            ("AVX2", std::arch::is_x86_feature_detected!("avx2")),
            ("FMA", std::arch::is_x86_feature_detected!("fma")),
            ("F16C", std::arch::is_x86_feature_detected!("f16c")),
            ("BMI2", std::arch::is_x86_feature_detected!("bmi2")),
        ]
        .into_iter()
        .filter(|(_, da)| !da)
        .map(|(m, _)| m)
        .collect();
        if !fehlt.is_empty() {
            return Some(format!("Dieser Prozessor kann kein {}. Die Abschrift braucht einen Prozessor ab etwa 2015.", fehlt.join(", ")));
        }
    }
    None
}

fn main() {
    // Eine Panik wird zur Fehlermeldung. Die Stelle im Programm geht an die Standardfehlerausgabe;
    // die App hält sie im Protokoll fest. Was die Panik selbst sagt, bleibt weg: Es kann aus der
    // Quelle zitieren.
    std::panic::set_hook(Box::new(|info| {
        eprintln!("Interner Fehler bei {}", sentiment_einlesen::protokoll::stelle(info));
        melden(&Meldung::Fehler("Die Erkennung ist an einem internen Fehler gescheitert. Vermutlich ist die Datei beschädigt oder ungewöhnlich aufgebaut.".into()));
    }));
    let mut zeile = String::new();
    if std::io::stdin().lock().read_line(&mut zeile).is_err() {
        std::process::exit(2);
    }
    let anfrage: Anfrage = match serde_json::from_str(&zeile) {
        Ok(a) => a,
        Err(_) => {
            melden(&Meldung::Fehler("App und Erkennungsprozess passen nicht zusammen. Bitte die App neu installieren.".into()));
            std::process::exit(2);
        }
    };
    if matches!(anfrage.auftrag, Auftrag::Abschrift { .. }) {
        if let Some(grund) = prozessor_fehlt() {
            melden(&Meldung::Fehler(grund));
            std::process::exit(1);
        }
    }
    match ausfuehren(anfrage) {
        Ok(e) => melden(&Meldung::Ergebnis(e)),
        Err(f) => {
            melden(&Meldung::Fehler(f));
            std::process::exit(1);
        }
    }
}
