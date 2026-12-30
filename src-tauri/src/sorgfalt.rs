//! Der Sorgfaltsmodus als [`Verfahren`]: zwei Modellprozesse nacheinander, nach den Regeln in
//! [`sentiment_kern::sorgfalt`].
//!
//! Je Analyse laufen bis zu vier Schritte, jeder mit einem eigenen Modellprozess (nie zwei
//! Modelle zugleich im Arbeitsspeicher):
//!
//! 1. das erste Modell, jeder Abschnitt zweimal (Anleitung und umgekehrte Reihenfolge),
//! 2. das zweite Modell, jeder Abschnitt einmal,
//! 3. das erste Modell denkt über die strittigen Abschnitte nach,
//! 4. das zweite Modell ebenso.
//!
//! Jede Antwort landet sofort im Zwischenspeicher (`<Daten>/zwischenspeicher/<Analyse>.jsonl`).
//! Wird die Analyse abgebrochen oder die App beendet, übernimmt der nächste Lauf alle schon
//! gegebenen Antworten: Die Analyse setzt fort, statt neu zu beginnen. Nach einer fertigen
//! Analyse löscht die App die Datei.
//!
//! Davor steht oft noch ein Schritt: die Zusammenfassung der Quellen ([`crate::zusammenfassung`]).
//! Danach kann eine Stufe außerhalb der Messung folgen: Beide Modelle lesen die strittigen
//! Abschnitte noch einmal mit deinen Beispielen ([`SorgfaltVerfahren::mit_beispielen`]). Ihre
//! Antworten liegen in einer eigenen Datei (`<Analyse>.beispiele`), damit ein angehaltener Lauf
//! später dort weitermacht.

use crate::sprachmodell::{fragen, nicht_beurteilbar, Rueckmeldung, JE_ANFRAGE};
use sentiment_kern::modell::{Urteil, VerfahrenInfo};
use sentiment_kern::sorgfalt::{self, Durchgang};
use sentiment_kern::sprachmodell as sm;
use sentiment_kern::verfahren::{Abbruch, Bewertung, Verfahren};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

/// Gemessene Sekunden je Antwort ohne Nachdenken (Hauptmessung, erste Stufe: 693 Antworten in
/// 71 Minuten auf vier Rechenkernen); nur für die erste Schätzung der Restzeit.
pub const SEKUNDEN_SCHNELL: f64 = 6.1;
/// Ebenso mit Nachdenken (zweite Stufe: 178 Antworten in 7 Stunden).
const SEKUNDEN_DENKEN: f64 = 141.0;
/// Anteil strittiger Abschnitte nach der ersten Stufe in der Hauptmessung (89 von 231); für die
/// Schätzung, bis die erste Stufe fertig ist.
const ANTEIL_STRITTIG: f64 = 89.0 / 231.0;
/// Ab so vielen neuen Antworten in einem Schritt gilt das eigene Tempo statt des gemessenen.
pub const TAKT_AB: usize = 8;

/// Geschätzte Sekunden für die ganze Auswertung von `n` Abschnitten im gemessenen Tempo.
pub fn dauer(n: usize) -> f64 {
    n as f64 * (3.0 * SEKUNDEN_SCHNELL + 2.0 * ANTEIL_STRITTIG * SEKUNDEN_DENKEN)
}

/// Ein Modell des Sorgfaltsmodus: Name, Datei und Prüfsumme.
#[derive(Clone, Debug)]
pub struct Teil {
    pub name: String,
    pub datei: PathBuf,
    pub sha256: String,
}

/// Wo die Analyse gerade steht (für die Oberfläche).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schritt {
    /// Ab 1; bei nur einem Schritt (`von` ist 1) zeigt die Oberfläche keine Nummer.
    pub nummer: u32,
    pub von: u32,
    pub text: String,
    /// Das Modell wird gerade geladen (noch keine Antwort in diesem Schritt).
    pub laedt: bool,
    /// Das Modell denkt über mehrere Stellen zugleich nach: Die Antworten kommen gesammelt.
    pub denkt: bool,
    /// Antworten in diesem Schritt.
    pub fertig: usize,
    pub gesamt: usize,
    /// Anteil der ganzen Analyse (geschätzt, 0 bis 1).
    pub anteil: f64,
    /// Geschätzte Restzeit der ganzen Analyse in Sekunden; `None`, solange es keine Grundlage gibt.
    pub rest_sekunden: Option<u64>,
    /// Davon in diesem Schritt. Beim Nachdenken kommen mehrere Antworten erst nach vielen Minuten
    /// zugleich; bis dahin zählt die Oberfläche die Zeit herunter, aber höchstens um so viel.
    pub schritt_sekunden: Option<u64>,
}

