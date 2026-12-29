//! Texterkennung und Abschrift in der App: der Erkennungsprozess als [`Erkenner`] und die
//! Abschriftmodelle (laden, löschen, wählen).
//!
//! Die Modelldateien liegen wie die Sprachmodelle in `<Daten der App>/modelle/`. Ihren endgültigen
//! Namen bekommen sie erst nach der Prüfung ihrer Prüfsumme
//! ([`sentiment_einlesen::netz::modell_laden`]); eine Datei mit diesem Namen und der richtigen
//! Größe gilt deshalb als geladen. Das gewählte Modell steht in `<Daten der App>/abschrift.json`.

use crate::hilfsprozess::{Ende, Hilfsprozess};
use sentiment_einlesen::erkennung::{Abschriftmodell, Anfrage, Auftrag, Erkannt, Erkenner, Meldung, ABSCHRIFTMODELLE};
use sentiment_einlesen::netz::{teil_pfad, ABGEBROCHEN};
use sentiment_einlesen::Fehler;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

type Ergebnis<T> = Result<T, String>;

/// Meldet den Stand einer Erkennung: Anteil (0 bis 1) und kurzer Text.
pub type Fortschritt = Box<dyn Fn(f32, &str) + Send + Sync>;

/// Name des Erkennungsprozesses (liegt neben dem Programm der App).
const PROGRAMM: &str = "sentiment-erkennung";

/// So lange darf der Erkennungsprozess nichts melden. Er meldet jede Seite und jedes Stück einer
/// Aufnahme; auf langsamen Rechnern dauert eines davon einige Minuten.
const SCHWEIGEN: Duration = Duration::from_secs(30 * 60);
/// So alt sind vergessene Dateien der Zwischenablage, die beim Start gelöscht werden (jüngere
/// können zu einer zweiten laufenden App gehören).
const ZWISCHENABLAGE_HOECHSTENS: Duration = Duration::from_secs(24 * 60 * 60);

/// Hinweis, wenn Audio oder Video ohne Abschriftmodell hinzugefügt wird.
pub const MODELL_FEHLT: &str = "Für Audio und Video braucht die App ein Abschriftmodell. Lade es unten in der Seitenleiste unter „Abschrift von Audio und Video“.";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Einstellungen {
    /// Kennung des gewählten Abschriftmodells.
    modell: Option<String>,
}

/// Ein Abschriftmodell mit seinem Stand auf diesem Rechner.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModellStand {
    pub modell: &'static Abschriftmodell,
    pub vorhanden: bool,
    /// Bytes eines abgebrochenen Downloads, der fortgesetzt werden kann.
    pub teil: u64,
}

/// Alles, was die Oberfläche über die Abschrift wissen muss.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AbschriftStand {
    /// Kennung des gewählten und vorhandenen Modells.
    pub gewaehlt: Option<String>,
    pub katalog: Vec<ModellStand>,
    /// Gesetzt, wenn dieser Prozessor die Abschrift nicht ausführen kann.
    pub prozessor: Option<String>,
    /// Liegt der Erkennungsprozess bei der App?
    pub programm: bool,
    /// Kennung des Modells, das gerade geladen wird.
    pub laedt: Option<String>,
}

/// Laufende Einlesevorgänge: je Kennung die Analyse und die Flagge zum Abbrechen.
type Vorgaenge = Arc<Mutex<HashMap<String, (String, Arc<AtomicBool>)>>>;

fn sperren<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ein laufendes Einlesen (Dateien oder eine Adresse) mit eigener Flagge zum Abbrechen; meldet
/// sich beim Verlassen ab.
pub struct Vorgang {
    pub kennung: String,
    pub abbrechen: Arc<AtomicBool>,
    alle: Vorgaenge,
}

impl Vorgang {
    pub fn abgebrochen(&self) -> bool {
        self.abbrechen.load(Ordering::SeqCst)
    }
}

