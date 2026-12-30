//! Die Zusammenfassung der Quellen als Lauf der App: Sie stellt die Fragen aus
//! [`sentiment_kern::zusammenfassung`] an die Modellprozesse, sichert jede Antwort sofort und
//! meldet, wie weit sie ist.
//!
//! Im Sorgfaltsmodus schreibt das erste Modell, und das zweite prüft. Ein Modellprozess bleibt
//! offen, solange dasselbe Modell gefragt ist: Es wird also höchstens dreimal eines geladen
//! (lesen und schreiben, prüfen und berichtigen, nachprüfen), nie zwei zugleich.

use crate::sorgfalt::{anhaengen, zwischenspeicher_lesen, zwischenspeicher_oeffnen, Eintrag, Melder, Schritt, Teil};
use crate::sprachmodell::{Gespraech, Rueckmeldung};
use sentiment_kern::modell::Projekt;
use sentiment_kern::sprachmodell::Anfrage;
use sentiment_kern::verfahren::Abbruch;
use sentiment_kern::zusammenfassung::{self as kz, Arbeit, Modelle};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

/// Gemessene Sekunden je Antwort auf vier Rechenkernen; nur für die erste Schätzung.
/// Notizen zu einem Stück und der Kern einer kurzen Quelle.
const SEKUNDEN_LESEN: f64 = 240.0;
const SEKUNDEN_KERN: f64 = 35.0;
const SEKUNDEN_SCHREIBEN: f64 = 360.0;
const SEKUNDEN_SATZ: f64 = 30.0;
/// So viele Sätze hat eine Zusammenfassung ungefähr, und so viele davon werden berichtigt.
const SAETZE: f64 = 20.0;
const BERICHTIGT: f64 = 3.0;

/// Sekunden je Antwort. Beim Lesen und Schreiben hängt es davon ab, wie lang die Antwort sein
/// darf: Notizen oder der ganze Text, oder nur der Kern einer Quelle.
fn sekunden(arbeit: Arbeit, a: &Anfrage) -> f64 {
    match arbeit {
        Arbeit::Lesen if a.max_token > 500 => SEKUNDEN_LESEN,
        Arbeit::Lesen => SEKUNDEN_KERN,
        Arbeit::Schreiben if a.max_token > 500 => SEKUNDEN_SCHREIBEN,
        _ => SEKUNDEN_SATZ,
    }
}

/// Was nach dieser Arbeit ungefähr noch folgt, in Sekunden.
fn spaeter(arbeit: Arbeit, a: &Anfrage) -> f64 {
    let berichtigen = BERICHTIGT * 2.0 * SEKUNDEN_SATZ;
    match arbeit {
        Arbeit::Lesen => SEKUNDEN_SCHREIBEN + SAETZE * SEKUNDEN_SATZ + berichtigen,
        Arbeit::Schreiben if a.max_token > 500 => SAETZE * SEKUNDEN_SATZ + berichtigen,
        Arbeit::Schreiben => SEKUNDEN_SCHREIBEN + SAETZE * SEKUNDEN_SATZ + berichtigen,
        Arbeit::Pruefen => berichtigen,
        Arbeit::Berichtigen => BERICHTIGT * SEKUNDEN_SATZ,
        Arbeit::Nachpruefen => 0.0,
    }
}

fn beschreibung(arbeit: Arbeit) -> &'static str {
    match arbeit {
        Arbeit::Lesen => "Die Quellen werden gelesen",
        Arbeit::Schreiben => "Die Zusammenfassung wird geschrieben",
        Arbeit::Pruefen | Arbeit::Nachpruefen => "Jeder Satz wird an den Quellen geprüft",
        Arbeit::Berichtigen => "Ungenaue Sätze werden berichtigt",
    }
}

/// Wie weit der Lauf ist und wie lange er noch dauert.
struct Uhr {
    /// Nummer dieses Schritts ist immer 1; `von` Schritte hat die ganze Analyse.
    von: u32,
    /// Sekunden im gemessenen Tempo, die nach der Zusammenfassung noch folgen (die Auswertung).
    danach: f64,
    /// Geleistet, im gemessenen Tempo.
    fertig: f64,
    /// Davon in diesem Lauf, und wie lange das wirklich gedauert hat.
    hier: f64,
    gebraucht: f64,
    /// Der Balken geht nie zurück, auch wenn mehr zu prüfen ist als gedacht.
    anteil: f64,
    melder: Melder,
}

