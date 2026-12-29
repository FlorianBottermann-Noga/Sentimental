//! Das Zeitbild als SVG: der Verlauf über die Zeit und darunter, woher er kommt.
//!
//! Je Zeitraum zeigt ein Balken nach oben den Anteil Lob und einer nach unten den Anteil Kritik,
//! mit dem 95-%-Intervall als feinem Strich. Zeiträume mit wenigen Textstellen sind blass. Wo
//! lange nichts liegt, ist die Achse sichtbar unterbrochen ([`crate::zeit`]); ein Stichtag steht
//! als gestrichelte Linie im Bild. Die Punkte unter der Achse sind die Quellen, eine Linie ist
//! eine Quelle, die über mehrere Zeiträume reicht (etwa eine Tabelle mit Datumsspalte).
//!
//! HTML-Bericht, PDF und App zeigen dasselbe Bild. Alle Beschriftungen sind Umrisse aus Open
//! Sans ([`crate::schrift`]), damit sie überall gleich aussehen.

use crate::bericht::{anteil_von, farbe, mit_intervall, WENIG};
use crate::datum::Datum;
use crate::erzaehlung::Strahlpunkt;
use crate::modell::{Analyse, Klasse, Projekt, Zeitpunkt, Zeitreihe};
use crate::schrift::{self, Glyphen, Lauf, Schnitt};
use std::fmt::Write as _;

const BREITE: f64 = 640.0;
const LINKS: f64 = 60.0;
const RECHTS: f64 = 10.0;
/// Höhe je Richtung (0 bis 100 %).
const HALB: f64 = 84.0;
const PLATZ_MAX: f64 = 104.0;
const LEISE: &str = "#5b6573";
const LINIE: &str = "#e3e7ec";
const TEXT: &str = "#1d2430";
/// Abstand der Quellenpunkte und wie viele Reihen es höchstens gibt.
const PUNKT: f64 = 11.0;
const REIHEN_MAX: usize = 3;
/// So viele Quellen mit mehreren Zeiträumen bekommen eine eigene Linie.
const LINIEN_MAX: usize = 4;
/// Längster Name eines Stichtags im Bild.
const STICHTAG_MAX: usize = 34;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Wo die Plätze der Achse liegen: linker Rand je Zeitpunkt und die Breite eines Platzes.
struct Achse {
    x: Vec<f64>,
    platz: f64,
    luecke: f64,
}

impl Achse {
    fn neu(z: &Zeitreihe) -> Achse {
        let n = z.punkte.len().max(1) as f64;
        let luecken = z.punkte.iter().filter(|p| p.luecke_davor.is_some()).count() as f64;
        let frei = BREITE - LINKS - RECHTS;
        let luecke = if luecken > 0.0 { (frei * 0.35 / luecken).clamp(12.0, 40.0) } else { 0.0 };
        let platz = ((frei - luecken * luecke) / n).min(PLATZ_MAX);
        // Wenige Zeiträume stehen in der Mitte statt links gedrängt.
        let mut pos = LINKS + (frei - n * platz - luecken * luecke) / 2.0;
        let mut x = Vec::with_capacity(z.punkte.len());
        for p in &z.punkte {
            if p.luecke_davor.is_some() {
                pos += luecke;
            }
            x.push(pos);
            pos += platz;
        }
        Achse { x, platz, luecke }
    }

    fn mitte(&self, i: usize) -> f64 {
        self.x[i] + self.platz / 2.0
    }

    /// Zusammenhängende Strecken der Achse (linker und rechter Rand).
    fn strecken(&self, z: &Zeitreihe) -> Vec<(f64, f64)> {
        let mut aus: Vec<(f64, f64)> = Vec::new();
        for (i, p) in z.punkte.iter().enumerate() {
            let ende = self.x[i] + self.platz;
            match aus.last_mut() {
                Some(s) if p.luecke_davor.is_none() => s.1 = ende,
                _ => aus.push((self.x[i], ende)),
            }
        }
        aus
    }