/// Meldet den Stand an die Oberfläche.
pub type Melder = Arc<dyn Fn(Schritt) + Send + Sync>;

pub struct SorgfaltVerfahren {
    pub programm: PathBuf,
    pub erstes: Teil,
    pub zweites: Teil,
    pub info: VerfahrenInfo,
    pub abbrechen: Arc<AtomicBool>,
    pub zwischenspeicher: PathBuf,
    pub melder: Melder,
    /// Ging dieser Auswertung ein Schritt voraus (die Zusammenfassung der Quellen)? Dann seine
    /// Dauer in Sekunden im gemessenen Tempo; die Schritte zählen danach ab 2.
    pub vorab: Option<f64>,
}

/// Eine gespeicherte Antwort.
#[derive(Serialize, Deserialize)]
pub(crate) struct Eintrag {
    /// Schlüssel aus Modelldatei, Durchgang, Fassung der Anleitung und Regeln und Text.
    pub s: String,
    /// Die Antwort des Modells.
    pub a: String,
}

/// Der Schlüssel einer Antwort: dieselbe Datei, derselbe Durchgang, dieselbe Anleitung und
/// derselbe Text ergeben dieselbe Antwort. Mit deinen Beispielen gehört die Anleitung samt
/// Beispielen dazu (`anleitung`).
fn schluessel(sha: &str, d: Durchgang, anleitung: Option<&str>, text: &str) -> String {
    let mut h = Sha256::new();
    h.update(format!("{sha}\n{}\n{}\n{}\n", d.name(), sm::ANLEITUNG_FASSUNG, sorgfalt::FASSUNG));
    if let Some(a) = anleitung {
        h.update(format!("{}\n", hex::encode(Sha256::digest(a.as_bytes()))));
    }
    h.update(text.trim_end());
    hex::encode(h.finalize())
}

/// Ein Schritt: Durchgänge mit demselben Modell, für welche Abschnitte, mit welcher Anleitung und
/// in welcher Datei gesichert.
struct Auftrag<'a> {
    nummer: u32,
    von: u32,
    d: &'a [Durchgang],
    welche: &'a [usize],
    /// Andere Anleitung als die der App (mit deinen Beispielen).
    anleitung: Option<&'a str>,
    datei: &'a Path,
}

/// Liest den Zwischenspeicher; unlesbare Zeilen (etwa nach einem Absturz mitten im Schreiben)
/// fallen weg, alle anderen gelten.
pub(crate) fn zwischenspeicher_lesen(datei: &Path) -> HashMap<String, String> {
    let Ok(f) = std::fs::File::open(datei) else {
        return HashMap::new();
    };
    // Als Bytes: Eine mitten in einem Umlaut abgerissene Zeile ist kein gültiger Text.
    BufReader::new(f).split(b'\n').map_while(Result::ok).filter_map(|z| serde_json::from_slice::<Eintrag>(&z).ok()).map(|e| (e.s, e.a)).collect()
}

/// Öffnet den Zwischenspeicher zum Anhängen. Endet er mit einer abgerissenen Zeile, wird sie
/// abgeschlossen, damit sie die nächste Antwort nicht mit verdirbt.
pub(crate) fn zwischenspeicher_oeffnen(datei: &Path) -> std::io::Result<std::fs::File> {
    if let Some(ordner) = datei.parent() {
        std::fs::create_dir_all(ordner)?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).read(true).open(datei)?;
    if f.metadata()?.len() > 0 {
        let mut letztes = [0u8];
        f.seek(SeekFrom::End(-1))?;
        f.read_exact(&mut letztes)?;
        if letztes != *b"\n" {
            f.write_all(b"\n")?;
        }
    }
    Ok(f)
}

/// Hängt eine Antwort an, in einem Zug mit dem Zeilenende.
pub(crate) fn anhaengen(datei: &mut impl Write, e: &Eintrag) -> std::io::Result<()> {
    let mut zeile = serde_json::to_vec(e).expect("JSON");
    zeile.push(b'\n');
    datei.write_all(&zeile)
}

/// Schätzt Anteil und Restzeit aus den gemessenen Zeiten, angepasst an das Tempo dieses Rechners.
struct Zeitplan {
    /// Schon geleistet, bevor die Auswertung begann (die Zusammenfassung der Quellen).
    vorab: f64,
    schnell_gesamt: usize,
    schnell_fertig: usize,
    /// Strittige Abschnitte; geschätzt, bis die erste Stufe fertig ist.
    denken_gesamt: Option<usize>,
    offen: usize,
    denken_fertig: usize,
    /// Eigenes Tempo im Verhältnis zum gemessenen (1: genauso schnell).
    faktor: Option<f64>,
}