impl Uhr {
    /// Meldet den Stand: `offen` Antworten zu je `je` Sekunden in dieser Runde, danach `spaeter`.
    fn melden(&mut self, text: &str, laedt: bool, (fertig, gesamt): (usize, usize), je: f64, spaeter: f64) {
        let faktor = if self.hier > 0.0 { self.gebraucht / self.hier } else { 1.0 };
        let runde = (gesamt - fertig) as f64 * je;
        let rest = runde + spaeter + self.danach;
        self.anteil = self.anteil.max(self.fertig / (self.fertig + rest).max(1.0));
        (self.melder)(Schritt {
            nummer: 1,
            von: self.von,
            text: text.into(),
            laedt,
            denkt: false,
            fertig,
            gesamt,
            anteil: self.anteil,
            rest_sekunden: Some((rest * faktor).round() as u64),
            schritt_sekunden: Some((runde * faktor).round() as u64),
        });
    }
}

pub struct Zusammenfasser {
    programm: PathBuf,
    /// Eines oder, im Sorgfaltsmodus, beide Modelle.
    modelle: Vec<Teil>,
    kontext: u32,
    abbrechen: Arc<AtomicBool>,
    /// Hier landet jede neue Antwort.
    datei: PathBuf,
    /// Antworten früherer Läufe.
    speicher: HashMap<String, String>,
    /// Der offene Modellprozess und welches Modell er geladen hat.
    gespraech: Option<(usize, Gespraech)>,
    uhr: Uhr,
}

/// Dasselbe Modell und dieselbe Frage ergeben dieselbe Antwort.
fn schluessel(sha: &str, a: &Anfrage) -> String {
    let mut h = Sha256::new();
    h.update(format!("{sha}\nZusammenfassung\n"));
    h.update(serde_json::to_vec(a).expect("Anfrage ist JSON"));
    hex::encode(h.finalize())
}

impl Zusammenfasser {
    /// `schon_da`: Dateien mit Antworten früherer Läufe; `danach`: Sekunden, die nach der
    /// Zusammenfassung noch folgen.
    #[allow(clippy::too_many_arguments)]
    pub fn neu(
        p: &Projekt,
        programm: PathBuf,
        erstes: Teil,
        zweites: Option<Teil>,
        abbrechen: Arc<AtomicBool>,
        datei: PathBuf,
        schon_da: &[PathBuf],
        melder: Melder,
        (von, danach): (u32, f64),
    ) -> Zusammenfasser {
        Zusammenfasser {
            programm,
            modelle: std::iter::once(erstes).chain(zweites).collect(),
            kontext: kz::kontext(p),
            abbrechen,
            datei,
            speicher: schon_da.iter().flat_map(|d: &PathBuf| zwischenspeicher_lesen(Path::new(d))).collect(),
            gespraech: None,
            uhr: Uhr { von, danach, fertig: 0.0, hier: 0.0, gebraucht: 0.0, anteil: 0.0, melder },
        }
    }

    /// Beendet den Modellprozess und sagt, wie lange die Zusammenfassung im gemessenen Tempo
    /// gebraucht hat.
    pub fn beenden(self) -> f64 {
        if let Some((_, g)) = self.gespraech {
            g.beenden();
        }
        self.uhr.fertig
    }
}

