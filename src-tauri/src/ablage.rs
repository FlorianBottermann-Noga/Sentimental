//! Ablage der Projekte auf dem eigenen Rechner.
//!
//! Jedes Projekt liegt in einem eigenen Ordner `<Daten der App>/projekte/<kennung>/` mit der Datei
//! `projekt.json` (lesbar, tragbar, leicht zu sichern) und den Originaldateien der Quellen in
//! `originale/` (aus dem Netz geholte Tabellen und Webseiten warten in `eingang/`, bis ihre
//! Spalten gewählt sind oder der Lesemodus sie übernimmt). Geschrieben wird erst in eine Hilfsdatei und dann umbenannt: Ein Absturz
//! hinterlässt nie ein halbes Projekt. Änderungen laufen nacheinander (siehe [`Ablage::aendern`]).

use sentiment_einlesen::Original;
use sentiment_kern::modell::{Projekt, PROJEKTFORMAT};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const DATEI: &str = "projekt.json";
const ORIGINALE: &str = "originale";
/// Aus dem Netz geholte Tabellen, bis ihre Spalten gewählt sind.
const EINGANG: &str = "eingang";
/// Die Projekte der Seitenleiste (Ordner für Analysen), neben den Analysen.
const ORDNERDATEI: &str = "ordner.json";

/// Ein Projekt der Seitenleiste: ein Ordner, in dem Analysen liegen. In der Oberfläche heißt er
/// „Projekt“, eine einzelne Analyse ist dort ein [`Projekt`] aus dem Kern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ordner {
    pub id: String,
    pub name: String,
    pub angelegt: chrono::DateTime<chrono::Utc>,
    /// Kennungen der Analysen darin; jede Analyse liegt in höchstens einem Ordner.
    pub analysen: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Ordnerdatei {
    format: u32,
    ordner: Vec<Ordner>,
}

/// Alles für die Seitenleiste: Ordner mit ihren Analysen und alle Analysen (neueste zuerst).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seitenleiste {
    pub ordner: Vec<Ordner>,
    pub analysen: Vec<ProjektKurz>,
}

fn ordnername_pruefen(name: &str) -> Ergebnis<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Gib dem Projekt einen Namen.".into());
    }
    if name.chars().count() > 120 {
        return Err("Der Name ist zu lang (höchstens 120 Zeichen).".into());
    }
    Ok(name)
}

/// Ein Projekt in der Liste (ohne Texte und Analyse).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjektKurz {
    pub id: String,
    pub name: String,
    pub geaendert: chrono::DateTime<chrono::Utc>,
    pub quellen: usize,
    pub analysiert: bool,
}

/// Was die Liste aus `projekt.json` braucht. Texte und Analyse werden überlesen, nicht aufgebaut.
#[derive(Deserialize)]
struct Projektkopf {
    format: u32,
    id: String,
    name: String,
    geaendert: chrono::DateTime<chrono::Utc>,
    quellen: Vec<IgnoredAny>,
    analyse: Option<IgnoredAny>,
}

#[derive(Clone, Debug)]
pub struct Ablage {
    wurzel: PathBuf,
    /// Sperre für Laden, Ändern und Speichern, damit sich gleichzeitige Änderungen nicht überschreiben.
    sperre: Arc<Mutex<()>>,
}

/// Ein Fehler der Ablage, als Text für die Oberfläche.
pub type Ergebnis<T> = Result<T, String>;

/// Schreibt eine Datei so, dass nach einem Absturz oder Stromausfall entweder die alte oder die
/// neue Fassung da ist, nie eine halbe: erst in eine Hilfsdatei, auf die Platte bringen, umbenennen.
pub fn sicher_schreiben(ziel: &Path, daten: &[u8]) -> std::io::Result<()> {
    sicher_ablegen(ziel, |hilf| fs::write(hilf, daten))
}

