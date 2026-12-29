//! Stimmungstacho: der Stimmungssaldo als Zeiger auf einem Halbkreis von Kritik bis Lob.
//!
//! - Der Zeiger zeigt den Saldo (Anteil positiv minus Anteil negativ, −1 bis +1).
//! - Der Bogen außen zeigt sein 95-%-Intervall (MOVER, wie überall in der App).
//! - Das Gesicht folgt derselben Regel wie die Schlagzeile ([`Tendenz`]): lächelnd nur, wenn
//!   das Lob deutlich überwiegt, traurig nur, wenn die Kritik deutlich überwiegt, sonst
//!   neutral. Es sagt also nie mehr, als die Daten hergeben.
//! - Keine Note und keine Zahl im Bild: Wert und Intervall stehen als Text daneben.

use crate::bericht::anzahl;
use crate::modell::{Kennzahlen, Klasse, Tendenz};
use crate::schrift::{self, Glyphen};
use crate::statistik::{mit_vorzeichen, saldo_intervall};
use std::f64::consts::PI;
use std::fmt::Write;

/// Maße des Bildes.
pub const BREITE: f64 = 228.0;
pub const HOEHE: f64 = 136.0;
const CX: f64 = 114.0;
const CY: f64 = 114.0;
/// Außen- und Innenradius des Bands, Radius des Intervallbogens, Radius des Gesichts.
const AUSSEN: f64 = 100.0;
const INNEN: f64 = 79.0;
const BOGEN: f64 = 107.0;
const GESICHT: f64 = 17.0;

/// Farben der fünf Felder von negativ bis positiv (Klassenfarben, außen kräftig).
const FELDER: [&str; 5] = ["#e4572e", "#f2a88f", "#d5dae0", "#8fd0b9", "#1a9e77"];
const TEXT: &str = "#1d2430";
const LEISE: &str = "#5b6573";

/// Winkel eines Saldos: −1 links (π), 0 oben (π/2), +1 rechts (0).
fn winkel(saldo: f64) -> f64 {
    PI * (1.0 - (saldo.clamp(-1.0, 1.0) + 1.0) / 2.0)
}

fn punkt(phi: f64, r: f64) -> (f64, f64) {
    (CX + r * phi.cos(), CY - r * phi.sin())
}

/// Das Feld `i` des Bands als Ringstück zwischen zwei Winkeln (`von` > `bis`, im Uhrzeigersinn von links nach rechts).
fn ringstueck(i: usize, von: f64, bis: f64, farbe: &str) -> String {
    let (a, b) = (punkt(von, AUSSEN), punkt(bis, AUSSEN));
    let (c, d) = (punkt(bis, INNEN), punkt(von, INNEN));
    format!(
        r#"<path d="M{:.2} {:.2}A{AUSSEN} {AUSSEN} 0 0 1 {:.2} {:.2}L{:.2} {:.2}A{INNEN} {INNEN} 0 0 0 {:.2} {:.2}Z" class="feld-{i}" fill="{farbe}"/>"#,
        a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1
    )
}

/// Saldo und 95-%-Intervall aus Kennzahlen (`None`, wenn nichts bewertbar war).
pub fn werte(k: &Kennzahlen) -> Option<(f64, f64, f64)> {
    let saldo = k.saldo?;
    let (u, o) = saldo_intervall(anzahl(k, Klasse::Positiv), anzahl(k, Klasse::Negativ), k.bewertbar);
    Some((saldo, u, o))
}

/// Saldo und Intervall als Text: („+0,25“, „−0,05 bis +0,52“), Grenzen nach außen gerundet.
pub fn texte(k: &Kennzahlen) -> Option<(String, String)> {
    let (s, u, o) = werte(k)?;
    Some((mit_vorzeichen(s), format!("{} bis {}", mit_vorzeichen((u * 100.0 + 1e-9).floor() / 100.0), mit_vorzeichen((o * 100.0 - 1e-9).ceil() / 100.0))))
}