impl Zeitplan {
    fn denken(&self) -> f64 {
        self.denken_gesamt.map_or(self.offen as f64 * ANTEIL_STRITTIG * 2.0, |s| (s * 2) as f64)
    }

    fn anteil(&self) -> f64 {
        let gesamt = self.vorab + self.schnell_gesamt as f64 * SEKUNDEN_SCHNELL + self.denken() * SEKUNDEN_DENKEN;
        if gesamt <= 0.0 {
            return 1.0;
        }
        ((self.vorab + self.schnell_fertig as f64 * SEKUNDEN_SCHNELL + self.denken_fertig as f64 * SEKUNDEN_DENKEN) / gesamt).clamp(0.0, 1.0)
    }

    fn rest(&self) -> Option<u64> {
        let f = self.faktor?;
        let rest = (self.schnell_gesamt - self.schnell_fertig) as f64 * SEKUNDEN_SCHNELL + (self.denken() - self.denken_fertig as f64).max(0.0) * SEKUNDEN_DENKEN;
        Some((rest * f).round() as u64)
    }

    /// Restzeit eines Schritts mit `offen` ausstehenden Antworten zu je `prior` Sekunden.
    fn rest_im_schritt(&self, offen: usize, prior: f64) -> Option<u64> {
        Some((offen as f64 * prior * self.faktor?).round() as u64)
    }
}

impl SorgfaltVerfahren {
    fn teil(&self, zweites: bool) -> &Teil {
        if zweites {
            &self.zweites
        } else {
            &self.erstes
        }
    }

