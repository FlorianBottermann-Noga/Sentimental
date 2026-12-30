//! Bericht, Kurzfassung und Bilder als Typst-Quelltext; das Crate `sentiment-pdf` setzt daraus
//! PDF, JPEG und PNG.
//!
//! Dieselben Teile in derselben Reihenfolge wie der HTML-Bericht (siehe [`crate::bericht`] und
//! [`crate::erzaehlung`]): die erste Seite erzählt, worum es geht, dann folgt, wie darüber
//! geschrieben wird, dann die Quellen und zuletzt die „Einzelheiten“. Papier lässt sich nicht
//! aufklappen; deshalb beginnen sie auf einer neuen Seite. Gesetzt in Open Sans für A4. Alle Texte
//! aus Quellen und Projekt werden maskiert: Jedes ASCII-Satzzeichen bekommt einen Rückstrich,
//! damit Typst nichts davon als Auszeichnung liest.

use crate::bericht::{
    anteil_von, anzahl, begriffe, ergebnissatz, f1_kurz, farbe, gruppen_hinweis, gruppen_titel, lizenz_adresse, methode, mit_intervall, nach_quelle, quellenangaben,
    saldo_gegenstand, saldo_von, uebereinstimmung_kurz, verlauf_felder, zeit_hinweis, zeit_teile, zeitraum_satz, DATENSATZ_SATZ, GEGENSTAENDE_MAX, WENIG,
};
use crate::erzaehlung::{self, Erzaehlung};
use crate::grafik;
use crate::modell::{Analyse, Beleg, Kennzahlen, Klasse, Projekt, QuellenArt, Zeitreihe};
use crate::statistik::{intervall_prozent, prozent};
use crate::wortwolke::Farbschema;
use std::fmt::Write;

/// Breite des Satzspiegels in Zentimetern (A4 mit 2,2 cm Rand links und rechts).
const BREITE_CM: f64 = 16.6;

/// Text für Typst-Auszeichnung: Satzzeichen maskiert, Zeilenumbrüche als Leerzeichen.
fn t(s: &str) -> String {
    let mut aus = String::with_capacity(s.len() + s.len() / 8);
    for c in s.chars() {
        match c {
            '\n' | '\r' | '\t' => aus.push(' '),
            c if c.is_ascii_punctuation() => {
                aus.push('\\');
                aus.push(c);
            }
            c if c.is_control() => {}
            c => aus.push(c),
        }
    }
    aus
}

/// Was zusammengehört, ohne Umbruch dazwischen („Sentimental 0.14.0“, „1 Kritik“).
fn zusammen(s: &str) -> String {
    s.replace(' ', "\u{a0}")
}

/// Text als Typst-Zeichenkette (`"…"`).
fn zeichenkette(s: &str) -> String {
    let mut aus = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => aus.push_str("\\\""),
            '\\' => aus.push_str("\\\\"),
            '\n' | '\r' | '\t' => aus.push(' '),
            c if c.is_control() => {}
            c => aus.push(c),
        }
    }
    aus.push('"');
    aus
}

fn rgb(k: Klasse) -> String {
    format!("rgb(\"{}\")", farbe(k))
}

/// Gemeinsamer Vorspann: Farben, Schrift, Skala und kleine Bausteine (Karten gleicher Höhe,
/// Tabellen, Mini-Balken).
const VORSPANN: &str = r##"#let dunkel = rgb("#1d2430")
#let leise = rgb("#5b6573")
#let linie = rgb("#e3e7ec")
#let flaeche = rgb("#f5f7f9")
#let akzent = rgb("#2b5d8a")
#set text(font: "Open Sans", size: 10pt, lang: "de", region: "DE", fill: dunkel)
#set par(justify: false, leading: 0.72em, spacing: 1.15em)
#show heading.where(level: 2): it => block(above: 2.6em, below: 1em, sticky: true, text(size: 15pt, weight: 700, it.body))
#show heading.where(level: 3): it => block(above: 1.9em, below: 0.95em, sticky: true, text(size: 11pt, weight: 600, it.body))
#show heading.where(level: 4): it => block(above: 0pt, below: 0.75em, sticky: true, text(weight: 700, it.body))
#show heading.where(level: 5): it => block(above: 1.6em, below: 0.8em, sticky: true, text(size: 10pt, weight: 600, it.body))
#show link: set text(fill: akzent)
#show raw: set text(font: "Open Sans", size: 7pt, fill: leise)
#let hinweis(inhalt) = text(size: 8.5pt, fill: leise, inhalt)
#let lesehilfe(inhalt) = block(above: 0pt, below: 1.4em, width: 90%, sticky: true, text(size: 9.5pt, fill: leise, inhalt))
#let etikett(inhalt) = text(size: 7.5pt, weight: 700, fill: leise, tracking: 0.08em, upper(inhalt))
#let erzaehlt(inhalt) = block(above: 0pt, below: 1.1em, width: 94%, sticky: true, text(size: 10.5pt, inhalt))
#let nummer(inhalt) = box(baseline: -2.5pt, inset: (x: 2.6pt, y: 1.3pt), radius: 5pt, fill: flaeche, stroke: 0.4pt + linie, text(size: 5.8pt, weight: 600, fill: leise, number-width: "tabular", inhalt))
#let punkt(farbe) = box(width: 6.5pt, height: 6.5pt, radius: 3.25pt, fill: farbe)
#let karte(breite: 100%, hoehe: auto, fuellung: white, inhalt) = block(width: breite, height: hoehe, inset: (x: 12pt, y: 11pt), radius: 8pt, stroke: 0.6pt + linie, fill: fuellung, breakable: false, inhalt)
#let gleich(spalten: 2, abstand: 8pt, ..teile) = layout(g => {
  let t = teile.pos()
  let b = (g.width - abstand * (spalten - 1)) / spalten
  let reihen = range(calc.ceil(t.len() / spalten)).map(r => t.slice(r * spalten, calc.min(t.len(), r * spalten + spalten)))
  for (i, r) in reihen.enumerate() {
    let h = calc.max(..r.map(x => measure(karte(breite: b, x)).height))
    block(above: 0pt, below: if i + 1 < reihen.len() { abstand } else { 0pt }, grid(columns: (b,) * spalten, column-gutter: abstand, ..r.map(x => karte(breite: b, hoehe: h, x))))
  }
})
#let tabelle(spalten, ausrichtung, ..zellen) = {
  set text(size: 8.5pt, number-width: "tabular")
  table(columns: spalten, align: ausrichtung, stroke: (x, y) => (bottom: 0.4pt + linie), inset: (x: 4pt, y: 4.5pt), ..zellen)
}
#let mini(teile, breite: 3.2cm, hoehe: 6pt) = box(width: breite, height: hoehe, radius: hoehe / 2, clip: true, fill: if hoehe > 6pt { none } else { linie }, grid(columns: teile.map(t => t.at(0) * 1fr), rows: hoehe, column-gutter: if hoehe > 6pt { 1.5pt } else { 0pt }, fill: (x, y) => teile.at(x).at(1), ..teile.map(t => [])))
"##;

/// Ein SVG als Typst-Bild mit fester Breite.
fn svg_bild(svg: &str, breite: &str) -> String {
    format!("image(bytes({}), format: \"svg\", width: {breite})", zeichenkette(svg))
}

/// Ein SVG, das auf Breite und Höhe gestreckt wird (Balken und Streifen).
fn svg_gestreckt(svg: &str, hoehe_pt: f64) -> String {
    format!("image(bytes({}), format: \"svg\", width: 100%, height: {hoehe_pt}pt, fit: \"stretch\")", zeichenkette(svg))
}

fn mini(k: &Kennzahlen) -> String {
    let teile: Vec<String> = crate::bericht::teile(k).into_iter().filter(|(_, n)| *n > 0).map(|(kl, n)| format!("({n}, {})", rgb(kl))).collect();
    if teile.is_empty() {
        "box(width: 3.2cm, height: 6pt, radius: 3pt, fill: linie)".into()
    } else {
        format!("mini(({},))", teile.join(", "))
    }
}

/// Wie [`mini`], aber über die ganze Breite der Zelle und kräftiger (vorderer Teil).
fn mini_breit(k: &Kennzahlen) -> String {
    let teile: Vec<String> = crate::bericht::teile(k).into_iter().filter(|(_, n)| *n > 0).map(|(kl, n)| format!("({n}, {})", rgb(kl))).collect();
    if teile.is_empty() {
        "box(width: 100%, height: 10pt, radius: 5pt, fill: linie)".into()
    } else {
        format!("mini(({},), breite: 100%, hoehe: 10pt)", teile.join(", "))
    }
}

/// Das Zeitbild ([`crate::zeitbild`]) in voller Breite.
fn zeit(p: &Projekt, a: &Analyse, z: &erzaehlung::Zeitteil) -> Option<String> {
    let bild = crate::zeitbild::svg(p, a, &z.strahl, "zb-")?;
    Some(format!("#block(above: 0.6em, below: 0.9em, breakable: false, {})\n", svg_bild(&bild, "100%")))
}

/// Text eines Abschnitts mit hervorgehobenen Belegen (UTF-16-Lage).
fn markiert(text: &str, belege: &[Beleg]) -> String {
    let mut aus = String::new();
    let mut pos = 0usize;
    let mut offen: Option<&Beleg> = None;
    for c in text.chars() {
        if offen.is_none() {
            if let Some(b) = belege.iter().find(|b| b.von == pos) {
                let grund = match b.richtung {
                    Klasse::Positiv => "#d4f0e6",
                    Klasse::Gemischt => "#e9e1f6",
                    _ => "#fbdcd2",
                };
                let _ = write!(aus, "#highlight(fill: rgb(\"{grund}\"), extent: 1pt)[");
                offen = Some(b);
            }
        }
        aus.push_str(&t(&c.to_string()));
        pos += c.len_utf16();
        if let Some(b) = offen {
            if pos >= b.bis {
                aus.push(']');
                offen = None;
            }
        }
    }
    if offen.is_some() {
        aus.push(']');
    }
    aus
}

