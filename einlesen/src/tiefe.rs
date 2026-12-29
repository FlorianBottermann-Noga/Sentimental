//! Schätzt vor dem Parsen, wie tief eine HTML-Seite verschachtelt ist.
//!
//! Der HTML-Parser geht bei fast jedem Element die Liste der offenen Elemente durch. Bei
//! zehntausenden offenen Elementen dauert das Minuten; Browser kappen deshalb bei 512 Ebenen.
//! Hier genügt ein Durchgang durch den Quelltext mit den Regeln, die auf echten Seiten zählen:
//! Elemente ohne Inhalt, Rohtext, Endmarken, die weggelassen werden dürfen (`<p>`, `<li>`,
//! `<td>` …), und nicht geschlossene Auszeichnungen (`<b>`, `<font>` …), die der Parser im
//! nächsten Absatz wieder öffnet. Es bleibt eine Schätzung, sie braucht keinen Baum.

/// Mehr Ebenen hat keine Seite, die Menschen lesen sollen (Grenze der Browser).
pub(crate) const TIEFE_MAX: usize = 512;

/// Elemente ohne Inhalt und Endmarke.
const LEER: &[&str] = &["area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input", "keygen", "link", "meta", "param", "source", "track", "wbr"];
/// Elemente, deren Inhalt bis zur Endmarke reiner Text ist.
const ROHTEXT: &[&str] = &["script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript"];
/// Auszeichnungen: Der Parser öffnet sie nach einem geschlossenen Block wieder.
const AUSZEICHNUNG: &[&str] = &["a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u"];
/// Elemente, die einen offenen Absatz (`<p>`) beenden.
const BEENDET_ABSATZ: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "search",
    "section",
    "summary",
    "table",
    "ul",
    "li",
    "dd",
    "dt",
];
/// Elemente, die ihren Inhalt nach außen abschließen: Weggelassene Endmarken wirken nicht darüber
/// hinaus, und offene Auszeichnungen enden mit ihnen.
const GRENZE: &[&str] = &["table", "td", "th", "caption", "object", "marquee", "applet", "template", "button"];

struct Offen<'a> {
    name: &'a str,
    /// Die ganze Anfangsmarke mit Attributen; gleiche Auszeichnungen öffnet der Parser höchstens
    /// dreimal wieder.
    marke: &'a str,
    auszeichnung: bool,
}

/// Liegen in der Seite mehr als [`TIEFE_MAX`] Ebenen ineinander?
pub(crate) fn zu_tief(seite: &str) -> bool {
    tiefe(seite, TIEFE_MAX) > TIEFE_MAX
}

/// Größte geschätzte Tiefe; hört auf, sobald sie über `grenze` liegt.
fn tiefe(seite: &str, grenze: usize) -> usize {
    // Kleinbuchstaben ändern keine Bytegrenzen (nur ASCII).
    let seite = seite.to_ascii_lowercase();
    let mut offen: Vec<Offen> = Vec::new();
    let mut groesste = 0;
    let mut pos = 0;
    while let Some(i) = seite[pos..].find('<') {
        let rest = &seite[pos + i..];
        if let Some(kommentar) = rest.strip_prefix("<!--") {
            // „<!-->“ und „<!--->“ sind leere Kommentare; auch „--!>“ beendet einen.
            let laenge = if kommentar.starts_with('>') || kommentar.starts_with("->") {
                kommentar.find('>').map(|e| e + 1)
            } else {
                [kommentar.find("-->").map(|e| e + 3), kommentar.find("--!>").map(|e| e + 4)].into_iter().flatten().min()
            };
            let Some(laenge) = laenge else { break };
            pos += i + 4 + laenge;
            continue;
        }
        let ende_marke = rest.starts_with("</");
        let ab = if ende_marke { 2 } else { 1 };
        if !rest[ab..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            pos += i + 1;
            continue;
        }
        let name_laenge = rest[ab..].find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>').unwrap_or(rest.len() - ab);
        let name = &rest[ab..ab + name_laenge];
        let Some(laenge) = marke_ende(rest) else { break };
        let marke = &rest[..laenge];
        pos += i + laenge;
        if ende_marke {
            schliessen(&mut offen, name);
            continue;
        }
        if BEENDET_ABSATZ.contains(&name) {
            ohne_endmarke(&mut offen, &["p"], &[]);
        }
        match name {
            "li" => ohne_endmarke(&mut offen, &["li"], &["ul", "ol", "menu", "dir"]),
            "dt" | "dd" => ohne_endmarke(&mut offen, &["dt", "dd"], &["dl"]),
            "option" | "optgroup" => ohne_endmarke(&mut offen, &["option"], &["select", "datalist"]),
            "rt" | "rp" => ohne_endmarke(&mut offen, &["rt", "rp"], &["ruby"]),
            "td" | "th" => zelle_schliessen(&mut offen, &["td", "th"]),
            "tr" => zelle_schliessen(&mut offen, &["tr"]),
            "tbody" | "thead" | "tfoot" => zelle_schliessen(&mut offen, &["tbody", "thead", "tfoot"]),
            // Links stecken nie ineinander: Ein neuer beendet den alten.
            "a" => {
                if let Some(i) = suchen(&offen, &["a"], &[]) {
                    offen.remove(i);
                }
            }
            _ => {}
        }
        if LEER.contains(&name) {
            continue;
        }
        // In SVG und MathML gelten andere Regeln: „/>“ schließt, und nichts ist Rohtext.
        let fremd = matches!(name, "svg" | "math") || offen.iter().any(|o| matches!(o.name, "svg" | "math"));
        if ROHTEXT.contains(&name) && !fremd {
            // Bis zur Endmarke ist alles Text; ohne Endmarke bis zum Ende der Seite.
            let schluss = format!("</{name}");
            match seite[pos..].find(&schluss) {
                Some(e) => pos += e,
                None => break,
            }
            continue;
        }
        if fremd && marke.ends_with("/>") {
            continue;
        }
        offen.push(Offen { name, marke, auszeichnung: AUSZEICHNUNG.contains(&name) });
        groesste = groesste.max(offen.len());
        if groesste > grenze {
            break;
        }
    }
    groesste
}