    /// Ein Schritt: die Durchgänge des Auftrags (alle mit demselben Modell und Kontext) für seine
    /// Abschnitte. Schon gespeicherte Antworten werden übernommen, die übrigen erfragt.
    fn schritt(
        &self,
        auftrag: &Auftrag,
        abschnitte: &[&str],
        speicher: &HashMap<String, String>,
        antworten: &mut HashMap<(Durchgang, usize), Bewertung>,
        plan: &mut Zeitplan,
    ) -> Result<(), Abbruch> {
        let Auftrag { nummer, von, d, welche, anleitung, datei: speicherdatei } = *auftrag;
        let zweites = d[0].zweites_modell();
        let teil = self.teil(zweites);
        let denken = d[0].denken().is_some();
        let text = match (anleitung, d.len()) {
            (Some(_), _) => format!("Mit deinen Beispielen: {} liest die strittigen Textstellen", teil.name),
            (_, 2) => format!("{} liest jede Textstelle zweimal", teil.name),
            (_, _) if denken => format!("{} denkt über die strittigen Textstellen nach", teil.name),
            _ => format!("{} prüft jede Textstelle", teil.name),
        };
        let n = abschnitte.len();
        let mut offen: Vec<(usize, usize)> = Vec::new(); // (Platz des Durchgangs, Abschnitt)
        for (platz, &dg) in d.iter().enumerate() {
            for &i in welche {
                match speicher.get(&schluessel(&teil.sha256, dg, anleitung, abschnitte[i])) {
                    Some(a) => {
                        antworten.insert((dg, i), sm::auswerten(abschnitte[i], a));
                    }
                    None => offen.push((platz, i)),
                }
            }
        }
        let gesamt = welche.len() * d.len();
        let mut fertig = gesamt - offen.len();
        let zaehlen = |plan: &mut Zeitplan, k: usize| {
            if denken {
                plan.denken_fertig += k;
            } else {
                plan.schnell_fertig += k;
            }
        };
        zaehlen(plan, fertig);
        let prior = if denken { SEKUNDEN_DENKEN } else { SEKUNDEN_SCHNELL };
        let melden = |plan: &Zeitplan, fertig: usize, laedt: bool| {
            let schritt_sekunden = plan.rest_im_schritt(gesamt - fertig, prior);
            (self.melder)(Schritt { nummer, von, text: text.clone(), laedt, denkt: denken, fertig, gesamt, anteil: plan.anteil(), rest_sekunden: plan.rest(), schritt_sekunden });
        };
        if offen.is_empty() {
            melden(plan, fertig, false);
            return Ok(());
        }
        melden(plan, fertig, true);
        let mut anfragen = Vec::new();
        for (platz, &dg) in d.iter().enumerate() {
            let eigene: Vec<usize> = offen.iter().filter(|(p, _)| *p == platz).map(|(_, i)| *i).collect();
            for stueck in eigene.chunks(JE_ANFRAGE) {
                let eingaben = stueck.iter().map(|&i| ((platz * n + i) as u64, abschnitte[i]));
                let a = match anleitung {
                    Some(t) => dg.anfrage_mit(t.to_string(), eingaben),
                    None => dg.anfrage(eingaben),
                };
                anfragen.push(serde_json::to_string(&a).expect("Anfrage ist JSON"));
            }
        }
        let mut datei = zwischenspeicher_oeffnen(speicherdatei).map_err(|e| Abbruch::Fehler(format!("Der Zwischenspeicher lässt sich nicht öffnen ({e}).")))?;
        let mut schreibfehler: Option<std::io::Error> = None;
        let argumente = ["--plaetze".to_string(), sorgfalt::PLAETZE.to_string(), "--kontext".to_string(), d[0].kontext().to_string()];
        let vorher = plan.faktor;
        let mut beginn: Option<Instant> = None;
        let mut neu = 0usize;
        let mut zuletzt = Instant::now();
        let r = fragen(&self.programm, &teil.datei, &argumente, anfragen, offen.len(), &self.abbrechen, &mut |r| {
            let (id, ergebnis) = match r {
                Rueckmeldung::Bereit => {
                    beginn = Some(Instant::now());
                    // Nach „Fortsetzen“ fehlt ein eigenes Tempo, und bis zur ersten Antwort vergehen
                    // beim Nachdenken viele Minuten: So lange gilt das gemessene.
                    if denken && plan.faktor.is_none() {
                        plan.faktor = Some(1.0);
                    }
                    melden(plan, fertig, false);
                    return true;
                }
                Rueckmeldung::Antwort(id, a) => (id as usize, Ok(a)),
                Rueckmeldung::Fehler(id, t) => (id as usize, Err(t)),
            };
            let (platz, i) = (id / n.max(1), id % n.max(1));
            let (Some(&dg), Some(&text)) = (d.get(platz), abschnitte.get(i)) else { return true };
            let b = match ergebnis {
                Ok(a) => {
                    // Erst sichern, dann zählen: Was gemeldet ist, ist gespeichert.
                    if let Err(e) = anhaengen(&mut datei, &Eintrag { s: schluessel(&teil.sha256, dg, anleitung, text), a: a.clone() }) {
                        schreibfehler = Some(e);
                        return false;
                    }
                    sm::auswerten(text, &a)
                }
                // Fehler werden nicht gespeichert: Der nächste Lauf versucht es erneut.
                Err(t) => nicht_beurteilbar(format!("Sprachmodell: {t}")),
            };
            antworten.insert((dg, i), b);
            fertig += 1;
            neu += 1;
            zaehlen(plan, 1);
            if let Some(t) = beginn.filter(|_| neu >= TAKT_AB) {
                let eigen = t.elapsed().as_secs_f64() / neu as f64;
                plan.faktor = Some(eigen / prior);
            } else if plan.faktor.is_none() {
                plan.faktor = vorher.or(Some(1.0));
            }
            if zuletzt.elapsed().as_millis() >= 500 || fertig == gesamt {
                zuletzt = Instant::now();
                melden(plan, fertig, false);
            }
            true
        });
        match schreibfehler {
            Some(e) => Err(Abbruch::Fehler(format!(
                "Die Antworten lassen sich nicht mehr sichern ({e}), deshalb wurde die Analyse angehalten. Ist die Festplatte voll? Alles bis hierhin ist gesichert; schaffe Platz und setze dann fort."
            ))),
            None => r,
        }
    }
}

impl SorgfaltVerfahren {
    /// Die Stufe mit deinen Beispielen: Beide Modelle lesen die Abschnitte mit `anleitung`, ohne
    /// Nachdenken, je in einem eigenen Schritt. Je Abschnitt das Urteil, wenn beide einig sind
    /// ([`sorgfalt::urteil_mit_beispielen`]). Die Antworten liegen in `datei`; ein angehaltener
    /// Lauf macht dort weiter.
    pub fn mit_beispielen(&self, abschnitte: &[&str], anleitung: &str, datei: &Path) -> Result<Vec<Option<Urteil>>, Abbruch> {
        let speicher = zwischenspeicher_lesen(datei);
        let alle: Vec<usize> = (0..abschnitte.len()).collect();
        let mut antworten: HashMap<(Durchgang, usize), Bewertung> = HashMap::new();
        let mut plan = Zeitplan { vorab: 0.0, schnell_gesamt: abschnitte.len() * 2, schnell_fertig: 0, denken_gesamt: Some(0), offen: 0, denken_fertig: 0, faktor: None };
        for (nummer, d) in [(1, Durchgang::ErstesBeispiele), (2, Durchgang::ZweitesBeispiele)] {
            let auftrag = Auftrag { nummer, von: 2, d: &[d], welche: &alle, anleitung: Some(anleitung), datei };
            self.schritt(&auftrag, abschnitte, &speicher, &mut antworten, &mut plan)?;
        }
        Ok((0..abschnitte.len())
            .map(|i| match (antworten.get(&(Durchgang::ErstesBeispiele, i)), antworten.get(&(Durchgang::ZweitesBeispiele, i))) {
                (Some(a), Some(b)) => sorgfalt::urteil_mit_beispielen(a, b),
                _ => None,
            })
            .collect())
    }
}