fn zeile(zellen: &[String]) -> String {
    zellen.iter().map(|z| format!("[{z}]")).collect::<Vec<_>>().join(", ")
}

/// Breite der Wortwolke: volle Breite, aber höchstens `hoehe_cm` hoch.
fn wolke_breite(svg: &str, breite_cm: f64, hoehe_cm: f64) -> f64 {
    crate::wortwolke::seitenverhaeltnis(svg).map_or(breite_cm, |v| breite_cm.min(hoehe_cm * v))
}

/// Maße eines Satzes: Breite in Zentimetern, Schriftgrößen von Titel und Antwort, Breite der
/// Tacho-Karte. A4 und Kurzfassung teilen so denselben Aufbau.
#[derive(Clone, Copy)]
struct Mass {
    breite_cm: f64,
    titel_pt: f64,
    antwort_pt: f64,
    tacho_cm: f64,
    wolke_hoehe_cm: f64,
}

const A4: Mass = Mass { breite_cm: BREITE_CM, titel_pt: 30.0, antwort_pt: 15.0, tacho_cm: 5.4, wolke_hoehe_cm: 8.5 };
const KURZ: Mass = Mass { breite_cm: 16.9, titel_pt: 25.0, antwort_pt: 14.0, tacho_cm: 5.2, wolke_hoehe_cm: 7.0 };

/// Kopf: Überzeile mit Kennzeichen, Titel und was ausgewertet wurde.
fn kopf(e: &Erzaehlung, m: Mass) -> String {
    let k = &e.kopf;
    let marke = k
        .kennzeichen
        .as_ref()
        .map(|z| format!(" #h(6pt) #box(baseline: 0.3pt, inset: (x: 6pt, y: 2.5pt), radius: 7pt, fill: rgb(\"#fff6e0\"), text(size: 7.5pt, weight: 600, fill: rgb(\"#7a5300\"), tracking: 0.02em)[{}])", t(z)))
        .unwrap_or_default();
    format!(
        "#block(above: 0pt, below: 0pt)[#text(size: 8pt, weight: 700, fill: akzent, tracking: 0.12em)[{}]{marke}]\n#block(above: 10pt, below: 0pt, text(size: {}pt, weight: 800, tracking: -0.015em, hyphenate: false, par(leading: 0.32em)[{}]))\n#block(above: 13pt, below: 0pt, text(size: 8.5pt, fill: leise)[{}])\n",
        t(&k.ueberzeile.to_uppercase()),
        m.titel_pt,
        t(&k.titel),
        t(&k.grundlage)
    )
}

/// Kleine Nummern der Quellen hinter einem Absatz.
fn verweise(quellen: &[erzaehlung::Verweis]) -> String {
    if quellen.is_empty() {
        return String::new();
    }
    let nummern: Vec<String> = quellen.iter().map(|v| format!("#nummer[{}]", v.nummer)).collect();
    format!("#h(3pt)#box[{}]", nummern.join("#h(1.5pt)"))
}

/// „Worum es geht“: Schlagzeile, Einstieg, Eckdaten und Kapitel.
fn worum(e: &Erzaehlung, groesse_pt: f64) -> String {
    let Some(w) = &e.worum else { return String::new() };
    let mut s = String::from("#v(26pt, weak: true)\n");
    match &w.ueberschrift {
        Some(titel) => {
            let _ =
                writeln!(s, "#block(above: 0pt, below: 10pt, sticky: true, text(size: 7.5pt, weight: 700, fill: akzent, tracking: 0.12em)[{}])", t(&w.ueberzeile.to_uppercase()));
            let _ = writeln!(s, "#[#show heading: it => block(above: 0pt, below: 0pt, sticky: true, text(size: {:.1}pt, weight: 800, tracking: -0.01em, hyphenate: false, par(leading: 0.36em, it.body)))\n== {}\n]", groesse_pt * 1.8, t(titel));
        }
        None => {
            let _ = writeln!(s, "== {}", t(&w.ueberzeile));
        }
    }
    let _ = writeln!(s, "#block(above: 15pt, below: 0pt, text(size: {:.1}pt, par(leading: 0.7em)[{}{}]))", groesse_pt * 1.14, t(&w.einstieg.text), verweise(&w.einstieg.quellen));
    if !w.eckdaten.is_empty() {
        s.push_str(&fakten(&w.eckdaten));
    }
    for k in &w.kapitel {
        if let Some(titel) = &k.titel {
            let _ = writeln!(s, "#block(above: 18pt, below: 0pt, sticky: true, text(size: {groesse_pt}pt, weight: 700)[{}])", t(titel));
        }
        let _ = writeln!(
            s,
            "#block(above: {}pt, below: 0pt, text(size: {groesse_pt}pt, par(leading: 0.72em)[{}{}]))",
            if k.titel.is_some() { 9 } else { 13 },
            t(&k.text),
            verweise(&k.quellen)
        );
    }
    let _ = writeln!(s, "#block(above: 14pt, below: 0pt, text(size: 7.5pt, fill: leise)[{}])\n", t(&w.hinweis));
    s
}

/// So viele Zeichen einer Geschichte passen sicher auf die Titelseite.
const TITELSEITE_ZEICHEN: usize = 2900;

/// Länge der Geschichte in Zeichen; eine Zwischenüberschrift nimmt so viel Platz wie zwei Zeilen.
fn zeichen(w: &erzaehlung::Worum) -> usize {
    let lang = |x: &str| x.chars().count();
    let titel = w.kapitel.iter().filter(|k| k.titel.is_some()).count();
    lang(&w.einstieg.text) + w.kapitel.iter().map(|k| lang(&k.text)).sum::<usize>() + lang(&w.hinweis) / 2 + 180 * titel + 90 * w.eckdaten.len().div_ceil(4)
}

/// Angaben nebeneinander, höchstens vier in einer Reihe: der Wert groß, darunter, was er ist.
fn fakten(liste: &[erzaehlung::Fakt]) -> String {
    let zellen: Vec<String> = liste
        .iter()
        .map(|f| {
            format!(
                "[#text(size: 12.5pt, weight: 800, number-width: \"tabular\", hyphenate: false)[{}] #linebreak() #text(size: 8pt, fill: leise)[{}]]",
                t(&f.wert),
                t(&f.bezeichnung)
            )
        })
        .collect();
    format!(
        "#block(above: 15pt, below: 0pt, width: 100%, inset: (y: 10pt), stroke: (top: 0.5pt + linie, bottom: 0.5pt + linie))[#set par(leading: 0.5em); #grid(columns: (1fr,) * {}, column-gutter: 14pt, row-gutter: 10pt, {})]\n",
        liste.len().min(4),
        zellen.join(", ")
    )
}

/// Die Antwort in einem Satz mit Einordnung, daneben der Tacho, darunter der Vorbehalt zum
/// Verfahren in einem Satz.
fn antwort(e: &Erzaehlung, zahlen: &Kennzahlen, m: Mass) -> String {
    let k = &e.kopf;
    let unterschrift = e.blick.tacho.as_ref().map_or_else(String::new, |z| {
        format!(
            "#v(6pt, weak: true) #text(size: 9pt, weight: 600, hyphenate: false, par(leading: 0.5em)[{}]) #v(4pt, weak: true) #text(size: 7.5pt, fill: leise, hyphenate: false, par(leading: 0.55em)[{}])",
            t(&z.satz),
            t(&z.spanne_satz)
        )
    });
    let mut s = format!(
        "#block(above: 16pt, below: 0pt, width: 100%, grid(columns: (1fr, {}cm), column-gutter: 22pt, align: (left + horizon, center + horizon), [#text(size: {}pt, weight: 600, hyphenate: false, par(leading: 0.5em)[{}]) #block(above: 11pt, below: 0pt, text(size: {:.1}pt, fill: leise)[{}])], [#{} {}]))\n\n",
        m.tacho_cm,
        m.antwort_pt,
        t(&k.antwort),
        m.antwort_pt * 0.68,
        t(&k.einordnung),
        svg_bild(&crate::tacho::svg(zahlen, "ta-"), &format!("{}cm", m.tacho_cm)),
        unterschrift
    );
    if let (Some(v), Some(z)) = (&k.vorschau_kurz, &k.kennzeichen) {
        let _ = writeln!(
            s,
            "#block(width: 100%, above: 14pt, below: 0pt, inset: (x: 10pt, y: 7pt), radius: 6pt, fill: rgb(\"#fff6e0\"), text(size: 8.5pt, fill: rgb(\"#7a5300\"))[*{}.* {}])\n",
            t(z),
            t(v)
        );
    }
    s
}

/// Das Bild in wenigen Sätzen, der letzte Absatz (Vorbehalt) kleiner; mit Überschrift „Kurz
/// gesagt“, wenn keine Geschichte davor steht.
fn kurz(e: &Erzaehlung, groesse_pt: f64) -> String {
    let k = &e.kurz;
    let mut s = if e.stimmung.is_none() { format!("== {}\n", t(&k.ueberschrift)) } else { "#v(16pt, weak: true)\n".into() };
    for (i, x) in k.absaetze.iter().enumerate() {
        let schluss = i > 0 && i + 1 == k.absaetze.len();
        let (g, farbe) = if schluss { (groesse_pt * 0.8, "leise") } else { (groesse_pt, "dunkel") };
        let _ = writeln!(s, "#block(above: 0pt, below: {:.1}pt, width: 96%, text(size: {g:.1}pt, fill: {farbe}, par(leading: 0.74em)[{}]))", groesse_pt * 1.25, t(x));
    }
    s.push('\n');
    s
}