impl Modelle for Zusammenfasser {
    fn antworten(&mut self, arbeit: Arbeit, anfragen: &[Anfrage]) -> Result<Vec<Option<String>>, Abbruch> {
        let Some(erste) = anfragen.first() else { return Ok(Vec::new()) };
        let platz = usize::from(arbeit.zweites() && self.zwei());
        let teil = self.modelle[platz].clone();
        let (text, je, spaeter) = (beschreibung(arbeit), sekunden(arbeit, erste), spaeter(arbeit, erste));
        let namen: Vec<String> = anfragen.iter().map(|a| schluessel(&teil.sha256, a)).collect();
        let mut aus: Vec<Option<String>> = namen.iter().map(|n| self.speicher.get(n).cloned()).collect();
        let offen: Vec<usize> = (0..aus.len()).filter(|&i| aus[i].is_none()).collect();
        let gesamt = aus.len();
        let mut fertig = gesamt - offen.len();
        self.uhr.fertig += fertig as f64 * je;
        if offen.is_empty() {
            self.uhr.melden(text, false, (fertig, gesamt), je, spaeter);
            return Ok(aus);
        }
        let gespraech = match self.gespraech.take() {
            Some((p, g)) if p == platz => g,
            anderes => {
                // Erst den alten Prozess beenden, dann den neuen starten: nie zwei Modelle im
                // Arbeitsspeicher.
                if let Some((_, g)) = anderes {
                    g.beenden();
                }
                self.uhr.melden(text, true, (fertig, gesamt), je, spaeter);
                let argumente = ["--plaetze".to_string(), "1".into(), "--kontext".into(), self.kontext.to_string()];
                Gespraech::beginnen(&self.programm, &teil.datei, &argumente, &self.abbrechen)?
            }
        };
        self.uhr.melden(text, false, (fertig, gesamt), je, spaeter);
        let zeilen = offen
            .iter()
            .map(|&i| {
                let mut a = anfragen[i].clone();
                a.abschnitte.iter_mut().for_each(|x| x.id = i as u64);
                serde_json::to_string(&a).expect("Anfrage ist JSON")
            })
            .collect();
        let mut datei = zwischenspeicher_oeffnen(&self.datei).map_err(|e| Abbruch::Fehler(format!("Der Zwischenspeicher lässt sich nicht öffnen ({e}).")))?;
        let mut schreibfehler: Option<std::io::Error> = None;
        let uhr = &mut self.uhr;
        let mut zuletzt = Instant::now();
        let r = gespraech.fragen(zeilen, offen.len(), &mut |r| {
            match r {
                Rueckmeldung::Bereit => return true,
                Rueckmeldung::Antwort(id, a) => {
                    let Some(name) = namen.get(id as usize) else { return true };
                    // Erst sichern, dann zählen: Was gemeldet ist, ist gespeichert.
                    if let Err(e) = anhaengen(&mut datei, &Eintrag { s: name.clone(), a: a.clone() }) {
                        schreibfehler = Some(e);
                        return false;
                    }
                    aus[id as usize] = Some(a);
                }
                // Ohne Antwort geht es ohne diese Stelle weiter; gespeichert wird das nicht.
                Rueckmeldung::Fehler(..) => {}
            }
            fertig += 1;
            uhr.fertig += je;
            uhr.hier += je;
            uhr.gebraucht += zuletzt.elapsed().as_secs_f64();
            zuletzt = Instant::now();
            uhr.melden(text, false, (fertig, gesamt), je, spaeter);
            true
        });
        if let Some(e) = schreibfehler {
            return Err(Abbruch::Fehler(format!("Die Antworten lassen sich nicht mehr sichern ({e}). Ist die Festplatte voll?")));
        }
        self.gespraech = Some((platz, r?));
        Ok(aus)
    }

    fn zwei(&self) -> bool {
        self.modelle.len() > 1
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use sentiment_kern::QuellenArt;
    use std::sync::Mutex;

    const TEXT: &str = "Am Samstag trennten sich Nordstadt und Südhafen vor 4.200 Zuschauern 2:1. In der 88. Minute traf Mira Falk per Elfmeter zum Sieg. Der Rasen war nach dem Regen tief, und viele Pässe blieben liegen. Südhafen reklamierte vergeblich ein Handspiel vor dem Elfmeter. Die nächste Partie bestreitet Nordstadt am kommenden Mittwoch in Oberfeld. Der Verein rechnet mit vielen Gästen und öffnet die Tore schon am Nachmittag, damit niemand lange warten muss.";

    /// Ein Ersatz für den Modellprozess. Was er sagt, hängt von der Anleitung ab; der Satz mit
    /// „Regen“ gilt als nicht belegt. Jeder Start und jede Anfrage landen in einer Liste neben
    /// der Modelldatei.
    fn ersatz(ordner: &Path) -> PathBuf {
        crate::testskript::skript(
            ordner,
            "zusammenfassung",
            r#"#!/bin/sh
modell="$2"
echo start >> "$modell.liste"
echo '{"bereit":{"name":"Test","kontext":8192,"kerne":1}}'
while IFS= read -r zeile; do
  echo anfrage >> "$modell.liste"
  id=$(printf '%s' "$zeile" | grep -o '"id":[0-9]*' | head -1 | cut -d: -f2)
  case "$zeile" in
    *'eine Quelle nicht gelesen haben'*) text='{\"satz\": \"Nordstadt schlägt Südhafen.\"}';;
    *'Du schreibst den Anfang'*) text='{\"ueberschrift\": \"Nordstadt schlägt Südhafen\", \"einstieg\": [{\"satz\": \"Nordstadt gewann 2:1.\", \"aus\": [1]}, {\"satz\": \"Der Platz war gut.\", \"aus\": [3]}], \"eckdaten\": [], \"kapitel\": [{\"titel\": \"Schwerer Boden\", \"saetze\": [{\"satz\": \"Es fiel viel Regen.\", \"aus\": [3]}, {\"satz\": \"Der Rasen war tief.\", \"aus\": [3]}]}, {\"titel\": \"Der Sieg\", \"saetze\": [{\"satz\": \"Mira Falk traf spät.\", \"aus\": [2]}]}]}';;
    *'sagt nicht genau das'*) text='{\"satz\": \"Es hatte geregnet.\"}';;
    *'Satz: Es fiel viel Regen.'*) text='{\"vergleich\": \"Viel steht dort nicht.\", \"belegt\": \"nein\"}';;
    *) text='{\"vergleich\": \"Stimmt.\", \"belegt\": \"ja\"}';;
  esac
  printf '{"antwort":{"id":%s,"text":"%s","token":3,"ms":1}}\n' "$id" "$text"
