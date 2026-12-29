//! Ein Hilfsprozess der App (Sprachmodell oder Erkennung): starten, seine Zeilen lesen und ihn
//! beenden, wenn der Nutzer abbricht oder wenn er lange nichts mehr meldet.
//!
//! Endet er unerwartet, stehen Beendigungsgrund und die letzten Zeilen seiner Fehlerausgabe im
//! Protokoll. Texte aus Quellen schreiben die Prozesse dort nicht hinein.

use sentiment_einlesen::protokoll;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Lines};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// So viele Zeilen der Fehlerausgabe werden aufgehoben.
const FEHLERZEILEN: usize = 12;
/// So lange darf ein Prozess nach seiner letzten Zeile noch aufräumen.
const AUSKLANG: Duration = Duration::from_secs(5);

/// Warum ein Prozess keine Zeile mehr liefert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ende {
    /// Der Nutzer hat abgebrochen.
    Abgebrochen,
    /// Er hat zu lange nichts gemeldet und wurde beendet.
    Verstummt,
    /// Er hat sich selbst beendet oder ist abgestürzt.
    Unerwartet,
}

struct Geteilt {
    kind: Mutex<Child>,
    /// Letzte Zeile des Prozesses und wie lange er danach schweigen darf.
    stand: Mutex<(Instant, Duration)>,
    fertig: AtomicBool,
    verstummt: AtomicBool,
    fehlerausgabe: Mutex<VecDeque<String>>,
}

pub struct Hilfsprozess {
    name: &'static str,
    geteilt: Arc<Geteilt>,
    abbrechen: Arc<AtomicBool>,
    zeilen: Option<Lines<BufReader<ChildStdout>>>,
    faeden: Vec<JoinHandle<()>>,
}