impl Verfahren for SorgfaltVerfahren {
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
        let vorab: Vec<Option<Bewertung>> = abschnitte.iter().map(|t| sm::vorab(t)).collect();
        let offen: Vec<usize> = (0..abschnitte.len()).filter(|&i| vorab[i].is_none()).collect();
        let mut fertig = abschnitte.len() - offen.len();
        if !fortschritt(fertig) {
            return Err(Abbruch::Abgebrochen);
        }
        let speicher = zwischenspeicher_lesen(&self.zwischenspeicher);
        let mut antworten: HashMap<(Durchgang, usize), Bewertung> = HashMap::new();
        let mut plan = Zeitplan {
            vorab: self.vorab.unwrap_or(0.0),
            schnell_gesamt: offen.len() * 3,
            schnell_fertig: 0,
            denken_gesamt: None,
            offen: offen.len(),
            denken_fertig: 0,
            faktor: None,
        };
        use Durchgang::*;
        let datei = self.zwischenspeicher.as_path();
        let davor = u32::from(self.vorab.is_some());
        let auftrag = |nummer: u32, d, welche| Auftrag { nummer: nummer + davor, von: 4 + davor, d, welche, anleitung: None, datei };
        if !offen.is_empty() {
            self.schritt(&auftrag(1, &[Erstes, ErstesVertauscht], &offen), abschnitte, &speicher, &mut antworten, &mut plan)?;
            self.schritt(&auftrag(2, &[Zweites], &offen), abschnitte, &speicher, &mut antworten, &mut plan)?;
        }
        let fehlt = || nicht_beurteilbar("Keine Antwort des Sprachmodells".into());
        let stufe_eins = |a: &HashMap<(Durchgang, usize), Bewertung>, i: usize| Durchgang::STUFE_EINS.map(|d| a.get(&(d, i)).cloned().unwrap_or_else(fehlt));
        let strittig: Vec<usize> = offen.iter().copied().filter(|&i| sorgfalt::strittig(stufe_eins(&antworten, i).each_ref())).collect();
        fertig += offen.len() - strittig.len();
        plan.denken_gesamt = Some(strittig.len());
        if !fortschritt(fertig) {
            return Err(Abbruch::Abgebrochen);
        }
        if strittig.is_empty() {
            // Nichts strittig: Die Schritte 3 und 4 entfallen.
            (self.melder)(Schritt {
                nummer: 4 + davor,
                von: 4 + davor,
                text: "Keine Textstelle ist strittig".into(),
                laedt: false,
                denkt: false,
                fertig: 0,
                gesamt: 0,
                anteil: 1.0,
                rest_sekunden: Some(0),
                schritt_sekunden: Some(0),
            });
        } else {
            self.schritt(&auftrag(3, &[ErstesDenken], &strittig), abschnitte, &speicher, &mut antworten, &mut plan)?;
            self.schritt(&auftrag(4, &[ZweitesDenken], &strittig), abschnitte, &speicher, &mut antworten, &mut plan)?;
        }
        fertig += strittig.len();
        if !fortschritt(fertig) {
            return Err(Abbruch::Abgebrochen);
        }
        Ok((0..abschnitte.len())
            .map(|i| match &vorab[i] {
                Some(b) => b.clone(),
                None => {
                    let eins = stufe_eins(&antworten, i);
                    let zwei = Durchgang::STUFE_ZWEI.map(|d| antworten.get(&(d, i)).cloned());
                    let zwei = match zwei {
                        [Some(a), Some(b)] => Some([a, b]),
                        _ => None,
                    };
                    sorgfalt::entscheiden(eins.each_ref(), zwei.as_ref().map(|z| z.each_ref()))
                }
            })
            .collect())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use sentiment_kern::Klasse;
    use std::sync::Mutex;

