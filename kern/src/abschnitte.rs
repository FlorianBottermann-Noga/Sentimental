//! Zerlegung eines Texts in Abschnitte (meist Sätze oder Zeilen).
//!
//! Regeln, bewusst einfach und nachvollziehbar:
//! - Ein Abschnitt endet nach `.`, `!`, `?` oder `…` (auch mehrfach, auch mit schließendem
//!   Anführungszeichen oder Klammer), wenn danach Leerraum oder das Textende folgt.
//! - Ein Zeilenumbruch beendet einen Abschnitt immer (Listen, Tabellenzeilen, Absätze).
//! - Kein Ende nach einem Punkt hinter einer Abkürzung („z. B.“, „Dr.“, „bzw.“), einem einzelnen
//!   Buchstaben oder einer ein- bis zweistelligen Zahl („12. November“), wohl aber nach einem
//!   Spielstand oder einer Uhrzeit („3:1.“, „18:30.“).
//! - Leerraum gehört zum vorangehenden Abschnitt; ein Abschnitt ohne Buchstaben und Ziffern
//!   („---“) wird dem vorigen angehängt.
//!
//! Die Abschnitte ergeben aneinandergereiht genau den Text: Nichts geht verloren, nichts wird
//! verändert. Darauf beruhen die Markierungen in der Oberfläche und die Prüfsummen.

/// Abkürzungen (klein, ohne Punkt), nach denen kein Satz endet.
const ABKUERZUNGEN: &[&str] = &[
    "bzw", "dr", "nr", "ca", "usw", "etc", "vgl", "ggf", "inkl", "evtl", "prof", "str", "mio", "mrd", "abs", "bspw", "sog", "geb", "jh", "jhd", "tel", "hr", "fr", "zb", "dh",
    "ua", "uvm", "mind", "max", "min", "bd", "hrsg", "aufl", "kap", "abb", "tab", "jan", "feb", "mär", "apr", "jun", "jul", "aug", "sep", "sept", "okt", "nov", "dez",
];

fn schliessend(c: char) -> bool {
    matches!(c, ')' | ']' | '"' | '\'' | '“' | '”' | '«' | '»' | '’' | '‘')
}