/// Setzt die Überschriften eines Teils tiefer, damit er unter „Einzelheiten“ steht.
fn tiefer(teil: &str) -> String {
    teil.split_inclusive('\n')
        .map(|z| match z {
            z if z.starts_with("=== ") => format!("=={z}"),
            z if z.starts_with("== ") => format!("={z}"),
            z => z.to_string(),
        })
        .collect()
}

/// Drei Kacheln nebeneinander, darunter die Verteilung.
fn kacheln(e: &Erzaehlung) -> String {
    let b = &e.blick;
    let mut s = String::new();
    let kacheln: Vec<String> = b
        .kacheln
        .iter()
        .map(|x| {
            let beschreibung = format!("{}: {}, Spanne {} (95 %)", x.bezeichnung, x.haeufigkeit, x.spanne);
            format!(
                "[#grid(columns: (1fr, auto), align: (left + horizon, right + horizon), [#punkt({}) #h(3pt) #etikett[{}]], text(size: 7.5pt, fill: leise)[{}]) #v(3pt) #text(size: 15pt, weight: 800)[{}] #linebreak() #text(size: 9pt, fill: leise)[{}] #v(1pt) #{} #v(-3pt) #text(size: 7.5pt, fill: leise)[Spanne: {} (95\u{a0}\\%)]]",
                rgb(x.klasse),
                t(&x.bezeichnung),
                t(&x.gezaehlt),
                t(&x.haeufigkeit),
                t(&x.verb),
                svg_bild(&grafik::zehner(x.klasse, x.anteil, x.unten, x.oben, &beschreibung), "4.4cm"),
                t(&x.spanne)
            )
        })
        .collect();
    if kacheln.is_empty() {
        s.push_str("#hinweis[Keine Textstelle ließ sich als Lob, Kritik oder neutral einordnen.]\n");
    } else {
        let _ = writeln!(s, "#gleich(spalten: 3, {})", kacheln.join(", "));
    }
    let teile: Vec<(Klasse, usize)> = b.verteilung.iter().map(|x| (x.klasse, x.anzahl)).collect();
    let legende: Vec<String> = b
        .verteilung
        .iter()
        .filter(|x| x.anzahl > 0 || x.klasse != Klasse::NichtBeurteilbar)
        .map(|x| format!("#punkt({}) {} {}", rgb(x.klasse), t(&x.bezeichnung), x.anzahl))
        .collect();
    let _ = writeln!(s, "#v(10pt)\n#{}\n#v(-1pt)\n#hinweis[{}]", svg_gestreckt(&grafik::balken(&teile, 640.0, 12.0, "Verteilung"), 7.0), legende.join(" #h(1.2em) "));
    s.push('\n');
    s
}

/// Was die Zahlen bedeuten: das Gezählte in Worten und wie man Tacho und Spannen liest.
fn zahlen_erklaert(e: &Erzaehlung) -> String {
    let b = &e.blick;
    let mut s = format!("=== Was die Zahlen bedeuten\n{}\n", t(&b.erzaehlt));
    for x in b.nebenbei.iter().chain(b.tacho.iter().map(|z| &z.lesehilfe)) {
        let _ = writeln!(s, "\n{}", t(x));
    }
    s.push('\n');
    s
}

/// Was jede Quelle sagt, mit ihrer Nummer.
fn je_quelle(e: &Erzaehlung) -> String {
    let Some(w) = e.worum.as_ref().filter(|w| !w.je_quelle.is_empty()) else { return String::new() };
    let mut s = String::from("=== Was jede Quelle sagt\n");
    for q in &w.je_quelle {
        let _ =
            writeln!(s, "#block(above: 9pt, below: 0pt, breakable: false)[*{}*{} #linebreak() {}]", t(q.titel.as_deref().unwrap_or_default()), verweise(&q.quellen), t(&q.text));
    }
    s.push('\n');
    s
}

/// Was gut ankommt / Was kritisiert wird, nebeneinander (`max` Gegenstände je Seite).
fn themen(e: &Erzaehlung, max: usize) -> String {
    let mut karten = Vec::new();
    for th in [&e.lob, &e.kritik].into_iter().filter(|x| !x.liste.is_empty()) {
        let hoechste = th.liste.iter().map(|x| x.anzahl).max().unwrap_or(1).max(1) as f64;
        let mut k = format!("[#text(size: 13pt, heading(level: 4)[{}]) #text(size: 9.5pt)[{}] #v(4pt)", t(&th.ueberschrift), t(&th.erzaehlt));
        for (i, x) in th.liste.iter().take(max).enumerate() {
            if i > 0 {
                k.push_str(" #line(length: 100%, stroke: 0.4pt + linie)");
            }
            let _ = write!(
                k,
                " #block(above: 8pt, below: 8pt)[#grid(columns: (1fr, auto), align: (left + bottom, right + bottom), text(weight: 600)[{}], text(size: 8pt, fill: leise)[{}]) #v(-5pt) #block(width: 100%, height: 3.5pt, radius: 1.75pt, fill: linie, clip: true, align(left, box(width: {:.1}%, height: 3.5pt, radius: 1.75pt, fill: {})))",
                t(&x.name),
                t(&x.anzahl_text),
                x.anzahl as f64 / hoechste * 100.0,
                rgb(th.klasse)
            );
            if let Some(b) = &x.beleg {
                let stelle = x.fundstelle.as_ref().map(|f| format!(" #linebreak() #text(size: 7.5pt, fill: leise)[{}]", t(f))).unwrap_or_default();
                let _ = write!(k, " #v(-3pt) #text(size: 9pt)[„{}“]{stelle}", t(b));
            }
            k.push(']');
        }
        k.push(']');
        karten.push(k);
    }
    if karten.is_empty() {
        return String::new();
    }
    format!("#v(1.4em)\n#gleich(spalten: {}, {})\n\n", karten.len(), karten.join(", "))
}

/// Worüber die Texte uneins sind: je Gegenstand ein Lob und eine Kritik nebeneinander.
fn uneins(e: &Erzaehlung, max: usize) -> String {
    let Some(u) = &e.uneins else { return String::new() };
    let mut s = format!("== {}\n#erzaehlt[{}]\n", t(&u.ueberschrift), t(&u.erzaehlt));
    for x in u.liste.iter().take(max) {
        let seite = |z: &Option<erzaehlung::Zitat>, k: Klasse, name: &str| {
            z.as_ref().map(|z| {
                let stelle = z.fundstelle.as_ref().map(|f| format!(" #linebreak() #text(size: 7.5pt, fill: leise)[{}]", t(f))).unwrap_or_default();
                format!(
                    "block(width: 100%, inset: (left: 9pt), stroke: (left: 2pt + {0}))[#text(size: 7.5pt)[#punkt({0}) #h(3pt) *{name}*] #v(-3pt) #text(size: 9pt)[„{1}“]{stelle}]",
                    rgb(k),
                    t(&z.text)
                )
            })
        };
        let seiten: Vec<String> = [seite(&x.beleg_lob, Klasse::Positiv, "Lob"), seite(&x.beleg_kritik, Klasse::Negativ, "Kritik")].into_iter().flatten().collect();
        let zitate = if seiten.is_empty() { String::new() } else { format!(" #v(2pt) #grid(columns: (1fr,) * {}, column-gutter: 16pt, {})", seiten.len(), seiten.join(", ")) };
        let _ = writeln!(
            s,
            "#block(above: 0pt, below: 8pt, karte[#grid(columns: (1fr, auto), align: (left + bottom, right + bottom), text(size: 11pt, weight: 700)[{}], text(size: 8pt, fill: leise)[{}]){zitate}])",
            t(&x.name),
            t(&x.anzahl_text)
        );
    }
    s.push('\n');
    s
}

/// Stimmen aus den Texten als Zitatkarten.
fn stimmen(e: &Erzaehlung, max: usize) -> String {
    let s = &e.stimmen;
    if s.liste.is_empty() {
        return String::new();
    }
    let karten: Vec<String> = s
        .liste
        .iter()
        .take(max)
        .map(|x| {
            let stelle = x.fundstelle.as_ref().map(|f| format!(" #h(6pt) #text(fill: leise)[{}]", t(f))).unwrap_or_default();
            format!(
                "[#block(height: 13pt, above: 0pt, below: 7pt, place(top + left, text(size: 34pt, weight: 800, fill: {})[“])) #text(size: 10pt)[{}] #v(4pt) #text(size: 7.5pt)[#punkt({}) #h(3pt) *{}*{stelle}]]",
                rgb(x.klasse),
                markiert(&x.text, &x.belege),
                rgb(x.klasse),
                t(&x.bezeichnung)
            )
        })
        .collect();
    format!("== {}\n#lesehilfe[{}]\n#gleich(spalten: 2, {})\n\n", t(&s.ueberschrift), t(&s.lesehilfe), karten.join(", "))
}

/// Legende der Wortwolke als eine Zeile („● lobend  ● kritisch“), leer bei reinen Themen.
fn wolke_legende(z: &crate::wortwolke::Wortzaehlung, schema: Farbschema) -> String {
    crate::wortwolke::legende_in(z, schema).iter().map(|(farbe, _, name)| format!("#punkt(rgb(\"{farbe}\")) {}", t(name))).collect::<Vec<_>>().join(" #h(1.4em) ")
}

