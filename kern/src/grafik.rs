//! Kleine Grafiken für Berichte, Kurzfassung und Bilder (SVG ohne Text).
//!
//! Dieselben Bilder stehen im HTML-Bericht (dort färbt CSS sie im dunklen Modus um, deshalb hat
//! jedes Teil eine Klasse) und im PDF (Typst liest nur die Farbattribute). Text steht nie im
//! Bild, sondern daneben: So bleibt er durchsuchbar, übersetzbar und in Open Sans gesetzt.

use crate::bericht::{farbe, STAPEL};
use crate::modell::Klasse;
use serde::Serialize;
use std::fmt::Write;

/// Linien und Spuren (hell), im dunklen Modus per CSS überschrieben.
const SPUR: &str = "#e3e7ec";
const LEISE: &str = "#5b6573";

/// Kurzname einer Klasse für CSS-Klassen (`f-pos` färbt eine Fläche, `s-pos` einen Strich).
pub fn kuerzel(k: Klasse) -> &'static str {
    match k {
        Klasse::Positiv => "pos",
        Klasse::Neutral => "neu",
        Klasse::Negativ => "neg",
        Klasse::Gemischt => "gem",
        Klasse::NichtBeurteilbar => "nb",
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Ein Anteil als Reihe aus zehn Feldern („etwa 5 von 10“), gefüllt bis zum genauen Anteil,
/// darunter eine Klammer für das 95-%-Intervall. Gleiche Skala für Füllung und Klammer: ein
/// Feld ist ein Zehntel.
pub fn zehner(k: Klasse, anteil: f64, unten: f64, oben: f64, beschreibung: &str) -> String {
    let (feld, luecke) = (18.0, 2.0);
    let mut s = String::new();
    for i in 0..10 {
        let x = f64::from(i) * (feld + luecke);
        let _ = write!(s, r#"<rect class="spur" x="{x}" y="0" width="{feld}" height="10" rx="3" fill="{SPUR}"/>"#);
        let w = (anteil.clamp(0.0, 1.0) * 200.0 - x).clamp(0.0, feld);
        if w > 0.05 {
            let _ = write!(s, r#"<rect class="f-{}" x="{x}" y="0" width="{w:.2}" height="10" rx="{:.2}" fill="{}"/>"#, kuerzel(k), (w / 2.0).min(3.0), farbe(k));
        }
    }
    let (u, o) = (unten.clamp(0.0, 1.0) * 200.0, oben.clamp(0.0, 1.0) * 200.0);
    let (u, o) = (u.clamp(0.75, 199.25), o.clamp(0.75, 199.25));
    let _ = write!(s, r#"<path class="klammer" d="M{u:.2} 15V23M{u:.2} 19H{o:.2}M{o:.2} 15V23" fill="none" stroke="{LEISE}" stroke-width="1.5" stroke-linecap="round"/>"#);
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" class="zehner" viewBox="0 0 200 24" role="img" aria-label="{}"><title>{0}</title>{s}</svg>"#, esc(beschreibung))
}

/// Gestapelter Balken aus Anzahlen je Klasse (Reihenfolge wie übergeben), Teile durch schmale
/// Lücken getrennt. Ohne Anzahlen eine leere Spur.
pub fn balken(teile: &[(Klasse, usize)], breite: f64, hoehe: f64, beschreibung: &str) -> String {
    let gesamt: usize = teile.iter().map(|(_, n)| n).sum();
    let luecke = 2.0;
    let mut s = String::new();
    let sichtbar: Vec<&(Klasse, usize)> = teile.iter().filter(|(_, n)| *n > 0).collect();
    let r = (hoehe / 2.0).min(4.0);
    if gesamt == 0 {
        let _ = write!(s, r#"<rect class="spur" width="{breite}" height="{hoehe}" rx="{r}" fill="{SPUR}"/>"#);
    } else {
        let platz = breite - luecke * (sichtbar.len() as f64 - 1.0);
        let mut x = 0.0;
        for (k, n) in sichtbar {
            let w = (*n as f64 / gesamt as f64 * platz).max(0.5);
            let _ = write!(
                s,
                r#"<rect class="f-{}" x="{x:.2}" width="{w:.2}" height="{hoehe}" rx="{:.2}" fill="{}"><title>{}: {n}</title></rect>"#,
                kuerzel(*k),
                r.min(w / 2.0),
                farbe(*k),
                crate::erzaehlung::bezeichnung(*k)
            );
            x += w + luecke;
        }
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" class="balken" viewBox="0 0 {breite} {hoehe}" preserveAspectRatio="none" role="img" aria-label="{}">{s}</svg>"#,
        esc(beschreibung)
    )
}

/// Verlauf einer Quelle: je Feld die Klassen seiner Abschnitte übereinander (siehe
/// [`crate::bericht::verlauf_felder`]). Bis 120 Felder mit schmalen Lücken.
pub fn streifen(felder: &[Vec<Klasse>], beschreibung: &str) -> String {
    let (breite, hoehe) = (640.0, 18.0);
    let n = felder.len().max(1) as f64;
    let w = breite / n;
    let luecke = if felder.len() <= 120 { (w * 0.12).clamp(0.0, 2.0) } else { 0.0 };
    let mut s = String::new();
    for (i, f) in felder.iter().enumerate() {
        let mut y = 0.0;
        for k in STAPEL {
            let h = f.iter().filter(|x| **x == k).count() as f64 / f.len().max(1) as f64 * hoehe;
            if h > 0.0 {
                let breite_feld = if luecke > 0.0 { w - luecke } else { w + 0.05 };
                let _ = write!(s, r#"<rect class="f-{}" x="{:.3}" y="{y:.3}" width="{breite_feld:.3}" height="{h:.3}" fill="{}"/>"#, kuerzel(k), i as f64 * w, farbe(k));
                y += h;
            }
        }
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" class="streifen" viewBox="0 0 {breite} {hoehe}" preserveAspectRatio="none" role="img" aria-label="{}">{s}</svg>"#,
        esc(beschreibung)
    )
}

/// Woher eine Quelle stammt, als Symbol auf ihrer Karte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Symbol {
    Webseite,
    Dokument,
    Tabelle,
    Bild,
    Audio,
    Video,
    /// Eingetippt oder eingefügt.
    Text,
}

/// Das Symbol als kleines Strichbild (24 × 24).
pub fn symbol(s: Symbol) -> String {
    let innen = match s {
        Symbol::Webseite => r#"<circle cx="12" cy="12" r="8.5"/><ellipse cx="12" cy="12" rx="3.6" ry="8.5"/><path d="M3.5 12h17M5 7.5h14M5 16.5h14"/>"#,
        Symbol::Dokument => r#"<path d="M6 3.5h8l4 4v13H6z"/><path d="M14 3.5v4h4M9 11.5h6M9 14.5h6M9 17.5h4"/>"#,
        Symbol::Tabelle => r#"<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M3.5 9.7h17M3.5 14.3h17M9.5 5v14"/>"#,
        Symbol::Bild => r#"<rect x="3.5" y="5" width="17" height="14" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M4 17.5l5-4.5 3.5 3 3-2.5 4.5 4"/>"#,
        Symbol::Audio => r#"<path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 10.5v3"/>"#,
        Symbol::Video => r#"<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M10.2 9.2v5.6l4.6-2.8z"/>"#,
        Symbol::Text => r#"<path d="M5 7h14M5 11h14M5 15h10M5 19h6"/>"#,
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" class="symbol" viewBox="0 0 24 24" aria-hidden="true"><g class="symbol-strich" fill="none" stroke="{LEISE}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{innen}</g></svg>"#
    )
}

/// Bild zu einem Schritt der Erklärung (1: zerlegen, 2: einordnen, 3: auszählen), 96 × 56.
pub fn schritt(nr: usize) -> String {
    let pos = farbe(Klasse::Positiv);
    let neu = farbe(Klasse::Neutral);
    let neg = farbe(Klasse::Negativ);
    let innen = match nr {
        // Ein Text wird zu einzelnen Textstellen.
        1 => format!(
            r#"<g class="f-spur" fill="{SPUR}"><rect x="4" y="8" width="30" height="40" rx="5"/></g><g class="f-leise" fill="{LEISE}"><rect x="9" y="15" width="20" height="3" rx="1.5"/><rect x="9" y="22" width="16" height="3" rx="1.5"/><rect x="9" y="29" width="20" height="3" rx="1.5"/><rect x="9" y="36" width="12" height="3" rx="1.5"/></g><path class="klammer" d="M40 28h10m-4-4 4 4-4 4" fill="none" stroke="{LEISE}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><g class="f-spur" fill="{SPUR}"><rect x="58" y="9" width="34" height="10" rx="5"/><rect x="58" y="23" width="28" height="10" rx="5"/><rect x="58" y="37" width="34" height="10" rx="5"/></g>"#
        ),
        // Jede Textstelle bekommt eine Farbe, markiert ist der Beleg.
        2 => format!(
            r#"<g class="f-spur" fill="{SPUR}"><rect x="6" y="9" width="84" height="10" rx="5"/><rect x="6" y="23" width="84" height="10" rx="5"/><rect x="6" y="37" width="84" height="10" rx="5"/></g><rect class="f-pos" x="30" y="9" width="34" height="10" rx="5" fill="{pos}"/><rect class="f-neu" x="6" y="23" width="84" height="10" rx="5" fill="{neu}" opacity=".45"/><rect class="f-neg" x="44" y="37" width="40" height="10" rx="5" fill="{neg}"/>"#
        ),
        // Auszählen, mit Spanne.
        _ => format!(
            r#"<path class="klammer" d="M6 50h84" stroke="{SPUR}" stroke-width="2" stroke-linecap="round"/><rect class="f-pos" x="16" y="20" width="16" height="28" rx="3" fill="{pos}"/><rect class="f-neu" x="40" y="34" width="16" height="14" rx="3" fill="{neu}"/><rect class="f-neg" x="64" y="27" width="16" height="21" rx="3" fill="{neg}"/><path class="klammer" d="M24 12v16M20 12h8M20 28h8M72 20v14M68 20h8M68 34h8" fill="none" stroke="{LEISE}" stroke-width="1.6" stroke-linecap="round"/>"#
        ),
    };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" class="schritt" viewBox="0 0 96 56" aria-hidden="true">{innen}</svg>"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zehner_fuellt_bis_zum_anteil() {
        let s = zehner(Klasse::Positiv, 0.46, 0.31, 0.62, "Lob <etwa 5>");
        // Vier volle Felder und ein angefangenes (0,46 · 200 = 92: Feld ab 80, 12 breit).
        assert_eq!(s.matches(r#"class="f-pos""#).count(), 5, "{s}");
        assert!(s.contains(r#"x="80" y="0" width="12.00""#), "{s}");
        assert!(s.contains("M62.00 15V23") && s.contains("H124.00"), "Klammer von 0,31 bis 0,62: {s}");
        assert!(s.contains("Lob &lt;etwa 5&gt;"));
        // Leer und voll.
        assert_eq!(zehner(Klasse::Negativ, 0.0, 0.0, 0.1, "x").matches("f-neg").count(), 0);
        assert_eq!(zehner(Klasse::Negativ, 1.0, 0.9, 1.0, "x").matches("f-neg").count(), 10);
    }

    #[test]
    fn balken_und_streifen() {
        let b = balken(&[(Klasse::Positiv, 3), (Klasse::Neutral, 0), (Klasse::Negativ, 1)], 400.0, 12.0, "Verteilung");
        assert_eq!(b.matches("<rect").count(), 2);
        assert!(b.contains("<title>Lob: 3</title>") && b.contains("<title>Kritik: 1</title>"), "{b}");
        assert!(balken(&[], 100.0, 8.0, "leer").contains(r#"class="spur""#));
        let s = streifen(&[vec![Klasse::Positiv], vec![Klasse::Negativ, Klasse::Neutral]], "Verlauf");
        assert_eq!(s.matches("<rect").count(), 3);
        assert!(!s.contains("NaN"));
    }

    #[test]
    fn symbole_und_schritte_sind_svg() {
        for s in [Symbol::Webseite, Symbol::Dokument, Symbol::Tabelle, Symbol::Bild, Symbol::Audio, Symbol::Video, Symbol::Text] {
            assert!(symbol(s).starts_with("<svg") && symbol(s).ends_with("</svg>"));
        }
        for nr in 1..=3 {
            assert!(schritt(nr).contains("viewBox=\"0 0 96 56\""));
        }
    }
}
