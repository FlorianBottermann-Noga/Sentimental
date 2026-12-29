//! Die Schrift der App, der Berichte und der Bilder: Open Sans (OFL-1.1, siehe `schriften/`).
//!
//! In Wortwolke und Tacho werden Buchstaben als Pfade ins SVG geschrieben. So sehen die Bilder in der App, im HTML- und
//! PDF-Bericht und als PNG gleich aus, ohne dass auf dem Rechner eine Schrift installiert sein
//! muss. Jede Glyphe steht einmal in `<defs>` und wird mit `<use>` wiederverwendet.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::sync::OnceLock;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// Alle eingebauten Schnitte von Open Sans (für Typst: Berichte, Kurzfassung und Bilder).
pub const OPEN_SANS: [&[u8]; 5] = [
    include_bytes!("../schriften/OpenSans-Regular.ttf"),
    include_bytes!("../schriften/OpenSans-Italic.ttf"),
    include_bytes!("../schriften/OpenSans-SemiBold.ttf"),
    include_bytes!("../schriften/OpenSans-Bold.ttf"),
    include_bytes!("../schriften/OpenSans-ExtraBold.ttf"),
];

/// Die kursiven Schnitte 600, 700 und 800: nur für wertende Wörter der Wortwolke (als Pfade).
pub const OPEN_SANS_KURSIV: [&[u8]; 3] = [
    include_bytes!("../schriften/OpenSans-SemiBoldItalic.ttf"),
    include_bytes!("../schriften/OpenSans-BoldItalic.ttf"),
    include_bytes!("../schriften/OpenSans-ExtraBoldItalic.ttf"),
];

/// Die Schnitte, die als Pfade in SVG-Bilder gehen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Schnitt {
    /// Beschriftungen von Achsen (400)
    Normal,
    /// Beschriftungen und kleine Wörter der Wortwolke (600)
    Halbfett,
    /// Wortwolke (700)
    Fett,
    /// Die größten Wörter der Wortwolke (800)
    Extrafett,
    /// Wertende Wörter der Wortwolke, kursiv (600, 700, 800)
    HalbfettKursiv,
    FettKursiv,
    ExtrafettKursiv,
}

impl Schnitt {
    const ALLE: [Schnitt; 7] = [Schnitt::Normal, Schnitt::Halbfett, Schnitt::Fett, Schnitt::Extrafett, Schnitt::HalbfettKursiv, Schnitt::FettKursiv, Schnitt::ExtrafettKursiv];

    fn daten(self) -> &'static [u8] {
        match self {
            Schnitt::Normal => OPEN_SANS[0],
            Schnitt::Halbfett => OPEN_SANS[2],
            Schnitt::Fett => OPEN_SANS[3],
            Schnitt::Extrafett => OPEN_SANS[4],
            Schnitt::HalbfettKursiv => OPEN_SANS_KURSIV[0],
            Schnitt::FettKursiv => OPEN_SANS_KURSIV[1],
            Schnitt::ExtrafettKursiv => OPEN_SANS_KURSIV[2],
        }
    }
    fn kuerzel(self) -> char {
        match self {
            Schnitt::Normal => 'n',
            Schnitt::Halbfett => 'h',
            Schnitt::Fett => 'f',
            Schnitt::Extrafett => 'x',
            Schnitt::HalbfettKursiv => 'H',
            Schnitt::FettKursiv => 'F',
            Schnitt::ExtrafettKursiv => 'X',
        }
    }
    /// Derselbe Schnitt kursiv (normal wird halbfett kursiv, den eigenen Schnitt gibt es hier nicht).
    pub fn kursiv(self) -> Schnitt {
        match self {
            Schnitt::Normal | Schnitt::Halbfett | Schnitt::HalbfettKursiv => Schnitt::HalbfettKursiv,
            Schnitt::Fett | Schnitt::FettKursiv => Schnitt::FettKursiv,
            Schnitt::Extrafett | Schnitt::ExtrafettKursiv => Schnitt::ExtrafettKursiv,
        }
    }
}