/// Wortwolke mit Lesehilfe, Legende und Bildunterschrift, hell (PDF, Kurzfassung, Bild) oder
/// dunkel (Bild): dieselbe Anordnung auf ihrer eigenen Fläche, nur in anderen Farben.
/// `einpassen`: Bleibt auf der Seite etwas weniger Platz als nötig, wird die Wolke bis auf drei
/// Viertel kleiner, statt eine halbe Seite leer zu lassen.
fn wolke(e: &Erzaehlung, a: &Analyse, m: Mass, schema: Farbschema, einpassen: bool) -> Option<String> {
    let teil = e.wortwolke.as_ref()?;
    let z = crate::wortwolke::zaehlen(a);
    let bild = crate::wortwolke::svg_in(&z, "ww-", schema)?;
    let legende = wolke_legende(&z, schema);
    let legende = if legende.is_empty() { String::new() } else { format!("#v(6pt)\n#align(center, hinweis[{legende}])\n") };
    let grund = match schema {
        Farbschema::Hell => crate::wortwolke::GRUND_HELL,
        Farbschema::Dunkel => crate::wortwolke::GRUND_DUNKEL,
    };
    // Die Fläche ist so breit wie der Text; die Wolke darin etwas schmaler.
    let breite = wolke_breite(&bild, m.breite_cm - 1.2, m.wolke_hoehe_cm);
    // Die leere Zeile davor bleibt auf der alten Seite und verrät, wie viel Platz dort noch ist.
    let (davor, danach) = if einpassen {
        (
            "#block(height: 0pt, above: 0pt, below: 0pt)[] <vor-der-wolke>\n",
            "#context {\n  let frei = page.height - 2.4cm - locate(<vor-der-wolke>).position().y\n  let passt(f) = measure(wortwolke(f), width: 100% * (page.width - 4.4cm)).height + 24pt <= frei\n  wortwolke((1.0, 0.92, 0.84, 0.76).find(passt))\n}\n\n",
        )
    } else {
        ("", "#wortwolke(1.0)\n\n")
    };
    Some(format!(
        "{davor}#let wortwolke(f) = block(above: 24pt, breakable: false)[\n#let f = if f == none {{ 1.0 }} else {{ f }}\n== {}\n#lesehilfe[{}]\n#block(width: 100%, fill: rgb(\"{grund}\"), radius: 8pt, inset: (x: 0.6cm, y: 0.5cm))[#align(center, {})\n{legende}]\n#v(4pt)\n#hinweis[{}]\n]\n{danach}",
        t(&teil.ueberschrift),
        t(&teil.lesehilfe),
        svg_bild(&bild, &format!("{breite:.2}cm * f")),
        t(&z.beschriftung())
    ))
}

/// Quelle für Quelle: in Worten und als Streifen je Quelle.
fn quelle_fuer_quelle(e: &Erzaehlung, a: &Analyse, max_quellen: usize) -> String {
    let en = &e.entwicklung;
    let gezeigt = en.quellen.len().min(max_quellen);
    // Wenige Quellen passen auf eine Seite: Dann reißt das Streifenbild nicht auseinander.
    let ganz = gezeigt <= 6;
    let mut s = String::from(if ganz { "#block(above: 24pt, width: 100%, breakable: false)[\n" } else { "" });
    let _ = writeln!(s, "== {}", t(&en.ueberschrift));
    if let Some(x) = &en.erzaehlt {
        let _ = writeln!(s, "#erzaehlt[{}]", t(x));
    }
    let _ = writeln!(s, "#lesehilfe[{}]", t(&en.lesehilfe));
    let je = nach_quelle(a);
    for (i, z) in en.quellen.iter().take(gezeigt).enumerate() {
        let teile = je.get(z.quelle_id.as_str()).map(Vec::as_slice).unwrap_or_default();
        let _ = writeln!(
            s,
            "#block(above: 10pt, below: 0pt, breakable: false)[#grid(columns: (1fr, auto), align: (left + bottom, right + bottom), text(weight: 600)[{}], text(size: 8pt, fill: leise)[{}]) #v(-4pt) #block(width: 100%, radius: 3pt, clip: true, {}){}]",
            t(&z.titel),
            t(&z.zusammenfassung),
            svg_gestreckt(&grafik::streifen(&verlauf_felder(teile), &z.titel), 10.0),
            // Die Beschriftung gehört zum letzten Streifen und bleibt auf seiner Seite.
            if i + 1 == gezeigt { " #v(-3pt) #grid(columns: (1fr, 1fr), hinweis[Anfang], align(right, hinweis[Ende]))" } else { "" }
        );
    }
    match en.quellen.len().saturating_sub(max_quellen) {
        0 => {}
        1 => s.push_str("#v(4pt) #hinweis[und 1 weitere Quelle]\n"),
        n => {
            let _ = writeln!(s, "#v(4pt) #hinweis[und {n} weitere Quellen]");
        }
    }
    s.push_str(if ganz { "]\n\n" } else { "\n\n" });
    s
}

/// Vergleich der Gruppen einer Tabelle.
fn gruppenvergleich(e: &Erzaehlung, a: &Analyse) -> String {
    let (Some(teil), Some(g)) = (&e.entwicklung.gruppen, &a.gruppen) else { return String::new() };
    let mut s = format!("=== {}\n#lesehilfe[{}]\n", t(&teil.ueberschrift), t(&teil.lesehilfe));
    s.push_str("#tabelle((auto, 1fr, auto), (left + horizon, left + horizon, right + horizon), table.header([*Gruppe*], [], [*Beiträge*]),\n");
    for x in &g.je_gruppe {
        let mut zellen = vec![t(&x.gruppe), format!("#{}", mini_breit(&x.kennzahlen)), x.beitraege.to_string()];
        if x.kennzahlen.bewertbar < WENIG {
            zellen = zellen.into_iter().map(|z| format!("#text(fill: leise)[{z}]")).collect();
        }
        let _ = writeln!(s, "  {},", zeile(&zellen));
    }
    s.push_str(")\n\n");
    s
}

/// Aus welcher Zeit die Quellen stammen: in Worten, Zeitbild, Vergleiche.
fn zeitteil(p: &Projekt, a: &Analyse, e: &Erzaehlung) -> String {
    let Some(z) = &e.zeit else { return String::new() };
    let mut s = format!("== {}\n#erzaehlt[{}]\n", t(&z.ueberschrift), t(&z.erzaehlt));
    if let (Some(l), Some(bild)) = (&z.lesehilfe, zeit(p, a, z)) {
        let _ = write!(s, "#lesehilfe[{}]\n{bild}", t(l));
    }
    for v in &z.vergleiche {
        // Kurze Vergleiche bleiben auf einer Seite.
        let ganz = v.zeilen.len() <= 12;
        s.push_str(if ganz { "#block(above: 2em, breakable: false)[\n" } else { "" });
        let _ = writeln!(s, "=== {}\n#tabelle((auto, 1fr, auto), (left + horizon, left + horizon, right + horizon),", t(&v.ueberschrift));
        for x in &v.zeilen {
            let teile: Vec<String> =
                x.verteilung.iter().filter(|x| x.anzahl > 0 && x.klasse != Klasse::NichtBeurteilbar).map(|x| format!("({}, {})", x.anzahl, rgb(x.klasse))).collect();
            let balken = if teile.is_empty() {
                "#box(width: 100%, height: 10pt, radius: 5pt, fill: linie)".into()
            } else {
                format!("#mini(({},), breite: 100%, hoehe: 10pt)", teile.join(", "))
            };
            let mut zellen = vec![t(&x.name), balken, t(&x.zusammenfassung)];
            if x.blass {
                zellen = zellen.into_iter().map(|z| format!("#text(fill: leise)[{z}]")).collect();
            }
            let _ = writeln!(s, "  {},", zeile(&zellen));
        }
        s.push_str(if ganz { ")\n]\n" } else { ")\n" });
    }
    let _ = writeln!(s, "#hinweis[{}]\n", t(&z.anmerkung));
    s
}

/// „Wie sicher ist das?“: Punkte in zwei Spalten, Schlusssatz.
fn sicherheit(e: &Erzaehlung) -> String {
    let x = &e.sicherheit;
    let punkte: Vec<String> =
        x.punkte.iter().map(|q| format!("[#text(size: 10pt, weight: 600)[{}] #v(-3pt) #text(size: 9pt, fill: leise)[{}]]", t(&q.titel), t(&q.text))).collect();
    format!(
        "#block(above: 2.4em, width: 100%, inset: 16pt, radius: 12pt, stroke: 0.6pt + linie, breakable: false)[#heading(level: 3)[{}] #grid(columns: (1fr, 1fr), column-gutter: 20pt, row-gutter: 14pt, {}) #v(6pt) #line(length: 100%, stroke: 0.4pt + linie) #v(2pt) #text(size: 9.5pt, weight: 600)[{}]]\n\n",
        t(&x.ueberschrift),
        punkte.join(", "),
        t(&x.schluss)
    )
}

/// Kurz erklärt: drei Schritte auf einer hellen Fläche.
fn erklaerung(e: &Erzaehlung) -> String {
    let er = &e.erklaerung;
    let schritte: Vec<String> = er
        .schritte
        .iter()
        .enumerate()
        .map(|(i, x)| {
            format!(
                "[#{} #v(6pt) #box(width: 13pt, height: 13pt, radius: 6.5pt, fill: dunkel, align(center + horizon, text(size: 7.5pt, weight: 700, fill: white)[{}])) #h(4pt) #text(size: 10.5pt, weight: 600)[{}] #v(-2pt) #text(size: 8.5pt, fill: leise)[{}]]",
                svg_bild(&grafik::schritt(i + 1), "2.6cm"),
                i + 1,
                t(&x.titel),
                t(&x.text)
            )
        })
        .collect();
    let mut s = format!(
        "#block(above: 2.4em, width: 100%, inset: (x: 16pt, y: 16pt), radius: 12pt, fill: flaeche, breakable: false)[#heading(level: 3)[{}] #text(size: 10pt)[{}] #v(8pt) #grid(columns: (1fr, 1fr, 1fr), column-gutter: 14pt, {})",
        t(&er.ueberschrift),
        t(&er.einleitung),
        schritte.join(", ")
    );
    s.push_str("]\n\n");
    s
}