    /// Wo ein Tag auf der Achse liegt, auch vor, nach und zwischen den Strecken.
    fn tag(&self, z: &Zeitreihe, d: &Datum) -> f64 {
        let tag = d.erster();
        let anfang = |p: &Zeitpunkt| chrono::NaiveDate::parse_from_str(&p.von, "%Y-%m-%d").ok();
        for (i, p) in z.punkte.iter().enumerate() {
            let Some(von) = anfang(p) else { continue };
            if tag <= von {
                // Vor diesem Zeitraum: in der Mitte der Unterbrechung, sonst an seinem Rand.
                return if p.luecke_davor.is_some() && tag < von { self.x[i] - self.luecke / 2.0 } else { self.x[i] };
            }
            let bis = crate::zeit::ende(von, z.einheit);
            if tag < bis {
                return self.x[i] + self.platz * (tag - von).num_days() as f64 / (bis - von).num_days().max(1) as f64;
            }
        }
        self.x.last().map_or(LINKS, |x| x + self.platz)
    }
}

/// Setzt Wörter als Umrisse.
struct Setzer {
    glyphen: Glyphen,
    em: f64,
}

impl Setzer {
    fn breite(&self, l: &Lauf, groesse: f64) -> f64 {
        l.breite / self.em * groesse
    }