    /// Ein Ersatz für den Modellprozess: antwortet je nach Datei. „einig“ sagt immer „positiv“;
    /// „uneinig“ sagt bei vertauschter Anleitung „negativ“, sonst „positiv“; „skeptisch“ sagt mit
    /// deinen Beispielen „neutral“. Mit Nachdenken sagen alle „neutral“. Jede Anfrage landet in
    /// einer Liste neben der Datei.
    fn ersatz(ordner: &Path) -> PathBuf {
        crate::testskript::skript(
            ordner,
            "sorgfalt",
            r#"#!/bin/sh
modell="$2"
echo '{"bereit":{"name":"Test","kontext":8192,"kerne":1}}'
while IFS= read -r zeile; do
  printf '%s\n' "$zeile" >> "$modell.anfragen"
  klasse=positiv
  case "$modell" in
    *uneinig*) case "$zeile" in *'\"nicht_beurteilbar\" (unverständlich, abgebrochen oder ohne Aussage), \"neutral\"'*) klasse=negativ;; esac;;
  esac
  case "$zeile" in *'"denken":1024'*) klasse=neutral;; esac
  case "$modell" in *skeptisch*) case "$zeile" in *'So hat die Person'*) klasse=neutral;; esac;; esac
  # Eine Wertung braucht einen Beleg aus dem Text; alle Testtexte enthalten „gut“.
  wertungen=''
  [ "$klasse" != neutral ] && wertungen="{\\\"gegenstand\\\":\\\"es\\\",\\\"richtung\\\":\\\"$klasse\\\",\\\"beleg\\\":\\\"gut\\\"}"
  for id in $(printf '%s' "$zeile" | grep -o '"id":[0-9]*' | cut -d: -f2); do
    printf '{"antwort":{"id":%s,"text":"{\\"wertungen\\":[%s],\\"unsicher\\":[],\\"klasse\\":\\"%s\\"}","token":3,"ms":1}}\n' "$id" "$wertungen" "$klasse"
  done