/// Der Tacho als SVG. `vorsilbe` hält die IDs der Glyphen eindeutig.
pub fn svg(k: &Kennzahlen, vorsilbe: &'static str) -> String {
    let w = werte(k);
    let mut s = String::new();
    // Fünf gleich breite Felder mit kleinen Lücken (2 Einheiten am Außenrand).
    let luecke = 1.0 / AUSSEN;
    for (i, farbe) in FELDER.iter().enumerate() {
        let von = PI * (1.0 - i as f64 / 5.0) - if i == 0 { 0.0 } else { luecke };
        let bis = PI * (1.0 - (i + 1) as f64 / 5.0) + if i == 4 { 0.0 } else { luecke };
        s.push_str(&ringstueck(i, von, bis, if w.is_some() { farbe } else { "#e3e7ec" }));
    }
    let mut beschreibung = String::from("Stimmungstacho");
    if let (Some((saldo, u, o)), Some((wert, intervall))) = (w, texte(k)) {
        // Intervall als Bogen außen mit kurzen Enden.
        let (pu, po) = (winkel(u), winkel(o));
        let (a, b) = (punkt(pu, BOGEN), punkt(po, BOGEN));
        let _ = write!(
            s,
            r#"<g class="klammer" stroke="{LEISE}" stroke-width="2.4" fill="none" stroke-linecap="round"><path d="M{:.2} {:.2}A{BOGEN} {BOGEN} 0 0 1 {:.2} {:.2}"/>"#,
            a.0, a.1, b.0, b.1
        );
        for phi in [pu, po] {
            let (i, j) = (punkt(phi, BOGEN - 4.0), punkt(phi, BOGEN + 4.0));
            let _ = write!(s, r#"<path d="M{:.2} {:.2}L{:.2} {:.2}"/>"#, i.0, i.1, j.0, j.1);
        }
        s.push_str("</g>");
        // Zeiger vom Gesicht nach außen.
        let phi = winkel(saldo);
        let (i, j) = (punkt(phi, GESICHT + 3.0), punkt(phi, AUSSEN - 3.0));
        let _ = write!(s, r#"<path class="nadel" d="M{:.2} {:.2}L{:.2} {:.2}" stroke="{TEXT}" stroke-width="3.6" stroke-linecap="round"/>"#, i.0, i.1, j.0, j.1);
        let _ = write!(beschreibung, ": {}. Zeiger bei {wert} auf einer Skala von −1 (nur Kritik) bis +1 (nur Lob), Spanne {intervall}.", k.tendenz.schlagzeile());
    } else {
        beschreibung.push_str(": Nichts einzuordnen.");
    }
    // Gesicht nach der Tendenz.
    let mund = match k.tendenz {
        Tendenz::Positiv => format!("M{} {}Q{CX} {} {} {}", CX - 7.5, CY + 4.5, CY + 11.5, CX + 7.5, CY + 4.5),
        Tendenz::Negativ => format!("M{} {}Q{CX} {} {} {}", CX - 7.5, CY + 9.5, CY + 2.5, CX + 7.5, CY + 9.5),
        Tendenz::Ausgeglichen | Tendenz::Offen => format!("M{} {}L{} {}", CX - 7.0, CY + 7.0, CX + 7.0, CY + 7.0),
    };
    let fuellung = if k.tendenz == Tendenz::Offen { "#e3e7ec" } else { "#ffd166" };
    let _ = write!(
        s,
        r#"<g class="gesicht" stroke="{TEXT}" stroke-linecap="round"><circle cx="{CX}" cy="{CY}" r="{GESICHT}" fill="{fuellung}" stroke-width="1.6"/><circle cx="{}" cy="{}" r="1.9" fill="{TEXT}" stroke="none"/><circle cx="{}" cy="{}" r="1.9" fill="{TEXT}" stroke="none"/><path d="{mund}" fill="none" stroke-width="2"/></g>"#,
        CX - 6.0,
        CY - 4.5,
        CX + 6.0,
        CY - 4.5
    );
    // Beschriftung an den Enden des Bands.
    let mut glyphen = Glyphen::neu(vorsilbe);
    let em = schrift::einheiten();
    for (wort, mitte) in [("Kritik", CX - (AUSSEN + INNEN) / 2.0), ("Lob", CX + (AUSSEN + INNEN) / 2.0)] {
        let l = schrift::lauf(schrift::Schnitt::Halbfett, wort);
        let groesse = 12.0;
        s.push_str(&glyphen.wort(&l, (mitte - l.breite / em * groesse / 2.0, CY + 17.0), groesse, false, &format!(r#" class="beschriftung" fill="{LEISE}""#), ""));
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" class="tacho" viewBox="0 0 {BREITE} {HOEHE}" role="img" aria-label="{beschreibung}"><title>{beschreibung}</title>{}{s}</svg>"#,
        glyphen.defs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statistik::kennzahlen;

    fn k(pos: usize, neu: usize, neg: usize) -> Kennzahlen {
        let mut v = vec![Klasse::Positiv; pos];
        v.extend(vec![Klasse::Neutral; neu]);
        v.extend(vec![Klasse::Negativ; neg]);
        kennzahlen(v)
    }

    #[test]
    fn winkel_und_werte() {
        assert!((winkel(-1.0) - PI).abs() < 1e-12 && winkel(1.0).abs() < 1e-12 && (winkel(0.0) - PI / 2.0).abs() < 1e-12);
        let (s, u, o) = werte(&k(30, 10, 10)).unwrap();
        assert!((s - 0.4).abs() < 1e-9 && u < s && s < o);
        assert!(werte(&k(0, 0, 0)).is_none() && texte(&k(0, 0, 0)).is_none());
        let (w, i) = texte(&k(30, 10, 10)).unwrap();
        assert_eq!(w, "+0,40");
        assert!(i.contains(" bis +0,"), "{i}");
    }

    #[test]
    fn gesicht_folgt_der_schlagzeile() {
        // Deutlich positiv: Lächeln (Mund nach unten gewölbt: Kontrollpunkt tiefer als die Enden).
        let a = k(40, 5, 5);
        assert_eq!(a.tendenz, Tendenz::Positiv);
        let svg = svg(&a, "t-");
        assert!(svg.contains(&format!("Q{CX} {}", CY + 11.5)));
        assert!(svg.contains("Mehr Lob als Kritik"));
        assert!(svg.contains("class=\"nadel\"") && svg.contains("class=\"klammer\""));
        // Wenige Abschnitte, Saldo positiv, aber kein deutlicher Unterschied: neutral.
        let b = k(3, 1, 2);
        assert_eq!(b.tendenz, Tendenz::Ausgeglichen);
        let svg = super::svg(&b, "t-");
        assert!(svg.contains(&format!("L{} {}", CX + 7.0, CY + 7.0)) && svg.contains("Kein deutlicher Unterschied"));
        // Deutlich negativ: traurig.
        assert!(super::svg(&k(2, 5, 40), "t-").contains(&format!("Q{CX} {}", CY + 2.5)));
        // Nichts bewertbar: kein Zeiger, graues Gesicht.
        let leer = super::svg(&k(0, 0, 0), "t-");
        assert!(!leer.contains("class=\"nadel\"") && leer.contains("Nichts einzuordnen") && leer.contains("#e3e7ec"));
        assert!(!leer.contains("NaN"));
    }
}
