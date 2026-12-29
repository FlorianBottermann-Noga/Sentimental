//! Textdateien: UTF-8 (mit oder ohne BOM), UTF-16 mit BOM, sonst Windows-1252.

use crate::{text_aufraeumen, Eingelesen};
use encoding_rs::{Encoding, WINDOWS_1252};

/// Dekodiert Bytes zu Text. `zeichensatz` ist ein Name wie „iso-8859-1“ (aus HTTP oder HTML).
/// Liefert den Text und gegebenenfalls einen Hinweis zur Annahme des Zeichensatzes.
pub(crate) fn dekodieren(daten: &[u8], zeichensatz: Option<&str>) -> (String, Vec<String>) {
    // Eine BOM gilt immer, egal was angegeben ist.
    if let Some((enc, laenge)) = Encoding::for_bom(daten) {
        let (s, _) = enc.decode_without_bom_handling(&daten[laenge..]);
        return (s.into_owned(), Vec::new());
    }
    if let Some(enc) = zeichensatz.and_then(|z| Encoding::for_label(z.trim().as_bytes())) {
        let (s, _, fehlerhaft) = enc.decode(daten);
        let hinweise = if fehlerhaft { vec![format!("Einige Zeichen passten nicht zum Zeichensatz {} und wurden ersetzt.", enc.name())] } else { Vec::new() };
        return (s.into_owned(), hinweise);
    }
    match std::str::from_utf8(daten) {
        Ok(s) => (s.to_string(), Vec::new()),
        Err(_) => {
            let (s, _, _) = WINDOWS_1252.decode(daten);
            (s.into_owned(), vec!["Die Datei ist nicht in UTF-8 gespeichert; gelesen wurde sie als Windows-1252.".into()])
        }
    }
}

pub(crate) fn lesen(daten: &[u8], zeichensatz: Option<&str>) -> Eingelesen {
    let (s, hinweise) = dekodieren(daten, zeichensatz);
    Eingelesen { titel: None, text: text_aufraeumen(&s), datum: None, hinweise, ..Eingelesen::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeichensaetze() {
        assert_eq!(dekodieren("\u{feff}Grüße".as_bytes(), None).0, "Grüße");
        assert_eq!(dekodieren(b"\xff\xfeG\x00\xfc\x00", None).0, "Gü");
        let (s, h) = dekodieren(b"Gr\xfc\xdfe", None);
        assert_eq!(s, "Grüße");
        assert_eq!(h.len(), 1);
        assert_eq!(dekodieren(b"Gr\xfc\xdfe", Some("iso-8859-1")).0, "Grüße");
        assert!(dekodieren("Grüße".as_bytes(), None).1.is_empty());
    }
}