fn schrift(schnitt: Schnitt) -> &'static Face<'static> {
    static SCHRIFTEN: [OnceLock<Face<'static>>; 7] = [const { OnceLock::new() }; 7];
    let nr = Schnitt::ALLE.iter().position(|s| *s == schnitt).expect("Jeder Schnitt steht in ALLE.");
    SCHRIFTEN[nr].get_or_init(|| Face::parse(schnitt.daten(), 0).expect("Die eingebaute Schrift lässt sich lesen."))
}

/// Schrifteinheiten je Geviert (Schriftgröße 1 entspricht so vielen Einheiten; gleich für alle Schnitte).
pub fn einheiten() -> f64 {
    f64::from(schrift(Schnitt::Fett).units_per_em())
}

/// Ein gesetztes Wort in Schrifteinheiten: Grundlinie bei y = 0, y wächst nach oben.
#[derive(Clone, Debug, PartialEq)]
pub struct Lauf {
    pub schnitt: Schnitt,
    /// Glyphe und ihr Abstand vom Wortanfang.
    pub glyphen: Vec<(GlyphId, f64)>,
    /// Breite bis zum Ende der letzten Glyphe.
    pub breite: f64,
    /// Höchster Punkt über der Grundlinie.
    pub oben: f64,
    /// Tiefster Punkt (negativ unter der Grundlinie).
    pub unten: f64,
}

/// Setzt ein Wort. Zeichen, die die Schrift nicht kennt, werden zu „?“.
pub fn lauf(schnitt: Schnitt, text: &str) -> Lauf {
    lauf_gesperrt(schnitt, text, 0.0)
}

/// Setzt ein Wort mit veränderter Laufweite: `sperrung` in Geviert je Buchstabenabstand
/// (negativ rückt die Buchstaben zusammen, wie es große Schriftgrade brauchen).
pub fn lauf_gesperrt(schnitt: Schnitt, text: &str, sperrung: f64) -> Lauf {
    let f = schrift(schnitt);
    let zusatz = sperrung * f64::from(f.units_per_em());
    let ersatz = f.glyph_index('?').unwrap_or(GlyphId(0));
    let (mut x, mut oben, mut unten) = (0.0f64, 0.0f64, 0.0f64);
    let mut glyphen = Vec::with_capacity(text.len());
    for c in text.chars() {
        let g = f.glyph_index(c).unwrap_or(ersatz);
        if let Some(b) = f.glyph_bounding_box(g) {
            oben = oben.max(f64::from(b.y_max));
            unten = unten.min(f64::from(b.y_min));
        }
        glyphen.push((g, x));
        x += f64::from(f.glyph_hor_advance(g).unwrap_or(0)) + zusatz;
    }
    // Die Sperrung gilt zwischen den Buchstaben, nicht nach dem letzten.
    if !glyphen.is_empty() {
        x -= zusatz;
    }
    Lauf { schnitt, glyphen, breite: x, oben, unten }
}

/// Schreibt Umrisse als SVG-Pfad in Schrifteinheiten (y nach oben, gespiegelt wird beim Setzen).
struct Pfad(String);

impl OutlineBuilder for Pfad {
    fn move_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "M{x} {y}");
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "L{x} {y}");
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let _ = write!(self.0, "Q{x1} {y1} {x} {y}");
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let _ = write!(self.0, "C{x1} {y1} {x2} {y2} {x} {y}");
    }
    fn close(&mut self) {
        self.0.push('Z');
    }
}

/// Sammelt die benutzten Glyphen eines Bildes und schreibt sie einmal als `<defs>`.
pub struct Glyphen {
    /// Vorsilbe der IDs, damit mehrere Bilder in einem HTML-Dokument sich nicht stören.
    vorsilbe: &'static str,
    benutzt: BTreeSet<(Schnitt, u16)>,
}

impl Glyphen {
    pub fn neu(vorsilbe: &'static str) -> Self {
        Glyphen { vorsilbe, benutzt: BTreeSet::new() }
    }