fn sperren<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hilfsprozess {
    /// Startet `befehl`; `schweigen` ist die längste Zeit ohne Zeile. Zurück kommt auch seine
    /// Standardeingabe.
    pub fn starten(name: &'static str, mut befehl: Command, abbrechen: &Arc<AtomicBool>, schweigen: Duration) -> std::io::Result<(Hilfsprozess, ChildStdin)> {
        let mut kind = befehl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().inspect_err(|e| {
            protokoll::eintragen(&format!("{name} startet nicht: {e}"));
        })?;
        let ein = kind.stdin.take().expect("stdin");
        let aus = kind.stdout.take().expect("stdout");
        let fehler = kind.stderr.take().expect("stderr");
        let geteilt = Arc::new(Geteilt {
            kind: Mutex::new(kind),
            stand: Mutex::new((Instant::now(), schweigen)),
            fertig: AtomicBool::new(false),
            verstummt: AtomicBool::new(false),
            fehlerausgabe: Mutex::default(),
        });
        let waechter = {
            let (g, abbrechen) = (geteilt.clone(), abbrechen.clone());
            std::thread::spawn(move || {
                while !g.fertig.load(Ordering::SeqCst) {
                    let zu_lange = {
                        let (zuletzt, schweigen) = *sperren(&g.stand);
                        zuletzt.elapsed() > schweigen
                    };
                    if zu_lange {
                        g.verstummt.store(true, Ordering::SeqCst);
                    }
                    if zu_lange || abbrechen.load(Ordering::SeqCst) {
                        let _ = sperren(&g.kind).kill();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            })
        };
        // Die Fehlerausgabe muss gelesen werden: Ist ihr Puffer voll, bliebe der Prozess stehen.
        let mitleser = {
            let g = geteilt.clone();
            std::thread::spawn(move || {
                let mut leser = BufReader::new(fehler);
                let mut zeile = Vec::new();
                while leser.read_until(b'\n', &mut zeile).is_ok_and(|n| n > 0) {
                    let text = String::from_utf8_lossy(&zeile);
                    // Bei einem Grammatikfehler zitiert llama.cpp hinter „piece:“ die Antwort.
                    let text: String = text.split("piece:").next().unwrap_or_default().trim().chars().take(200).collect();
                    zeile.clear();
                    let mut f = sperren(&g.fehlerausgabe);
                    if f.len() == FEHLERZEILEN {
                        f.pop_front();
                    }
                    f.push_back(text);
                }
            })
        };
        let p = Hilfsprozess { name, geteilt, abbrechen: abbrechen.clone(), zeilen: Some(BufReader::new(aus).lines()), faeden: vec![waechter, mitleser] };
        Ok((p, ein))
    }

    /// Ab jetzt darf der Prozess so lange schweigen.
    pub fn schweigen_bis(&self, d: Duration) {
        *sperren(&self.geteilt.stand) = (Instant::now(), d);
    }

    /// Die nächste Zeile; `None`, wenn keine mehr kommt (dann [`Hilfsprozess::unerwartet`]).
    pub fn zeile(&mut self) -> Option<String> {
        let z = self.zeilen.as_mut()?.next()?.ok()?;
        sperren(&self.geteilt.stand).0 = Instant::now();
        Some(z)
    }

    /// Der Prozess ist weg, obwohl noch etwas fehlte: warum? Hält die Einzelheiten fest.
    pub fn unerwartet(mut self) -> Ende {
        let status = self.schliessen(false);
        let ende = if self.abbrechen.load(Ordering::SeqCst) {
            return Ende::Abgebrochen;
        } else if self.geteilt.verstummt.load(Ordering::SeqCst) {
            Ende::Verstummt
        } else {
            Ende::Unerwartet
        };
        let grund = if ende == Ende::Verstummt {
            "meldete nichts mehr und wurde beendet".into()
        } else {
            format!("endete unerwartet ({})", status.as_deref().unwrap_or("Grund unbekannt"))
        };
        let ausgabe = sperren(&self.geteilt.fehlerausgabe).iter().cloned().collect::<Vec<_>>().join(" | ");
        protokoll::eintragen(&format!("{} {grund}. Fehlerausgabe: {ausgabe}", self.name));
        ende
    }

    /// Alles ist da: den Prozess auslaufen lassen oder, mit `sofort`, gleich beenden.
    pub fn beenden(mut self, sofort: bool) {
        self.schliessen(sofort);
        // Auch wenn er seinen Fehler selbst gemeldet hat: Die Stelle im Programm steht nur hier.
        for z in sperren(&self.geteilt.fehlerausgabe).iter().filter(|z| z.starts_with("Interner Fehler")) {
            protokoll::eintragen(&format!("{}: {z}", self.name));
        }
    }

    fn schliessen(&mut self, sofort: bool) -> Option<String> {
        self.zeilen = None;
        self.geteilt.fertig.store(true, Ordering::SeqCst);
        let bis = Instant::now() + AUSKLANG;
        let status = loop {
            let mut k = sperren(&self.geteilt.kind);
            match k.try_wait() {
                Ok(Some(s)) => break Some(s.to_string()),
                Ok(None) if !sofort && Instant::now() < bis => {}
                _ => {
                    let _ = k.kill();
                    break k.wait().ok().map(|s| s.to_string());
                }
            }
            drop(k);
            std::thread::sleep(Duration::from_millis(20));
        };
        // Der Mitleser endet mit der Fehlerausgabe; hielte sie jemand offen, liefe er für sich weiter.
        let bis = Instant::now() + Duration::from_secs(1);
        while self.faeden.iter().any(|f| !f.is_finished()) && Instant::now() < bis {
            std::thread::sleep(Duration::from_millis(10));
        }
        self.faeden.clear();
        status
    }
}

impl Drop for Hilfsprozess {
    fn drop(&mut self) {
        if !self.faeden.is_empty() {
            self.schliessen(true);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::Write;

    fn starten(skript: &str, abbrechen: &Arc<AtomicBool>, schweigen: Duration) -> (Hilfsprozess, ChildStdin) {
        let mut c = Command::new("sh");
        c.arg("-c").arg(skript);
        Hilfsprozess::starten("Probe", c, abbrechen, schweigen).unwrap()
    }

    #[test]
    fn zeilen_und_ende() {
        let nie = Arc::default();
        let (mut p, mut ein) = starten("read x; echo \"$x\"; echo zwei", &nie, AUSKLANG);
        writeln!(ein, "eins").unwrap();
        assert_eq!((p.zeile().as_deref(), p.zeile().as_deref()), (Some("eins"), Some("zwei")));
        p.beenden(false);
        // Viel Fehlerausgabe hält den Prozess nicht auf; aufgehoben werden die letzten Zeilen.
        let (mut p, _ein) = starten("i=0; while [ $i -lt 5000 ]; do echo \"Zeile $i mit etwas Text dahinter\" >&2; i=$((i+1)); done; echo da; exit 3", &nie, AUSKLANG);
        assert_eq!(p.zeile().as_deref(), Some("da"));
        assert_eq!(p.zeile(), None);
        let g = p.geteilt.clone();
        assert_eq!(p.unerwartet(), Ende::Unerwartet);
        let f = sperren(&g.fehlerausgabe);
        assert_eq!((f.len(), f.back().unwrap().as_str()), (FEHLERZEILEN, "Zeile 4999 mit etwas Text dahinter"));
    }

    #[test]
    fn verstummte_und_abgebrochene_prozesse_enden() {
        let beginn = Instant::now();
        let (mut p, _ein) = starten("echo da; exec sleep 60", &Arc::default(), Duration::from_millis(300));
        assert_eq!(p.zeile().as_deref(), Some("da"));
        assert_eq!(p.zeile(), None);
        assert_eq!(p.unerwartet(), Ende::Verstummt);
        let abbrechen = Arc::new(AtomicBool::new(false));
        let (mut p, _ein) = starten("echo da; exec sleep 60", &abbrechen, AUSKLANG);
        assert_eq!(p.zeile().as_deref(), Some("da"));
        abbrechen.store(true, Ordering::SeqCst);
        assert_eq!(p.zeile(), None);
        assert_eq!(p.unerwartet(), Ende::Abgebrochen);
        // Auch ohne ausdrückliches Ende bleibt kein Prozess zurück.
        let (p, _ein) = starten("exec sleep 60", &Arc::default(), AUSKLANG);
        let g = p.geteilt.clone();
        drop(p);
        assert!(sperren(&g.kind).try_wait().unwrap().is_some());
        assert!(beginn.elapsed() < Duration::from_secs(20));
    }
}