/// Quellen als Karten (`kurz`: nur eine Liste).
fn quellen(e: &Erzaehlung, kurz: bool) -> String {
    let q = &e.quellen;
    if kurz {
        let mut s = format!("#block(above: 2.3em)[#text(size: 13pt, weight: 700)[{}] #v(3pt)", t(&q.ueberschrift));
        for k in &q.karten {
            let mut teile = vec![t(&k.art)];
            teile.extend(k.herkunft.iter().map(|h| t(h)));
            teile.extend(k.datum.iter().map(|x| t(x)));
            // „1 Kritik“ bleibt in der schmalen Liste zusammen.
            teile.push(k.zusammenfassung.split(" · ").map(|x| t(&zusammen(x))).collect::<Vec<_>>().join(" · "));
            let _ = write!(
                s,
                " #block(above: 5pt, below: 0pt, grid(columns: (12pt, 1fr), column-gutter: 5pt, align: horizon, {}, text(size: 8.5pt)[*{}*{} #h(3pt) #text(fill: leise)[{}]]))",
                svg_bild(&grafik::symbol(k.symbol), "11pt"),
                t(&k.titel),
                k.nummer.filter(|_| e.worum.is_some()).map(|n| format!(" #nummer[{n}]")).unwrap_or_default(),
                teile.join(" · ")
            );
        }
        s.push_str("]\n");
        return s;
    }
    let karten: Vec<String> = q
        .karten
        .iter()
        .map(|k| {
            let mut c = format!(
                "[#grid(columns: (auto, 1fr, auto), column-gutter: 6pt, align: horizon, box(width: 18pt, height: 18pt, radius: 5pt, fill: flaeche, align(center + horizon, {})), etikett[{}], [{}]) #v(2pt) #text(size: 10.5pt, weight: 600)[{}]",
                svg_bild(&grafik::symbol(k.symbol), "11pt"),
                t(&k.art),
                k.nummer.map(|n| format!("#nummer[#text(size: 7.5pt)[{n}]]")).unwrap_or_default(),
                t(&k.titel)
            );
            match (&k.adresse, &k.herkunft) {
                (Some(url), _) => {
                    let _ = write!(c, " #linebreak() #text(size: 8pt)[#link({})[{}]]", zeichenkette(url), t(url));
                }
                (None, Some(h)) => {
                    let _ = write!(c, " #linebreak() #text(size: 8pt, fill: leise)[{}]", t(h));
                }
                (None, None) => {}
            }
            if !k.angaben.is_empty() {
                let _ = write!(c, " #linebreak() #text(size: 8pt, fill: leise)[{}]", t(&k.angaben.join(" · ")));
            }
            if let Some(d) = &k.datum {
                let _ = write!(c, " #linebreak() #text(size: 8pt, weight: 600)[{}]#text(size: 8pt, fill: leise)[{}]", t(d), k.datum_art.as_ref().map(|x| format!(" · {}", t(x))).unwrap_or_default());
            }
            let teile: Vec<(Klasse, usize)> = k.verteilung.iter().map(|x| (x.klasse, x.anzahl)).collect();
            let _ = write!(c, " #v(4pt) #{} #v(-6pt) #text(size: 8pt, fill: leise)[{}]", svg_gestreckt(&grafik::balken(&teile, 300.0, 8.0, &k.zusammenfassung), 4.5), t(&k.zusammenfassung));
            for x in &k.hinweise {
                let _ = write!(c, " #block(above: 6pt, width: 100%, inset: 6pt, radius: 4pt, fill: rgb(\"#fff6e0\"), text(size: 7.5pt, fill: rgb(\"#7a5300\"))[{}])", t(x));
            }
            c.push(']');
            c
        })
        .collect();
    let teil = format!("== {}\n#lesehilfe[{}]\n#gleich(spalten: 2, {})\n", t(&q.ueberschrift), t(&q.lesehilfe), karten.join(", "));
    // Wenige Karten bleiben beisammen, statt eine einzelne auf die nächste Seite zu schieben.
    if q.karten.len() <= 6 {
        format!("#block(above: 24pt, width: 100%, breakable: false)[\n{teil}]\n\n")
    } else {
        teil + "\n"
    }
}

/// Tabelle der Anteile mit Intervallen und dem Hinweis dazu.
fn genaue_anteile(k: &Kennzahlen, z: crate::entscheidung::Zaehlung) -> String {
    let mut s = String::from("#tabelle((1fr, auto, auto, auto), (left, right, right, right), table.header([*Einordnung*], [*Textstellen*], [*Anteil*], [*95-%-Intervall*]),\n");
    for an in &k.anteile {
        let _ = writeln!(s, "  {},", zeile(&[t(an.klasse.anzeige()), an.anzahl.to_string(), t(&prozent(an.anteil)), t(&intervall_prozent(an.unten, an.oben))]));
    }
    s.push_str(")\n");
    let satz = format!("{} {}", ergebnissatz(k), crate::bericht::genau_hinweis(k, z));
    let _ = writeln!(s, "#hinweis[{}]\n", t(&satz));
    s
}

/// Alle Wörter der Wolke als Tabelle.
fn woerter_tabelle(a: &Analyse) -> Option<String> {
    let z = crate::wortwolke::zaehlen(a);
    if z.woerter.is_empty() {
        return None;
    }
    let mut s = String::from(
        "#tabelle((1fr, auto, auto, 14pt, 1fr, auto, auto), (left, left, right, left, left, left, right), table.header([*Begriff*], [*Art*], [*Textstellen*], [], [*Begriff*], [*Art*], [*Textstellen*]),\n",
    );
    for reihe in z.woerter.chunks(2) {
        let mut zellen: Vec<String> = reihe.iter().flat_map(|w| [t(&w.wort), t(w.art.name()), w.textstellen.to_string()]).collect();
        zellen.resize(6, String::new());
        zellen.insert(3, String::new()); // Steg zwischen den Hälften
        let _ = writeln!(s, "  {},", zeile(&zellen));
    }
    let _ = writeln!(s, ")\n#hinweis[{}]\n", t(&format!("Gezählt: {}", z.grundlage())));
    Some(s)
}

/// Verlauf über die Zeit als Tabelle.
fn zeit_tabelle(z: &Zeitreihe) -> String {
    let mut s = format!("#hinweis[{}]\n\n", t(&format!("Je {}; Anteile mit 95-%-Intervall. Grau: weniger als {WENIG} eingeordnete Textstellen.", z.einheit.name())));
    s.push_str("#tabelle((1fr, auto, auto, auto), (left, right, right, right), table.header([*Zeitraum*], [*Textstellen*], [*Lob (95 %)*], [*Kritik (95 %)*]),\n");
    for p in z.punkte.iter().filter(|p| p.kennzahlen.bewertbar > 0) {
        let kz = &p.kennzahlen;
        let zellen = [t(&p.bezeichnung), kz.bewertbar.to_string(), t(&mit_intervall(&anteil_von(kz, Klasse::Positiv))), t(&mit_intervall(&anteil_von(kz, Klasse::Negativ)))];
        let zellen: Vec<String> = if kz.bewertbar < WENIG { zellen.iter().map(|z| format!("#text(fill: leise)[{z}]")).collect() } else { zellen.to_vec() };
        let _ = writeln!(s, "  {},", zeile(&zellen));
    }
    let _ = writeln!(s, ")\n#hinweis[{}]\n", t(&zeit_hinweis(z)));
    s
}

/// Vergleich nach Gruppen als Tabelle.
fn gruppen_tabelle(g: &crate::modell::Gruppen) -> String {
    let mut s = format!("#hinweis[{}]\n\n", t(&format!("Ton je Gruppe (Balken: Lob, neutral, gemischt, Kritik). Grau: weniger als {WENIG} eingeordnete Textstellen.")));
    s.push_str("#tabelle((1fr, auto, auto, auto, auto, auto), (left + horizon, left + horizon, right, right, right, right), table.header([*Gruppe*], [], [*Beiträge*], [*Textstellen*], [*Lob (95 %)*], [*Kritik (95 %)*]),\n");
    for x in &g.je_gruppe {
        let kz = &x.kennzahlen;
        let mut zellen = vec![
            t(&x.gruppe),
            String::new(),
            x.beitraege.to_string(),
            kz.bewertbar.to_string(),
            t(&mit_intervall(&anteil_von(kz, Klasse::Positiv))),
            t(&mit_intervall(&anteil_von(kz, Klasse::Negativ))),
        ];
        if kz.bewertbar < WENIG {
            zellen = zellen.into_iter().map(|z| if z.is_empty() { z } else { format!("#text(fill: leise)[{z}]") }).collect();
        }
        zellen[1] = format!("#{}", mini(kz));
        let _ = writeln!(s, "  {},", zeile(&zellen));
    }
    let _ = writeln!(s, ")\n#hinweis[{}]\n", t(&gruppen_hinweis(g)));
    s
}

/// Häufigste Gegenstände als Tabelle.
fn gegenstaende_tabelle(a: &Analyse) -> String {
    let mut s = String::from("#tabelle((1fr, auto, auto, auto, auto, auto, auto, auto), (left + horizon, left + horizon, right, right, right, right, right, right), table.header([*Thema*], [], [*Nennungen*], [*Lob*], [*neutr.*], [*gem.*], [*Kritik*], [*Saldo (95 %)*]),\n");
    for g in a.gegenstaende.iter().take(GEGENSTAENDE_MAX) {
        let teile: Vec<String> = [(g.positiv, Klasse::Positiv), (g.neutral, Klasse::Neutral), (g.gemischt, Klasse::Gemischt), (g.negativ, Klasse::Negativ)]
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, kl)| format!("({n}, {})", rgb(*kl)))
            .collect();
        let bild = if teile.is_empty() { "#box(width: 3.2cm, height: 6pt, radius: 3pt, fill: linie)".into() } else { format!("#mini(({},))", teile.join(", ")) };
        let zahlen = [g.nennungen, g.positiv, g.neutral, g.gemischt, g.negativ].map(|n| n.to_string());
        let mut zellen = vec![t(&g.name), bild];
        zellen.extend(zahlen);
        zellen.push(t(&saldo_gegenstand(g)));
        let _ = writeln!(s, "  {},", zeile(&zellen));
    }
    let _ = writeln!(s, ")\n#hinweis[Die {} häufigsten Themen; ein Thema zählt je Textstelle einmal.]\n", a.gegenstaende.len().min(GEGENSTAENDE_MAX));
    s
}