done
"#,
        )
    }

    fn verfahren(ordner: &Path, erstes: &str, zweites: &str) -> (SorgfaltVerfahren, Arc<Mutex<Vec<Schritt>>>) {
        let gemeldet: Arc<Mutex<Vec<Schritt>>> = Arc::default();
        let g = gemeldet.clone();
        let teil = |name: &str| {
            let datei = ordner.join(name);
            std::fs::write(&datei, b"x").unwrap();
            Teil { name: name.into(), datei, sha256: format!("{name:0<64}") }
        };
        let v = SorgfaltVerfahren {
            programm: ersatz(ordner),
            erstes: teil(erstes),
            zweites: teil(zweites),
            info: sorgfalt::verfahren_info(("A", &"a".repeat(64)), ("B", &"b".repeat(64))),
            abbrechen: Arc::default(),
            zwischenspeicher: ordner.join("zwischenspeicher").join("analyse.jsonl"),
            melder: Arc::new(move |s| g.lock().unwrap().push(s)),
            vorab: None,
        };
        (v, gemeldet)
    }

    fn anfragen(ordner: &Path, modell: &str) -> usize {
        std::fs::read_to_string(ordner.join(format!("{modell}.anfragen"))).map_or(0, |t| t.lines().count())
    }

    #[test]
    fn einige_abschnitte_entscheidet_die_erste_stufe() {
        let d = tempfile::tempdir().unwrap();
        let (v, gemeldet) = verfahren(d.path(), "einig-a", "einig-b");
        let b = v.bewerten_alle(&["Das ist gut.", "Prima und gut."], &mut |_| true).unwrap();
        assert!(b.iter().all(|x| x.klasse == Klasse::Positiv && x.hinweise.is_empty()), "{b:?}");
        // Erstes Modell: eine Anfrage je Durchgang; zweites: eine; keine zweite Stufe.
        assert_eq!((anfragen(d.path(), "einig-a"), anfragen(d.path(), "einig-b")), (2, 1));
        let s = gemeldet.lock().unwrap();
        assert!(s.iter().any(|x| x.nummer == 1 && x.laedt) && s.iter().any(|x| x.nummer == 2 && x.fertig == 2));
        assert!(!s.iter().any(|x| x.nummer == 3), "nichts strittig");
        assert_eq!(s.last().unwrap().text, "Keine Textstelle ist strittig");
        assert!((s.last().unwrap().anteil - 1.0).abs() < 1e-9);
    }

    #[test]
    fn nach_der_zusammenfassung_zaehlen_die_schritte_weiter() {
        let d = tempfile::tempdir().unwrap();
        let (mut v, gemeldet) = verfahren(d.path(), "einig-a", "einig-b");
        v.vorab = Some(100.0);
        v.bewerten_alle(&["Das ist gut."], &mut |_| true).unwrap();
        let s = gemeldet.lock().unwrap();
        assert!(s.iter().all(|x| x.von == 5 && (2..=5).contains(&x.nummer)));
        // Der Balken geht dort weiter, wo die Zusammenfassung aufgehört hat.
        assert!(s[0].anteil > 0.4 && s[0].anteil < 0.5, "{}", s[0].anteil);
    }

    #[test]
    fn strittige_abschnitte_gehen_in_die_zweite_stufe_und_setzen_fort() {
        let d = tempfile::tempdir().unwrap();
        let (v, _) = verfahren(d.path(), "uneinig-a", "einig-b");
        let b = v.bewerten_alle(&["Das ist gut."], &mut |_| true).unwrap();
        // Uneinig in der ersten Stufe, beide denken nach und sagen „neutral“: abgewogen.
        assert_eq!(b[0].klasse, Klasse::Neutral);
        assert_eq!(b[0].hinweise, vec![sorgfalt::ABGEWOGEN.to_string()]);
        assert_eq!((anfragen(d.path(), "uneinig-a"), anfragen(d.path(), "einig-b")), (3, 2));
        // Ein zweiter Lauf übernimmt alle Antworten aus dem Zwischenspeicher: keine neue Anfrage.
        let zweiter = v.bewerten_alle(&["Das ist gut."], &mut |_| true).unwrap();
        assert_eq!(zweiter, b);
        assert_eq!((anfragen(d.path(), "uneinig-a"), anfragen(d.path(), "einig-b")), (3, 2));
        // Ein neuer Abschnitt: nur er wird erfragt.
        v.bewerten_alle(&["Das ist gut.", "Neu und gut."], &mut |_| true).unwrap();
        assert_eq!(anfragen(d.path(), "einig-b"), 4);
    }

    #[test]
    fn restzeit_steht_auch_nach_dem_fortsetzen_fest() {
        let d = tempfile::tempdir().unwrap();
        let (v, gemeldet) = verfahren(d.path(), "uneinig-a", "einig-b");
        v.bewerten_alle(&["Das ist gut."], &mut |_| true).unwrap();
        // Angehalten vor dem Nachdenken: Nur die drei schnellen Antworten sind gesichert.
        let zeilen: Vec<String> = std::fs::read_to_string(&v.zwischenspeicher).unwrap().lines().take(3).map(String::from).collect();
        std::fs::write(&v.zwischenspeicher, zeilen.join("\n") + "\n").unwrap();
        gemeldet.lock().unwrap().clear();
        v.bewerten_alle(&["Das ist gut."], &mut |_| true).unwrap();
        let s = gemeldet.lock().unwrap();
        // Noch keine Antwort in diesem Lauf, aber schon eine Schätzung: zwei Antworten, eine davon hier.
        let beginn = s.iter().find(|x| x.nummer == 3 && !x.laedt && x.fertig == 0).expect("Beginn von Schritt 3");
        assert_eq!((beginn.rest_sekunden, beginn.schritt_sekunden), (Some(2 * SEKUNDEN_DENKEN as u64), Some(SEKUNDEN_DENKEN as u64)));
    }

    #[test]
    fn abbruch_behaelt_den_zwischenspeicher() {
        let d = tempfile::tempdir().unwrap();
        let (v, _) = verfahren(d.path(), "einig-a", "einig-b");
        let mut n = 0;
        // Nach den ersten Antworten abbrechen (über das Fortschrittszeichen der zweiten Stufe).
        let e = v.bewerten_alle(&["Gut.", "Sehr gut."], &mut |_| {
            n += 1;
            n < 2
        });
        assert!(matches!(e, Err(Abbruch::Abgebrochen)));
        assert_eq!(zwischenspeicher_lesen(&v.zwischenspeicher).len(), 6, "alle Antworten der ersten Stufe sind gesichert");
    }

    #[test]
    fn mit_beispielen_nur_bei_einigkeit_und_in_eigener_datei() {
        let d = tempfile::tempdir().unwrap();
        let beispiele: Vec<sorgfalt::Beispiel> = (0..5).map(|i| sorgfalt::Beispiel { text: format!("Beispiel {i}"), klasse: Klasse::Neutral }).collect();
        let anleitung = sorgfalt::anleitung_mit_beispielen(&beispiele);
        let datei = d.path().join("zwischenspeicher").join("analyse.beispiele");
        let (v, gemeldet) = verfahren(d.path(), "einig-a", "skeptisch-b");
        assert_eq!(v.mit_beispielen(&["Das ist gut."], &anleitung, &datei).unwrap(), vec![None], "uneinig: bleibt strittig");
        let s = gemeldet.lock().unwrap().clone();
        assert!(s.iter().any(|x| x.nummer == 2 && x.von == 2 && x.text == "Mit deinen Beispielen: skeptisch-b liest die strittigen Textstellen"));
        assert!(std::fs::read_to_string(d.path().join("einig-a.anfragen")).unwrap().contains("So hat die Person"));
        let (v, _) = verfahren(d.path(), "einig-a", "einig-b");
        let u = v.mit_beispielen(&["Das ist gut.", "Prima und gut."], &anleitung, &datei).unwrap();
        assert!(u.iter().all(|x| x.as_ref().is_some_and(|x| x.klasse == Klasse::Positiv && x.hinweise == vec![sorgfalt::MIT_BEISPIELEN_HINWEIS.to_string()])), "{u:?}");
        assert_eq!(anfragen(d.path(), "einig-a"), 2, "die erste Antwort kam aus der Datei");
        assert!(!v.zwischenspeicher.exists(), "der Zwischenspeicher der Analyse bleibt unberührt");
        // Andere Beispiele: neue Antworten.
        v.mit_beispielen(&["Das ist gut."], &sorgfalt::anleitung_mit_beispielen(&beispiele[1..]), &datei).unwrap();
        assert_eq!(anfragen(d.path(), "einig-a"), 3);
    }

    #[test]
    fn abgerissene_zeilen_kosten_nur_sich_selbst() {
        let d = tempfile::tempdir().unwrap();
        let datei = d.path().join("zwischenspeicher").join("analyse.jsonl");
        let eintrag = |n: u32| Eintrag { s: format!("s{n}"), a: format!("schön {n}") };
        anhaengen(&mut zwischenspeicher_oeffnen(&datei).unwrap(), &eintrag(1)).unwrap();
        // Mitten im Umlaut abgerissen: ungültiges UTF-8, kein Zeilenende.
        std::fs::OpenOptions::new().append(true).open(&datei).unwrap().write_all(b"{\"s\":\"s2\",\"a\":\"sch\xc3").unwrap();
        let mut f = zwischenspeicher_oeffnen(&datei).unwrap();
        anhaengen(&mut f, &eintrag(3)).unwrap();
        anhaengen(&mut f, &eintrag(4)).unwrap();
        let gelesen = zwischenspeicher_lesen(&datei);
        assert_eq!(gelesen.len(), 3);
        assert_eq!(gelesen["s4"], "schön 4");
        // Ohne Not entsteht keine Leerzeile.
        assert_eq!(std::fs::read(&datei).unwrap().iter().filter(|b| **b == b'\n').count(), 4);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn schreibfehler_haelt_die_analyse_an() {
        let d = tempfile::tempdir().unwrap();
        let (mut v, _) = verfahren(d.path(), "einig-a", "einig-b");
        // Diese Datei des Systems lässt sich öffnen und lesen, nimmt unsere Zeilen aber nicht an.
        // (`/dev/full` taugt hier nicht: Es liefert beim Lesen endlos Nullen.)
        v.zwischenspeicher = PathBuf::from("/proc/self/coredump_filter");
        match v.bewerten_alle(&["Das ist gut."], &mut |_| true) {
            Err(Abbruch::Fehler(t)) => assert!(t.contains("nicht mehr sichern"), "{t}"),
            anders => panic!("{anders:?}"),
        }
    }

    #[test]
    fn zeitplan_schaetzt_nach_eigenem_tempo() {
        let mut p = Zeitplan { vorab: 0.0, schnell_gesamt: 30, schnell_fertig: 0, denken_gesamt: None, offen: 10, denken_fertig: 0, faktor: None };
        assert_eq!(p.rest(), None);
        assert_eq!(p.anteil(), 0.0);
        p.faktor = Some(2.0);
        p.schnell_fertig = 30;
        p.denken_gesamt = Some(4);
        assert_eq!(p.rest(), Some((8.0 * SEKUNDEN_DENKEN * 2.0) as u64));
        // Das erste von zwei Modellen denkt über vier Stellen nach: die Hälfte der Restzeit.
        assert_eq!(p.rest_im_schritt(4, SEKUNDEN_DENKEN), Some((4.0 * SEKUNDEN_DENKEN * 2.0) as u64));
        p.denken_fertig = 8;
        assert_eq!((p.rest(), p.anteil()), (Some(0), 1.0));
    }
}
