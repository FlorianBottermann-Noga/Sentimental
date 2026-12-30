//! Die Sprachmodelle der App: Katalog, Download, Aktualisierung, eigene Dateien, das aktive
//! Verfahren und der Modellprozess als [`Verfahren`].
//!
//! Alle Modelle liegen in `<Daten der App>/modelle/`. Welche geladen sind und was aktiv ist,
//! steht in `modelle.json`, mit der geprüften Prüfsumme jeder Datei, damit die App sie nicht bei
//! jedem Start neu berechnen muss. Hat sich die Änderungszeit einer Datei seitdem geändert, prüft
//! die App sie vor der nächsten Analyse noch einmal. Ist `modelle.json` nicht lesbar, legt die App
//! sie beiseite und nimmt die vorhandenen Dateien wieder auf, statt sie neu zu laden. Aktiv ist immer genau eines oder keines: der Sorgfaltsmodus
//! (Kennung [`sorgfalt::KENNUNG`], braucht beide Modelle des Katalogs) oder ein einzelnes
//! eigenes oder früheres Modell. Die beiden Katalogmodelle arbeiten nur zusammen. Zu einem Modell gehören
//! nur Dateien, die mit seinem Dateinamen beginnen: die Datei selbst, `.teil` (angehaltener
//! Download), `.neu` und `.neu.teil` (Aktualisierung). Eigene Dateien liegen als Kopie unter
//! `eigen-<Prüfsumme>.gguf`; das Original bleibt unberührt.

use crate::ablage::sicher_schreiben;
use crate::hilfsprozess::{Ende, Hilfsprozess};
use crate::sorgfalt::{Melder, Schritt, SorgfaltVerfahren, Teil};
use crate::zusammenfassung::Zusammenfasser;
use sentiment_einlesen::netz::teil_pfad;
use sentiment_einlesen::protokoll;
use sentiment_kern::modell::{Klasse, Projekt, VerfahrenInfo};
use sentiment_kern::referenz::{self, Kurzguete};
use sentiment_kern::sorgfalt;
use sentiment_kern::sprachmodell::{self as sm, Katalogmodell, Meldung, FRUEHERE, KATALOG};
use sentiment_kern::verfahren::{Abbruch, Bewertung, Verfahren};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Ergebnis<T> = Result<T, String>;

/// Name des Modellprozesses (liegt neben dem Programm der App).
const PROGRAMM: &str = "sentiment-sprachmodell";
/// So viele Abschnitte gehen in einer Anfrage an den Modellprozess.
pub(crate) const JE_ANFRAGE: usize = 256;
/// Liste der geladenen Modelle im Ordner `modelle`.
const REGISTER: &str = "modelle.json";
/// So weit wird eine eigene Datei vorab gelesen, um ihr Format zu prüfen.
const KOPF_MAX: u64 = 96 * 1024 * 1024;
/// So lange darf das Laden eines Modells dauern (20 GB von einer langsamen Festplatte).
const LADEN_MAX: Duration = Duration::from_secs(60 * 60);
/// So lange darf der Modellprozess ohne Antwort rechnen. Mit Nachdenken laufen acht Abschnitte
/// zugleich; auf langsamen Rechnern kommt die erste Antwort erst nach über einer Stunde.
const SCHWEIGEN_MAX: Duration = Duration::from_secs(4 * 60 * 60);
/// Längste Zeit für den Probelauf einer eigenen Modelldatei.
const PROBE_MAX: Duration = Duration::from_secs(300);
/// Der Satz für den Probelauf (erfunden).
const PROBESATZ: &str = "Der neue Lesesaal ist hell und ruhig, nur die Garderobe ist zu klein.";

/// Woher ein geladenes Modell stammt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Herkunft {
    /// Aus dem Katalog der App (feste Quelle, Prüfsumme bekannt).
    Katalog,
    /// Vom Rechner eingebunden.
    Eigen,
}

/// Ein geladenes Modell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Eintrag {
    pub kennung: String,
    pub name: String,
    pub herkunft: Herkunft,
    /// Dateiname im Ordner `modelle`.
    pub datei: String,
    pub sha256: String,
    pub bytes: u64,
    /// Commit im Repository der Quelle (nur Katalog).
    #[serde(default)]
    pub fassung: Option<String>,
    /// Geladen oder zuletzt aktualisiert am (JJJJ-MM-TT).
    pub seit: String,
    /// Änderungszeit der Datei bei der letzten Prüfung der Prüfsumme (Millisekunden seit 1970);
    /// 0: noch nicht geprüft.
    #[serde(default)]
    pub dateizeit: Option<u64>,
}

impl Eintrag {
    /// Ein Modell des Katalogs oder ein früher angebotenes, das unter seinem Namen in `ordner`
    /// liegt und geprüft ist.
    fn katalog(m: &Katalogmodell, ordner: &Path) -> Eintrag {
        Eintrag {
            kennung: m.kennung.into(),
            name: m.name.into(),
            herkunft: Herkunft::Katalog,
            datei: m.datei.into(),
            sha256: m.sha256.into(),
            bytes: m.bytes,
            fassung: Some(m.fassung.into()),
            seit: heute(),
            dateizeit: dateizeit(&ordner.join(m.datei)),
        }
    }
}

fn dateizeit(datei: &Path) -> Option<u64> {
    let z = std::fs::metadata(datei).ok()?.modified().ok()?;
    z.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis().try_into().ok()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Register {
    aktiv: Option<String>,
    modelle: Vec<Eintrag>,
    /// Eigene Dateien, deren Eintrag mit einer unlesbaren `modelle.json` verloren ging. Sie werden
    /// nicht gelöscht, sondern im Hintergrund wieder aufgenommen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    waisen: Vec<String>,
}

/// Ein geladenes Modell, wie die Oberfläche es zeigt.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Geladen {
    #[serde(flatten)]
    pub eintrag: Eintrag,
    pub aktiv: bool,
    /// Der Katalogeintrag (Familie, Größe, Hersteller, Lizenz), falls es eines ist: dann ein
    /// Teil des Sorgfaltsmodus, nicht allein nutzbar.
    pub katalog: Option<&'static Katalogmodell>,
    /// Ein Modell, das frühere Fassungen der App angeboten haben (nutzbar wie ein eigenes).
    pub frueher: bool,
    /// Güte aus der Referenzmessung genau dieser Datei, wenn sie allein arbeitet; `None`: nicht
    /// gemessen (Vorschau) oder ein Teil des Sorgfaltsmodus.
    pub guete: Option<Kurzguete>,
    /// Eine neuere Fassung als die, mit der die App ausgeliefert wurde.
    pub aktualisiert: bool,
}

/// Ein Modell des Katalogs, wie die Auswahl es zeigt.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Angebot {
    pub modell: &'static Katalogmodell,
    pub adresse: String,
    pub guete: Option<Kurzguete>,
    pub geladen: bool,
    /// Bytes eines angehaltenen Downloads, der fortgesetzt werden kann.
    pub teil: u64,
}

/// Was gerade im Hintergrund läuft.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Arbeit {
    pub kennung: String,
    /// `laden`, `aktualisieren` oder `einbinden`.
    pub art: &'static str,
}

/// Der Sorgfaltsmodus, wie die Oberfläche ihn zeigt.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SorgfaltStand {
    pub kennung: &'static str,
    /// Beide Modelle sind geladen.
    pub bereit: bool,
    pub aktiv: bool,
    /// Kennungen der Modelle, die noch fehlen.
    pub fehlt: Vec<&'static str>,
    /// Bytes, die noch zu laden sind, und davon schon angehaltene Downloads.
    pub bytes: u64,
    pub teil: u64,
    /// Bytes beider Modelle zusammen.
    pub bytes_gesamt: u64,
    /// Güte des Paars, wie es geladen ist (oder, solange nicht, wie der Katalog es anbietet);
    /// `None`: nicht gemessen, etwa nach der Aktualisierung eines Modells.
    pub guete: Option<Kurzguete>,
    pub sekunden_je_abschnitt: u32,
    pub arbeitsspeicher_gb: u32,
}

/// Alles, was die Oberfläche über die Sprachmodelle wissen muss.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stand {
    pub katalog: Vec<Angebot>,
    pub geladen: Vec<Geladen>,
    /// Kennung des aktiven Verfahrens ([`sorgfalt::KENNUNG`] oder ein einzelnes Modell).
    pub aktiv: Option<String>,
    pub sorgfalt: SorgfaltStand,
    pub arbeit: Option<Arbeit>,
    /// Gesetzt, wenn dieser Prozessor das Sprachmodell nicht ausführen kann.
    pub prozessor: Option<String>,
    /// Liegt der Modellprozess bei der App?
    pub programm: bool,
}

/// Ergebnis der Frage nach einer neueren Fassung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Aktualisierung {
    /// Die geladene Fassung ist die neueste.
    Aktuell,
    /// Eine neuere Fassung wurde geladen, geprüft und ist jetzt aktiv.
    Aktualisiert,
    /// Die Quelle bietet die Datei nicht mehr an; die geladene bleibt.
    NichtMehrAngeboten,
}

/// Zustand der App rund um die Sprachmodelle.
pub struct Modelle {
    ordner: PathBuf,
    /// Zwischenspeicher laufender Analysen (`<Daten>/zwischenspeicher`).
    zwischen: PathBuf,
    register: Mutex<Register>,
    arbeit: Mutex<Option<Arbeit>>,
    pub laden_abbrechen: Arc<AtomicBool>,
    pub analyse_abbrechen: Arc<AtomicBool>,
    pub analyse_laeuft: AtomicBool,
    /// Die Analyse, die gerade läuft.
    laufend: Mutex<Option<String>>,
}

/// Kann dieser Prozessor, wofür der Modellprozess gebaut ist (siehe `.cargo/config.toml`)?
pub fn prozessor_fehlt() -> Option<String> {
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
            return Some(format!(
                "Dieser Prozessor kann kein {}. Das Sprachmodell braucht einen Prozessor ab etwa 2015; auf diesem Rechner lassen sich Quellen nur sammeln, nicht analysieren.",
                fehlt.join(", ")
            ));
        }
    }
    None
}

/// Der Modellprozess neben dem Programm der App.
pub fn programm_pfad() -> Option<PathBuf> {
    let ordner = std::env::current_exe().ok()?.parent()?.to_path_buf();
    Some(ordner.join(format!("{PROGRAMM}{}", std::env::consts::EXE_SUFFIX)))
}

/// `<datei><endung>` im selben Ordner.
fn mit_endung(datei: &Path, endung: &str) -> PathBuf {
    let mut s = datei.as_os_str().to_owned();
    s.push(endung);
    PathBuf::from(s)
}

/// Alle Dateien, die zu einer Modelldatei gehören (auch halbe Downloads und Aktualisierungen).
fn zugehoerige(datei: &Path) -> [PathBuf; 4] {
    let neu = mit_endung(datei, ".neu");
    [datei.to_path_buf(), teil_pfad(datei), teil_pfad(&neu), neu]
}

/// Sprachmodelle früherer Fassungen, die die App selbst geladen hat und nicht mehr braucht
/// (Qwen3 1.7B bis 0.7). Nur genau diese Dateien werden beim Start entfernt.
const FRUEHERE_MODELLE: &[&str] = &["Qwen3-1.7B-Q8_0.gguf"];

fn heute() -> String {
    chrono::Utc::now().date_naive().to_string()
}

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1e9).replace('.', ",")
}