fn satzzeichen(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

/// Das Wort vor dem Punkt an `punkt` (Zeichenindex), klein und ohne innere Punkte.
fn wort_davor(zeichen: &[(usize, char)], punkt: usize) -> String {
    let mut i = punkt;
    let mut wort = Vec::new();
    while i > 0 {
        let c = zeichen[i - 1].1;
        if c.is_alphanumeric() || (c == '.' && i >= 2 && zeichen[i - 2].1.is_alphanumeric()) {
            if c != '.' {
                wort.push(c);
            }
            i -= 1;
        } else {
            break;
        }
    }
    wort.reverse();
    wort.into_iter().collect::<String>().to_lowercase()
}

fn kein_satzende(zeichen: &[(usize, char)], punkt: usize) -> bool {
    let w = wort_davor(zeichen, punkt);
    if w.is_empty() {
        return false;
    }
    let einbuchstabe = w.chars().count() == 1 && w.chars().all(char::is_alphabetic);
    let ziffern = w.chars().count() <= 2 && w.chars().all(|c| c.is_ascii_digit());
    // „3:1.“, „18:30.“ und „2,5.“ sind keine Ordnungszahlen.
    let davor = punkt.checked_sub(w.chars().count() + 1).map(|i| zeichen[i].1);
    let ordnungszahl = ziffern && !matches!(davor, Some(':' | ','));
    einbuchstabe || ordnungszahl || ABKUERZUNGEN.contains(&w.as_str())
}

/// Zerlegt einen Text lückenlos in Abschnitte.
pub fn zerlegen(text: &str) -> Vec<&str> {
    let zeichen: Vec<(usize, char)> = text.char_indices().collect();
    let n = zeichen.len();
    let byte = |i: usize| if i < n { zeichen[i].0 } else { text.len() };
    let mut grenzen = Vec::new();
    let mut i = 0;
    while i < n {
        let c = zeichen[i].1;
        let mut ende = None;
        if c == '\n' {
            ende = Some(i + 1);
        } else if satzzeichen(c) && !(c == '.' && kein_satzende(&zeichen, i)) {
            let mut j = i + 1;
            while j < n && (satzzeichen(zeichen[j].1) || schliessend(zeichen[j].1)) {
                j += 1;
            }
            if j == n || zeichen[j].1.is_whitespace() {
                ende = Some(j);
            }
        }
        match ende {
            Some(mut j) => {
                // Folgender Leerraum gehört dazu (auch weitere Zeilenumbrüche).
                while j < n && zeichen[j].1.is_whitespace() {
                    j += 1;
                }
                grenzen.push(j);
                i = j;
            }
            None => i += 1,
        }
    }
    if grenzen.last() != Some(&n) {
        grenzen.push(n);
    }
    let mut teile: Vec<&str> = Vec::new();
    let mut start = 0;
    for g in grenzen {
        if g <= start {
            continue;
        }
        let teil = &text[byte(start)..byte(g)];
        let hat_inhalt = teil.chars().any(char::is_alphanumeric);
        match teile.last_mut() {
            Some(letzter) if !hat_inhalt => {
                // Ohne Buchstaben und Ziffern an den vorigen Abschnitt hängen (bleibt lückenlos).
                let anfang = letzter.as_ptr() as usize - text.as_ptr() as usize;
                *letzter = &text[anfang..byte(g)];
            }
            _ => teile.push(teil),
        }
        start = g;
    }
    teile
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pruefen(text: &str, erwartet: &[&str]) {
        let t = zerlegen(text);
        assert_eq!(t, erwartet, "{text:?}");
        assert_eq!(t.concat(), text, "lückenlos");
    }

    #[test]
    fn saetze_und_zeilen() {
        pruefen("Der Kuchen war hervorragend. Der Kaffee leider kalt.", &["Der Kuchen war hervorragend. ", "Der Kaffee leider kalt."]);
        pruefen("Punkt eins\nPunkt zwei\n\nDritter Absatz", &["Punkt eins\n", "Punkt zwei\n\n", "Dritter Absatz"]);
        pruefen("Wirklich?! Ja … vielleicht.", &["Wirklich?! ", "Ja … ", "vielleicht."]);
        pruefen("Rheinau gewinnt mit 3:1. Der Sturm traf.", &["Rheinau gewinnt mit 3:1. ", "Der Sturm traf."]);
        pruefen("Sie kam um 18:30. Es war der 3. Versuch.", &["Sie kam um 18:30. ", "Es war der 3. Versuch."]);
        pruefen("Er sagte: „Das ist toll.“ Dann ging er.", &["Er sagte: „Das ist toll.“ ", "Dann ging er."]);
    }

    #[test]
    fn abkuerzungen_und_zahlen_beenden_keinen_satz() {
        pruefen("Am 12. November kam z. B. Dr. Müller. Gut!", &["Am 12. November kam z. B. Dr. Müller. ", "Gut!"]);
        pruefen("Das war bzw. ist so, d.h. richtig. Im Jahr 2026. Ende.", &["Das war bzw. ist so, d.h. richtig. ", "Im Jahr 2026. ", "Ende."]);
        pruefen("Die Version 1.5 ist da.", &["Die Version 1.5 ist da."]);
    }

    #[test]
    fn leerraum_und_zeichen_ohne_inhalt() {
        pruefen("  Vorne Leerraum.  ", &["  Vorne Leerraum.  "]);
        pruefen("Gut. --- \nSchlecht.", &["Gut. --- \n", "Schlecht."]);
        pruefen("---\nText", &["---\n", "Text"]);
        pruefen("", &[]);
        pruefen("Ohne Punkt am Ende", &["Ohne Punkt am Ende"]);
        pruefen("Emoji 😀 drin. Ölpreis hoch!", &["Emoji 😀 drin. ", "Ölpreis hoch!"]);
    }
}