    /// Ein Wort als SVG-Gruppe. `(x, y)` ist der Anfang der Grundlinie, `groesse` die
    /// Schriftgröße in Bildeinheiten; `gedreht` setzt das Wort von unten nach oben.
    /// `zusatz` kommt unverändert in das `<g>`-Element (Klasse, Füllung).
    pub fn wort(&mut self, l: &Lauf, (x, y): (f64, f64), groesse: f64, gedreht: bool, zusatz: &str, innen: &str) -> String {
        let s = groesse / einheiten();
        let drehung = if gedreht { " rotate(-90)" } else { "" };
        let mut aus = format!(r#"<g{zusatz} transform="translate({x:.2} {y:.2}){drehung} scale({s:.5} {:.5})">{innen}"#, -s);
        let f = schrift(l.schnitt);
        for (g, dx) in &l.glyphen {
            if f.outline_glyph(*g, &mut Pfad(String::new())).is_none() {
                continue; // Leerzeichen und andere Glyphen ohne Umriss
            }
            self.benutzt.insert((l.schnitt, g.0));
            let _ = write!(aus, r##"<use href="#{}{}{}" x="{dx}"/>"##, self.vorsilbe, l.schnitt.kuerzel(), g.0);
        }
        aus.push_str("</g>");
        aus
    }

    /// Die Umrisse aller benutzten Glyphen.
    pub fn defs(&self) -> String {
        let mut aus = String::from("<defs>");
        for &(schnitt, g) in &self.benutzt {
            let mut p = Pfad(String::new());
            if schrift(schnitt).outline_glyph(GlyphId(g), &mut p).is_some() {
                let _ = write!(aus, r#"<path id="{}{}{g}" d="{}"/>"#, self.vorsilbe, schnitt.kuerzel(), p.0);
            }
        }
        aus.push_str("</defs>");
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn woerter_setzen() {
        let a = lauf(Schnitt::Fett, "Bibliothek");
        assert_eq!(a.glyphen.len(), 10);
        assert!(a.breite > 0.0 && a.oben > 0.0 && a.unten <= 0.0);
        // Breiter mit mehr Buchstaben, Umlaute und ß sind in der Schrift.
        assert!(lauf(Schnitt::Fett, "Bibliotheken").breite > a.breite);
        let u = lauf(Schnitt::Fett, "Größe");
        assert!(u.glyphen.iter().all(|(g, _)| g.0 != schrift(Schnitt::Fett).glyph_index('?').unwrap().0));
        // Halbfett ist schmaler als fett.
        assert!(lauf(Schnitt::Halbfett, "Bibliothek").breite < a.breite);
    }

    #[test]
    fn glyphen_einmal_in_defs() {
        let mut g = Glyphen::neu("t-");
        let l = lauf(Schnitt::Fett, "Anna");
        let svg = g.wort(&l, (10.0, 20.0), 12.0, false, r#" class="x""#, "");
        assert_eq!(svg.matches("<use ").count(), 4);
        let defs = g.defs();
        assert_eq!(defs.matches("<path ").count(), 3); // A, n, a
        assert!(svg.starts_with(r#"<g class="x" transform="translate(10.00 20.00) scale("#));
        let gedreht = g.wort(&l, (0.0, 0.0), 12.0, true, "", "");
        assert!(gedreht.contains("rotate(-90)"));
        // Leerzeichen haben keinen Umriss und erzeugen kein <use>.
        assert_eq!(g.wort(&lauf(Schnitt::Fett, "a b"), (0.0, 0.0), 10.0, false, "", "").matches("<use ").count(), 2);
        // Derselbe Buchstabe in zwei Schnitten steht zweimal in den Umrissen.
        g.wort(&lauf(Schnitt::Halbfett, "A"), (0.0, 0.0), 10.0, false, "", "");
        assert_eq!(g.defs().matches("<path ").count(), 5); // A, n, a, b fett und A halbfett
    }
}