impl Modelle {
    pub fn neu(daten: &Path) -> Ergebnis<Modelle> {
        let ordner = daten.join("modelle");
        std::fs::create_dir_all(&ordner).map_err(|e| format!("Der Ordner für Modelle lässt sich nicht anlegen ({e})."))?;
        for name in FRUEHERE_MODELLE {
            for f in zugehoerige(&ordner.join(name)) {
                let _ = std::fs::remove_file(f);
            }
        }
        let (register, geaendert) = Self::register_lesen(&ordner);
        let m = Modelle {
            ordner,
            zwischen: daten.join("zwischenspeicher"),
            register: Mutex::new(register),
            arbeit: Mutex::new(None),
            laden_abbrechen: Arc::default(),
            analyse_abbrechen: Arc::default(),
            analyse_laeuft: AtomicBool::new(false),
            laufend: Mutex::new(None),
        };
        m.aufraeumen();
        // Nur bei einer Änderung, und nie als Grund, nicht zu starten: Gerade bei voller Platte
        // muss der Nutzer Modelle löschen können.
        if geaendert {
            let r = m.register.lock().expect("Register").clone();
            if let Err(e) = m.speichern(&r) {
                protokoll::eintragen(&format!("Beim Start: {e}"));
            }
        }
        Ok(m)
    }

