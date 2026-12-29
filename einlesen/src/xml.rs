//! Kleine Helfer für XML in Word- und ODT-Dateien.

use crate::{fehler, Fehler};
use quick_xml::events::{BytesRef, BytesStart};
use std::collections::{HashMap, HashSet};
use std::io::Read;

/// Liest eine Datei aus einem ZIP-Archiv als Text. `None`, wenn es sie nicht gibt.
pub(crate) fn aus_zip(daten: &[u8], name: &str) -> Result<Option<String>, Fehler> {
    let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(daten)).map_err(|_| fehler("Die Datei ist beschädigt (kein gültiges ZIP-Archiv)."))?;
    let mut datei = match archiv.by_name(name) {
        Ok(d) => d,
        Err(_) => return Ok(None),
    };
    // Schutz gegen „ZIP-Bomben“: entpackt höchstens 256 MB. Größeres wird abgelehnt statt still
    // abgeschnitten.
    const GRENZE: u64 = 256 * 1024 * 1024;
    let mut s = String::new();
    datei.by_ref().take(GRENZE + 1).read_to_string(&mut s).map_err(|_| fehler(format!("„{name}“ in der Datei ist beschädigt.")))?;
    if s.len() as u64 > GRENZE {
        return Err(fehler("Die Datei ist entpackt größer als 256 MB und wird nicht eingelesen."));
    }
    Ok(Some(s))
}

/// Wert eines Attributs mit vollem Namen (etwa `w:val`).
pub(crate) fn attribut(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.as_ref() == name).and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()).map(|v| v.into_owned())
}

/// Text einer Entität wie `&amp;` oder `&#228;`.
pub(crate) fn referenz(r: &BytesRef) -> String {
    if let Ok(Some(c)) = r.resolve_char_ref() {
        return c.to_string();
    }
    match &**r {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => "",
    }
    .to_string()
}

/// Was über die Sichtbarkeit von Text bekannt ist. `None` heißt: hier nicht angegeben, es gilt,
/// was die Vorlage oder das umgebende Element sagt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Aussehen {
    /// Als ausgeblendet gekennzeichnet.
    pub ausgeblendet: Option<bool>,
    /// Weiße Schrift.
    pub weiss: Option<bool>,
    /// So kleine Schrift, dass sie niemand lesen kann.
    pub winzig: Option<bool>,
    /// Der Hintergrund ist so dunkel, dass weiße Schrift darauf lesbar ist.
    pub dunkel: Option<bool>,
}

impl Aussehen {
    /// Diese Angaben, ergänzt um die der Vorlage, wo sie nichts sagen.
    pub(crate) fn ueber(self, vorlage: Aussehen) -> Aussehen {
        Aussehen {
            ausgeblendet: self.ausgeblendet.or(vorlage.ausgeblendet),
            weiss: self.weiss.or(vorlage.weiss),
            winzig: self.winzig.or(vorlage.winzig),
            dunkel: self.dunkel.or(vorlage.dunkel),
        }
    }

    /// Sieht ein Leser den Text nicht?
    pub(crate) fn unsichtbar(self) -> bool {
        self.ausgeblendet == Some(true) || self.winzig == Some(true) || (self.weiss == Some(true) && self.dunkel != Some(true))
    }
}

/// Formatvorlagen eines Dokuments: je Schlüssel die eigenen Angaben und die Vorlage, auf der sie
/// aufbaut.
#[derive(Debug, Default)]
pub(crate) struct Vorlagen(pub HashMap<String, (Aussehen, Option<String>)>);

impl Vorlagen {
    /// Die Angaben einer Vorlage mit allem, was sie erbt. Kreise in den Verweisen enden dort, wo
    /// sie sich schließen.
    pub(crate) fn aussehen(&self, schluessel: &str) -> Aussehen {
        let mut a = Aussehen::default();
        let mut besucht = HashSet::new();
        let mut naechste = Some(schluessel);
        while let Some((eigen, vorlage)) = naechste.filter(|s| besucht.insert(*s)).and_then(|s| self.0.get(s)) {
            a = a.ueber(*eigen);
            naechste = vorlage.as_deref();
        }
        a
    }
}

/// Eine Farbe `RRGGBB` (mit oder ohne `#`), auf der weiße Schrift gut zu lesen ist; `None`, wenn
/// es keine Farbe ist („auto“, „transparent“).
pub(crate) fn dunkle_farbe(farbe: &str) -> Option<bool> {
    let hex = farbe.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let anteil = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(f32::from);
    let helligkeit = (0.299 * anteil(0)? + 0.587 * anteil(2)? + 0.114 * anteil(4)?) / 255.0;
    Some(helligkeit < 0.8)
}

/// Titel aus Dokumenteigenschaften (`dc:title` in `docProps/core.xml` oder `meta.xml`).
pub(crate) fn dc_titel(xml: &str) -> Option<String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_str(xml);
    let mut drin = false;
    let mut titel = String::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == "dc:title" => drin = true,
            Ok(Event::End(e)) if e.name().as_ref() == "dc:title" => break,
            Ok(Event::Text(t)) if drin => titel.push_str(&t),
            Ok(Event::GeneralRef(g)) if drin => titel.push_str(&referenz(&g)),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    crate::titel_saeubern(&titel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorlagen_erben() {
        let a = |ausgeblendet, weiss| Aussehen { ausgeblendet, weiss, ..Aussehen::default() };
        let mut v = Vorlagen::default();
        v.0.insert("Basis".into(), (a(Some(true), Some(true)), None));
        v.0.insert("Mitte".into(), (a(None, Some(false)), Some("Basis".into())));
        v.0.insert("Oben".into(), (a(Some(false), None), Some("Mitte".into())));
        // Ein Kreis in den Verweisen.
        v.0.insert("Kreis".into(), (a(None, Some(true)), Some("Kreis".into())));
        assert_eq!(v.aussehen("Mitte"), a(Some(true), Some(false)));
        assert_eq!(v.aussehen("Oben"), a(Some(false), Some(false)));
        assert_eq!(v.aussehen("Kreis"), a(None, Some(true)));
        assert_eq!(v.aussehen("Fehlt"), Aussehen::default());
    }

    #[test]
    fn weiss_auf_dunklem_grund_ist_sichtbar() {
        assert_eq!(dunkle_farbe("1F3864"), Some(true));
        assert_eq!(dunkle_farbe("#5b9bd5"), Some(true));
        assert_eq!(dunkle_farbe("FFFF00"), Some(false));
        assert_eq!(dunkle_farbe("ffffff"), Some(false));
        for keine in ["auto", "transparent", "", "ä1F38", "12345"] {
            assert_eq!(dunkle_farbe(keine), None, "{keine}");
        }
        assert!(Aussehen { weiss: Some(true), ..Default::default() }.unsichtbar());
        assert!(!Aussehen { weiss: Some(true), dunkel: Some(true), ..Default::default() }.unsichtbar());
        assert!(Aussehen { ausgeblendet: Some(true), dunkel: Some(true), ..Default::default() }.unsichtbar());
    }
}