/// Länge einer Marke bis einschließlich `>`; ein `>` in einem Wert mit Anführungszeichen zählt
/// nicht.
fn marke_ende(rest: &str) -> Option<usize> {
    #[derive(Clone, Copy, PartialEq)]
    enum Lage {
        /// Im Namen der Marke.
        Marke,
        /// Vor einem Attributnamen.
        Davor,
        Name,
        NachName,
        NachGleich,
        Wert,
        InZeichen(u8),
    }
    let mut lage = Lage::Marke;
    for (i, &b) in rest.as_bytes().iter().enumerate().skip(1) {
        let leer = b.is_ascii_whitespace();
        lage = match (lage, b) {
            (Lage::InZeichen(q), _) => {
                if b == q {
                    Lage::Davor
                } else {
                    lage
                }
            }
            (_, b'>') => return Some(i + 1),
            (Lage::Marke, _) if !leer && b != b'/' => lage,
            (Lage::NachGleich, b'"' | b'\'') => Lage::InZeichen(b),
            (Lage::NachGleich, _) if leer => lage,
            (Lage::NachGleich | Lage::Wert, _) => {
                if leer {
                    Lage::Davor
                } else {
                    Lage::Wert
                }
            }
            (Lage::Name | Lage::NachName, b'=') => Lage::NachGleich,
            (Lage::Name | Lage::NachName, _) if leer => Lage::NachName,
            (_, b'/') => Lage::Davor,
            (Lage::Marke | Lage::Davor, _) if leer => Lage::Davor,
            _ => Lage::Name,
        };
    }
    None
}

/// Das innerste offene Element mit einem dieser Namen, höchstens bis zu einer Grenze.
fn suchen(offen: &[Offen], namen: &[&str], halt: &[&str]) -> Option<usize> {
    for (i, o) in offen.iter().enumerate().rev() {
        if namen.contains(&o.name) {
            return Some(i);
        }
        if GRENZE.contains(&o.name) || halt.contains(&o.name) {
            return None;
        }
    }
    None
}

/// Ein neues Element beendet ein offenes, dessen Endmarke fehlen darf.
fn ohne_endmarke(offen: &mut Vec<Offen>, namen: &[&str], halt: &[&str]) {
    if let Some(i) = suchen(offen, namen, halt) {
        kuerzen(offen, i);
    }
}

/// Eine neue Zelle, Zeile oder Gruppe beendet die vorige derselben Tabelle.
fn zelle_schliessen(offen: &mut Vec<Offen>, namen: &[&str]) {
    let tabelle = offen.iter().rposition(|o| o.name == "table").map_or(0, |t| t + 1);
    if let Some(i) = offen[tabelle..].iter().position(|o| namen.contains(&o.name)) {
        offen.truncate(tabelle + i);
    }
}

/// Eine Endmarke schließt das innerste Element dieses Namens; ohne passendes bleibt sie wirkungslos.
fn schliessen(offen: &mut Vec<Offen>, name: &str) {
    if AUSZEICHNUNG.contains(&name) {
        if let Some(i) = suchen(offen, &[name], &[]) {
            offen.remove(i);
        }
        return;
    }
    // Zellen und Zeilen enden über Grenzen hinweg, alles andere nur bis zur nächsten.
    let i = if matches!(name, "table" | "tr" | "td" | "th" | "tbody" | "thead" | "tfoot") { offen.iter().rposition(|o| o.name == name) } else { suchen(offen, &[name], &[]) };
    if let Some(i) = i {
        kuerzen(offen, i);
    }
}