impl Drop for Vorgang {
    fn drop(&mut self) {
        sperren(&self.alle).remove(&self.kennung);
    }
}

/// Zustand der App rund um Texterkennung und Abschrift.
pub struct Erkennung {
    ordner: PathBuf,
    /// Vorübergehende Dateien für den Erkennungsprozess (`<Daten>/zwischenablage`).
    zwischenablage: PathBuf,
    einstellungen_datei: PathBuf,
    einstellungen: Mutex<Einstellungen>,
    laedt: Mutex<Option<String>>,
    pub laden_abbrechen: Arc<AtomicBool>,
    vorgaenge: Vorgaenge,
}

/// Der Erkennungsprozess neben dem Programm der App.
pub fn programm_pfad() -> Option<PathBuf> {
    let ordner = std::env::current_exe().ok()?.parent()?.to_path_buf();
    Some(ordner.join(format!("{PROGRAMM}{}", std::env::consts::EXE_SUFFIX)))
}

/// Kann dieser Prozessor die Abschrift ausführen (whisper.cpp ist wie llama.cpp gebaut)?
fn prozessor_fehlt() -> Option<String> {
    crate::sprachmodell::prozessor_fehlt()
        .map(|_| "Dieser Prozessor ist für die Abschrift zu alt (sie braucht einen Prozessor ab etwa 2015). Texterkennung geht weiterhin.".to_string())
}

