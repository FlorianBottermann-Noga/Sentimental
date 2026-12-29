//! Ausführbare Ersatz-Skripte für Tests der Prozesse.
//!
//! Das Skript schreibt ein eigener Kindprozess (`cat`), nicht der Testprozess selbst: Hielte der
//! Testprozess die Datei zum Schreiben offen, während ein anderer Test-Thread gerade einen Prozess
//! startet, erbte dessen Kind kurz den Schreibzugriff, und das Starten des Skripts scheiterte mit
//! „Text file busy“ (ETXTBSY). Jeder Aufruf schreibt eine neue Datei.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NUMMER: AtomicUsize = AtomicUsize::new(0);

/// Legt in `ordner` ein neues ausführbares Shell-Skript mit `inhalt` an.
pub fn skript(ordner: &Path, name: &str, inhalt: &str) -> PathBuf {
    let p = ordner.join(format!("{name}-{}", NUMMER.fetch_add(1, Ordering::Relaxed)));
    let mut cat = Command::new("sh").arg("-c").arg(r#"cat > "$1" && chmod 755 "$1""#).arg("sh").arg(&p).stdin(Stdio::piped()).spawn().expect("sh");
    cat.stdin.take().expect("stdin").write_all(inhalt.as_bytes()).expect("schreiben");
    assert!(cat.wait().expect("warten").success(), "Skript anlegen");
    assert!(std::fs::metadata(&p).expect("Skript").permissions().mode() & 0o111 != 0);
    p
}