/// Schließt alles ab `i`. Offene Auszeichnungen darin öffnet der Parser beim nächsten Text wieder
/// (gleiche höchstens dreimal), außer eine Grenze wurde geschlossen.
fn kuerzen(offen: &mut Vec<Offen>, i: usize) {
    let weg = offen.split_off(i);
    if GRENZE.contains(&weg[0].name) {
        return;
    }
    for o in weg.into_iter().filter(|o| o.auszeichnung) {
        if offen.iter().rev().take_while(|x| !GRENZE.contains(&x.name)).filter(|x| x.marke == o.marke).count() < 3 {
            offen.push(o);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scraper::{Html, Node};

    /// Die wirkliche Tiefe im Baum des Parsers (ohne `html` und `body`).
    fn gemessen(seite: &str) -> usize {
        let d = Html::parse_document(seite);
        d.tree
            .nodes()
            .filter(|n| matches!(n.value(), Node::Element(_)))
            .map(|n| n.ancestors().filter(|a| matches!(a.value(), Node::Element(_))).count() + 1)
            .max()
            .unwrap_or(0)
            .saturating_sub(2)
    }

    #[test]
    fn schaetzung_passt_zum_parser() {
        let viele = |s: &str| s.repeat(40);
        for seite in [
            viele("<p>Absatz ohne Ende"),
            viele("<ul><li>eins<li>zwei</ul>"),
            format!("<ul>{}</ul>", viele("<li><b>Punkt</b> ohne Endmarke")),
            format!("<table>{}</table>", viele("<tr><td>a<td>b")),
            format!("<dl>{}</dl>", viele("<dt>Wort<dd>Erklärung")),
            viele("<div><br><img src=x><hr>Text</div>"),
            viele("<a name=x>Anker ohne Ende "),
            viele("<div><a href=x>Link</div>"),
            viele("<div>"),
            viele("<DIV CLASS='a>b'><P>x</P>"),
            viele("<b>"),
            format!("{}{}", viele("<b>"), viele("<div></div>")),
            viele("<table><tr><td>"),
            viele("<div></div></div></span>"),
            "<div><!-- <div><div><div> --><p>x</p></div>".to_string(),
            format!("<!-- x --!>{}", viele("<div>")),
            format!("<x=\">{}", viele("<div>")),
            format!("<div a=b= \">{}", viele("<div>")),
            format!("<div a = '>' b=\"x'>\" c=d/e>{}", viele("<div>")),
            format!("<svg><title>{}", viele("<div>")),
            "<div><script>if (a<b) { x('<div><div><div>'); }</script></div>".to_string(),
            viele("<svg><path d='M0'/><g><rect/></g></svg>"),
            format!("<select>{}</select>", viele("<option>a")),
            viele("<h2>Kopf</h2><p>Text <em>betont</em> und <a href='#'>Link</a>.</p>"),
        ] {
            let (s, g) = (tiefe(&seite, 100_000), gemessen(&seite));
            // Tabellen bekommen vom Parser ein `tbody` je Ebene, ein Rahmenelement mehr schadet nicht.
            let tbody = seite.matches("<table").count().min(40);
            assert!(s <= g + 2 && s + tbody + 3 >= g, "geschätzt {s}, gemessen {g}: {}", &seite[..seite.len().min(60)]);
        }
    }

    #[test]
    fn nicht_geschlossene_auszeichnungen() {
        // Je Absatz eine offene Auszeichnung: gleiche öffnet der Parser höchstens dreimal wieder.
        assert!(!zu_tief(&"<p><font color=red>Alter Text".repeat(5000)));
        // Verschiedene sammeln sich an, auch im Baum.
        let verschieden: String = (0..40).map(|i| format!("<p><font color=c{i}>Text")).collect();
        let (s, g) = (tiefe(&verschieden, 1000), gemessen(&verschieden));
        assert!(s.abs_diff(g) <= 2, "geschätzt {s}, gemessen {g}");
        let viele: String = (0..600).map(|i| format!("<p><font color=c{i}>Text")).collect();
        assert!(zu_tief(&viele));
    }

    #[test]
    fn grenze() {
        assert!(!zu_tief(&"<div>".repeat(TIEFE_MAX)));
        assert!(zu_tief(&"<div>".repeat(TIEFE_MAX + 1)));
        assert!(!zu_tief(&"<div>Text</div>".repeat(20_000)));
        assert!(!zu_tief(&"<p>Text<br>".repeat(20_000)));
        assert!(!zu_tief("<"));
        assert!(!zu_tief("a < b und <3 <!-- offen"));
        assert!(!zu_tief("<div title='"));
        assert!(!zu_tief("<!--><p>x"));
        assert!(!zu_tief("Grüße <ä> €"));
    }
}