impl Erkennung {
    pub fn neu(daten: &Path) -> Ergebnis<Erkennung> {
        let ordner = daten.join("modelle");
        std::fs::create_dir_all(&ordner).map_err(|e| format!("Der Ordner für Modelle lässt sich nicht anlegen ({e})."))?;
        let einstellungen_datei = daten.join("abschrift.json");
        let einstellungen = std::fs::read(&einstellungen_datei).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default();
        let zwischenablage = daten.join("zwischenablage");
        for f in std::fs::read_dir(&zwischenablage).into_iter().flatten().flatten() {
            if f.metadata().and_then(|m| m.modified()).is_ok_and(|z| z.elapsed().is_ok_and(|d| d > ZWISCHENABLAGE_HOECHSTENS)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
        Ok(Erkennung {
            ordner,
            zwischenablage,
            einstellungen_datei,
            einstellungen: Mutex::new(einstellungen),
            laedt: Mutex::new(None),
            laden_abbrechen: Arc::default(),
            vorgaenge: Arc::default(),
        })
    }

    /// Meldet ein Einlesen in die Analyse `projekt` an.
    pub fn vorgang(&self, projekt: &str) -> Vorgang {
        let v = Vorgang { kennung: uuid::Uuid::new_v4().to_string(), abbrechen: Arc::default(), alle: self.vorgaenge.clone() };
        sperren(&self.vorgaenge).insert(v.kennung.clone(), (projekt.to_string(), v.abbrechen.clone()));
        v
    }

    /// Bricht ein Einlesen ab, ohne Kennung alle laufenden.
    pub fn abbrechen(&self, kennung: Option<&str>) {
        for (k, (_, flagge)) in sperren(&self.vorgaenge).iter() {
            if kennung.is_none_or(|x| x == k) {
                flagge.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Wird gerade in diese Analyse eingelesen?
    pub fn liest_ein(&self, projekt: &str) -> bool {
        sperren(&self.vorgaenge).values().any(|(p, _)| p == projekt)
    }

    fn modell(kennung: &str) -> Ergebnis<&'static Abschriftmodell> {
        ABSCHRIFTMODELLE.iter().find(|m| m.kennung == kennung).ok_or_else(|| "Dieses Abschriftmodell gibt es nicht.".to_string())
    }

    fn datei(&self, m: &Abschriftmodell) -> PathBuf {
        self.ordner.join(m.datei)
    }

    fn vorhanden(&self, m: &Abschriftmodell) -> bool {
        std::fs::metadata(self.datei(m)).is_ok_and(|x| x.is_file() && x.len() == m.bytes)
    }

    fn einstellungen_setzen(&self, e: Einstellungen) -> Ergebnis<()> {
        let json = serde_json::to_vec_pretty(&e).map_err(|x| format!("Die Einstellungen lassen sich nicht speichern ({x})."))?;
        crate::ablage::sicher_schreiben(&self.einstellungen_datei, &json).map_err(|x| format!("Die Einstellungen lassen sich nicht speichern ({x})."))?;
        *self.einstellungen.lock().expect("Einstellungen") = e;
        Ok(())
    }

    /// Das gewählte Modell, wenn es geladen und geprüft ist; sonst das erste vorhandene.
    fn gewaehlt(&self) -> Option<&'static Abschriftmodell> {
        let e = self.einstellungen.lock().expect("Einstellungen").clone();
        let gewaehlt = e.modell.as_deref().and_then(|k| Self::modell(k).ok()).filter(|m| self.vorhanden(m));
        gewaehlt.or_else(|| ABSCHRIFTMODELLE.iter().find(|m| self.vorhanden(m)))
    }

    pub fn stand(&self) -> AbschriftStand {
        AbschriftStand {
            gewaehlt: self.gewaehlt().map(|m| m.kennung.to_string()),
            katalog: ABSCHRIFTMODELLE
                .iter()
                .map(|m| ModellStand { modell: m, vorhanden: self.vorhanden(m), teil: std::fs::metadata(teil_pfad(&self.datei(m))).map_or(0, |x| x.len()) })
                .collect(),
            prozessor: prozessor_fehlt(),
            programm: programm_pfad().is_some_and(|p| p.is_file()),
            laedt: self.laedt.lock().expect("laedt").clone(),
        }
    }

    /// Lädt ein Abschriftmodell und wählt es; `fortschritt(geladen, gesamt)`.
    pub fn laden(&self, kennung: &str, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<()> {
        let m = Self::modell(kennung)?;
        {
            let mut l = self.laedt.lock().expect("laedt");
            if l.is_some() {
                return Err("Es wird schon ein Abschriftmodell geladen.".into());
            }
            *l = Some(kennung.to_string());
        }
        self.laden_abbrechen.store(false, Ordering::SeqCst);
        let ziel = self.datei(m);
        let abbrechen = self.laden_abbrechen.clone();
        let datei = sentiment_einlesen::netz::Modelldatei { adresse: m.adresse, bytes: m.bytes, sha256: m.sha256 };
        let r = sentiment_einlesen::netz::modell_laden(datei, &ziel, &mut |n| {
            fortschritt(n, m.bytes);
            !abbrechen.load(Ordering::SeqCst)
        });
        *self.laedt.lock().expect("laedt") = None;
        match r {
            Ok(()) => self.einstellungen_setzen(Einstellungen { modell: Some(kennung.to_string()) }),
            Err(_) if self.laden_abbrechen.load(Ordering::SeqCst) => Err("Download angehalten. Erneut laden setzt fort.".into()),
            Err(e) => Err(e.0),
        }
    }

    /// Löscht ein Abschriftmodell (auch einen angefangenen Download).
    pub fn loeschen(&self, kennung: &str) -> Ergebnis<()> {
        let m = Self::modell(kennung)?;
        if self.laedt.lock().expect("laedt").as_deref() == Some(kennung) {
            return Err("Das Modell wird gerade geladen.".into());
        }
        let d = self.datei(m);
        for p in [teil_pfad(&d), d] {
            if p.exists() {
                std::fs::remove_file(&p).map_err(|e| format!("Die Datei lässt sich nicht löschen ({e})."))?;
            }
        }
        Ok(())
    }

    /// Wählt ein geladenes Abschriftmodell.
    pub fn waehlen(&self, kennung: &str) -> Ergebnis<()> {
        let m = Self::modell(kennung)?;
        if !self.vorhanden(m) {
            return Err(format!("Lade zuerst {}.", m.name));
        }
        self.einstellungen_setzen(Einstellungen { modell: Some(kennung.to_string()) })
    }

    /// Der Erkennungsprozess für ein Einlesen; `fortschritt(anteil, text)` meldet den Stand.
    pub fn prozess(&self, vorgang: &Vorgang, fortschritt: Fortschritt) -> Prozess {
        Prozess {
            programm: programm_pfad(),
            abschriftmodell: self.gewaehlt().map(|m| self.datei(m)),
            ablage: Some(self.zwischenablage.clone()),
            abbrechen: vorgang.abbrechen.clone(),
            fortschritt,
        }
    }
}

/// Führt Aufträge im Erkennungsprozess aus, je Auftrag ein Prozess.
pub struct Prozess {
    pub programm: Option<PathBuf>,
    pub abschriftmodell: Option<PathBuf>,
    /// Ordner für vorübergehende Dateien.
    pub ablage: Option<PathBuf>,
    pub abbrechen: Arc<AtomicBool>,
    pub fortschritt: Fortschritt,
}

impl Erkenner for Prozess {
    fn ablage(&self) -> Option<&Path> {
        self.ablage.as_deref()
    }

    fn erkennen(&self, auftrag: &Auftrag) -> Result<Erkannt, Fehler> {
        let abschrift = matches!(auftrag, Auftrag::Abschrift { .. });
        if abschrift {
            if self.abschriftmodell.is_none() {
                return Err(Fehler(MODELL_FEHLT.into()));
            }
            if let Some(p) = prozessor_fehlt() {
                return Err(Fehler(p));
            }
        }
        if self.abbrechen.load(Ordering::SeqCst) {
            return Err(Fehler(ABGEBROCHEN.into()));
        }
        let programm =
            self.programm.as_ref().filter(|p| p.is_file()).ok_or_else(|| Fehler("Der Erkennungsprozess fehlt in dieser Installation. Bitte die App neu installieren.".into()))?;
        let abschriftmodell = if abschrift { self.abschriftmodell.clone() } else { None };
        // Der Prozess legt dort die eingebaute Spracherkennung ab; der Ordner entsteht bei Bedarf.
        let anfrage = Anfrage { auftrag: auftrag.clone(), abschriftmodell, ablage: self.ablage.clone() };
        let zeile = serde_json::to_string(&anfrage).map_err(|_| Fehler("Der Name der Datei enthält Zeichen, die die App nicht weitergeben kann. Bitte umbenennen.".into()))?;

        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut c = Command::new(programm);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Kein Konsolenfenster.
            c.creation_flags(0x0800_0000);
        }
        let (mut prozess, mut ein) =
            Hilfsprozess::starten("Erkennungsprozess", c, &self.abbrechen, SCHWEIGEN).map_err(|e| Fehler(format!("Der Erkennungsprozess startet nicht ({e}).")))?;
        let _ = writeln!(ein, "{zeile}").and_then(|()| ein.flush());
        drop(ein);
        let mut ergebnis: Option<Result<Erkannt, Fehler>> = None;
        while let Some(z) = prozess.zeile() {
            match serde_json::from_str::<Meldung>(&z) {
                Ok(Meldung::Fortschritt { anteil, text }) => (self.fortschritt)(anteil, &text),
                Ok(Meldung::Ergebnis(e)) => ergebnis = Some(Ok(e)),
                Ok(Meldung::Fehler(f)) => ergebnis = Some(Err(Fehler(f))),
                Err(_) => {}
            }
        }
        if let Some(e) = ergebnis {
            prozess.beenden(true);
            return if self.abbrechen.load(Ordering::SeqCst) { Err(Fehler(ABGEBROCHEN.into())) } else { e };
        }
        Err(Fehler(match prozess.unerwartet() {
            Ende::Abgebrochen => ABGEBROCHEN.into(),
            Ende::Verstummt => "Der Erkennungsprozess hat eine halbe Stunde lang nichts mehr gemeldet und wurde beendet. Bitte erneut versuchen oder die Datei aufteilen.".into(),
            Ende::Unerwartet if abschrift => "Der Erkennungsprozess hat sich unerwartet beendet. Reicht der Arbeitsspeicher für das Abschriftmodell?".into(),
            Ende::Unerwartet => "Der Erkennungsprozess hat sich unerwartet beendet.".into(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentiment_einlesen::erkennung::Teil;

    /// Ein Ersatz für den Erkennungsprozess als Shell-Skript (nur unter Unix).
    #[cfg(unix)]
    fn ersatz(ordner: &Path, antwort: &str) -> PathBuf {
        crate::testskript::skript(
            ordner,
            "ersatz-erkennung",
            &format!("#!/bin/sh\nread zeile\necho '{{\"fortschritt\":{{\"anteil\":0.5,\"text\":\"Seite 1 von 2 erkannt\"}}}}'\n{antwort}\n"),
        )
    }

    #[cfg(unix)]
    #[test]
    fn prozess_meldet_fortschritt_und_ergebnis() {
        let d = tempfile::tempdir().unwrap();
        let gemeldet = Arc::new(Mutex::new(Vec::new()));
        let g = gemeldet.clone();
        let prozess = |programm, modell| Prozess {
            programm: Some(programm),
            abschriftmodell: modell,
            ablage: None,
            abbrechen: Arc::default(),
            fortschritt: Box::new({
                let g = g.clone();
                move |a, t| g.lock().unwrap().push((a, t.to_string()))
            }),
        };
        let bild = Auftrag::Bild { datei: d.path().join("schild.png") };
        let ok = ersatz(d.path(), r#"echo '{"ergebnis":{"verfahren":"Probe","teile":[{"text":"Hallo","woerter":1,"unsicher":0}]}}'"#);
        let e = prozess(ok.clone(), None).erkennen(&bild).unwrap();
        assert_eq!(e.teile, vec![Teil { text: "Hallo".into(), woerter: 1, ..Teil::default() }]);
        assert_eq!(gemeldet.lock().unwrap().as_slice(), &[(0.5, "Seite 1 von 2 erkannt".to_string())]);
        // Ohne Modell keine Abschrift; der Prozess wird gar nicht erst gestartet.
        let ton = Auftrag::Abschrift { datei: d.path().join("interview.mp3") };
        assert_eq!(prozess(ok, None).erkennen(&ton).unwrap_err().0, MODELL_FEHLT);
        // Fehler des Prozesses und ein Absturz ohne Antwort kommen als Fehler an.
        let fehler = ersatz(d.path(), r#"echo '{"fehler":"Das Bild ist beschädigt."}'"#);
        assert_eq!(prozess(fehler, None).erkennen(&bild).unwrap_err().0, "Das Bild ist beschädigt.");
        let stirbt = ersatz(d.path(), "exit 3");
        assert!(prozess(stirbt, None).erkennen(&bild).unwrap_err().0.contains("unerwartet beendet"));
        // Fehlt der Prozess, sagt die App, was zu tun ist.
        assert!(prozess(d.path().join("fehlt"), None).erkennen(&bild).unwrap_err().0.contains("neu installieren"));
    }

    #[test]
    fn modelle_laden_waehlen_loeschen() {
        let d = tempfile::tempdir().unwrap();
        let e = Erkennung::neu(d.path()).unwrap();
        let s = e.stand();
        assert_eq!(s.gewaehlt, None);
        assert_eq!(s.katalog.len(), ABSCHRIFTMODELLE.len());
        assert!(e.waehlen("whisper-small-q5_1").unwrap_err().contains("Lade zuerst"));
        assert!(e.waehlen("gibt-es-nicht").is_err());
        // Ein vorhandenes Modell wird gewählt (hier nachgestellt).
        let m = &ABSCHRIFTMODELLE[0];
        let datei = d.path().join("modelle").join(m.datei);
        std::fs::File::create(&datei).unwrap().set_len(m.bytes).unwrap();
        assert_eq!(e.stand().gewaehlt.as_deref(), Some(m.kennung));
        e.waehlen(m.kennung).unwrap();
        let neu = Erkennung::neu(d.path()).unwrap();
        assert_eq!(neu.einstellungen.lock().unwrap().modell.as_deref(), Some(m.kennung));
        assert_eq!(neu.prozess(&neu.vorgang("p"), Box::new(|_, _| {})).abschriftmodell, Some(datei.clone()));
        e.loeschen(m.kennung).unwrap();
        assert!(!datei.exists());
        assert_eq!(e.stand().gewaehlt, None);
    }

    #[test]
    fn geladene_modelle_ueberstehen_den_neustart() {
        // Bis 0.13 löschte der Start der Sprachmodelle die Beidatei mit der Prüfsumme, ohne die das
        // Abschriftmodell als nicht geladen galt.
        let d = tempfile::tempdir().unwrap();
        let ordner = d.path().join("modelle");
        std::fs::create_dir_all(&ordner).unwrap();
        let m = &ABSCHRIFTMODELLE[1];
        std::fs::File::create(ordner.join(m.datei)).unwrap().set_len(m.bytes).unwrap();
        std::fs::write(d.path().join("abschrift.json"), format!(r#"{{"modell":"{}"}}"#, m.kennung)).unwrap();
        for _ in 0..2 {
            crate::sprachmodell::Modelle::neu(d.path()).unwrap();
            assert_eq!(Erkennung::neu(d.path()).unwrap().stand().gewaehlt.as_deref(), Some(m.kennung));
        }
        // Ein halber Download zählt nicht.
        std::fs::File::options().write(true).open(ordner.join(m.datei)).unwrap().set_len(10).unwrap();
        assert_eq!(Erkennung::neu(d.path()).unwrap().stand().gewaehlt, None);
    }

    #[test]
    fn jeder_vorgang_hat_seine_flagge() {
        let d = tempfile::tempdir().unwrap();
        let e = Erkennung::neu(d.path()).unwrap();
        let (a, b) = (e.vorgang("p1"), e.vorgang("p2"));
        assert!(e.liest_ein("p1") && e.liest_ein("p2") && !e.liest_ein("p3"));
        e.abbrechen(Some(&a.kennung));
        assert!(a.abgebrochen() && !b.abgebrochen());
        // Ein neuer Vorgang hebt den Abbruch eines anderen nicht auf.
        let c = e.vorgang("p1");
        assert!(a.abgebrochen() && !c.abgebrochen());
        drop(a);
        assert!(e.liest_ein("p1"));
        drop(c);
        assert!(!e.liest_ein("p1"));
        // Ohne Kennung: alle.
        e.abbrechen(None);
        assert!(b.abgebrochen());
    }

    #[test]
    fn vergessene_dateien_der_zwischenablage_verschwinden() {
        let d = tempfile::tempdir().unwrap();
        let ordner = d.path().join("zwischenablage");
        std::fs::create_dir_all(&ordner).unwrap();
        for n in ["alt.pdf", "neu.pdf"] {
            std::fs::write(ordner.join(n), b"x").unwrap();
        }
        let vorgestern = std::time::SystemTime::now() - ZWISCHENABLAGE_HOECHSTENS * 2;
        std::fs::File::options().write(true).open(ordner.join("alt.pdf")).unwrap().set_modified(vorgestern).unwrap();
        Erkennung::neu(d.path()).unwrap();
        assert!(!ordner.join("alt.pdf").exists() && ordner.join("neu.pdf").exists());
    }
}