/// Stichwort und Text nebeneinander (Methode, Begriffe).
fn liste(eintraege: &[(&str, String)]) -> String {
    // Kurze Erklärungen reißen nicht über zwei Seiten.
    let zelle = |text: &str| if text.chars().count() < 700 { format!("block(breakable: false)[{}]", t(text)) } else { format!("[{}]", t(text)) };
    let zellen: Vec<String> = eintraege.iter().map(|(titel, text)| format!("[*{}*], {}", t(titel), zelle(text))).collect();
    format!("#grid(columns: (3.4cm, 1fr), column-gutter: 10pt, row-gutter: 9pt, {})\n", zellen.join(", "))
}

/// Genaue Zahlen, Methode, Messungen, Begriffe und Prüfsummen.
fn nachpruefen(p: &Projekt, a: &Analyse, e: &Erzaehlung) -> String {
    let k = &a.kennzahlen;
    let mut s = String::from("#[\n#set text(size: 9pt)\n=== Genaue Anteile\n");
    s.push_str(&genaue_anteile(k, crate::entscheidung::zaehlen(a)));
    s.push_str("=== Methode\n");
    if let (Some(v), Some(z)) = (&e.kopf.vorschau, &e.kopf.kennzeichen) {
        let _ = writeln!(
            s,
            "#block(width: 100%, above: 0pt, below: 11pt, inset: (x: 10pt, y: 8pt), radius: 6pt, fill: rgb(\"#fff6e0\"), text(fill: rgb(\"#7a5300\"))[*{}.* {}])",
            t(z),
            t(v)
        );
    }
    s.push_str(&liste(&methode(p, a)));
    let messungen: Vec<&crate::referenz::Referenzmessung> = a.verfahren.referenz.iter().chain(a.verfahren.weitere_referenzen.iter()).collect();
    if !messungen.is_empty() {
        s.push_str("=== Referenzmessungen\n#tabelle((1fr, auto, auto, auto, auto), (left, left, right, right, right), table.header([*Datensatz*], [*Rolle*], [*Texte*], [*Makro-F1 (95 %)*], [*Übereinstimmung (95 %)*]),\n");
        for (i, m) in messungen.iter().enumerate() {
            let _ = writeln!(
                s,
                "  {},",
                zeile(&[
                    t(&m.datensatz),
                    if i == 0 { "Hauptmessung".into() } else { "Vergleich".into() },
                    m.guete.anzahl.to_string(),
                    t(&f1_kurz(&m.guete)),
                    t(&uebereinstimmung_kurz(&m.guete))
                ])
            );
        }
        s.push_str(")\n#hinweis[*Namensnennung der Datensätze:* ");
        for m in &messungen {
            let lizenz = match lizenz_adresse(&m.lizenz) {
                Some(url) => format!("#link({})[{}]", zeichenkette(url), t(&m.lizenz)),
                None => t(&m.lizenz),
            };
            let _ = write!(s, "{} von {}, Lizenz {lizenz}, #link({})[{}]. ", t(&m.datensatz), t(&m.urheber), zeichenkette(&m.adresse), t(&m.adresse));
        }
        let _ = writeln!(s, "{}]\n", t(DATENSATZ_SATZ));
    }
    s.push_str("=== Je Quelle\n#tabelle((1fr, auto, auto, auto, auto, auto, auto, auto), (left, right, right, right, right, right, right, right), table.header([*Quelle*], [*Stellen*], [*Lob*], [*neutr.*], [*gem.*], [*Kritik*], [*n. e.*], [*Saldo (95 %)*]),\n");
    for q in &a.je_quelle {
        let kz = &q.kennzahlen;
        let zahlen = [kz.abschnitte, anzahl(kz, Klasse::Positiv), anzahl(kz, Klasse::Neutral), anzahl(kz, Klasse::Gemischt), anzahl(kz, Klasse::Negativ), kz.nicht_beurteilbar];
        let mut zellen = vec![t(&q.titel)];
        zellen.extend(zahlen.iter().map(ToString::to_string));
        zellen.push(t(&saldo_von(kz)));
        let _ = writeln!(s, "  {},", zeile(&zellen));
    }
    s.push_str(")\n#hinweis[Stellen: Textstellen, neutr.: neutral, gem.: gemischt, n. e.: nicht einordenbar.]\n");
    if !a.gegenstaende.is_empty() {
        s.push_str("=== Themen\n");
        s.push_str(&gegenstaende_tabelle(a));
    }
    if let Some(z) = &e.zeit {
        let _ = writeln!(s, "=== Zeitraum der Quellen\n{}\n", t(&zeitraum_satz(&z.zeitraum)));
        let teile = zeit_teile(&z.zeitraum);
        if !teile.is_empty() {
            s.push_str("#tabelle((1fr, auto, auto, auto, auto), (left, right, right, right, right), table.header([*Teil*], [*Textstellen*], [*Lob (95 %)*], [*Kritik (95 %)*], [*Saldo (95 %)*]),\n");
            for (name, kz) in teile {
                let _ = writeln!(
                    s,
                    "  {},",
                    zeile(&[
                        t(&name),
                        kz.bewertbar.to_string(),
                        t(&mit_intervall(&anteil_von(kz, Klasse::Positiv))),
                        t(&mit_intervall(&anteil_von(kz, Klasse::Negativ))),
                        t(&saldo_von(kz))
                    ])
                );
            }
            s.push_str(")\n");
        }
    }
    if let Some(z) = &a.zeitraum {
        let _ = writeln!(s, "=== Verlauf je {}", z.einheit.name());
        s.push_str(&zeit_tabelle(z));
    }
    if let Some(g) = &a.gruppen {
        let _ = writeln!(s, "=== {}", t(&gruppen_titel(g)));
        s.push_str(&gruppen_tabelle(g));
    }
    if let Some(w) = woerter_tabelle(a) {
        s.push_str("=== Häufigste Wörter\n");
        s.push_str(&w);
    }
    s.push_str("=== Fachbegriffe\n");
    s.push_str(&liste(&begriffe(a)));
    s.push_str("=== Prüfsummen der Quellen\n");
    for (i, q) in p.quellen.iter().enumerate() {
        let mut angaben = vec![t(&q.titel)];
        if let Some(h) = q.herkunft.as_ref().filter(|h| **h != q.titel) {
            if q.art == QuellenArt::Adresse && (h.starts_with("http://") || h.starts_with("https://")) {
                angaben.push(format!("#link({})[{}]", zeichenkette(h), t(h)));
            } else {
                angaben.push(t(h));
            }
        }
        angaben.extend(quellenangaben(q).iter().map(|x| t(x)));
        let _ = writeln!(s, "+ {} \\\n  #raw({}) ", angaben.join(" · "), zeichenkette(&format!("SHA-256 {}", q.sha256)));
        for x in &q.hinweise {
            let _ = writeln!(s, "  \\ #hinweis[{}]", t(x));
        }
        if i + 1 < p.quellen.len() {
            s.push('\n');
        }
    }
    s.push_str("]\n");
    s
}

/// Inhaltsverzeichnis am Fuß der ersten Seite (Überschriften der Ebenen 2 und 4), nur wenn
/// es dort Platz hat; sonst entfällt es (die Lesezeichen des PDFs bleiben).
const INHALT: &str = r#"#context {
  let h = query(heading.where(level: 2).or(heading.where(level: 4)))
  let n = calc.ceil(h.len() / 2)
  let eintrag(x) = if x == none { [] } else { link(x.location(), grid(columns: (1fr, auto), column-gutter: 6pt, text(fill: dunkel, x.body), text(fill: leise, str(counter(page).at(x.location()).first())))) }
  let inhalt = block(width: 16.6cm, breakable: false)[#line(length: 100%, stroke: 0.5pt + linie) #v(4pt) #etikett[In diesem Bericht] #v(4pt)
    #set text(size: 8.5pt)
    #grid(columns: (1fr, 1fr), column-gutter: 32pt, row-gutter: 6pt, ..range(n).map(i => range(2).map(j => eintrag(h.at(i + j * n, default: none)))).flatten())]
  let frei = 29.7cm - 2.4cm - here().position().y
  if here().page() == 1 and measure(inhalt).height + 0.8cm <= frei { place(bottom + left, inhalt) }
}
"#;

