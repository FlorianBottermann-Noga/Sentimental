//! Der Spielstand des Trainings (`<Daten>/stimmungscheck.json`). Er enthält keine Texte;
//! die Regeln stehen in [`sentiment_kern::stimmungscheck`].

use crate::ablage::sicher_schreiben;
use crate::Ergebnis;
use sentiment_kern::stimmungscheck::Spielstand;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Spiel {
    datei: PathBuf,
    sperre: Mutex<()>,
}

impl Spiel {
    pub fn neu(daten: &Path) -> Spiel {
        Spiel { datei: daten.join("stimmungscheck.json"), sperre: Mutex::new(()) }
    }

    /// Der Spielstand; ohne Datei oder bei einer beschädigten Datei ein neuer.
    pub fn stand(&self) -> Spielstand {
        let _s = self.sperre.lock().expect("Spielstand");
        self.lesen()
    }

    fn lesen(&self) -> Spielstand {
        std::fs::read(&self.datei).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
    }

    /// Ändert den Spielstand und speichert ihn.
    pub fn aendern<T>(&self, f: impl FnOnce(&mut Spielstand) -> Ergebnis<T>) -> Ergebnis<(Spielstand, T)> {
        let _s = self.sperre.lock().expect("Spielstand");
        let mut stand = self.lesen();
        let t = f(&mut stand)?;
        if let Some(ordner) = self.datei.parent() {
            let _ = std::fs::create_dir_all(ordner);
        }
        let json = serde_json::to_vec_pretty(&stand).expect("Spielstand ist JSON");
        sicher_schreiben(&self.datei, &json).map_err(|e| format!("Der Spielstand lässt sich nicht speichern ({e})."))?;
        Ok((stand, t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spielstand_wird_gespeichert_und_beschaedigt_neu_begonnen() {
        let d = tempfile::tempdir().unwrap();
        let spiel = Spiel::neu(d.path());
        assert_eq!(spiel.stand(), Spielstand::default());
        let heute = chrono::NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        spiel
            .aendern(|s| {
                s.zaehlen(heute);
                Ok(())
            })
            .unwrap();
        assert_eq!(Spiel::neu(d.path()).stand().gesamt, 1);
        std::fs::write(d.path().join("stimmungscheck.json"), b"{kaputt").unwrap();
        assert_eq!(spiel.stand(), Spielstand::default());
    }
}
