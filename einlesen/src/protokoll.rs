//! Protokoll für die Fehlersuche: Was eine Meldung für den Nutzer nur zusammenfasst, steht hier
//! mit seinen Einzelheiten.
//!
//! Die Datei liegt im Datenordner der App und bleibt auf dem Rechner. Hinein kommen nur
//! Fehlerarten, Stellen im Programm und Ausgaben der Hilfsprozesse, **nie Texte aus Quellen**
//! und keine Adressen. Die Meldung einer Panik fehlt deshalb: Sie zitiert manchmal den Text, an
//! dem sie auftrat.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, PoisonError};

/// So groß wird das Protokoll höchstens; darüber fällt die ältere Hälfte weg.
pub const MAX_BYTES: u64 = 1_000_000;
/// So lang wird ein Eintrag höchstens (Zeichen).
const EINTRAG_MAX: usize = 2000;

static DATEI: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Legt fest, wohin geschrieben wird. Ohne diesen Aufruf (Tests, Beispiele) geschieht nichts.
/// Hält ab jetzt auch jede Panik mit ihrer Stelle fest.
pub fn einrichten(datei: PathBuf) {
    *DATEI.lock().unwrap_or_else(PoisonError::into_inner) = Some(datei);
    static EINMAL: Once = Once::new();
    EINMAL.call_once(|| {
        let bisher = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            eintragen(&format!("Interner Fehler bei {}", stelle(info)));
            bisher(info);
        }));
    });
}

/// Wo eine Panik auftrat (`datei.rs:12`), ohne ihre Meldung.
pub fn stelle(info: &std::panic::PanicHookInfo<'_>) -> String {
    info.location().map_or_else(|| "unbekannter Stelle".into(), |l| format!("{}:{}", l.file(), l.line()))
}

/// Hält etwas fest. Fehler beim Schreiben bleiben ohne Folgen.
pub fn eintragen(text: &str) {
    let datei = DATEI.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(d) = datei.as_deref() {
        let _ = anfuegen(d, text, MAX_BYTES);
    }
}

fn anfuegen(datei: &Path, text: &str, max: u64) -> std::io::Result<()> {
    let text: String = text.trim().chars().take(EINTRAG_MAX).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let zeile = format!("{} {text}\n", chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ"));
    if std::fs::metadata(datei).is_ok_and(|m| m.len() + zeile.len() as u64 > max) {
        let alt = std::fs::read(datei)?;
        let ab = alt.len().saturating_sub(max as usize / 2);
        let ab = alt[ab..].iter().position(|b| *b == b'\n').map_or(alt.len(), |i| ab + i + 1);
        std::fs::write(datei, &alt[ab..])?;
    }
    let mut o = std::fs::OpenOptions::new();
    o.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(datei)?.write_all(zeile.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protokoll_bleibt_klein() {
        let d = tempfile::tempdir().unwrap();
        let datei = d.path().join("protokoll.txt");
        for i in 0..200 {
            anfuegen(&datei, &format!("Eintrag {i}\nzweite Zeile"), 2000).unwrap();
        }
        let s = std::fs::read_to_string(&datei).unwrap();
        assert!(s.len() <= 2000, "{}", s.len());
        assert!(s.ends_with("Eintrag 199 zweite Zeile\n"));
        // Nur ganze Einträge, die ältesten fehlen.
        assert!(s.lines().all(|z| z.contains("Z Eintrag ")) && !s.contains("Eintrag 0 "), "{s}");
        anfuegen(&datei, &"ä".repeat(10_000), 20_000).unwrap();
        assert_eq!(std::fs::read_to_string(&datei).unwrap().lines().last().unwrap().matches('ä').count(), EINTRAG_MAX);
    }
}