done
"#,
        )
    }

    fn projekt() -> Projekt {
        let mut p = Projekt::neu("Derby").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Spielbericht", TEXT, None).unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Das Spiel war lange offen.", None).unwrap();
        p
    }

    fn zusammenfasser(ordner: &Path, p: &Projekt, zwei: bool) -> (Zusammenfasser, Arc<Mutex<Vec<Schritt>>>) {
        let gemeldet: Arc<Mutex<Vec<Schritt>>> = Arc::default();
        let g = gemeldet.clone();
        let teil = |name: &str| {
            let datei = ordner.join(name);
            std::fs::write(&datei, b"x").unwrap();
            Teil { name: name.into(), datei, sha256: format!("{name:0<64}") }
        };
        let datei = ordner.join("zwischenspeicher").join("p.worum");
        let z = Zusammenfasser::neu(
            p,
            ersatz(ordner),
            teil("eins"),
            zwei.then(|| teil("zwei")),
            Arc::default(),
            datei.clone(),
            &[datei],
            Arc::new(move |s| g.lock().unwrap().push(s)),
            (5, 1000.0),
        );
        (z, gemeldet)
    }

    fn zaehlen(ordner: &Path, modell: &str, was: &str) -> usize {
        std::fs::read_to_string(ordner.join(format!("{modell}.liste"))).unwrap_or_default().lines().filter(|z| *z == was).count()
    }

    #[test]
    fn eines_schreibt_und_das_andere_prueft() {
        let d = tempfile::tempdir().unwrap();
        let p = projekt();
        let (mut z, gemeldet) = zusammenfasser(d.path(), &p, true);
        let fertig = kz::zusammenfassen(&p, &mut z).unwrap().expect("eine Zusammenfassung");
        assert!(z.beenden() > 2.0 * SEKUNDEN_KERN + SEKUNDEN_SCHREIBEN);
        assert_eq!(fertig.ueberschrift, "Nordstadt schlägt Südhafen");
        assert!(fertig.gegengelesen);
        assert_eq!(fertig.kapitel[0].saetze[0].text, "Es hatte geregnet.", "neu gefasst und nachgeprüft");
        // Das erste Modell wird zweimal geladen (lesen und schreiben, später nachprüfen), das zweite einmal.
        assert_eq!((zaehlen(d.path(), "eins", "start"), zaehlen(d.path(), "zwei", "start")), (2, 1));
        assert_eq!(zaehlen(d.path(), "eins", "anfrage"), 4, "zwei Kerne, der Text und ein Satz zum Nachprüfen");
        let s = gemeldet.lock().unwrap();
        assert!(s.iter().all(|x| x.nummer == 1 && x.von == 5 && x.rest_sekunden.is_some() && !x.denkt));
        assert!(s.windows(2).all(|w| w[0].anteil <= w[1].anteil) && s.last().unwrap().anteil < 0.75, "die Auswertung kommt erst noch");
        assert!(s.iter().any(|x| x.laedt) && s.iter().any(|x| x.text == "Ungenaue Sätze werden berichtigt"));
    }

    #[test]
    fn ein_zweiter_lauf_fragt_nicht_noch_einmal() {
        let d = tempfile::tempdir().unwrap();
        let p = projekt();
        let (mut z, _) = zusammenfasser(d.path(), &p, true);
        let erste = kz::zusammenfassen(&p, &mut z).unwrap();
        z.beenden();
        let (mut z, _) = zusammenfasser(d.path(), &p, true);
        assert_eq!(kz::zusammenfassen(&p, &mut z).unwrap(), erste);
        assert_eq!((zaehlen(d.path(), "eins", "start"), zaehlen(d.path(), "zwei", "start")), (2, 1), "alles aus dem Zwischenspeicher");
    }

    #[test]
    fn ein_modell_allein_und_abbruch() {
        let d = tempfile::tempdir().unwrap();
        let p = projekt();
        let (mut z, _) = zusammenfasser(d.path(), &p, false);
        assert!(!kz::zusammenfassen(&p, &mut z).unwrap().unwrap().gegengelesen);
        z.beenden();
        assert_eq!(zaehlen(d.path(), "eins", "start"), 1, "ein Prozess für alles");
        let d = tempfile::tempdir().unwrap();
        let (mut z, _) = zusammenfasser(d.path(), &p, true);
        z.abbrechen.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(kz::zusammenfassen(&p, &mut z).unwrap_err(), Abbruch::Abgebrochen);
    }
}