    /// Liest `modelle.json`; dazu, ob das Ergebnis von der Datei abweicht. Fehlt sie oder ist sie
    /// nicht lesbar, werden die vorhandenen Dateien wieder aufgenommen (siehe
    /// [`Self::aus_dateien`]). Einträge ohne passende Datei fallen weg.
    fn register_lesen(ordner: &Path) -> (Register, bool) {
        let pfad = ordner.join(REGISTER);
        let gelesen = match std::fs::read(&pfad) {
            Ok(b) => serde_json::from_slice::<Register>(&b).map_err(|e| Some(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(None),
            Err(e) => Err(Some(e.to_string())),
        };
        let alt = gelesen.as_ref().ok().cloned();
        let mut r = gelesen.unwrap_or_else(|unlesbar| {
            if let Some(grund) = &unlesbar {
                protokoll::eintragen(&format!("Die Liste der Modelle ist nicht lesbar und wird neu aufgebaut: {grund}"));
                let _ = std::fs::rename(&pfad, ordner.join(format!("{REGISTER}.unlesbar")));
            }
            Self::aus_dateien(ordner)
        });
        r.modelle.retain(|e| datei_gueltig(&e.datei) && std::fs::metadata(ordner.join(&e.datei)).is_ok_and(|x| x.len() == e.bytes));
        let mut gesehen = std::collections::HashSet::new();
        r.modelle.retain(|e| gesehen.insert(e.kennung.clone()));
        // Einträge bis 0.13 kennen die Änderungszeit nicht: Von der jetzigen aus wird gezählt.
        for e in r.modelle.iter_mut().filter(|e| e.dateizeit.is_none()) {
            e.dateizeit = dateizeit(&ordner.join(&e.datei));
        }
        if !r.aktiv.as_deref().is_some_and(|a| Self::aktivierbar(&r.modelle, a)) {
            r.aktiv = Self::nachfolger(&r.modelle);
        }
        let geaendert = alt.as_ref() != Some(&r);
        (r, geaendert)
    }

    /// Baut das Register aus den Dateien im Ordner auf: Modelle des Katalogs und frühere an Name
    /// und Größe. Ihre Prüfsumme prüft die App vor der ersten Analyse ([`Self::geprueft`]). Eigene
    /// Dateien kommen auf die Liste für [`Self::waisen_aufnehmen`].
    fn aus_dateien(ordner: &Path) -> Register {
        let mut r = Register::default();
        for m in KATALOG.iter().chain(&FRUEHERE) {
            if std::fs::metadata(ordner.join(m.datei)).is_ok_and(|x| x.len() == m.bytes) {
                r.modelle.push(Eintrag { dateizeit: Some(0), ..Eintrag::katalog(m, ordner) });
            }
        }
        let namen = std::fs::read_dir(ordner).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok());
        r.waisen = namen.filter(|n| n.starts_with("eigen-") && datei_gueltig(n)).collect();
        r.waisen.sort();
        r
    }

    /// Nimmt eigene Dateien wieder auf, deren Eintrag verloren ging: Der Dateiname nennt den Anfang
    /// ihrer Prüfsumme, der Name des Modells steht in der Datei. Dauert je Datei einige Sekunden
    /// bis Minuten und läuft deshalb im Hintergrund.
    pub fn waisen_aufnehmen(&self) {
        let waisen = self.register.lock().expect("Register").waisen.clone();
        for datei in waisen {
            let pfad = self.ordner.join(&datei);
            let sha = match pruefsumme(&pfad, &AtomicBool::new(false)) {
                Ok(sha) => sha,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                // Vielleicht nur gerade nicht lesbar: beim nächsten Start noch einmal.
                Err(_) => continue,
            };
            let gelesen = sha.and_then(|sha| {
                let mut kopf = Vec::new();
                std::fs::File::open(&pfad).ok()?.take(KOPF_MAX).read_to_end(&mut kopf).ok()?;
                Some((sha, sm::gguf_pruefen(&kopf).ok()?.1, std::fs::metadata(&pfad).ok()?.len()))
            });
            let r = self.aendern(|r| {
                r.waisen.retain(|w| *w != datei);
                if let Some((sha, name, bytes)) = gelesen {
                    let kennung = format!("eigen-{}", &sha[..12]);
                    if datei == format!("{kennung}.gguf") && !r.modelle.iter().any(|e| e.kennung == kennung) {
                        let name = name.filter(|n| !n.trim().is_empty()).map_or_else(|| "Eigenes Modell".into(), |n| n.trim().chars().take(60).collect());
                        r.modelle.push(Eintrag { kennung, name, herkunft: Herkunft::Eigen, datei, sha256: sha, bytes, fassung: None, seit: heute(), dateizeit: dateizeit(&pfad) });
                        if r.aktiv.is_none() {
                            r.aktiv = Self::nachfolger(&r.modelle);
                        }
                    }
                }
                Ok(())
            });
            if let Err(e) = r {
                protokoll::eintragen(&format!("Eigene Modelle wieder aufnehmen: {e}"));
                return;
            }
        }
    }

    /// Ist ein Modell ein Teil des Sorgfaltsmodus (nur zusammen nutzbar)?
    fn teil_des_sorgfaltsmodus(kennung: &str) -> bool {
        sm::katalogmodell(kennung).is_some()
    }

    /// Sind beide Modelle des Sorgfaltsmodus geladen?
    fn sorgfalt_bereit(modelle: &[Eintrag]) -> bool {
        KATALOG.iter().all(|k| modelle.iter().any(|e| e.kennung == k.kennung))
    }

    /// Kann `kennung` aktiv sein: der Sorgfaltsmodus mit beiden Modellen oder ein einzelnes
    /// geladenes Modell, das kein Teil von ihm ist?
    fn aktivierbar(modelle: &[Eintrag], kennung: &str) -> bool {
        if kennung == sorgfalt::KENNUNG {
            Self::sorgfalt_bereit(modelle)
        } else {
            !Self::teil_des_sorgfaltsmodus(kennung) && modelle.iter().any(|e| e.kennung == kennung)
        }
    }

    /// Was aktiv wird, wenn nichts (mehr) aktiv ist: der Sorgfaltsmodus, wenn beide Modelle da
    /// sind, sonst das erste einzelne Modell.
    fn nachfolger(modelle: &[Eintrag]) -> Option<String> {
        if Self::sorgfalt_bereit(modelle) {
            return Some(sorgfalt::KENNUNG.into());
        }
        modelle.iter().find(|e| !Self::teil_des_sorgfaltsmodus(&e.kennung)).map(|e| e.kennung.clone())
    }

    /// Entfernt Reste: Prüfsummen-Dateien früherer Fassungen, halbe Kopien eigener Dateien und
    /// eigene Dateien, die nicht (mehr) eingetragen sind, sowie abgebrochene Aktualisierungen.
    fn aufraeumen(&self) {
        let r = self.register.lock().expect("Register").clone();
        let Ok(liste) = std::fs::read_dir(&self.ordner) else { return };
        for f in liste.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let eigen = name.starts_with("eigen-");
            let eingetragen = r.modelle.iter().any(|e| e.datei == name) || r.waisen.contains(&name);
            let weg = name.ends_with(".sha256")
                || name.ends_with(".neu")
                || (eigen && !eingetragen)
                || name.starts_with(".einbinden")
                || (name.starts_with('.') && name.ends_with(".tmp"));
            if weg && f.path().is_file() {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    fn speichern(&self, r: &Register) -> Ergebnis<()> {
        let json = serde_json::to_vec_pretty(r).expect("Register ist JSON");
        sicher_schreiben(&self.ordner.join(REGISTER), &json).map_err(|e| format!("Die Liste der Modelle lässt sich nicht speichern ({e})."))
    }

    /// Ändert das Register und speichert es.
    fn aendern<T>(&self, f: impl FnOnce(&mut Register) -> Ergebnis<T>) -> Ergebnis<T> {
        let mut r = self.register.lock().expect("Register");
        let mut neu = r.clone();
        let t = f(&mut neu)?;
        self.speichern(&neu)?;
        *r = neu;
        Ok(t)
    }

    pub fn stand(&self) -> Stand {
        let r = self.register.lock().expect("Register").clone();
        let geladen = r
            .modelle
            .iter()
            .map(|e| {
                let katalog = (e.herkunft == Herkunft::Katalog).then(|| sm::katalogmodell(&e.kennung)).flatten();
                let frueher = e.herkunft == Herkunft::Katalog && sm::frueheres_modell(&e.kennung).is_some();
                Geladen {
                    eintrag: e.clone(),
                    aktiv: r.aktiv.as_deref() == Some(e.kennung.as_str()) || (katalog.is_some() && r.aktiv.as_deref() == Some(sorgfalt::KENNUNG)),
                    katalog,
                    frueher,
                    guete: if katalog.is_some() { None } else { referenz::kurz(&sm::verfahren_kennung(&e.sha256)) },
                    aktualisiert: katalog.is_some_and(|k| k.sha256 != e.sha256),
                }
            })
            .collect();
        let teil = |m: &Katalogmodell| std::fs::metadata(teil_pfad(&self.ordner.join(m.datei))).map_or(0, |x| x.len());
        let katalog = KATALOG
            .iter()
            .map(|m| Angebot {
                modell: m,
                adresse: format!("https://huggingface.co/{}", m.repo),
                guete: None,
                geladen: r.modelle.iter().any(|e| e.kennung == m.kennung),
                teil: teil(m),
            })
            .collect();
        let sha = |m: &Katalogmodell| r.modelle.iter().find(|e| e.kennung == m.kennung).map_or(m.sha256.to_string(), |e| e.sha256.clone());
        let fehlt: Vec<&'static Katalogmodell> = KATALOG.iter().filter(|m| !r.modelle.iter().any(|e| e.kennung == m.kennung)).collect();
        let sorgfalt = SorgfaltStand {
            kennung: sorgfalt::KENNUNG,
            bereit: fehlt.is_empty(),
            aktiv: r.aktiv.as_deref() == Some(sorgfalt::KENNUNG),
            fehlt: fehlt.iter().map(|m| m.kennung).collect(),
            bytes: fehlt.iter().map(|m| m.bytes).sum(),
            teil: fehlt.iter().map(|m| teil(m)).sum(),
            bytes_gesamt: KATALOG.iter().map(|m| m.bytes).sum(),
            guete: referenz::kurz(&sorgfalt::verfahren_kennung(&sha(&KATALOG[0]), &sha(&KATALOG[1]))),
            sekunden_je_abschnitt: sorgfalt::SEKUNDEN_JE_ABSCHNITT,
            arbeitsspeicher_gb: KATALOG.iter().map(|m| m.arbeitsspeicher_gb).max().unwrap_or(16),
        };
        Stand {
            katalog,
            geladen,
            aktiv: r.aktiv.clone(),
            sorgfalt,
            arbeit: self.arbeit.lock().expect("Arbeit").clone(),
            prozessor: prozessor_fehlt(),
            programm: programm_pfad().is_some_and(|p| p.is_file()),
        }
    }

    /// Meldet eine Arbeit an; es läuft immer nur eine (Download, Aktualisierung, Einbinden).
    fn beginnen(&self, kennung: &str, art: &'static str) -> Ergebnis<ArbeitGuard<'_>> {
        let mut a = self.arbeit.lock().expect("Arbeit");
        if let Some(l) = a.as_ref() {
            return Err(if l.art == "einbinden" {
                "Gerade wird eine Modelldatei eingebunden. Warte, bis das fertig ist.".into()
            } else {
                "Gerade wird ein Modell geladen. Warte, bis der Download fertig ist, oder halte ihn an.".into()
            });
        }
        *a = Some(Arbeit { kennung: kennung.into(), art });
        self.laden_abbrechen.store(false, Ordering::SeqCst);
        Ok(ArbeitGuard(&self.arbeit))
    }

    fn eintrag(&self, kennung: &str) -> Option<Eintrag> {
        self.register.lock().expect("Register").modelle.iter().find(|e| e.kennung == kennung).cloned()
    }

    fn download(&self, adresse: &str, bytes: u64, sha256: &str, ziel: &Path, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<()> {
        let abbrechen = self.laden_abbrechen.clone();
        let datei = sentiment_einlesen::netz::Modelldatei { adresse, bytes, sha256 };
        let r = sentiment_einlesen::netz::modell_laden(datei, ziel, &mut |n| {
            fortschritt(n, bytes);
            !abbrechen.load(Ordering::SeqCst)
        });
        match r {
            Ok(()) => Ok(()),
            Err(_) if self.laden_abbrechen.load(Ordering::SeqCst) => Err("Download angehalten. Erneut laden setzt fort.".into()),
            Err(e) => Err(e.0),
        }
    }

    /// Lädt ein Modell des Katalogs oder, mit [`sorgfalt::KENNUNG`], alle noch fehlenden des
    /// Sorgfaltsmodus nacheinander; `fortschritt(geladen, gesamt)` über alle zusammen. Ein
    /// angehaltener Download wird fortgesetzt; jedes fertige Modell ist sofort eingetragen. Sind
    /// danach beide da, wird der Sorgfaltsmodus aktiv: beim Laden des Sorgfaltsmodus immer (außer
    /// während einer Analyse), beim Laden eines einzelnen Teils nur, wenn nichts aktiv ist.
    pub fn laden(&self, kennung: &str, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<()> {
        let liste: Vec<&'static Katalogmodell> =
            if kennung == sorgfalt::KENNUNG { KATALOG.iter().collect() } else { vec![sm::katalogmodell(kennung).ok_or("Dieses Modell gibt es im Katalog nicht.")?] };
        let fehlt: Vec<&'static Katalogmodell> = liste.into_iter().filter(|m| self.eintrag(m.kennung).is_none()).collect();
        let ganz = kennung == sorgfalt::KENNUNG;
        let aktivieren = |r: &mut Register, laeuft: bool| {
            if Self::sorgfalt_bereit(&r.modelle) && (r.aktiv.is_none() || (ganz && !laeuft)) {
                r.aktiv = Some(sorgfalt::KENNUNG.into());
            }
        };
        if fehlt.is_empty() {
            let laeuft = self.analyse_laeuft.load(Ordering::SeqCst);
            return self.aendern(|r| {
                aktivieren(r, laeuft);
                Ok(())
            });
        }
        let _arbeit = self.beginnen(kennung, "laden")?;
        let gesamt: u64 = fehlt.iter().map(|m| m.bytes).sum();
        let mut vorher = 0u64;
        for m in fehlt {
            let ziel = self.ordner.join(m.datei);
            self.download(&m.adresse(), m.bytes, m.sha256, &ziel, &mut |n, _| fortschritt(vorher + n, gesamt))?;
            vorher += m.bytes;
            self.aendern(|r| {
                r.modelle.push(Eintrag::katalog(m, &self.ordner));
                Ok(())
            })?;
        }
        let laeuft = self.analyse_laeuft.load(Ordering::SeqCst);
        self.aendern(|r| {
            aktivieren(r, laeuft);
            Ok(())
        })
    }

    /// Verwirft einen angehaltenen Download (mit [`sorgfalt::KENNUNG`] die beider Modelle).
    pub fn verwerfen(&self, kennung: &str) -> Ergebnis<()> {
        let liste: Vec<&'static Katalogmodell> =
            if kennung == sorgfalt::KENNUNG { KATALOG.iter().collect() } else { vec![sm::katalogmodell(kennung).ok_or("Dieses Modell gibt es im Katalog nicht.")?] };
        if self.arbeit.lock().expect("Arbeit").is_some() {
            return Err("Halte den Download zuerst an.".into());
        }
        for m in liste {
            match std::fs::remove_file(teil_pfad(&self.ordner.join(m.datei))) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Der angehaltene Download lässt sich nicht löschen ({e}).")),
            }
        }
        Ok(())
    }

    /// Macht den Sorgfaltsmodus oder ein geladenes einzelnes Modell aktiv; das bisherige ist
    /// danach nicht mehr aktiv.
    pub fn aktivieren(&self, kennung: &str) -> Ergebnis<()> {
        if self.analyse_laeuft.load(Ordering::SeqCst) {
            return Err("Während einer Analyse lässt sich das Modell nicht wechseln.".into());
        }
        self.aendern(|r| {
            if kennung == sorgfalt::KENNUNG && !Self::sorgfalt_bereit(&r.modelle) {
                return Err("Für den Sorgfaltsmodus fehlt noch ein Modell. Lade es zuerst.".into());
            }
            if Self::teil_des_sorgfaltsmodus(kennung) {
                return Err("Dieses Modell arbeitet nur zusammen mit dem zweiten im Sorgfaltsmodus.".into());
            }
            if kennung != sorgfalt::KENNUNG && !r.modelle.iter().any(|e| e.kennung == kennung) {
                return Err("Dieses Modell ist nicht geladen.".into());
            }
            r.aktiv = Some(kennung.into());
            Ok(())
        })
    }

    /// Löscht ein Modell mit allen zugehörigen Dateien. War es aktiv (oder ein Teil des aktiven
    /// Sorgfaltsmodus), wird nach [`Self::nachfolger`] etwas anderes aktiv (oder nichts); zurück
    /// kommt die Kennung des nun aktiven.
    pub fn loeschen(&self, kennung: &str) -> Ergebnis<Option<String>> {
        let e = self.eintrag(kennung).ok_or("Dieses Modell ist nicht geladen.")?;
        if self.arbeit.lock().expect("Arbeit").as_ref().is_some_and(|a| a.kennung == kennung) {
            return Err("Für dieses Modell läuft gerade ein Download. Halte ihn zuerst an.".into());
        }
        let aktiv = {
            let r = self.register.lock().expect("Register");
            r.aktiv.as_deref() == Some(kennung) || (Self::teil_des_sorgfaltsmodus(kennung) && r.aktiv.as_deref() == Some(sorgfalt::KENNUNG))
        };
        if aktiv && self.analyse_laeuft.load(Ordering::SeqCst) {
            return Err("Während einer Analyse lässt sich das aktive Modell nicht löschen.".into());
        }
        let datei = self.ordner.join(&e.datei);
        // Erst austragen, dann löschen: Scheitert das Löschen, räumt der nächste Start auf.
        let neu = self.aendern(|r| {
            r.modelle.retain(|x| x.kennung != kennung);
            if !r.aktiv.as_deref().is_some_and(|a| Self::aktivierbar(&r.modelle, a)) {
                r.aktiv = Self::nachfolger(&r.modelle);
            }
            Ok(r.aktiv.clone())
        })?;
        for f in zugehoerige(&datei) {
            match std::fs::remove_file(&f) {
                Ok(()) => {}
                Err(x) if x.kind() == std::io::ErrorKind::NotFound => {}
                Err(x) => return Err(format!("{} ließ sich nicht vollständig löschen ({x}). Sie wird beim nächsten Start entfernt.", e.name)),
            }
        }
        Ok(neu)
    }

    /// Fragt an der Quelle des Modells nach einer neueren Fassung. Gibt es eine, wird sie neben der alten
    /// geladen und geprüft und ersetzt sie erst dann; schlägt etwas fehl, bleibt die bisherige
    /// Fassung unverändert. Danach ist der Sorgfaltsmodus aktiv, wenn beide Modelle da sind.
    pub fn aktualisieren(&self, kennung: &str, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<Aktualisierung> {
        let e = self.eintrag(kennung).ok_or("Dieses Modell ist nicht geladen.")?;
        let m = match (e.herkunft, sm::katalogmodell(kennung)) {
            (Herkunft::Katalog, Some(m)) => m,
            (Herkunft::Katalog, None) => return Err("Dieses Modell bietet die App nicht mehr an; es wird nicht mehr aktualisiert.".into()),
            _ => return Err("Eigene Modelldateien lassen sich nicht über die App aktualisieren.".into()),
        };
        let _arbeit = self.beginnen(kennung, "aktualisieren")?;
        let Some(f) = sentiment_einlesen::netz::modell_fassung(m.repo, m.datei).map_err(|x| x.0)? else {
            return Ok(Aktualisierung::NichtMehrAngeboten);
        };
        if f.sha256 == e.sha256 {
            return Ok(Aktualisierung::Aktuell);
        }
        let datei = self.ordner.join(&e.datei);
        let neu = mit_endung(&datei, ".neu");
        self.download(&sm::adresse(m.repo, &f.fassung, m.datei), f.bytes, &f.sha256, &neu, fortschritt)?;
        if self.analyse_laeuft.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(&neu);
            return Err("Während einer Analyse lässt sich das aktive Modell nicht austauschen. Prüfe danach erneut.".into());
        }
        if let Err(x) = std::fs::rename(&neu, &datei) {
            let _ = std::fs::remove_file(&neu);
            return Err(format!("Die neue Fassung ließ sich nicht übernehmen ({x}); die bisherige bleibt."));
        }
        self.aendern(|r| {
            if let Some(x) = r.modelle.iter_mut().find(|x| x.kennung == kennung) {
                x.sha256 = f.sha256.clone();
                x.bytes = f.bytes;
                x.fassung = Some(f.fassung.clone());
                x.seit = heute();
                x.dateizeit = dateizeit(&datei);
            }
            if Self::sorgfalt_bereit(&r.modelle) {
                r.aktiv = Some(sorgfalt::KENNUNG.into());
            }
            Ok(())
        })?;
        Ok(Aktualisierung::Aktualisiert)
    }

    /// Bindet eine Modelldatei vom Rechner ein: Format prüfen, als Kopie ablegen (mit
    /// Prüfsumme), Probelauf, dann aktiv. Ist es eine Datei des Katalogs, gilt sie als Teil des
    /// Sorgfaltsmodus; eine früher angebotene als solche (mit ihrer damaligen Messung).
    /// `fortschritt(kopiert, gesamt)`; beim Probelauf kommt `(0, 0)`.
    pub fn einbinden(&self, quelle: &Path, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<String> {
        self.einbinden_mit(quelle, programm_pfad(), fortschritt)
    }

    fn einbinden_mit(&self, quelle: &Path, programm: Option<PathBuf>, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<String> {
        let waehrend_analyse = "Während einer Analyse lässt sich kein Modell einbinden. Warte, bis sie fertig ist, oder brich sie ab.";
        if self.analyse_laeuft.load(Ordering::SeqCst) {
            return Err(waehrend_analyse.into());
        }
        let _arbeit = self.beginnen("eigen", "einbinden")?;
        let lesefehler = |x: std::io::Error| format!("Die Datei lässt sich nicht lesen ({x}).");
        let gesamt = std::fs::metadata(quelle).map_err(lesefehler)?.len();
        let mut kopf = Vec::new();
        std::fs::File::open(quelle).map_err(lesefehler)?.take(KOPF_MAX).read_to_end(&mut kopf).map_err(lesefehler)?;
        let (architektur, name) = sm::gguf_pruefen(&kopf)?;
        drop(kopf);
        let tmp = self.ordner.join(".einbinden.teil");
        // Verschwindet auf jedem Weg hinaus; nach dem Umbenennen gibt es sie nicht mehr.
        let _weg = Hilfsdatei(tmp.clone());
        let sha = kopieren(quelle, &tmp, gesamt, &self.laden_abbrechen, fortschritt)?;
        // Während des Kopierens kann eine Analyse begonnen haben; sie behält ihre Modelle.
        if self.analyse_laeuft.load(Ordering::SeqCst) {
            return Err(waehrend_analyse.into());
        }
        // Schon geladen: nur aktivieren.
        let schon = self.register.lock().expect("Register").modelle.iter().find(|e| e.sha256 == sha).cloned();
        if let Some(e) = schon {
            self.aktivieren(&e.kennung)?;
            return Ok(format!("{} war schon eingebunden und ist jetzt aktiv.", e.name));
        }
        // Eine Datei des Katalogs oder eine früher angebotene: als solche übernehmen.
        if let Some(m) = KATALOG.iter().chain(&FRUEHERE).find(|m| m.sha256 == sha) {
            let ziel = self.ordner.join(m.datei);
            std::fs::rename(&tmp, &ziel).map_err(|x| format!("Die Kopie lässt sich nicht ablegen ({x})."))?;
            let _ = std::fs::remove_file(teil_pfad(&ziel));
            let teil = Self::teil_des_sorgfaltsmodus(m.kennung);
            let bereit = self.aendern(|r| {
                // Eine andere Fassung desselben Modells ist mit der Datei ersetzt.
                r.modelle.retain(|e| e.kennung != m.kennung);
                r.modelle.push(Eintrag::katalog(m, &self.ordner));
                let bereit = Self::sorgfalt_bereit(&r.modelle);
                if !teil {
                    r.aktiv = Some(m.kennung.into());
                } else if bereit {
                    r.aktiv = Some(sorgfalt::KENNUNG.into());
                }
                Ok(bereit)
            })?;
            return Ok(match (teil, bereit) {
                (true, true) => format!("Die Datei ist {} aus dem Katalog. Der Sorgfaltsmodus ist jetzt vollständig und aktiv.", m.name),
                (true, false) => format!("Die Datei ist {} aus dem Katalog. Für den Sorgfaltsmodus fehlt noch das zweite Modell.", m.name),
                (false, _) => format!("Die Datei ist {}, das frühere Fassungen der App angeboten haben; es ist jetzt aktiv. Analysen damit gelten als Vorschau.", m.name),
            });
        }
        let kennung = format!("eigen-{}", &sha[..12]);
        let datei = format!("{kennung}.gguf");
        let ziel = self.ordner.join(&datei);
        std::fs::rename(&tmp, &ziel).map_err(|x| format!("Die Kopie lässt sich nicht ablegen ({x})."))?;
        fortschritt(0, 0);
        let name = name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| quelle.file_stem().map_or_else(|| "Eigenes Modell".into(), |s| s.to_string_lossy().into_owned()));
        let name: String = name.trim().chars().take(60).collect();
        let probe = programm
            .filter(|p| p.is_file())
            .ok_or_else(|| "Der Modellprozess fehlt in dieser Installation. Bitte die App neu installieren.".to_string())
            .and_then(|p| self.probelauf_mit(&p, &ziel));
        if let Err(x) = probe {
            let _ = std::fs::remove_file(&ziel);
            return Err(format!("{x} (Architektur laut Datei: {architektur}.)"));
        }
        let aktiv = self.aendern(|r| {
            r.modelle.push(Eintrag {
                kennung: kennung.clone(),
                name: name.clone(),
                herkunft: Herkunft::Eigen,
                datei,
                sha256: sha,
                bytes: gesamt,
                fassung: None,
                seit: heute(),
                dateizeit: dateizeit(&ziel),
            });
            // Der Probelauf dauert Minuten: Eine inzwischen begonnene Analyse behält ihr Modell.
            let aktivieren = !self.analyse_laeuft.load(Ordering::SeqCst);
            if aktivieren {
                r.aktiv = Some(kennung.clone());
            }
            Ok(aktivieren)
        })?;
        Ok(if aktiv { format!("{name} ist eingebunden und jetzt aktiv.") } else { format!("{name} ist eingebunden. Aktivieren kannst du es nach der laufenden Analyse.") })
    }

    /// Startet den Modellprozess mit der Datei und lässt ihn einen Satz bewerten.
    fn probelauf_mit(&self, programm: &Path, datei: &Path) -> Ergebnis<()> {
        let stopp = Arc::new(AtomicBool::new(false));
        let fertig = Arc::new(AtomicBool::new(false));
        let uhr = {
            let (stopp, fertig, abbrechen) = (stopp.clone(), fertig.clone(), self.laden_abbrechen.clone());
            std::thread::spawn(move || {
                let beginn = Instant::now();
                while !fertig.load(Ordering::SeqCst) {
                    if abbrechen.load(Ordering::SeqCst) || beginn.elapsed() > PROBE_MAX {
                        stopp.store(true, Ordering::SeqCst);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            })
        };
        let v = SprachmodellVerfahren { programm: programm.into(), modell: datei.into(), info: sm::verfahren_info("Probe", &"0".repeat(64)), abbrechen: stopp.clone() };
        let r = v.bewerten_alle(&[PROBESATZ], &mut |_| true);
        fertig.store(true, Ordering::SeqCst);
        let _ = uhr.join();
        let unbrauchbar =
            "Das Modell lässt sich laden, liefert aber keine verwertbare Antwort. Die App braucht ein Modell, das Anweisungen folgt (meist „Instruct“ oder „it“ im Namen).";
        match r {
            Ok(b) if b[0].hinweise.iter().any(|h| h.starts_with("Sprachmodell:") || h.starts_with("Keine Antwort") || h.starts_with("Antwort des Sprachmodells")) => {
                Err(unbrauchbar.into())
            }
            Ok(_) => Ok(()),
            Err(Abbruch::Abgebrochen) if self.laden_abbrechen.load(Ordering::SeqCst) => Err("Einbinden abgebrochen.".into()),
            Err(Abbruch::Abgebrochen) => Err("Der Probelauf dauerte länger als fünf Minuten. Das Modell ist für diesen Rechner vermutlich zu groß.".into()),
            Err(Abbruch::Fehler(t)) => Err(format!("Das Modell lässt sich mit der App nicht ausführen: {t}")),
        }
    }

    /// Meldet eine Analyse an; `false`, wenn schon eine läuft (es läuft immer nur eine).
    pub fn analyse_beginnen(&self, projekt: &str) -> bool {
        if self.analyse_laeuft.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.analyse_abbrechen.store(false, Ordering::SeqCst);
        *self.laufend.lock().expect("laufend") = Some(projekt.into());
        true
    }

    pub fn analyse_beenden(&self) {
        *self.laufend.lock().expect("laufend") = None;
        self.analyse_laeuft.store(false, Ordering::SeqCst);
    }

    pub fn laufende_analyse(&self) -> Option<String> {
        self.laufend.lock().expect("laufend").clone()
    }

    /// Die Analysen mit gesicherten Antworten eines abgebrochenen Laufs (ohne die laufende).
    pub fn unterbrochene(&self) -> Vec<String> {
        let laufend = self.laufende_analyse();
        let mut v: Vec<String> = std::fs::read_dir(&self.zwischen)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.metadata().is_ok_and(|m| m.len() > 0))
            .filter_map(|f| f.file_name().to_str().and_then(|n| n.strip_suffix(".jsonl")).map(String::from))
            .filter(|id| laufend.as_deref() != Some(id.as_str()))
            .collect();
        v.sort();
        v
    }

    /// Der Zwischenspeicher einer Analyse im Sorgfaltsmodus.
    pub fn zwischenspeicher(&self, projekt: &str) -> PathBuf {
        let name: String = projekt.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        self.zwischen.join(format!("{name}.jsonl"))
    }

    /// Löscht den Zwischenspeicher einer Analyse (nach dem Ende oder wenn sie gelöscht wird).
    pub fn zwischenspeicher_loeschen(&self, projekt: &str) {
        let _ = std::fs::remove_file(self.zwischenspeicher(projekt));
    }

    /// Löscht alle Zwischenspeicher einer gelöschten Analyse.
    pub fn alles_loeschen(&self, projekt: &str) {
        self.zwischenspeicher_loeschen(projekt);
        let _ = std::fs::remove_file(self.beispiele_speicher(projekt));
        let _ = std::fs::remove_file(self.worum_speicher(projekt));
    }

    /// Antworten zur Zusammenfassung der Quellen, wenn sie für sich geschrieben wird
    /// (`<Daten>/zwischenspeicher/<Analyse>.worum`). Als Schritt einer Analyse liegen sie in
    /// deren Zwischenspeicher, damit „Fortsetzen“ auch sie übernimmt.
    pub fn worum_speicher(&self, projekt: &str) -> PathBuf {
        self.zwischenspeicher(projekt).with_extension("worum")
    }

    /// Antworten der Stufe mit deinen Beispielen (`<Daten>/zwischenspeicher/<Analyse>.beispiele`).
    pub fn beispiele_speicher(&self, projekt: &str) -> PathBuf {
        self.zwischenspeicher(projekt).with_extension("beispiele")
    }

    /// Die Kennung des aktiven Verfahrens, wie sie in Analysen steht; leer ohne aktives Modell.
    pub fn aktive_kennung(&self) -> Option<String> {
        let r = self.register.lock().expect("Register");
        let aktiv = r.aktiv.as_deref()?;
        let eintrag = |k: &str| r.modelle.iter().find(|e| e.kennung == k);
        if aktiv == sorgfalt::KENNUNG {
            let (a, b) = (eintrag(sorgfalt::ERSTES)?, eintrag(sorgfalt::ZWEITES)?);
            return Some(sorgfalt::verfahren_kennung(&a.sha256, &b.sha256));
        }
        eintrag(aktiv).map(|e| sm::verfahren_info(&e.name, &e.sha256).kennung)
    }

    /// Der Sorgfaltsmodus für die Stufe mit deinen Beispielen; `None`, wenn er nicht aktiv ist.
    pub fn sorgfalt(&self, projekt: &str, melder: Melder) -> Ergebnis<Option<SorgfaltVerfahren>> {
        if self.register.lock().expect("Register").aktiv.as_deref() != Some(sorgfalt::KENNUNG) {
            return Ok(None);
        }
        Ok(match self.bereit(Some(&melder))? {
            Bereit { programm, erstes, zweites: Some(zweites) } => Some(self.sorgfalt_aus(projekt, programm, erstes, zweites, melder)),
            _ => None,
        })
    }

    /// Das aktive Verfahren, bereit zur Analyse von `projekt`. `melder` bekommt im Sorgfaltsmodus
    /// den Stand der Schritte; `vorab` sind die Sekunden, die der Schritt davor gebraucht hat
    /// ([`SorgfaltVerfahren::vorab`]).
    pub fn verfahren(&self, projekt: &str, melder: Melder, vorab: Option<f64>) -> Ergebnis<Box<dyn Verfahren>> {
        let Bereit { programm, erstes, zweites } = self.bereit(Some(&melder))?;
        Ok(match zweites {
            Some(zweites) => Box::new(SorgfaltVerfahren { vorab, ..self.sorgfalt_aus(projekt, programm, erstes, zweites, melder) }),
            None => Box::new(SprachmodellVerfahren {
                programm,
                info: sm::verfahren_info(&erstes.name, &erstes.sha256),
                modell: erstes.datei,
                abbrechen: self.analyse_abbrechen.clone(),
            }),
        })
    }

    fn sorgfalt_aus(&self, projekt: &str, programm: PathBuf, erstes: Teil, zweites: Teil, melder: Melder) -> SorgfaltVerfahren {
        let info = sorgfalt::verfahren_info((&erstes.name, &erstes.sha256), (&zweites.name, &zweites.sha256));
        SorgfaltVerfahren { programm, erstes, zweites, info, abbrechen: self.analyse_abbrechen.clone(), zwischenspeicher: self.zwischenspeicher(projekt), melder, vorab: None }
    }

    /// Was die Zusammenfassung der Quellen von `p` schreibt: das aktive Modell oder im
    /// Sorgfaltsmodus beide. Die Antworten liegen in `datei`; aus dem Zwischenspeicher der Analyse
    /// und dem der Zusammenfassung werden die schon gegebenen übernommen. `ablauf`: Wie viele
    /// Schritte der ganze Lauf hat und wie viele Sekunden danach noch folgen.
    pub fn zusammenfasser(&self, p: &Projekt, datei: PathBuf, melder: Melder, ablauf: (u32, f64)) -> Ergebnis<Zusammenfasser> {
        let Bereit { programm, erstes, zweites } = self.bereit(Some(&melder))?;
        let schon_da = [self.zwischenspeicher(&p.id), self.worum_speicher(&p.id)];
        Ok(Zusammenfasser::neu(p, programm, erstes, zweites, self.analyse_abbrechen.clone(), datei, &schon_da, melder, ablauf))
    }

    /// Die Datei eines Modells, wenn sie vollständig ist und zu ihrer Prüfsumme passt. Gerechnet
    /// wird nur, wenn sich die Datei seit der letzten Prüfung geändert hat (1 bis 2 Minuten).
    fn geprueft(&self, e: &Eintrag, melder: Option<&Melder>) -> Ergebnis<PathBuf> {
        let datei = self.ordner.join(&e.datei);
        if !std::fs::metadata(&datei).is_ok_and(|x| x.len() == e.bytes) {
            return Err(format!("Die Datei von {} fehlt oder ist unvollständig ({} GB erwartet). Lösche das Modell in den Einstellungen und lade es neu.", e.name, gb(e.bytes)));
        }
        let zeit = dateizeit(&datei);
        if zeit.is_none() || zeit == e.dateizeit {
            return Ok(datei);
        }
        if let Some(melder) = melder {
            melder(Schritt {
                nummer: 1,
                von: 1,
                text: format!("Die Datei von {} wird geprüft …", e.name),
                laedt: false,
                denkt: false,
                fertig: 0,
                gesamt: 0,
                anteil: 0.0,
                rest_sekunden: None,
                schritt_sekunden: None,
            });
        }
        match pruefsumme(&datei, &self.analyse_abbrechen) {
            Ok(Some(sha)) if sha == e.sha256 => {}
            Ok(Some(_)) => {
                protokoll::eintragen(&format!("Prüfsumme von {} passt nicht mehr", e.datei));
                return Err(format!("Die Datei von {} ist beschädigt (ihre Prüfsumme stimmt nicht). Lösche das Modell in den Einstellungen und lade es neu.", e.name));
            }
            Ok(None) => return Err("Analyse abgebrochen. Die bisherige Analyse bleibt.".into()),
            Err(x) => return Err(format!("Die Datei von {} lässt sich nicht lesen ({x}).", e.name)),
        }
        let r = self.aendern(|r| {
            if let Some(x) = r.modelle.iter_mut().find(|x| x.kennung == e.kennung && x.sha256 == e.sha256) {
                x.dateizeit = zeit;
            }
            Ok(())
        });
        // Dann wird beim nächsten Mal eben noch einmal geprüft.
        if let Err(x) = r {
            protokoll::eintragen(&x);
        }
        Ok(datei)
    }

    /// Das aktive Modell, im Sorgfaltsmodus beide, mit geprüften Dateien und dem Programm, das sie
    /// rechnen lässt.
    fn bereit(&self, melder: Option<&Melder>) -> Ergebnis<Bereit> {
        let (aktiv, modelle) = {
            let r = self.register.lock().expect("Register");
            (r.aktiv.clone(), r.modelle.clone())
        };
        let Some(aktiv) = aktiv else {
            return Err("Richte zuerst ein Sprachmodell ein (Startseite oder Einstellungen).".into());
        };
        let teil = |kennung: &str, fehlt: &str| -> Ergebnis<Teil> {
            let e = modelle.iter().find(|e| e.kennung == kennung).cloned().ok_or_else(|| fehlt.to_string())?;
            Ok(Teil { datei: self.geprueft(&e, melder)?, name: e.name, sha256: e.sha256 })
        };
        let (erstes, zweites) = if aktiv == sorgfalt::KENNUNG {
            let fehlt = "Für den Sorgfaltsmodus fehlt ein Modell. Lade es in den Einstellungen.";
            (teil(sorgfalt::ERSTES, fehlt)?, Some(teil(sorgfalt::ZWEITES, fehlt)?))
        } else {
            (teil(&aktiv, "Das aktive Modell ist nicht mehr geladen. Wähle in den Einstellungen ein anderes.")?, None)
        };
        if let Some(p) = prozessor_fehlt() {
            return Err(p);
        }
        let programm = programm_pfad().filter(|p| p.is_file()).ok_or("Der Modellprozess fehlt in dieser Installation. Bitte die App neu installieren.")?;
        Ok(Bereit { programm, erstes, zweites })
    }
}

/// Womit gerechnet wird ([`Modelle::bereit`]).
struct Bereit {
    programm: PathBuf,
    erstes: Teil,
    /// Nur im Sorgfaltsmodus.
    zweites: Option<Teil>,
}

/// Gibt die laufende Arbeit frei, auch bei einem Fehler.
struct ArbeitGuard<'a>(&'a Mutex<Option<Arbeit>>);

impl Drop for ArbeitGuard<'_> {
    fn drop(&mut self) {
        *self.0.lock().expect("Arbeit") = None;
    }
}

/// Löscht die Datei beim Verlassen, falls es sie noch gibt.
struct Hilfsdatei(PathBuf);

impl Drop for Hilfsdatei {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Die Prüfsumme (SHA-256) einer Datei; `None`, wenn abgebrochen wurde.
fn pruefsumme(datei: &Path, abbrechen: &AtomicBool) -> std::io::Result<Option<String>> {
    let mut ein = std::fs::File::open(datei)?;
    let mut summe = Sha256::new();
    let mut puffer = vec![0u8; 1 << 20];
    loop {
        if abbrechen.load(Ordering::SeqCst) {
            return Ok(None);
        }
        match ein.read(&mut puffer)? {
            0 => return Ok(Some(hex::encode(summe.finalize()))),
            n => summe.update(&puffer[..n]),
        }
    }
}

/// Dateinamen im Register: nur ein Name, kein Pfad.
fn datei_gueltig(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name.ends_with(".gguf") && !name.contains(['/', '\\', ':'])
}

/// Kopiert `quelle` nach `ziel` und berechnet dabei die Prüfsumme.
fn kopieren(quelle: &Path, ziel: &Path, gesamt: u64, abbrechen: &AtomicBool, fortschritt: &mut dyn FnMut(u64, u64)) -> Ergebnis<String> {
    let mut ein = std::fs::File::open(quelle).map_err(|e| format!("Die Datei lässt sich nicht lesen ({e})."))?;
    let mut aus = std::fs::File::create(ziel).map_err(|e| format!("Die Kopie lässt sich nicht anlegen ({e})."))?;
    let mut summe = Sha256::new();
    let mut puffer = vec![0u8; 1 << 20];
    let mut kopiert = 0u64;
    let mut zuletzt = Instant::now();
    loop {
        if abbrechen.load(Ordering::SeqCst) {
            return Err("Einbinden abgebrochen.".into());
        }
        let n = ein.read(&mut puffer).map_err(|e| format!("Die Datei lässt sich nicht lesen ({e})."))?;
        if n == 0 {
            break;
        }
        aus.write_all(&puffer[..n]).map_err(|e| format!("Die Kopie lässt sich nicht schreiben ({e}). Ist genug Platz frei?"))?;
        summe.update(&puffer[..n]);
        kopiert += n as u64;
        if zuletzt.elapsed() >= Duration::from_millis(200) {
            zuletzt = Instant::now();
            fortschritt(kopiert, gesamt);
        }
    }
    aus.sync_all().map_err(|e| format!("Die Kopie lässt sich nicht schreiben ({e}). Ist genug Platz frei?"))?;
    fortschritt(kopiert, gesamt);
    Ok(hex::encode(summe.finalize()))
}

/// Bewertung durch ein lokales Sprachmodell im eigenen Prozess.
pub struct SprachmodellVerfahren {
    pub programm: PathBuf,
    pub modell: PathBuf,
    pub info: VerfahrenInfo,
    pub abbrechen: Arc<AtomicBool>,
}

pub(crate) fn nicht_beurteilbar(grund: String) -> Bewertung {
    Bewertung { klasse: Klasse::NichtBeurteilbar, belege: Vec::new(), hinweise: vec![grund] }
}

/// Der Aufruf des Modellprozesses mit niedriger Priorität, damit der Rechner bei langen Analysen
/// bedienbar bleibt (Linux: über `nice`, Windows: „niedriger als normal“).
fn befehl(programm: &Path, modell: &Path, argumente: &[String]) -> Command {
    #[cfg(unix)]
    let mut c = match ["/usr/bin/nice", "/bin/nice"].into_iter().find(|n| Path::new(n).is_file()) {
        Some(nice) => {
            let mut c = Command::new(nice);
            c.args(["-n", "10"]).arg(programm);
            c
        }
        None => Command::new(programm),
    };
    #[cfg(not(unix))]
    let mut c = Command::new(programm);
    c.arg("--modell").arg(modell).args(argumente);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Kein Konsolenfenster (CREATE_NO_WINDOW), Priorität „niedriger als normal“.
        c.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    c
}

/// Was der Modellprozess zu einer Kennung antwortet.
pub(crate) enum Rueckmeldung {
    /// Der Modellprozess ist bereit (Modell geladen).
    Bereit,
    /// Die Antwort des Modells (JSON nach der Grammatik).
    Antwort(u64, String),
    /// Ein Fehler bei genau dieser Kennung.
    Fehler(u64, String),
}

/// Ein laufender Modellprozess, der eine Runde Anfragen nach der anderen beantwortet. So wird das
/// Modell nur einmal geladen, auch wenn sich die nächsten Fragen erst aus den Antworten ergeben.
pub(crate) struct Gespraech {
    prozess: Hilfsprozess,
    ein: ChildStdin,
}

impl Gespraech {
    /// Startet den Modellprozess und wartet, bis das Modell geladen ist.
    pub(crate) fn beginnen(programm: &Path, modell: &Path, argumente: &[String], abbrechen: &Arc<AtomicBool>) -> Result<Gespraech, Abbruch> {
        let (mut prozess, ein) = Hilfsprozess::starten("Modellprozess", befehl(programm, modell, argumente), abbrechen, LADEN_MAX)
            .map_err(|e| Abbruch::Fehler(format!("Der Modellprozess startet nicht ({e}).")))?;
        match prozess.zeile().and_then(|z| serde_json::from_str::<Meldung>(&z).ok()) {
            Some(Meldung::Bereit { .. }) => Ok(Gespraech { prozess, ein }),
            Some(Meldung::Fehler { text, .. }) => {
                prozess.beenden(true);
                Err(Abbruch::Fehler(text))
            }
            _ => Err(match prozess.unerwartet() {
                Ende::Abgebrochen => Abbruch::Abgebrochen,
                Ende::Verstummt => Abbruch::Fehler("Das Laden des Modells dauerte länger als eine Stunde und wurde beendet. Reicht der Arbeitsspeicher für dieses Modell?".into()),
                Ende::Unerwartet => Abbruch::Fehler("Der Modellprozess hat sich beim Start beendet. Reicht der Arbeitsspeicher für dieses Modell?".into()),
            }),
        }
    }

    /// Schickt Anfragen (fertige JSON-Zeilen) und meldet jede Antwort an `je`, bis `erwartet`
    /// Antworten da sind. `je` gibt `false` zurück, um abzubrechen. Wird abgebrochen oder geht
    /// etwas schief, ist der Prozess beendet; sonst kommt das Gespräch für die nächste Runde zurück.
    pub(crate) fn fragen(self, anfragen: Vec<String>, erwartet: usize, je: &mut dyn FnMut(Rueckmeldung) -> bool) -> Result<Gespraech, Abbruch> {
        let Gespraech { mut prozess, mut ein } = self;
        prozess.schweigen_bis(SCHWEIGEN_MAX);
        // Schreiben in einem eigenen Faden, damit Lesen und Schreiben sich nicht blockieren.
        let schreiber = std::thread::spawn(move || {
            for a in anfragen {
                if writeln!(ein, "{a}").and_then(|()| ein.flush()).is_err() {
                    break;
                }
            }
            ein
        });
        let mut rest = erwartet;
        let mut fehler: Option<Abbruch> = None;
        while rest > 0 && fehler.is_none() {
            let Some(zeile) = prozess.zeile() else {
                let ende = prozess.unerwartet();
                let _ = schreiber.join();
                return Err(match ende {
                    Ende::Abgebrochen => Abbruch::Abgebrochen,
                    Ende::Verstummt => Abbruch::Fehler("Der Modellprozess hat mehrere Stunden lang nicht geantwortet und wurde beendet. Starte die Analyse noch einmal.".into()),
                    Ende::Unerwartet => Abbruch::Fehler("Der Modellprozess hat sich unerwartet beendet. Reicht der Arbeitsspeicher für dieses Modell?".into()),
                });
            };
            let r = match serde_json::from_str::<Meldung>(&zeile) {
                Ok(Meldung::Antwort { id, text, .. }) => Rueckmeldung::Antwort(id, text),
                Ok(Meldung::Fehler { id: Some(id), text }) => Rueckmeldung::Fehler(id, text),
                Ok(Meldung::Fehler { id: None, text }) => {
                    fehler = Some(Abbruch::Fehler(text));
                    break;
                }
                _ => continue,
            };
            rest -= 1;
            if !je(r) {
                fehler = Some(Abbruch::Abgebrochen);
            }
        }
        if let Some(f) = fehler {
            prozess.beenden(true);
            let _ = schreiber.join();
            return Err(f);
        }
        let ein = schreiber.join().map_err(|_| Abbruch::Fehler("Der Modellprozess nimmt keine Anfragen mehr an.".into()))?;
        Ok(Gespraech { prozess, ein })
    }

    /// Alles ist beantwortet: den Prozess auslaufen lassen.
    pub(crate) fn beenden(self) {
        // Das Ende seiner Eingabe sagt dem Prozess, dass nichts mehr kommt.
        drop(self.ein);
        self.prozess.beenden(false);
    }

    /// Den Prozess sofort beenden.
    pub(crate) fn abbrechen(self) {
        self.prozess.beenden(true);
    }
}

/// Ein Gespräch mit genau einer Runde. `je` erfährt zuerst, dass der Prozess bereit ist.
pub(crate) fn fragen(
    programm: &Path,
    modell: &Path,
    argumente: &[String],
    anfragen: Vec<String>,
    erwartet: usize,
    abbrechen: &Arc<AtomicBool>,
    je: &mut dyn FnMut(Rueckmeldung) -> bool,
) -> Result<(), Abbruch> {
    let g = Gespraech::beginnen(programm, modell, argumente, abbrechen)?;
    if !je(Rueckmeldung::Bereit) {
        g.abbrechen();
        return Err(Abbruch::Abgebrochen);
    }
    g.fragen(anfragen, erwartet, je)?.beenden();
    Ok(())
}

impl Verfahren for SprachmodellVerfahren {
    fn info(&self) -> VerfahrenInfo {
        self.info.clone()
    }

    fn bewerten(&self, abschnitt: &str) -> Bewertung {
        match self.bewerten_alle(&[abschnitt], &mut |_| true) {
            Ok(mut b) => b.remove(0),
            Err(e) => nicht_beurteilbar(e.to_string()),
        }
    }

    fn ist_wertungswort(&self, _: &str) -> bool {
        false
    }

    fn bewerten_alle(&self, abschnitte: &[&str], fortschritt: &mut dyn FnMut(usize) -> bool) -> Result<Vec<Bewertung>, Abbruch> {
        let mut aus: Vec<Option<Bewertung>> = abschnitte.iter().map(|t| sm::vorab(t)).collect();
        let offen: Vec<usize> = (0..abschnitte.len()).filter(|&i| aus[i].is_none()).collect();
        let mut fertig = abschnitte.len() - offen.len();
        if fertig > 0 && !fortschritt(fertig) {
            return Err(Abbruch::Abgebrochen);
        }
        if !offen.is_empty() {
            let anfragen: Vec<String> =
                offen.chunks(JE_ANFRAGE).map(|teil| serde_json::to_string(&sm::anfrage(teil.iter().map(|&i| (i as u64, abschnitte[i])))).expect("Anfrage ist JSON")).collect();
            fragen(&self.programm, &self.modell, &[], anfragen, offen.len(), &self.abbrechen, &mut |r| {
                let (i, b) = match r {
                    Rueckmeldung::Bereit => return true,
                    Rueckmeldung::Antwort(id, text) => (id as usize, sm::auswerten(abschnitte.get(id as usize).copied().unwrap_or(""), &text)),
                    Rueckmeldung::Fehler(id, text) => (id as usize, nicht_beurteilbar(format!("Sprachmodell: {text}"))),
                };
                if i < aus.len() && aus[i].is_none() {
                    aus[i] = Some(b);
                    fertig += 1;
                }
                fortschritt(fertig)
            })?;
        }
        Ok(aus.into_iter().map(|b| b.unwrap_or_else(|| nicht_beurteilbar("Keine Antwort des Sprachmodells".into()))).collect())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Ein Ersatz für den Modellprozess: antwortet auf jede Kennung „neutral“ oder, mit
    /// `stirbt`, beendet sich nach der Bereitmeldung.
    fn ersatz(ordner: &Path, stirbt: bool) -> PathBuf {
        let schleife = if stirbt {
            "read -r zeile; exit 3"
        } else {
            r#"while IFS= read -r zeile; do
  for id in $(printf '%s' "$zeile" | grep -o '"id":[0-9]*' | cut -d: -f2); do
    printf '{"antwort":{"id":%s,"text":"{\\"wertungen\\":[],\\"unsicher\\":[],\\"klasse\\":\\"neutral\\"}","token":3,"ms":1}}\n' "$id"
  done
done"#
        };
        crate::testskript::skript(
            ordner,
            if stirbt { "stirbt" } else { "ersatz" },
            &format!("#!/bin/sh\necho '{{\"bereit\":{{\"name\":\"Test\",\"kontext\":4096,\"kerne\":1}}}}'\n{schleife}\n"),
        )
    }

    fn verfahren(programm: PathBuf) -> SprachmodellVerfahren {
        SprachmodellVerfahren { programm, modell: PathBuf::from("modell.gguf"), info: sm::verfahren_info("Test", &"a".repeat(64)), abbrechen: Arc::default() }
    }

    #[test]
    fn modellprozess_beantwortet_alle_abschnitte() {
        let d = tempfile::tempdir().unwrap();
        let v = verfahren(ersatz(d.path(), false));
        let texte: Vec<String> = (0..600).map(|i| format!("Satz Nummer {i}.")).chain(["1234 !!".to_string()]).collect();
        let t: Vec<&str> = texte.iter().map(String::as_str).collect();
        let mut zuletzt = 0;
        let b = v
            .bewerten_alle(&t, &mut |n| {
                zuletzt = n;
                true
            })
            .unwrap();
        assert_eq!(b.len(), 601);
        assert_eq!(zuletzt, 601);
        assert!(b[..600].iter().all(|x| x.klasse == Klasse::Neutral));
        assert_eq!(b[600].klasse, Klasse::NichtBeurteilbar, "ohne Wort: gar nicht erst gefragt");
        // Abbruch während der Bewertung.
        let r = v.bewerten_alle(&t, &mut |n| n < 10);
        assert_eq!(r.unwrap_err(), Abbruch::Abgebrochen);
        // Abbruch von außen (Knopf „Abbrechen“).
        v.abbrechen.store(true, Ordering::SeqCst);
        assert_eq!(v.bewerten_alle(&t[..5], &mut |_| true).unwrap_err(), Abbruch::Abgebrochen);
    }

    #[test]
    fn abgestuerzter_modellprozess_wird_gemeldet() {
        let d = tempfile::tempdir().unwrap();
        let v = verfahren(ersatz(d.path(), true));
        match v.bewerten_alle(&["Gut."], &mut |_| true) {
            Err(Abbruch::Fehler(t)) => assert!(t.contains("unerwartet beendet"), "{t}"),
            anders => panic!("{anders:?}"),
        }
        let v = verfahren(d.path().join("fehlt"));
        assert!(matches!(v.bewerten_alle(&["Gut."], &mut |_| true), Err(Abbruch::Fehler(_))));
    }

    /// Ein Modell des Katalogs oder ein früher angebotenes.
    fn katalog(kennung: &str) -> &'static Katalogmodell {
        sm::katalogmodell(kennung).or_else(|| sm::frueheres_modell(kennung)).unwrap()
    }

    /// Legt eine Datei in der Größe des Katalogmodells an (dünn, ohne Inhalt).
    fn attrappe(ordner: &Path, m: &Katalogmodell) -> PathBuf {
        let d = ordner.join(m.datei);
        std::fs::File::create(&d).unwrap().set_len(m.bytes).unwrap();
        d
    }

    fn kein_melder() -> Melder {
        Arc::new(|_| {})
    }

    #[test]
    fn fruehere_modelle_werden_entfernt() {
        let d = tempfile::tempdir().unwrap();
        let ordner = d.path().join("modelle");
        std::fs::create_dir_all(&ordner).unwrap();
        let alt = ordner.join(FRUEHERE_MODELLE[0]);
        for f in [alt.clone(), teil_pfad(&alt), ordner.join("Qwen3-8B-Q4_K_M.gguf.teil"), ordner.join("fremd.gguf")] {
            std::fs::write(f, b"x").unwrap();
        }
        Modelle::neu(d.path()).unwrap();
        assert!(!alt.exists() && !teil_pfad(&alt).exists());
        assert!(ordner.join("Qwen3-8B-Q4_K_M.gguf.teil").exists(), "angehaltene Downloads bleiben");
        assert!(ordner.join("fremd.gguf").exists(), "nur genau die früheren Modelle");
    }

    #[test]
    fn modell_bis_0_10_wird_uebernommen() {
        let d = tempfile::tempdir().unwrap();
        let ordner = d.path().join("modelle");
        std::fs::create_dir_all(&ordner).unwrap();
        let q = katalog("qwen3-4b-q4km");
        let datei = attrappe(&ordner, q);
        std::fs::write(mit_endung(&datei, ".sha256"), q.sha256).unwrap();
        let m = Modelle::neu(d.path()).unwrap();
        let s = m.stand();
        assert_eq!(s.aktiv.as_deref(), Some("qwen3-4b-q4km"), "ein früheres Modell bleibt nutzbar");
        assert_eq!(s.geladen.len(), 1);
        let g = &s.geladen[0];
        assert!(g.aktiv && g.frueher && g.katalog.is_none() && !g.aktualisiert);
        let guete = g.guete.as_ref().expect("früher gemessen");
        assert_eq!(guete.stufe, sentiment_kern::guete::Stufe::Vorschau, "unter dem Standard der App");
        assert!(!mit_endung(&datei, ".sha256").exists(), "die Prüfsumme steht jetzt in modelle.json");
        assert_eq!(g.eintrag.dateizeit, Some(0), "vor der ersten Analyse prüft die App die Prüfsumme");
        assert!(ordner.join(REGISTER).exists());
        assert!(!s.sorgfalt.bereit && !s.sorgfalt.aktiv && s.sorgfalt.fehlt.len() == 2);
        // Beim nächsten Start aus modelle.json, ohne .sha256.
        let m2 = Modelle::neu(d.path()).unwrap();
        assert_eq!(m2.stand().aktiv.as_deref(), Some("qwen3-4b-q4km"));
        // Mit falscher Größe gilt es nicht als geladen.
        std::fs::File::options().write(true).open(&datei).unwrap().set_len(10).unwrap();
        let s3 = Modelle::neu(d.path()).unwrap().stand();
        assert!(s3.geladen.is_empty() && s3.aktiv.is_none());
    }

    /// Trägt Modelle des Katalogs oder frühere als geladen ein (Attrappen in voller Größe).
    fn mit_modellen(kennungen: &[&str]) -> (tempfile::TempDir, Modelle) {
        let d = tempfile::tempdir().unwrap();
        let m = Modelle::neu(d.path()).unwrap();
        for k in kennungen {
            let km = katalog(k);
            attrappe(&m.ordner, km);
            m.aendern(|r| {
                r.modelle.push(Eintrag::katalog(km, &m.ordner));
                if r.aktiv.is_none() {
                    r.aktiv = Modelle::nachfolger(&r.modelle);
                }
                Ok(())
            })
            .unwrap();
        }
        (d, m)
    }

    #[test]
    fn sorgfaltsmodus_braucht_beide_modelle() {
        let (_d, m) = mit_modellen(&[sorgfalt::ERSTES]);
        let s = m.stand();
        assert!(s.aktiv.is_none() && !s.sorgfalt.bereit, "ein Teil allein ist nicht nutzbar");
        assert_eq!(s.sorgfalt.fehlt, [sorgfalt::ZWEITES]);
        assert_eq!(s.sorgfalt.bytes, katalog(sorgfalt::ZWEITES).bytes);
        assert!(m.aktivieren(sorgfalt::KENNUNG).unwrap_err().contains("fehlt"));
        assert!(m.aktivieren(sorgfalt::ERSTES).unwrap_err().contains("zusammen"));
        assert!(m.verfahren("p1", kein_melder(), None).err().unwrap().starts_with("Richte zuerst"));
        // Das zweite dazu: Der Sorgfaltsmodus ist vollständig und gemessen (vorläufig).
        let (_d, m) = mit_modellen(&[sorgfalt::ERSTES, sorgfalt::ZWEITES]);
        let s = m.stand();
        assert!(s.sorgfalt.bereit && s.sorgfalt.aktiv && s.sorgfalt.fehlt.is_empty() && s.sorgfalt.bytes == 0);
        assert_eq!(s.aktiv.as_deref(), Some(sorgfalt::KENNUNG));
        assert!(s.geladen.iter().all(|g| g.aktiv && g.katalog.is_some() && g.guete.is_none()), "beide Teile gelten als aktiv");
        let g = s.sorgfalt.guete.expect("gemessen");
        assert_eq!(g.stufe, sentiment_kern::guete::Stufe::Vorlaeufig);
        // Das Verfahren braucht den Modellprozess (fehlt im Test).
        let e = m.verfahren("p1", kein_melder(), None).err().unwrap();
        assert!(e.contains("Modellprozess") || e.contains("Prozessor"), "{e}");
    }

    #[test]
    fn immer_nur_eines_aktiv() {
        let (_d, m) = mit_modellen(&["ministral-3-3b-q4km", sorgfalt::ERSTES, sorgfalt::ZWEITES]);
        assert_eq!(m.stand().aktiv.as_deref(), Some("ministral-3-3b-q4km"), "das zuerst geladene bleibt aktiv");
        m.aktivieren(sorgfalt::KENNUNG).unwrap();
        let s = m.stand();
        assert!(s.sorgfalt.aktiv && !s.geladen.iter().find(|g| g.eintrag.kennung == "ministral-3-3b-q4km").unwrap().aktiv);
        m.aktivieren("ministral-3-3b-q4km").unwrap();
        let s = m.stand();
        assert!(!s.sorgfalt.aktiv && s.geladen.iter().filter(|g| g.aktiv).count() == 1);
        assert!(m.aktivieren("qwen3-4b-q4km").is_err(), "nicht geladen");
        // Während einer Analyse kein Wechsel.
        assert!(m.analyse_beginnen("p1"));
        assert!(!m.analyse_beginnen("p2"), "immer nur eine Analyse");
        assert_eq!(m.laufende_analyse().as_deref(), Some("p1"));
        assert!(m.aktivieren(sorgfalt::KENNUNG).unwrap_err().contains("Analyse"));
        m.analyse_beenden();
        assert!(m.laufende_analyse().is_none());
    }

    #[test]
    fn loeschen_entfernt_alles_und_waehlt_nachfolger() {
        let (_d, m) = mit_modellen(&[sorgfalt::ERSTES, sorgfalt::ZWEITES, "qwen3-4b-q4km"]);
        assert_eq!(m.stand().aktiv.as_deref(), Some(sorgfalt::KENNUNG));
        let g = m.ordner.join(katalog(sorgfalt::ERSTES).datei);
        for f in &zugehoerige(&g)[1..] {
            std::fs::write(f, b"x").unwrap();
        }
        // Einen Teil des aktiven Sorgfaltsmodus löschen: Das übrige einzelne Modell wird aktiv.
        assert_eq!(m.loeschen(sorgfalt::ERSTES).unwrap().as_deref(), Some("qwen3-4b-q4km"));
        for f in zugehoerige(&g) {
            assert!(!f.exists(), "{f:?} bleibt liegen");
        }
        assert!(!m.stand().sorgfalt.bereit);
        // Das letzte einzelne löschen: Der übrige Teil allein ist nicht nutzbar.
        assert_eq!(m.loeschen("qwen3-4b-q4km").unwrap(), None);
        assert!(m.verfahren("p1", kein_melder(), None).err().unwrap().starts_with("Richte zuerst ein Sprachmodell ein"));
        assert_eq!(m.loeschen(sorgfalt::ZWEITES).unwrap(), None);
        let s = m.stand();
        assert!(s.geladen.is_empty() && s.aktiv.is_none());
        // Übrig bleibt nur die Liste.
        let rest: Vec<String> = std::fs::read_dir(&m.ordner).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(rest, [REGISTER]);
        assert!(m.loeschen("qwen3-4b-q4km").is_err());
    }

    #[test]
    fn angehaltenen_download_verwerfen() {
        let d = tempfile::tempdir().unwrap();
        let m = Modelle::neu(d.path()).unwrap();
        let teile: Vec<PathBuf> = KATALOG.iter().map(|k| teil_pfad(&m.ordner.join(k.datei))).collect();
        std::fs::write(&teile[0], vec![0u8; 1234]).unwrap();
        std::fs::write(&teile[1], vec![0u8; 66]).unwrap();
        let s = m.stand();
        assert_eq!(s.katalog.iter().find(|a| a.modell.kennung == KATALOG[0].kennung).unwrap().teil, 1234);
        assert_eq!(s.sorgfalt.teil, 1300, "beide angehaltenen Downloads zusammen");
        m.verwerfen(KATALOG[1].kennung).unwrap();
        assert!(teile[0].exists() && !teile[1].exists());
        m.verwerfen(sorgfalt::KENNUNG).unwrap();
        assert!(!teile[0].exists());
        m.verwerfen(sorgfalt::KENNUNG).unwrap();
    }

    #[test]
    fn fruehere_modelle_werden_nicht_aktualisiert() {
        let (_d, m) = mit_modellen(&["qwen3-4b-q4km"]);
        assert!(m.aktualisieren("qwen3-4b-q4km", &mut |_, _| {}).unwrap_err().contains("nicht mehr an"));
    }

    #[test]
    fn zwischenspeicher_je_analyse() {
        let (_d, m) = mit_modellen(&[]);
        let z = m.zwischenspeicher("abc-123/../x");
        assert!(z.starts_with(&m.zwischen) && z.file_name().unwrap() == "abc-123x.jsonl", "{z:?}");
        assert!(m.unterbrochene().is_empty());
        std::fs::create_dir_all(&m.zwischen).unwrap();
        std::fs::write(m.zwischenspeicher("a"), b"{}\n").unwrap();
        std::fs::write(m.zwischenspeicher("leer"), b"").unwrap();
        assert_eq!(m.unterbrochene(), ["a"]);
        assert!(m.analyse_beginnen("a"));
        assert!(m.unterbrochene().is_empty(), "die laufende zählt nicht als unterbrochen");
        m.analyse_beenden();
        m.zwischenspeicher_loeschen("a");
        assert!(m.unterbrochene().is_empty());
        // Eine angehaltene Zusammenfassung ist keine angehaltene Analyse.
        std::fs::write(m.worum_speicher("a"), b"{}\n").unwrap();
        assert!(m.unterbrochene().is_empty());
        m.alles_loeschen("a");
        assert!(!m.worum_speicher("a").exists());
    }

    #[test]
    fn eigene_modelle_werden_nicht_aktualisiert() {
        let (_d, m) = mit_modellen(&[]);
        std::fs::write(m.ordner.join("eigen-abc.gguf"), b"x").unwrap();
        m.aendern(|r| {
            r.modelle.push(Eintrag {
                kennung: "eigen-abc".into(),
                name: "Mein Modell".into(),
                herkunft: Herkunft::Eigen,
                datei: "eigen-abc.gguf".into(),
                sha256: "c".repeat(64),
                bytes: 1,
                fassung: None,
                seit: heute(),
                dateizeit: None,
            });
            Ok(())
        })
        .unwrap();
        assert!(m.aktualisieren("eigen-abc", &mut |_, _| {}).unwrap_err().contains("Eigene"));
        let g = m.stand().geladen;
        assert!(g[0].guete.is_none() && g[0].katalog.is_none(), "nicht gemessen: Vorschau");
    }

    /// Eine kleine GGUF-Datei mit Chatvorlage (für den Ersatz-Modellprozess).
    fn gguf_datei(pfad: &Path, architektur: &str) {
        let mut d = b"GGUF".to_vec();
        d.extend(3u32.to_le_bytes());
        d.extend(0u64.to_le_bytes());
        d.extend(3u64.to_le_bytes());
        for (k, v) in [("general.architecture", architektur), ("general.name", "Testmodell"), ("tokenizer.chat_template", "{{ m }}")] {
            d.extend((k.len() as u64).to_le_bytes());
            d.extend(k.as_bytes());
            d.extend(8u32.to_le_bytes());
            d.extend((v.len() as u64).to_le_bytes());
            d.extend(v.as_bytes());
        }
        d.extend(vec![7u8; 4096]);
        std::fs::write(pfad, d).unwrap();
    }

    #[test]
    fn eigene_datei_einbinden() {
        let d = tempfile::tempdir().unwrap();
        let m = Modelle::neu(&d.path().join("daten")).unwrap();
        let quelle = d.path().join("Mein-Modell.gguf");
        gguf_datei(&quelle, "llama");
        // Kein GGUF: klare Meldung, nichts angelegt.
        let falsch = d.path().join("text.gguf");
        std::fs::write(&falsch, "Das ist ein Text und kein Modell, aber lang genug für den Kopf.").unwrap();
        assert!(m.einbinden_mit(&falsch, None, &mut |_, _| {}).unwrap_err().contains("keine GGUF-Datei"));
        // Zusatzdatei für Bilder: abgelehnt.
        let bild = d.path().join("mmproj.gguf");
        gguf_datei(&bild, "clip");
        assert!(m.einbinden_mit(&bild, None, &mut |_, _| {}).unwrap_err().contains("mmproj"));
        // Probelauf scheitert (Prozess stirbt): Kopie wird entfernt.
        let tot = ersatz(d.path(), true);
        let e = m.einbinden_mit(&quelle, Some(tot), &mut |_, _| {}).unwrap_err();
        assert!(e.contains("nicht ausführen") || e.contains("unerwartet"), "{e}");
        assert!(m.stand().geladen.is_empty());
        let ohne: Vec<String> = std::fs::read_dir(&m.ordner).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(ohne, [REGISTER], "keine Reste nach Fehlschlag");
        // Gelingt: als Kopie abgelegt, aktiv, nicht gemessen.
        let mut gemeldet = 0;
        let text = m
            .einbinden_mit(&quelle, Some(ersatz(d.path(), false)), &mut |n, _| {
                gemeldet = gemeldet.max(n);
            })
            .unwrap();
        assert!(text.contains("Testmodell") && text.contains("aktiv"), "{text}");
        let s = m.stand();
        let g = &s.geladen[0];
        assert!(g.aktiv && g.eintrag.herkunft == Herkunft::Eigen && g.guete.is_none() && g.eintrag.name == "Testmodell");
        assert_eq!(gemeldet, std::fs::metadata(&quelle).unwrap().len());
        assert!(m.ordner.join(&g.eintrag.datei).exists() && quelle.exists(), "Kopie in der App, Original bleibt");
        // Dieselbe Datei noch einmal: nur aktiviert, keine zweite Kopie.
        let noch = m.einbinden_mit(&quelle, None, &mut |_, _| {}).unwrap();
        assert!(noch.contains("schon eingebunden"), "{noch}");
        assert_eq!(m.stand().geladen.len(), 1);
        // Löschen entfernt die Kopie.
        let kennung = g.eintrag.kennung.clone();
        m.loeschen(&kennung).unwrap();
        assert!(!m.ordner.join(&g.eintrag.datei).exists() && quelle.exists());
    }

    #[test]
    fn volle_platte_verhindert_den_start_nicht() {
        let (d, m) = mit_modellen(&["qwen3-4b-q4km"]);
        let datei = m.ordner.join(REGISTER);
        let vorher = std::fs::metadata(&datei).unwrap().modified().unwrap();
        drop(m);
        // Ohne Änderung schreibt der Start nichts.
        Modelle::neu(d.path()).unwrap();
        assert_eq!(std::fs::metadata(&datei).unwrap().modified().unwrap(), vorher);
        // Lässt sich die Liste nicht schreiben (hier: ein Ordner steht im Weg), startet die App doch.
        std::fs::remove_file(&datei).unwrap();
        std::fs::create_dir_all(datei.join("voll")).unwrap();
        std::fs::create_dir_all(d.path().join("modelle").join(format!("{REGISTER}.unlesbar")).join("voll")).unwrap();
        let m = Modelle::neu(d.path()).unwrap();
        assert_eq!(m.stand().aktiv.as_deref(), Some("qwen3-4b-q4km"));
        assert!(m.aktivieren("qwen3-4b-q4km").unwrap_err().contains("nicht speichern"));
    }

    #[test]
    fn unlesbare_liste_loescht_keine_modelle() {
        let (d, m) = mit_modellen(&[sorgfalt::ERSTES, sorgfalt::ZWEITES]);
        let ordner = m.ordner.clone();
        let quelle = d.path().join("quelle.gguf");
        gguf_datei(&quelle, "llama");
        let kennung = format!("eigen-{}", &hex::encode(Sha256::digest(std::fs::read(&quelle).unwrap()))[..12]);
        let eigen = ordner.join(format!("{kennung}.gguf"));
        std::fs::copy(&quelle, &eigen).unwrap();
        drop(m);
        // Nach einem Stromausfall: Größe stimmt, Inhalt sind Nullen.
        std::fs::write(ordner.join(REGISTER), vec![0u8; 500]).unwrap();
        for start in 0..3 {
            if start == 2 {
                // Ließ sich die neue Liste nicht speichern, fehlt sie beim nächsten Start.
                std::fs::remove_file(ordner.join(REGISTER)).unwrap();
            }
            let m = Modelle::neu(d.path()).unwrap();
            let s = m.stand();
            assert!(s.sorgfalt.bereit && s.sorgfalt.aktiv, "beide Katalogmodelle sind wieder da");
            assert!(eigen.exists(), "die eigene Datei bleibt, auch wenn die App vorher endet");
        }
        assert_eq!(std::fs::read(ordner.join(format!("{REGISTER}.unlesbar"))).unwrap(), vec![0u8; 500]);
        let m = Modelle::neu(d.path()).unwrap();
        m.waisen_aufnehmen();
        let g = m.stand().geladen;
        let e = &g.iter().find(|g| g.eintrag.kennung == kennung).expect("wieder eingetragen").eintrag;
        assert_eq!((e.name.as_str(), e.herkunft), ("Testmodell", Herkunft::Eigen));
        let m = Modelle::neu(d.path()).unwrap();
        assert!(m.register.lock().unwrap().waisen.is_empty() && eigen.exists() && m.stand().geladen.len() == 3);
    }

    #[test]
    fn geaenderte_dateien_werden_neu_geprueft() {
        let (_d, m) = mit_modellen(&[]);
        let datei = m.ordner.join("eigen-abc.gguf");
        std::fs::write(&datei, b"Inhalt").unwrap();
        let e = Eintrag {
            kennung: "eigen-abc".into(),
            name: "Mein Modell".into(),
            herkunft: Herkunft::Eigen,
            datei: "eigen-abc.gguf".into(),
            sha256: hex::encode(Sha256::digest(b"Inhalt")),
            bytes: 6,
            fassung: None,
            seit: heute(),
            dateizeit: Some(0),
        };
        m.aendern(|r| {
            r.modelle.push(e.clone());
            Ok(())
        })
        .unwrap();
        let gemeldet: Arc<Mutex<Vec<String>>> = Arc::default();
        let melder: Melder = {
            let g = gemeldet.clone();
            Arc::new(move |s| g.lock().unwrap().push(s.text))
        };
        assert_eq!(m.geprueft(&e, Some(&melder)).unwrap(), datei);
        assert_eq!(*gemeldet.lock().unwrap(), ["Die Datei von Mein Modell wird geprüft …"]);
        // Danach genügt die Änderungszeit.
        let e = m.eintrag("eigen-abc").unwrap();
        assert_eq!(e.dateizeit, dateizeit(&datei));
        m.geprueft(&e, Some(&melder)).unwrap();
        assert_eq!(gemeldet.lock().unwrap().len(), 1);
        // Gleiche Größe, anderer Inhalt.
        std::fs::write(&datei, [0u8; 6]).unwrap();
        std::fs::File::options().write(true).open(&datei).unwrap().set_modified(std::time::SystemTime::now() + Duration::from_secs(5)).unwrap();
        assert!(m.geprueft(&e, Some(&melder)).unwrap_err().contains("beschädigt"));
    }

    #[test]
    fn einbinden_waehrend_einer_analyse_hinterlaesst_nichts() {
        let d = tempfile::tempdir().unwrap();
        let m = Modelle::neu(&d.path().join("daten")).unwrap();
        let quelle = d.path().join("Mein-Modell.gguf");
        gguf_datei(&quelle, "llama");
        assert!(m.analyse_beginnen("p1"));
        assert!(m.einbinden_mit(&quelle, None, &mut |_, _| {}).unwrap_err().contains("Während einer Analyse"));
        m.analyse_beenden();
        // Beginnt sie während des Kopierens, bleibt nichts liegen.
        let r = m.einbinden_mit(&quelle, None, &mut |_, _| {
            m.analyse_beginnen("p1");
        });
        assert!(r.unwrap_err().contains("Während einer Analyse"));
        assert!(!m.ordner.join(".einbinden.teil").exists());
        m.analyse_beenden();
        // Scheitert das Ablegen (hier: ein Ordner mit dem Namen des Ziels), auch nicht.
        let sha = hex::encode(Sha256::digest(std::fs::read(&quelle).unwrap()));
        std::fs::create_dir_all(m.ordner.join(format!("eigen-{}.gguf", &sha[..12])).join("x")).unwrap();
        assert!(m.einbinden_mit(&quelle, None, &mut |_, _| {}).unwrap_err().contains("ablegen"));
        assert!(!m.ordner.join(".einbinden.teil").exists());
        assert!(m.stand().geladen.is_empty());
    }
}