fn sicher_ablegen(ziel: &Path, schreiben: impl FnOnce(&Path) -> std::io::Result<()>) -> std::io::Result<()> {
    let name = ziel.file_name().and_then(|n| n.to_str()).unwrap_or("datei");
    let hilf = ziel.with_file_name(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    // Unter Windows braucht das Leeren der Puffer Schreibrechte auf die Datei.
    let ergebnis = schreiben(&hilf).and_then(|_| fs::OpenOptions::new().write(true).open(&hilf)?.sync_all()).and_then(|_| fs::rename(&hilf, ziel));
    if ergebnis.is_err() {
        let _ = fs::remove_file(&hilf);
    }
    ergebnis
}

/// Ein kopiertes Original, das noch keinen Namen hat. Wird es nicht übernommen, verschwindet es.
pub struct Vorbereitet(PathBuf);

impl Drop for Vorbereitet {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Geholte Dateien, die so lange im Eingang liegen, wurden nie übernommen.
const EINGANG_HOECHSTENS: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

impl Ablage {
    pub fn neu(wurzel: PathBuf) -> Ergebnis<Ablage> {
        fs::create_dir_all(&wurzel).map_err(|e| format!("Der Ordner für Analysen lässt sich nicht anlegen ({e})."))?;
        Ok(Ablage { wurzel, sperre: Arc::new(Mutex::new(())) })
    }

    /// Der Ordner eines Projekts. Nur gültige Kennungen (UUID) führen zu einem Pfad.
    fn ordner(&self, id: &str) -> Ergebnis<PathBuf> {
        let gueltig = uuid::Uuid::parse_str(id).map(|u| u.to_string() == id).unwrap_or(false);
        if !gueltig {
            return Err("Diese Analyse gibt es nicht.".into());
        }
        Ok(self.wurzel.join(id))
    }

    pub fn speichern(&self, p: &Projekt) -> Ergebnis<()> {
        let ordner = self.ordner(&p.id)?;
        fs::create_dir_all(&ordner).map_err(|e| format!("Der Ordner der Analyse lässt sich nicht anlegen ({e})."))?;
        let json = serde_json::to_vec_pretty(p).map_err(|e| format!("Die Analyse lässt sich nicht speichern ({e})."))?;
        sicher_schreiben(&ordner.join(DATEI), &json).map_err(|e| format!("Die Analyse lässt sich nicht speichern ({e})."))
    }

    /// Beim Start: Reste abgebrochener Speichervorgänge und nie übernommene geholte Dateien
    /// entfernen. Fehler werden übergangen; es geht nur um Platz.
    pub fn aufraeumen(&self) {
        let Ok(projekte) = fs::read_dir(&self.wurzel) else { return };
        for projekt in projekte.flatten() {
            let ordner = projekt.path();
            for unter in [ordner.clone(), ordner.join(ORIGINALE)] {
                for e in fs::read_dir(unter).into_iter().flatten().flatten() {
                    let n = e.file_name();
                    let n = n.to_string_lossy();
                    if n.starts_with('.') && n.ends_with(".tmp") {
                        let _ = fs::remove_file(e.path());
                    }
                }
            }
            for e in fs::read_dir(ordner.join(EINGANG)).into_iter().flatten().flatten() {
                let alt = e.metadata().and_then(|m| m.modified()).ok().and_then(|z| z.elapsed().ok()).is_some_and(|d| d > EINGANG_HOECHSTENS);
                if alt {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    }

    /// Lädt ein Projekt, ändert es mit `f` und speichert es, ohne dass eine andere Änderung
    /// dazwischenkommt. Liefert das gespeicherte Projekt und das Ergebnis von `f`.
    pub fn aendern<T>(&self, id: &str, f: impl FnOnce(&mut Projekt) -> Ergebnis<T>) -> Ergebnis<(Projekt, T)> {
        let _gesperrt = self.sperre.lock().unwrap_or_else(|v| v.into_inner());
        let mut p = self.laden(id)?;
        let t = f(&mut p)?;
        self.speichern(&p)?;
        Ok((p, t))
    }

    /// Lädt ein Projekt, sobald keine Änderung daran mehr läuft.
    pub fn laden_abgestimmt(&self, id: &str) -> Ergebnis<Projekt> {
        let _gesperrt = self.sperre.lock().unwrap_or_else(|v| v.into_inner());
        self.laden(id)
    }

    /// Ein Unterordner einer vorhandenen Analyse. Ist sie inzwischen gelöscht, entsteht nichts:
    /// Sonst bliebe ein Ordner zurück, den die App nie wieder zeigt.
    fn unterordner(&self, id: &str, name: &str) -> Ergebnis<PathBuf> {
        let ordner = self.ordner(id)?;
        if !ordner.join(DATEI).is_file() {
            return Err("die Analyse gibt es nicht mehr".into());
        }
        let unter = ordner.join(name);
        match fs::create_dir(&unter) {
            Err(e) if !unter.is_dir() => Err(e.to_string()),
            _ => Ok(unter),
        }
    }

    /// Bewahrt die Originaldatei einer Quelle auf; liefert ihren Dateinamen im Projektordner.
    pub fn original_speichern(&self, id: &str, quelle_id: &str, endung: &str, original: &Original) -> Ergebnis<String> {
        let v = self.original_vorbereiten(id, original)?;
        self.original_uebernehmen(id, quelle_id, endung, v)
    }

    /// Erster Schritt von [`Ablage::original_speichern`]: kopiert das Original in den Projektordner
    /// und bringt es auf die Platte. Das dauert bei Aufnahmen lange und läuft deshalb, ohne das
    /// Projekt zu sperren.
    pub fn original_vorbereiten(&self, id: &str, original: &Original) -> Ergebnis<Vorbereitet> {
        let ordner = self.unterordner(id, ORIGINALE).map_err(|e| format!("Der Ordner für Originaldateien lässt sich nicht anlegen ({e})."))?;
        let v = Vorbereitet(ordner.join(format!(".{}.tmp", uuid::Uuid::new_v4().simple())));
        // Große Dateien (Audio, Video) werden kopiert, nicht erst in den Speicher geladen.
        match original {
            Original::Daten(daten) => fs::write(&v.0, daten),
            Original::Datei(pfad) => fs::copy(pfad, &v.0).map(|_| ()),
        }
        .and_then(|_| fs::OpenOptions::new().write(true).open(&v.0)?.sync_all())
        .map_err(|e| format!("Die Originaldatei lässt sich nicht aufbewahren ({e})."))?;
        Ok(v)
    }

    /// Zweiter Schritt: gibt dem vorbereiteten Original den Namen der Quelle (schnell).
    pub fn original_uebernehmen(&self, id: &str, quelle_id: &str, endung: &str, v: Vorbereitet) -> Ergebnis<String> {
        let gueltig = uuid::Uuid::parse_str(quelle_id).is_ok_and(|u| u.to_string() == quelle_id) && !endung.is_empty() && endung.chars().all(|c| c.is_ascii_alphanumeric());
        if !gueltig {
            return Err("Ungültige Quelle.".into());
        }
        let name = format!("{quelle_id}.{endung}");
        fs::rename(&v.0, self.ordner(id)?.join(ORIGINALE).join(&name)).map_err(|e| format!("Die Originaldatei lässt sich nicht aufbewahren ({e})."))?;
        Ok(name)
    }

    /// Legt eine aus dem Netz geholte Tabelle oder Webseite im Eingang des Projekts ab; liefert ihren Pfad.
    pub fn eingang_speichern(&self, id: &str, endung: &str, daten: &[u8]) -> Ergebnis<PathBuf> {
        if endung.is_empty() || !endung.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Ungültige Endung.".into());
        }
        let ordner = self.unterordner(id, EINGANG).map_err(|e| format!("Der Ordner für geholte Dateien lässt sich nicht anlegen ({e})."))?;
        let pfad = ordner.join(format!("{}.{endung}", uuid::Uuid::new_v4()));
        fs::write(&pfad, daten).map_err(|e| format!("Die geholte Datei lässt sich nicht zwischenspeichern ({e})."))?;
        Ok(pfad)
    }

    /// Ist `pfad` eine Datei im Eingang des Projekts?
    pub fn im_eingang(&self, id: &str, pfad: &std::path::Path) -> Ergebnis<bool> {
        let ordner = self.ordner(id)?.join(EINGANG);
        let (Ok(o), Ok(p)) = (ordner.canonicalize(), pfad.canonicalize()) else { return Ok(false) };
        Ok(p.parent() == Some(o.as_path()) && p.is_file())
    }

    /// Entfernt eine Datei aus dem Eingang (nur dort).
    pub fn eingang_loeschen(&self, id: &str, pfad: &std::path::Path) -> Ergebnis<()> {
        if self.im_eingang(id, pfad)? {
            fs::remove_file(pfad).map_err(|e| format!("Die geholte Datei lässt sich nicht löschen ({e})."))?;
        }
        Ok(())
    }

    /// Entfernt die Originaldatei einer Quelle, falls es eine gibt.
    pub fn original_loeschen(&self, id: &str, quelle_id: &str) -> Ergebnis<()> {
        let ordner = self.ordner(id)?.join(ORIGINALE);
        let Ok(eintraege) = fs::read_dir(&ordner) else { return Ok(()) };
        for e in eintraege.flatten() {
            let pfad = e.path();
            if pfad.file_stem().and_then(|s| s.to_str()) == Some(quelle_id) {
                fs::remove_file(&pfad).map_err(|e| format!("Die Originaldatei lässt sich nicht löschen ({e})."))?;
            }
        }
        Ok(())
    }

    pub fn laden(&self, id: &str) -> Ergebnis<Projekt> {
        let pfad = self.ordner(id)?.join(DATEI);
        let daten = fs::read(&pfad).map_err(|_| "Diese Analyse gibt es nicht.".to_string())?;
        let mut p: Projekt = serde_json::from_slice(&daten).map_err(|e| format!("Die Datei der Analyse ist beschädigt ({e})."))?;
        if p.format > PROJEKTFORMAT {
            return Err("Diese Analyse stammt aus einer neueren Fassung der App. Bitte aktualisiere die App.".into());
        }
        if let Some(a) = p.analyse.as_mut() {
            sentiment_kern::referenz::auffrischen(&mut a.verfahren);
        }
        Ok(p)
    }

    /// Alle lesbaren Analysen (für das Training und deine Beispiele).
    pub fn alle(&self) -> Ergebnis<Vec<Projekt>> {
        let mut aus = Vec::new();
        for e in fs::read_dir(&self.wurzel).map_err(|e| format!("Der Ordner für Analysen lässt sich nicht lesen ({e})."))?.flatten() {
            if let Some(p) = e.file_name().to_str().and_then(|id| self.laden(id).ok()) {
                aus.push(p);
            }
        }
        aus.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(aus)
    }

    pub fn liste(&self) -> Ergebnis<Vec<ProjektKurz>> {
        let mut aus = Vec::new();
        for e in fs::read_dir(&self.wurzel).map_err(|e| format!("Der Ordner für Analysen lässt sich nicht lesen ({e})."))?.flatten() {
            let Some(ordner) = e.file_name().to_str().and_then(|id| self.ordner(id).ok()) else { continue };
            let Ok(daten) = fs::read(ordner.join(DATEI)) else { continue };
            if let Some(p) = serde_json::from_slice::<Projektkopf>(&daten).ok().filter(|p| p.format <= PROJEKTFORMAT) {
                aus.push(ProjektKurz { id: p.id, name: p.name, geaendert: p.geaendert, quellen: p.quellen.len(), analysiert: p.analyse.is_some() });
            }
        }
        aus.sort_by_key(|p| std::cmp::Reverse(p.geaendert));
        Ok(aus)
    }

    pub fn loeschen(&self, id: &str) -> Ergebnis<()> {
        let ordner = self.ordner(id)?;
        {
            // Unter der Sperre: Eine gleichzeitige Änderung speicherte die Analyse sonst danach
            // wieder, ohne ihre Originale.
            let _gesperrt = self.sperre.lock().unwrap_or_else(|v| v.into_inner());
            if !ordner.join(DATEI).is_file() {
                return Err("Diese Analyse gibt es nicht.".into());
            }
            fs::remove_dir_all(&ordner).map_err(|e| format!("Die Analyse lässt sich nicht löschen ({e})."))?;
        }
        // Aus ihrem Projekt nehmen; fehlt das, räumt `seitenleiste` beim nächsten Lesen auf.
        let _ = self.ordner_aendern(|d| {
            for o in &mut d.ordner {
                o.analysen.retain(|a| a != id);
            }
            Ok(())
        });
        Ok(())
    }

    fn ordnerdatei_lesen(&self) -> Ergebnis<Ordnerdatei> {
        match fs::read(self.wurzel.join(ORDNERDATEI)) {
            Ok(daten) => serde_json::from_slice(&daten).map_err(|e| format!("Die Liste der Projekte ist beschädigt ({e}).")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Ordnerdatei { format: 1, ordner: Vec::new() }),
            Err(e) => Err(format!("Die Liste der Projekte lässt sich nicht lesen ({e}).")),
        }
    }

    /// Ändert die Liste der Projekte unter derselben Sperre wie die Analysen.
    fn ordner_aendern(&self, f: impl FnOnce(&mut Ordnerdatei) -> Ergebnis<()>) -> Ergebnis<()> {
        let _gesperrt = self.sperre.lock().unwrap_or_else(|v| v.into_inner());
        let mut d = self.ordnerdatei_lesen()?;
        f(&mut d)?;
        d.format = 1;
        let json = serde_json::to_vec_pretty(&d).map_err(|e| format!("Die Liste der Projekte lässt sich nicht speichern ({e})."))?;
        sicher_schreiben(&self.wurzel.join(ORDNERDATEI), &json).map_err(|e| format!("Die Liste der Projekte lässt sich nicht speichern ({e})."))
    }

    /// Projekte (alphabetisch) und Analysen (neueste zuerst). Kennungen gelöschter Analysen
    /// fallen weg, ebenso doppelte Einträge.
    pub fn seitenleiste(&self) -> Ergebnis<Seitenleiste> {
        let analysen = self.liste()?;
        let mut ordner = self.ordnerdatei_lesen()?.ordner;
        let mut gesehen = std::collections::HashSet::new();
        for o in &mut ordner {
            o.analysen.retain(|a| analysen.iter().any(|p| &p.id == a) && gesehen.insert(a.clone()));
        }
        ordner.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.angelegt.cmp(&b.angelegt)));
        Ok(Seitenleiste { ordner, analysen })
    }

    pub fn ordner_anlegen(&self, name: &str) -> Ergebnis<Ordner> {
        let neu = Ordner { id: uuid::Uuid::new_v4().to_string(), name: ordnername_pruefen(name)?, angelegt: chrono::Utc::now(), analysen: Vec::new() };
        let kopie = neu.clone();
        self.ordner_aendern(|d| {
            d.ordner.push(kopie);
            Ok(())
        })?;
        Ok(neu)
    }

    pub fn ordner_umbenennen(&self, id: &str, name: &str) -> Ergebnis<()> {
        let name = ordnername_pruefen(name)?;
        self.ordner_aendern(|d| {
            let o = d.ordner.iter_mut().find(|o| o.id == id).ok_or("Dieses Projekt gibt es nicht.")?;
            o.name = name;
            Ok(())
        })
    }

    /// Löscht nur das Projekt; die Analysen darin bleiben und stehen danach ohne Projekt da.
    pub fn ordner_loeschen(&self, id: &str) -> Ergebnis<()> {
        self.ordner_aendern(|d| {
            let vorher = d.ordner.len();
            d.ordner.retain(|o| o.id != id);
            if d.ordner.len() == vorher {
                return Err("Dieses Projekt gibt es nicht.".into());
            }
            Ok(())
        })
    }

    /// Legt eine Analyse in ein Projekt (`ziel`) oder nimmt sie aus allen heraus (`None`).
    pub fn verschieben(&self, analyse: &str, ziel: Option<&str>) -> Ergebnis<()> {
        if !self.ordner(analyse)?.join(DATEI).is_file() {
            return Err("Diese Analyse gibt es nicht.".into());
        }
        self.ordner_aendern(|d| {
            if let Some(z) = ziel {
                if !d.ordner.iter().any(|o| o.id == z) {
                    return Err("Dieses Projekt gibt es nicht.".into());
                }
            }
            for o in &mut d.ordner {
                o.analysen.retain(|a| a != analyse);
                if Some(o.id.as_str()) == ziel {
                    o.analysen.insert(0, analyse.to_string());
                }
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentiment_kern::QuellenArt;

    #[test]
    fn aufraeumen_entfernt_nur_reste() {
        let d = tempfile::tempdir().unwrap();
        let a = Ablage::neu(d.path().join("projekte")).unwrap();
        let p = Projekt::neu("Reste").unwrap();
        a.speichern(&p).unwrap();
        let ordner = d.path().join("projekte").join(&p.id);
        std::fs::write(ordner.join(".projekt.json.abc.tmp"), b"halb").unwrap();
        let frisch = a.eingang_speichern(&p.id, "html", b"<p>neu</p>").unwrap();
        let alt = a.eingang_speichern(&p.id, "csv", b"a\nb").unwrap();
        let vorgestern = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 60 * 60);
        std::fs::File::options().write(true).open(&alt).unwrap().set_modified(vorgestern).unwrap();
        a.aufraeumen();
        assert!(!ordner.join(".projekt.json.abc.tmp").exists());
        assert!(frisch.exists() && !alt.exists());
        assert_eq!(a.laden(&p.id).unwrap(), p);
    }

    #[test]
    fn speichern_laden_liste_loeschen() {
        let d = tempfile::tempdir().unwrap();
        let a = Ablage::neu(d.path().join("projekte")).unwrap();
        let mut p = Projekt::neu("Erstes").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "t", "Gut.", None).unwrap();
        a.speichern(&p).unwrap();
        assert_eq!(a.laden(&p.id).unwrap(), p);
        let l = a.liste().unwrap();
        assert_eq!((l.len(), l[0].quellen, l[0].analysiert), (1, 1, false));
        // Keine Hilfsdatei bleibt liegen.
        assert_eq!(fs::read_dir(d.path().join("projekte").join(&p.id)).unwrap().count(), 1);
        a.loeschen(&p.id).unwrap();
        assert!(a.laden(&p.id).is_err());
        assert!(a.liste().unwrap().is_empty());
    }

    #[test]
    fn projekte_der_seitenleiste() {
        let d = tempfile::tempdir().unwrap();
        let a = Ablage::neu(d.path().join("projekte")).unwrap();
        let eins = Projekt::neu("Eins").unwrap();
        let zwei = Projekt::neu("Zwei").unwrap();
        a.speichern(&eins).unwrap();
        a.speichern(&zwei).unwrap();
        assert!(a.seitenleiste().unwrap().ordner.is_empty());
        assert!(a.ordner_anlegen("   ").is_err());
        let b = a.ordner_anlegen("  Bibliothek  ").unwrap();
        let f = a.ordner_anlegen("Fußball").unwrap();
        assert_eq!(b.name, "Bibliothek");
        a.verschieben(&eins.id, Some(&b.id)).unwrap();
        a.verschieben(&zwei.id, Some(&b.id)).unwrap();
        // Verschieben nimmt die Analyse aus dem alten Projekt.
        a.verschieben(&eins.id, Some(&f.id)).unwrap();
        let s = a.seitenleiste().unwrap();
        assert_eq!(
            s.ordner.iter().map(|o| (o.name.as_str(), o.analysen.clone())).collect::<Vec<_>>(),
            vec![("Bibliothek", vec![zwei.id.clone()]), ("Fußball", vec![eins.id.clone()])]
        );
        assert_eq!(s.analysen.len(), 2);
        assert!(a.verschieben(&eins.id, Some("gibt-es-nicht")).is_err());
        a.verschieben(&eins.id, None).unwrap();
        assert!(a.seitenleiste().unwrap().ordner[1].analysen.is_empty());
        a.ordner_umbenennen(&f.id, "Aaa").unwrap();
        assert_eq!(a.seitenleiste().unwrap().ordner[0].name, "Aaa");
        // Gelöschte Analysen verschwinden aus ihrem Projekt, gelöschte Projekte lassen die Analysen da.
        a.loeschen(&zwei.id).unwrap();
        assert!(a.seitenleiste().unwrap().ordner.iter().all(|o| o.analysen.is_empty()));
        a.verschieben(&eins.id, Some(&b.id)).unwrap();
        a.ordner_loeschen(&b.id).unwrap();
        assert!(a.ordner_loeschen(&b.id).is_err());
        let s = a.seitenleiste().unwrap();
        assert_eq!((s.ordner.len(), s.analysen.len()), (1, 1));
        // Die Liste der Projekte stört die Liste der Analysen nicht.
        assert!(d.path().join("projekte").join(ORDNERDATEI).is_file());
    }

    #[test]
    fn geloeschte_analysen_entstehen_nicht_wieder() {
        let d = tempfile::tempdir().unwrap();
        let a = Ablage::neu(d.path().join("projekte")).unwrap();
        let p = Projekt::neu("Kurz").unwrap();
        a.speichern(&p).unwrap();
        // Löschen wartet, bis eine laufende Änderung gespeichert ist.
        let (b, id) = (a.clone(), p.id.clone());
        let (los, warten) = std::sync::mpsc::channel();
        let loescht = std::thread::spawn(move || {
            warten.recv().unwrap();
            b.loeschen(&id)
        });
        a.aendern(&p.id, |_| {
            los.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(200));
            Ok(())
        })
        .unwrap();
        loescht.join().unwrap().unwrap();
        // Ein Einlesen, das danach fertig wird, legt den Ordner nicht wieder an.
        assert!(a.original_vorbereiten(&p.id, &Original::Daten(b"x".to_vec())).is_err());
        assert!(a.eingang_speichern(&p.id, "html", b"x").is_err());
        assert!(!d.path().join("projekte").join(&p.id).exists());
    }

    #[test]
    fn nur_gueltige_kennungen() {
        let d = tempfile::tempdir().unwrap();
        let a = Ablage::neu(d.path().to_path_buf()).unwrap();
        for boese in ["../x", "..", "", "abc", "/etc/passwd", "00000000-0000-0000-0000-000000000000/../x"] {
            assert!(a.laden(boese).is_err(), "{boese}");
            assert!(a.loeschen(boese).is_err(), "{boese}");
        }
    }

    #[test]
    fn aendern_und_originale() {
        let d = tempfile::tempdir().unwrap();
        let a = Ablage::neu(d.path().join("projekte")).unwrap();
        let p = Projekt::neu("Mit Original").unwrap();
        a.speichern(&p).unwrap();
        let (p, qid) = a
            .aendern(&p.id, |p| {
                let q = p.quelle_hinzufuegen(QuellenArt::Datei, "Bericht", "Gut.", Some("bericht.pdf".into())).map_err(|e| e.0)?;
                Ok(q.id.clone())
            })
            .unwrap();
        assert_eq!(a.laden(&p.id).unwrap().quellen.len(), 1);
        let name = a.original_speichern(&p.id, &qid, "pdf", &Original::Daten(b"%PDF-1.4".to_vec())).unwrap();
        let pfad = d.path().join("projekte").join(&p.id).join("originale").join(&name);
        assert_eq!(fs::read(&pfad).unwrap(), b"%PDF-1.4");
        assert!(a.original_speichern(&p.id, "../x", "pdf", &Original::Daten(Vec::new())).is_err());
        assert!(a.original_speichern(&p.id, &qid, "p/f", &Original::Daten(Vec::new())).is_err());
        a.original_loeschen(&p.id, &qid).unwrap();
        assert!(!pfad.exists());
        // Ein Fehler in der Änderung speichert nichts.
        assert!(a
            .aendern(&p.id, |p| -> Ergebnis<()> {
                p.quellen.clear();
                Err("nein".into())
            })
            .is_err());
        assert_eq!(a.laden(&p.id).unwrap().quellen.len(), 1);
    }
}