    /// `anker` 0 = links, 0,5 = mittig, 1 = rechts von `x`.
    fn wort(&mut self, text: &str, (x, y): (f64, f64), groesse: f64, anker: f64, fett: bool) -> String {
        let l = schrift::lauf(if fett { Schnitt::Halbfett } else { Schnitt::Normal }, text);
        let x = x - self.breite(&l, groesse) * anker;
        let (klasse, farbe) = if fett { ("wort", TEXT) } else { ("achse", LEISE) };
        self.glyphen.wort(&l, (x, y), groesse, false, &format!(r#" class="{klasse}" fill="{farbe}""#), "")
    }
}

/// Welche Zeiträume eine Beschriftung bekommen: der erste und letzte jeder Strecke zuerst, dann
/// in gleichem Abstand, was ohne Überlappung passt.
fn beschriftet(z: &Zeitreihe, achse: &Achse, breiten: &[f64]) -> Vec<usize> {
    let n = z.punkte.len();
    let mut reihenfolge = vec![0, n - 1];
    for (i, p) in z.punkte.iter().enumerate() {
        if p.luecke_davor.is_some() {
            reihenfolge.extend([i, i - 1]);
        }
    }
    let breiteste = breiten.iter().copied().fold(0.0, f64::max);
    let schritt = ((breiteste + 12.0) / achse.platz).ceil().max(1.0) as usize;
    reihenfolge.extend((0..n).step_by(schritt));
    let mut gewaehlt: Vec<usize> = Vec::new();
    for i in reihenfolge {
        let frei = gewaehlt.iter().all(|&j| (achse.mitte(i) - achse.mitte(j)).abs() >= (breiten[i] + breiten[j]) / 2.0 + 8.0);
        if frei {
            gewaehlt.push(i);
        }
    }
    gewaehlt.sort_unstable();
    gewaehlt
}

/// Name eines Zeitraums auf der Achse: Tage ohne Jahr („15. Mai“), wenn alle im selben liegen;
/// das Jahr steht dann im Text darüber.
fn kurzname(z: &Zeitreihe, p: &Zeitpunkt) -> String {
    let jahr = |p: &Zeitpunkt| p.von.get(..4).map(str::to_string);
    let selbes = z.punkte.first().and_then(jahr) == z.punkte.last().and_then(jahr);
    match Datum::aus_iso(&p.von) {
        Some(d) if z.einheit == crate::modell::Zeiteinheit::Tag && selbes => d.lang().rsplit_once(' ').map_or_else(|| p.bezeichnung.clone(), |x| x.0.to_string()),
        _ => p.bezeichnung.clone(),
    }
}

/// Der Hinweis zu einem Zeitraum: Bezeichnung, Zahl der Textstellen, Anteile mit Intervall.
pub fn hinweis(p: &Zeitpunkt) -> Vec<String> {
    let k = &p.kennzahlen;
    if k.bewertbar == 0 {
        return vec![p.bezeichnung.clone(), "Keine eingeordneten Textstellen".into()];
    }
    vec![
        p.bezeichnung.clone(),
        format!("{} eingeordnete {}", k.bewertbar, if k.bewertbar == 1 { "Textstelle" } else { "Textstellen" }),
        format!("Lob {}", mit_intervall(&anteil_von(k, Klasse::Positiv))),
        format!("Kritik {}", mit_intervall(&anteil_von(k, Klasse::Negativ))),
    ]
}

/// Das Zeitbild einer Analyse; `None` ohne Verlauf über die Zeit.
pub fn svg(p: &Projekt, a: &Analyse, strahl: &[Strahlpunkt], vorsilbe: &'static str) -> Option<String> {
    let z = a.zeitraum.as_ref().filter(|z| !z.punkte.is_empty())?;
    let stichtag = p.stichtag.as_ref().and_then(|s| Some((s.name.as_str(), Datum::aus_iso(&s.datum)?)));
    let achse = Achse::neu(z);
    let mut w = Setzer { glyphen: Glyphen::neu(vorsilbe), em: schrift::einheiten() };
    let oben = if stichtag.is_some() { 32.0 } else { 10.0 };
    let null = oben + HALB;
    let unten = null + HALB;
    let mut s = String::new();

    // Gitter und Skala.
    for (y, text) in [(oben, Some("100\u{a0}%")), (oben + HALB / 2.0, None), (null, Some("0\u{a0}%")), (null + HALB / 2.0, None), (unten, Some("100\u{a0}%"))] {
        if y != null {
            for (von, bis) in achse.strecken(z) {
                let _ = write!(s, r#"<path class="gitter" d="M{von:.1} {y}H{bis:.1}" stroke="{LINIE}" stroke-width="1"/>"#);
            }
        }
        if let Some(t) = text {
            s.push_str(&w.wort(t, (achse.x[0] - 8.0, y + 3.8), 10.5, 1.0, false));
        }
    }
    for (text, mitte) in [("Lob", oben + HALB / 2.0), ("Kritik", null + HALB / 2.0)] {
        let l = schrift::lauf(Schnitt::Halbfett, text);
        let halb = w.breite(&l, 11.5) / 2.0;
        s.push_str(&w.glyphen.wort(&l, (achse.x[0] - 44.0, mitte + halb), 11.5, true, &format!(r#" class="achse" fill="{LEISE}""#), ""));
    }

    // Balken mit Intervall.
    let balken = (achse.platz * 0.62).clamp(1.0, 34.0);
    for (i, punkt) in z.punkte.iter().enumerate() {
        let k = &punkt.kennzahlen;
        let titel = esc(&hinweis(punkt).join(" · "));
        let _ = write!(
            s,
            r#"<g class="zeitraum" data-i="{i}"><title>{titel}</title><rect x="{:.1}" y="{oben}" width="{:.1}" height="{:.1}" fill="none" pointer-events="all"/>"#,
            achse.x[i],
            achse.platz,
            2.0 * HALB
        );
        if k.bewertbar > 0 {
            let (pos, neg) = (anteil_von(k, Klasse::Positiv), anteil_von(k, Klasse::Negativ));
            let m = achse.mitte(i);
            let x = m - balken / 2.0;
            let _ = write!(s, r#"<g opacity="{}">"#, if k.bewertbar < WENIG { "0.4" } else { "1" });
            for (anteil, klasse, name, hoch) in [(&pos, Klasse::Positiv, "f-pos", -1.0), (&neg, Klasse::Negativ, "f-neg", 1.0)] {
                let h = anteil.anteil * HALB;
                if h >= 0.5 {
                    // Nur das äußere Ende ist gerundet, der Fuß steht auf der Nulllinie.
                    let r = (balken / 2.0).min(3.5).min(h);
                    let (fuss, kopf) = (null, null + hoch * h);
                    let _ = write!(
                        s,
                        r#"<path class="{name}" d="M{x:.2} {fuss}V{:.2}Q{x:.2} {kopf:.2} {:.2} {kopf:.2}H{:.2}Q{:.2} {kopf:.2} {:.2} {:.2}V{fuss}Z" fill="{}"/>"#,
                        kopf - hoch * r,
                        x + r,
                        x + balken - r,
                        x + balken,
                        x + balken,
                        kopf - hoch * r,
                        farbe(klasse)
                    );
                }
                let _ = write!(
                    s,
                    r#"<path class="fein" d="M{m:.2} {:.2}V{:.2}" stroke="{TEXT}" stroke-width="1.2" stroke-linecap="round"/>"#,
                    null + hoch * anteil.unten * HALB,
                    null + hoch * anteil.oben * HALB
                );
            }
            s.push_str("</g>");
        }
        s.push_str("</g>");
    }

    // Nulllinie, unterbrochen, wo die Achse Zeit auslässt.
    let strecken = achse.strecken(z);
    for (von, bis) in &strecken {
        let _ = write!(s, r#"<path class="achse-linie" d="M{von:.1} {null}H{bis:.1}" stroke="{LEISE}" stroke-width="1.2"/>"#);
    }
    for paar in strecken.windows(2) {
        let m = (paar[0].1 + paar[1].0) / 2.0;
        let _ = write!(
            s,
            r#"<path class="achse-linie bruch" d="M{:.1} {}l5 -12M{:.1} {}l5 -12" stroke="{LEISE}" stroke-width="1.4" stroke-linecap="round" fill="none"/>"#,
            m - 5.0,
            null + 6.0,
            m,
            null + 6.0
        );
    }

    // Beschriftung der Zeiträume.
    let zeile = unten + 17.0;
    let namen: Vec<String> = z.punkte.iter().map(|p| kurzname(z, p)).collect();
    let breiten: Vec<f64> = namen.iter().map(|n| w.breite(&schrift::lauf(Schnitt::Normal, n), 11.5)).collect();
    for i in beschriftet(z, &achse, &breiten) {
        let halb = breiten[i] / 2.0;
        let x = achse.mitte(i).clamp(halb.min(BREITE / 2.0), BREITE - halb);
        s.push_str(&w.wort(&namen[i], (x, zeile), 11.5, 0.5, false));
    }

    // Die Quellen: Punkte je Zeitraum, Linien für Quellen über mehrere Zeiträume.
    let mut y = zeile + 16.0;
    let (lang, kurz): (Vec<&Strahlpunkt>, Vec<&Strahlpunkt>) = strahl.iter().filter(|q| q.platz_bis < z.punkte.len()).partition(|q| q.platz_bis > q.platz_von);
    let titel = |q: &Strahlpunkt| esc(&format!("{} · {} · {}", q.titel, q.datum, crate::erzaehlung::textstellen(q.textstellen)));
    for q in lang.iter().take(LINIEN_MAX) {
        let (von, bis) = (achse.mitte(q.platz_von), achse.mitte(q.platz_bis));
        let _ = write!(
            s,
            r#"<g class="quelle"><title>{}</title><path class="achse-linie" d="M{von:.1} {y:.1}H{bis:.1}" stroke="{LEISE}" stroke-width="2"/><circle class="f-leise" cx="{von:.1}" cy="{y:.1}" r="4" fill="{LEISE}"/><circle class="f-leise" cx="{bis:.1}" cy="{y:.1}" r="4" fill="{LEISE}"/></g>"#,
            titel(q)
        );
        y += PUNKT;
    }
    let je_reihe = ((achse.platz - 4.0) / PUNKT).floor().clamp(1.0, 5.0) as usize;
    let mut reihen = 0;
    for i in 0..z.punkte.len() {
        let hier: Vec<&&Strahlpunkt> = kurz.iter().filter(|q| q.platz_von == i).collect();
        let passt = hier.len() <= je_reihe * REIHEN_MAX;
        let zeigen = if passt { hier.len() } else { je_reihe * (REIHEN_MAX - 1) };
        for (reihe, teil) in hier[..zeigen].chunks(je_reihe).enumerate() {
            let x0 = achse.mitte(i) - (teil.len() - 1) as f64 * PUNKT / 2.0;
            for (j, q) in teil.iter().enumerate() {
                let _ = write!(
                    s,
                    r#"<g class="quelle"><title>{}</title><circle class="f-leise" cx="{:.1}" cy="{:.1}" r="4" fill="{LEISE}"/></g>"#,
                    titel(q),
                    x0 + j as f64 * PUNKT,
                    y + reihe as f64 * PUNKT
                );
            }
            reihen = reihen.max(reihe + 1);
        }
        if !passt {
            s.push_str(&w.wort(&format!("+{}", hier.len() - zeigen), (achse.mitte(i), y + (REIHEN_MAX - 1) as f64 * PUNKT + 3.5), 10.5, 0.5, false));
            reihen = REIHEN_MAX;
        }
    }
    if reihen > 0 {
        y += (reihen - 1) as f64 * PUNKT;
    } else if !lang.is_empty() {
        y -= PUNKT;
    }
    let hoehe = y + 8.0;

    // Der Stichtag als gestrichelte Linie mit Namen.
    let mut aria = format!("Anteil Lob und Kritik je {}, {} bis {}", z.einheit.name(), z.punkte[0].bezeichnung, z.punkte[z.punkte.len() - 1].bezeichnung);
    if let Some((name, datum)) = stichtag {
        let x = achse.tag(z, &datum);
        let mut kurzname: String = name.chars().take(STICHTAG_MAX).collect();
        if kurzname.chars().count() < name.chars().count() {
            kurzname = kurzname.trim_end().to_string() + "…";
        }
        let text = format!("{kurzname}, {}", datum.lang());
        let halb = w.breite(&schrift::lauf(Schnitt::Halbfett, &text), 11.5) / 2.0;
        let mitte = x.clamp((LINKS + halb).min(BREITE / 2.0), (BREITE - halb).max(BREITE / 2.0));
        let _ = write!(s, r#"<path class="achse-linie stichtag" d="M{x:.1} {}V{unten}" stroke="{LEISE}" stroke-width="1.4" stroke-dasharray="4 4" fill="none"/>"#, oben - 10.0);
        s.push_str(&w.wort(&text, (mitte, oben - 16.0), 11.5, 0.5, true));
        let _ = write!(aria, "; Stichtag {name}, {}", datum.lang());
    }

    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" class="zeitbild" viewBox="0 0 {BREITE} {hoehe:.1}" role="img" aria-label="{}">{}{s}</svg>"#,
        esc(&aria),
        w.glyphen.defs()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analysieren, erzaehlung, DemoWortliste, QuellenArt};

    fn projekt(quellen: &[(&str, &str, usize)]) -> (Projekt, Analyse) {
        let mut p = Projekt::neu("Zeit").unwrap();
        for (titel, datum, n) in quellen {
            p.quelle_hinzufuegen(QuellenArt::Eingabe, titel, &format!("{titel} war hervorragend. ").repeat(*n), None).unwrap();
            let id = p.quellen.last().unwrap().id.clone();
            p.datum_setzen(&id, datum).unwrap();
        }
        let a = analysieren(&p, &DemoWortliste);
        (p, a)
    }

    fn bild(p: &Projekt, a: &Analyse) -> String {
        svg(p, a, &erzaehlung::erzaehlen(p, a).zeit.unwrap().strahl, "t-").unwrap()
    }

    #[test]
    fn unterbrochene_achse_und_stichtag() {
        let (mut p, a) = projekt(&[("Brief", "1863", 12), ("Rede", "1864", 12), ("Lehrbuch", "2024", 12)]);
        let s = bild(&p, &a);
        assert_eq!(s.matches(r#"class="zeitraum""#).count(), 3);
        assert_eq!(s.matches("bruch").count(), 1, "eine Unterbrechung zwischen 1864 und 2024");
        assert_eq!(s.matches(r#"class="quelle""#).count(), 3);
        assert!(!s.contains("stichtag"));
        p.stichtag_setzen("Gedenken <1963>", "1963").unwrap();
        let s = bild(&p, &a);
        assert!(s.contains("stichtag") && s.contains("Stichtag Gedenken &lt;1963&gt;, 1963"));
        assert_eq!(s.matches("<g").count(), s.matches("</g>").count());
    }

    #[test]
    fn viele_quellen_an_einem_tag_werden_gezaehlt() {
        let mut quellen: Vec<(String, &str, usize)> = (0..30).map(|i| (format!("Q{i}"), "14.05.2026", 1)).collect();
        quellen.push(("Später".into(), "16.05.2026", 3));
        let (p, a) = projekt(&quellen.iter().map(|(t, d, n)| (t.as_str(), *d, *n)).collect::<Vec<_>>());
        let s = bild(&p, &a);
        // 30 Quellen passen nicht: Zwei Reihen Punkte und „+n“.
        assert!(s.matches(r#"class="quelle""#).count() < 31);
        assert!(s.contains("Q0 · 14. Mai 2026 · 1 Textstelle"));
    }

    #[test]
    fn beschriftungen_ueberlappen_nicht() {
        let quellen: Vec<(String, String)> = (0..35).map(|i| (format!("Q{i}"), format!("2026-{:02}-{:02}", 1 + i / 28, 1 + i % 28))).collect();
        let (_, a) = projekt(&quellen.iter().map(|(t, d)| (t.as_str(), d.as_str(), 12)).collect::<Vec<_>>());
        let z = a.zeitraum.unwrap();
        let achse = Achse::neu(&z);
        let breiten = vec![60.0; z.punkte.len()];
        let l = beschriftet(&z, &achse, &breiten);
        assert!(l.contains(&0) && l.contains(&(z.punkte.len() - 1)));
        assert!(l.windows(2).all(|w| achse.mitte(w[1]) - achse.mitte(w[0]) >= 68.0));
    }
}