/// Der Bericht als Typst-Quelltext (A4).
pub fn bericht(p: &Projekt, a: &Analyse, programm: &str) -> String {
    let e = erzaehlung::erzaehlen(p, a);
    let k = &a.kennzahlen;
    let mut s = String::new();
    let _ = writeln!(s, "#set document(title: {}, keywords: (\"Sentimentanalyse\",))", zeichenkette(&format!("{} · Sentimentanalyse", e.kopf.titel)));
    s.push_str(VORSPANN);
    s.push_str("#set page(paper: \"a4\", margin: (x: 2.2cm, top: 2.2cm, bottom: 2.4cm))\n");
    // Die letzte Seite nennt im Fuß, wann und womit der Bericht entstand. Als eigene Zeile am
    // Ende des Textes landete der Satz sonst manchmal allein auf einer leeren Seite.
    let _ = writeln!(
        s,
        "#set page(footer: context [#set text(size: 7.5pt, fill: leise); #if counter(page).get() == counter(page).final() [{}] else [{}] #h(1fr) #counter(page).display(\"1 / 1\", both: true)])",
        t(&format!("Erstellt am {} mit {}", datum(a, "%d.%m.%Y um %H:%M Uhr"), programm)),
        t(&format!("{} · Sentimentanalyse", e.kopf.titel))
    );

    // Erste Seite: wie ein Titelblatt, unten der Inhalt.
    s.push_str("#place(top + left, dx: -2.2cm, dy: -2.2cm, rect(width: 21cm, height: 6pt, fill: akzent, stroke: none))\n#v(0.9cm)\n");
    s.push_str(&kopf(&e, A4));
    if e.worum.is_some() {
        s.push_str(&worum(&e, 10.5));
    } else {
        s.push_str(&antwort(&e, k, A4));
        s.push_str(&kurz(&e, 11.5));
    }
    s.push_str(INHALT);
    // Eine Geschichte, die auf die zweite Seite reicht, geht dort ohne Umbruch weiter. Typst
    // selbst zu fragen, auf welcher Seite sie endet, brächte die Seitenzahlen durcheinander.
    if e.worum.as_ref().is_none_or(|w| zeichen(w) <= TITELSEITE_ZEICHEN) {
        s.push_str("#pagebreak(weak: true)\n");
    }

    // Vorderer Teil.
    if let Some(titel) = &e.stimmung {
        let _ = writeln!(s, "== {}", t(titel));
        s.push_str(&antwort(&e, k, A4));
        s.push_str(&kurz(&e, 10.5));
    } else {
        let _ = writeln!(s, "== {}", t(&e.blick.ueberschrift));
    }
    s.push_str(&kacheln(&e));
    s.push_str(&themen(&e, erzaehlung::THEMEN_MAX));
    s.push_str(&uneins(&e, usize::MAX));
    s.push_str(&stimmen(&e, usize::MAX));
    if let Some(w) = wolke(&e, a, A4, Farbschema::Hell, true) {
        s.push_str(&w);
    }
    s.push_str(&quellen(&e, false));

    // Einzelheiten.
    let _ = writeln!(s, "#pagebreak(weak: true)\n== {}\n#lesehilfe[{}]", t(&e.weitere.ueberschrift), t(&e.weitere.lesehilfe));
    s.push_str(&je_quelle(&e));
    s.push_str(&tiefer(&quelle_fuer_quelle(&e, a, usize::MAX)));
    s.push_str(&tiefer(&gruppenvergleich(&e, a)));
    s.push_str(&tiefer(&zeitteil(p, a, &e)));
    s.push_str(&sicherheit(&e));
    s.push_str(&erklaerung(&e));
    s.push_str(&zahlen_erklaert(&e));
    s.push_str(&nachpruefen(p, a, &e));
    s
}

/// Die Kurzfassung als ein hohes Bild für Blog und soziale Netze (Typst, 540 pt breit, Höhe
/// nach Inhalt, weißer Grund): Kopf, „Worum es geht“, Antwort mit Tacho und Kacheln, Gelobtes und
/// Kritisiertes, zwei Stimmen, Wortwolke, die Quellen als kurze Liste und eine Fußzeile mit Programm, Fassung und dem Hinweis auf den vollständigen Bericht (bei Vorschau mit Kennzeichnung).
pub fn kurzfassung(p: &Projekt, a: &Analyse, programm: &str) -> String {
    let programm = zusammen(programm);
    let e = erzaehlung::erzaehlen(p, a);
    let k = &a.kennzahlen;
    let mut s = String::from(VORSPANN);
    s.push_str("#set page(width: 540pt, height: auto, margin: (x: 30pt, top: 34pt, bottom: 26pt), fill: white, footer: none)\n#set text(size: 9.5pt)\n");
    s.push_str("#show heading.where(level: 2): it => block(above: 2.3em, below: 0.95em, sticky: true, text(size: 13pt, weight: 700, it.body))\n");
    s.push_str("#show heading.where(level: 3): it => block(above: 1.5em, below: 0.85em, sticky: true, text(size: 10pt, weight: 600, it.body))\n");
    s.push_str("#place(top + left, dx: -30pt, dy: -34pt, rect(width: 540pt, height: 5pt, fill: akzent, stroke: none))\n");
    s.push_str(&kopf(&e, KURZ));
    s.push_str(&worum(&e, 10.0));
    if let Some(titel) = &e.stimmung {
        let _ = writeln!(s, "== {}", t(titel));
    }
    s.push_str(&antwort(&e, k, KURZ));
    s.push_str(&kurz(&e, 10.0));
    s.push_str(&kacheln(&e));
    s.push_str(&themen(&e, 3));
    s.push_str(&uneins(&e, 1));
    s.push_str(&stimmen(&e, 2));
    if let Some(w) = wolke(&e, a, KURZ, Farbschema::Hell, false) {
        s.push_str(&w);
    }
    s.push_str(&quellen(&e, true));
    let vorschau = match e.kopf.kennzeichen.as_deref() {
        Some("Vorläufig") => "#text(fill: rgb(\"#7a5300\"), weight: \"bold\")[Vorläufig: Das Verfahren verfehlt das Ziel der App knapp.] ",
        Some(_) => "#text(fill: rgb(\"#7a5300\"), weight: \"bold\")[Vorschau: Das Verfahren ist nicht belastbar.] ",
        None => "",
    };
    let _ = writeln!(
        s,
        "#v(14pt)\n#line(length: 100%, stroke: 0.5pt + linie)\n#v(2pt)\n#text(size: 7.5pt, fill: leise)[{vorschau}{}]",
        t(&format!(
            "Kurzfassung einer Sentimentanalyse vom {} mit {programm}. Den vollständigen Bericht mit Methode, gemessener Güte und allen Quellen gibt es als PDF und HTML.",
            datum(a, "%d.%m.%Y")
        ))
    );
    s
}

fn datum(a: &Analyse, format: &str) -> String {
    a.erstellt.with_timezone(&chrono::Local).format(format).to_string()
}

/// Ein Bild zum Speichern: Dateiname, Typst-Quelltext einer Seite und Breite in Pixeln.
#[derive(Clone, Debug)]
pub struct Bild {
    pub datei: &'static str,
    pub quelltext: String,
    pub breite_px: u32,
}

/// Der Vorspann mit hellen Schriftfarben für Bilder auf dunklem Grund (Wortwolke dunkel).
fn vorspann_dunkel() -> String {
    VORSPANN
        .replacen(r##"#let dunkel = rgb("#1d2430")"##, r##"#let dunkel = rgb("#eef2f8")"##, 1)
        .replacen(r##"#let leise = rgb("#5b6573")"##, r##"#let leise = rgb("#a9b5c6")"##, 1)
        .replacen(r##"#let linie = rgb("#e3e7ec")"##, r##"#let linie = rgb("#2a3a52")"##, 1)
}

/// Grund der Seite um die dunkle Wortwolke (die Bühne selbst hat `wortwolke::GRUND_DUNKEL`).
const SEITE_DUNKEL: &str = "#0a1220";

/// Seite für ein einzelnes Diagramm: Satzbreite wie im PDF, Höhe nach Inhalt. Die Überschrift
/// steht ohne Abstand darüber.
const BILDSEITE: &str = "#set page(width: 18.2cm, height: auto, margin: (x: 0.8cm, y: 0.8cm), fill: white, footer: none)
#show heading.where(level: 2): it => block(above: 0pt, below: 10pt, text(size: 15pt, weight: 700, it.body))
";

/// Fußzeile jedes Bildes: woher es stammt, bei Vorschau mit Kennzeichnung.
fn bildfuss(p: &Projekt, a: &Analyse, programm: &str) -> String {
    let programm = zusammen(programm);
    let vorschau = match crate::bericht::kennzeichen(&a.verfahren) {
        Some("Vorläufig") => "#text(fill: rgb(\"#a06a00\"), weight: \"bold\")[Vorläufig, Verfahren knapp unter dem Ziel] · ",
        Some(_) => "#text(fill: rgb(\"#a06a00\"), weight: \"bold\")[Vorschau, Verfahren nicht belastbar] · ",
        None => "",
    };
    format!("#v(14pt, weak: true)#text(size: 7.5pt, fill: leise)[{vorschau}{}]\n", t(&format!("{} · Sentimentanalyse vom {} · {programm}", p.ueberschrift(), datum(a, "%d.%m.%Y"))))
}

/// Alle Diagramme als einzelne Bilder (für Blogbeiträge), dazu das Teaserbild.
pub fn bilder(p: &Projekt, a: &Analyse, programm: &str) -> Vec<Bild> {
    let k = &a.kennzahlen;
    let e = erzaehlung::erzaehlen(p, a);
    let fuss = bildfuss(p, a, programm);
    let seite = |inhalt: String| format!("{VORSPANN}{BILDSEITE}{inhalt}{fuss}");
    let mass = Mass { breite_cm: BREITE_CM, ..A4 };
    let klein = Mass { titel_pt: 20.0, antwort_pt: 13.0, ..A4 };
    let stimmung = format!("{}{}#v(18pt, weak: true)\n{}", kopf(&e, klein), antwort(&e, k, klein), kacheln(&e));
    let mut aus = vec![
        Bild { datei: "teaserbild.png", quelltext: teaserbild(p, a, programm), breite_px: 1200 },
        Bild { datei: "stimmung.png", quelltext: seite(stimmung), breite_px: 1600 },
        Bild { datei: "verteilung.png", quelltext: seite(format!("== Genaue Anteile\n{}", genaue_anteile(k, crate::entscheidung::zaehlen(a)))), breite_px: 1600 },
    ];
    // Die Wortwolke hell und dunkel: gleicher Inhalt, gleiche Anordnung, nur andere Farben.
    if let Some(w) = wolke(&e, a, Mass { wolke_hoehe_cm: 11.0, ..mass }, Farbschema::Hell, false) {
        aus.push(Bild { datei: "wortwolke-hell.png", quelltext: seite(w), breite_px: 1600 });
    }
    if let Some(w) = wolke(&e, a, Mass { wolke_hoehe_cm: 11.0, ..mass }, Farbschema::Dunkel, false) {
        // Die Seite eine Spur dunkler als die Bühne der Wolke, so wie hell Weiß um Creme; der
        // Vorschau-Hinweis heller, damit er auf dunklem Grund lesbar bleibt (Kontrast über 4,5:1).
        let seite_dunkel = BILDSEITE.replace("fill: white", &format!("fill: rgb(\"{SEITE_DUNKEL}\")"));
        let dunkel = format!("{}{seite_dunkel}{w}{}", vorspann_dunkel(), fuss.replace("#a06a00", "#f2b84b"));
        aus.push(Bild { datei: "wortwolke-dunkel.png", quelltext: dunkel, breite_px: 1600 });
    }
    aus.push(Bild { datei: "verlauf.png", quelltext: seite(quelle_fuer_quelle(&e, a, usize::MAX)), breite_px: 1600 });
    if a.zeitraum.is_some() {
        aus.push(Bild { datei: "zeitverlauf.png", quelltext: seite(zeitteil(p, a, &e)), breite_px: 1600 });
    }
    if let Some(g) = &a.gruppen {
        aus.push(Bild { datei: "gruppen.png", quelltext: seite(format!("== {}\n{}", t(&gruppen_titel(g)), gruppen_tabelle(g))), breite_px: 1600 });
    }
    if !a.gegenstaende.is_empty() {
        let th = themen(&e, erzaehlung::THEMEN_MAX);
        let inhalt = if th.is_empty() { format!("== Themen\n{}", gegenstaende_tabelle(a)) } else { th.replacen("#v(1.4em)\n", "", 1) };
        aus.push(Bild { datei: "gegenstaende.png", quelltext: seite(inhalt), breite_px: 1600 });
    }
    aus
}

/// Das Teaserbild für Blog und soziale Netze (1200 × 630): Titel, Antwort, Tacho, Wortwolke.
pub fn teaserbild(p: &Projekt, a: &Analyse, programm: &str) -> String {
    let k = &a.kennzahlen;
    let e = erzaehlung::erzaehlen(p, a);
    let mut s = String::from(VORSPANN);
    s.push_str("#set page(width: 1200pt, height: 630pt, margin: 0pt, fill: white, footer: none)\n#set text(font: \"Open Sans\", weight: \"bold\")\n#set par(justify: false)\n");
    s.push_str("#place(top + left, rect(width: 100%, height: 10pt, fill: akzent, stroke: none))\n");
    let vorschau = e.kopf.kennzeichen.as_deref().map(|z| format!(" · {}", z.to_uppercase())).unwrap_or_default();
    let titel = p.ueberschrift();
    let laenge = titel.chars().count();
    let groesse = if laenge <= 22 {
        64
    } else if laenge <= 44 {
        52
    } else {
        40
    };
    let _ = writeln!(
        s,
        "#place(top + left, dx: 64pt, dy: 58pt, block(width: 540pt, height: 330pt, clip: true)[#text(size: 21pt, fill: akzent, tracking: 0.06em)[{}] #v(10pt) #text(size: {groesse}pt, weight: 800, tracking: -0.015em, hyphenate: false, par(leading: 0.3em)[{}])])",
        t(&format!("SENTIMENTANALYSE · {}{vorschau}", datum(a, "%d.%m.%Y"))),
        t(titel)
    );
    let saldo = e.blick.tacho.as_ref().map_or_else(String::new, |z| format!("#v(10pt) #text(size: 18pt, weight: 600, fill: leise, hyphenate: false)[{}]", t(&z.satz)));
    let antwort = &e.kopf.antwort;
    let antwort_pt = if antwort.chars().count() <= 40 { 30 } else { 24 };
    let tacho = crate::tacho::svg(k, "ta-");
    let z = crate::wortwolke::zaehlen(a);
    if let Some(bild) = crate::wortwolke::svg(&z, "ww-") {
        let v = crate::wortwolke::seitenverhaeltnis(&bild).unwrap_or(1.6);
        let breite = 500f64.min(470.0 * v);
        let _ = writeln!(
            s,
            "#place(top + left, dx: 64pt, dy: 392pt, grid(columns: (210pt, 318pt), column-gutter: 20pt, align: horizon, image(bytes({}), format: \"svg\", width: 210pt), [#text(size: {antwort_pt}pt, hyphenate: false, par(leading: 0.35em)[{}]) {saldo}]))",
            zeichenkette(&tacho),
            t(antwort)
        );
        // Legende direkt unter der Wolke, mit Punkten in Bildgröße.
        let legende: Vec<String> = crate::wortwolke::legende(&z)
            .iter()
            .map(|(farbe, _, name)| format!("#box(width: 11pt, height: 11pt, radius: 5.5pt, fill: rgb(\"{farbe}\")) #h(3pt) {}", t(name)))
            .collect();
        let legende = if legende.is_empty() { String::new() } else { format!(", text(size: 16pt, weight: 400, fill: leise)[{}]", legende.join(" #h(18pt) ")) };
        let _ = writeln!(
            s,
            "#place(top + left, dx: 640pt, dy: 50pt, block(width: 500pt, height: 520pt, align(center + horizon, stack(spacing: 22pt, image(bytes({}), format: \"svg\", width: {breite:.1}pt){legende}))))",
            zeichenkette(&bild)
        );
    } else {
        let _ = writeln!(s, "#place(top + left, dx: 64pt, dy: 410pt, block(width: 540pt)[#text(size: {antwort_pt}pt, hyphenate: false)[{}] {saldo}])", t(antwort));
        let _ = writeln!(s, "#place(top + left, dx: 660pt, dy: 120pt, image(bytes({}), format: \"svg\", width: 460pt))", zeichenkette(&tacho));
    }
    let _ = writeln!(
        s,
        "#place(bottom + left, dx: 64pt, dy: -30pt, text(size: 16pt, weight: 400, fill: leise)[{}])",
        t(&format!("{} Textstellen aus {} {} · {programm}", k.abschnitte, p.quellen.len(), if p.quellen.len() == 1 { "Quelle" } else { "Quellen" }))
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dunkler_vorspann_tauscht_alle_schriftfarben() {
        let d = vorspann_dunkel();
        assert_ne!(d, VORSPANN);
        for alt in ["#1d2430", "#5b6573", "#e3e7ec"] {
            assert!(VORSPANN.contains(alt) && !d.contains(alt), "{alt}");
        }
    }

    #[test]
    fn maskiert_auszeichnung() {
        assert_eq!(t("a*b_c #x [y] $z \\ \"q\" 50 %\nneu"), "a\\*b\\_c \\#x \\[y\\] \\$z \\\\ \\\"q\\\" 50 \\% neu");
        assert_eq!(t("Grüße „so“ – gut"), "Grüße „so“ – gut");
        assert_eq!(zeichenkette("a \"b\" \\ c"), "\"a \\\"b\\\" \\\\ c\"");
    }

    #[test]
    fn quelltext_enthaelt_alle_teile() {
        let mut p = Projekt::neu("Café #1 [Test]").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Adresse, "Seite *fett*", "Der Kuchen war hervorragend. Der Kaffee war leider kalt.", Some("https://example.org/a?b=\"c\"".into()))
            .unwrap();
        let a = crate::analysieren(&p, &crate::DemoWortliste);
        let q = bericht(&p, &a, "Sentimental 0.3.0");
        assert!(q.contains("Café \\#1 \\[Test\\]"));
        assert!(q.contains("Seite \\*fett\\*"));
        assert!(q.contains("*Vorschau.*"));
        assert!(q.contains("#link(\"https://example.org/a?b=\\\"c\\\"\")"));
        assert!(q.contains("#highlight(fill: rgb(\"#d4f0e6\"), extent: 1pt)[hervorragend]"), "{q}");
        assert!(q.contains("§ 44b UrhG"));
        // Reihenfolge: vorne die Erzählung, hinten die Einzelheiten.
        let stelle = |s: &str| q.find(s).unwrap_or_else(|| panic!("{s} fehlt"));
        assert!(stelle("== Auf einen Blick") < stelle("== Stimmen aus den Texten"));
        assert!(stelle("== Stimmen aus den Texten") < stelle("== Quellen"));
        assert!(stelle("== Quellen") < stelle("== Einzelheiten"));
        for x in ["Kurz erklärt", "Wie sicher ist das", "=== Was die Zahlen bedeuten", "=== Genaue Anteile", "=== Methode"] {
            assert!(stelle("== Einzelheiten") < stelle(x), "{x}");
        }
    }

    #[test]
    fn titel_ist_die_frage() {
        let mut p = Projekt::neu("Bibliothek").unwrap();
        p.frage_setzen("Wie kommt die neue Bibliothek an?").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Notiz", "Der Lesesaal ist hervorragend. Die Automaten sind schlecht.", None).unwrap();
        let a = crate::analysieren(&p, &crate::DemoWortliste);
        for q in [bericht(&p, &a, "x"), kurzfassung(&p, &a, "x"), teaserbild(&p, &a, "x")] {
            assert!(q.contains(&t("Wie kommt die neue Bibliothek an?")), "{q}");
        }
        let k = kurzfassung(&p, &a, "Sentimental 0.9.0");
        assert!(k.contains("width: 540pt, height: auto") && k.contains("fill: white"));
        assert!(k.contains("Vorschau: Das Verfahren ist nicht belastbar."));
        assert!(k.contains("vollständigen Bericht mit Methode") && k.contains(&t("Sentimental\u{a0}0.9.0")));
        assert!(!k.contains("Einzelheiten") && !k.contains("Wie sicher ist das"), "die Kurzfassung ist nur der vordere Teil");
    }
}
