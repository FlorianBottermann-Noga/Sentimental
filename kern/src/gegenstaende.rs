//! Gegenstände: worüber gesprochen wird.
//!
//! Nennt das Verfahren zu jedem Beleg den Gegenstand (Sprachmodell), zählen genau diese: Je
//! Abschnitt und Gegenstand ergibt sich die Bewertung aus seinen Belegen (positiv und negativ:
//! gemischt). Sonst gilt eine einfache, offen benannte Näherung: Kandidaten sind Wörter, die
//! großgeschrieben sind (im Deutschen meist Nomen), nicht am Anfang eines Abschnitts stehen,
//! mindestens drei Buchstaben haben, kein Füllwort und kein Wertungswort sind. Ein Gegenstand
//! übernimmt dann die Bewertung der Abschnitte, in denen er vorkommt.
//!
//! Wortformen eines Nomens zählen zusammen, wenn beide im Text stehen („Preis“ und „Preise“);
//! die Regeln sind dieselben wie in der Wortwolke ([`crate::wortwolke`]). Gezeigt wird die
//! Grundform, die übrigen stehen in `Gegenstand::formen`.
//!
//! Sprachmodelle nennen denselben Gegenstand mal mit, mal ohne Artikel und beugen Adjektive
//! nicht immer richtig („Das Café am Ufer“, „veganer Angebot“). [`benennen`] vereinheitlicht das,
//! bevor gezählt wird: „Café am Ufer“, „veganes Angebot“. Steht dasselbe Nomen mal mit, mal ohne
//! Adjektiv da („alte Brücke“, „Brücke“), ist das ein Gegenstand ([`naehere_bezeichnungen`]).

use crate::modell::{Abschnitt, Gegenstand, Klasse};
use crate::verfahren::{woerter, Verfahren};
use std::collections::{BTreeMap, BTreeSet};

/// Höchstens so viele Gegenstände kommen in eine Analyse.
pub const GEGENSTAENDE_MAX: usize = 40;

/// Großgeschriebene Wörter, die keine Gegenstände sind (Anrede, Pronomen, Wochentage …).
const FUELLWOERTER: &[&str] = &[
    "sie",
    "ihr",
    "ihre",
    "ihnen",
    "ihrer",
    "ich",
    "wir",
    "uns",
    "herr",
    "frau",
    "montag",
    "dienstag",
    "mittwoch",
    "donnerstag",
    "freitag",
    "samstag",
    "sonntag",
    "januar",
    "februar",
    "märz",
    "april",
    "mai",
    "juni",
    "juli",
    "august",
    "september",
    "oktober",
    "november",
    "dezember",
    "jahr",
    "jahre",
    "jahren",
    "tag",
    "tage",
    "tagen",
    "woche",
    "wochen",
    "monat",
    "monate",
    "uhr",
    "mal",
    "teil",
    "art",
    "weise",
    "ende",
    "anfang",
    "seite",
    "prozent",
    "euro",
];

/// Ist das Wort ein Kandidat für einen Gegenstand (ohne Lage im Satz)?
fn kandidat(w: &str, verfahren: &dyn Verfahren) -> bool {
    let erster = w.chars().next();
    erster.is_some_and(char::is_uppercase)
        && w.chars().filter(|c| c.is_alphabetic()).count() >= 3
        && !w.chars().all(char::is_uppercase) // Abkürzungen in Großbuchstaben bleiben außen vor
        && !FUELLWOERTER.contains(&w.to_lowercase().as_str())
        && !verfahren.ist_wertungswort(w)
}

/// Artikel, die vor einem Gegenstand wegfallen.
const ARTIKEL: &[&str] = &["der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "eines"];

/// Einheitlicher Name eines Gegenstands, wie ihn das Sprachmodell zum Abschnitt nennt: ohne
/// Artikel, und das Adjektiv davor so gebeugt, wie es ohne Artikel heißt („das vegane Angebot“
/// wird „veganes Angebot“). Das Geschlecht verrät der Artikel im Abschnitt; steht dort keiner oder
/// ist er mehrdeutig („dem“), bleibt die Form des Modells. Gehört der Artikel zum Namen (im Text
/// mitten im Satz großgeschrieben, „in Die Brücke“), bleibt alles, wie es ist.
pub(crate) fn benennen(name: &str, abschnitt: &str) -> String {
    let mut w: Vec<&str> = name.split_whitespace().collect();
    let artikel = w.first().map(|a| a.to_lowercase()).filter(|a| w.len() > 1 && ARTIKEL.contains(&a.as_str()));
    if artikel.is_some() {
        if artikel_im_eigennamen(w[0], w[1], abschnitt) {
            return name.to_string();
        }
        w.remove(0);
    }
    let ohne = w.join(" ");
    // Nur „Adjektiv(e) + Nomen“ am Anfang; alles andere („zwei Züge“) bleibt.
    let Some(n) = w.iter().position(|x| x.chars().next().is_some_and(char::is_uppercase)).filter(|&n| n > 0) else { return ohne };
    let Some(teile) = w[..n].iter().map(|x| adjektiv(x)).collect::<Option<Vec<_>>>() else { return ohne };
    let text: Vec<&str> = woerter(abschnitt).iter().map(|x| x.text).collect();
    let im_text = text.windows(n + 2).find_map(|f| {
        let gleich = f[n + 1] == w[n] && teile.iter().zip(&f[1..=n]).all(|(t, x)| adjektiv(x).is_some_and(|a| a.0 == t.0));
        gleich.then(|| starke_endung(&f[0].to_lowercase(), adjektiv(f[1])?.1, w[n])).flatten()
    });
    let Some(endung) = im_text.or_else(|| starke_endung(&artikel?, teile[0].1, w[n])) else { return ohne };
    let mut aus: Vec<String> = teile.iter().map(|(stamm, _)| format!("{stamm}{endung}")).collect();
    aus.extend(w[n..].iter().map(|x| x.to_string()));
    aus.join(" ")
}

/// Stamm und Endung eines gebeugten Adjektivs („vegane“: „vegan“, „e“); sonst nichts.
fn adjektiv(w: &str) -> Option<(&str, &str)> {
    ["en", "em", "er", "es", "e"].iter().find_map(|e| {
        let stamm = w.strip_suffix(e)?;
        (stamm.chars().count() >= 2 && stamm.chars().all(|c| c.is_lowercase() || c == '-')).then(|| (stamm, &w[stamm.len()..]))
    })
}

/// Endung des Adjektivs ohne Artikel im Werfall, hergeleitet aus Artikel und Endung im Satz.
/// Mehrdeutiges („dem neuen“: Bus oder Haus?) gibt nichts.
fn starke_endung(artikel: &str, endung: &str, nomen: &str) -> Option<&'static str> {
    // „ein“, „kein“, „mein“ … und was daran hängt („eine“: „e“).
    let begleiter = ["ein", "kein", "mein", "dein", "sein", "ihr", "unser", "euer"].iter().find_map(|b| artikel.strip_prefix(b));
    match (artikel, begleiter, endung) {
        ("das", _, "e") | (_, Some(""), "es") => Some("es"),
        ("der", _, "e") | (_, Some(""), "er") => Some("er"),
        // „die neue Halle“, „die neuen Züge“, „der neuen Halle“, „zur neuen Halle“
        ("die", _, "e" | "en") | ("der" | "zur", _, "en") | (_, Some("e"), "e" | "en") | (_, Some("er"), "en") => Some("e"),
        ("einen", _, "en") => Some("er"),
        // „den neuen Tisch“; endet das Nomen auf n oder s, kann es auch Mehrzahl sein („den neuen Wagen“)
        ("den", _, "en") | (_, Some("en"), "en") if !nomen.ends_with(['n', 's']) => Some("er"),
        _ => None,
    }
}

/// Steht „Die Brücke“ mitten im Satz mit großem Artikel, ist er Teil eines Eigennamens.
fn artikel_im_eigennamen(artikel: &str, naechstes: &str, abschnitt: &str) -> bool {
    artikel.starts_with(char::is_uppercase)
        && abschnitt.match_indices(&format!("{artikel} {naechstes}")).any(|(b, _)| abschnitt[..b].trim_end().chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == ','))
}

/// „alte Brücke“ meint dieselbe Sache wie „Brücke“, wenn beides vorkommt und das Adjektiv nichts
/// unterscheidet: Nennt ein Text auch die „neue Brücke“, bleiben alle getrennt. Ergibt je Name mit
/// Adjektiv (klein geschrieben) die Grundform des Nomens.
fn naehere_bezeichnungen(namen: &[&str], grundform: &dyn Fn(&str) -> String) -> BTreeMap<String, String> {
    let allein: BTreeSet<String> = namen.iter().filter(|n| !n.contains(char::is_whitespace)).map(|n| grundform(n)).collect();
    // Je Nomen: welche Adjektive (Stämme) davor stehen und in welchen Namen.
    let mut je: BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> = BTreeMap::new();
    for name in namen {
        let w: Vec<&str> = name.split_whitespace().collect();
        let Some((nomen, davor)) = w.split_last().filter(|(n, d)| !d.is_empty() && n.starts_with(char::is_uppercase)) else { continue };
        let Some(staemme) = davor.iter().map(|x| adjektiv(x).map(|a| a.0)).collect::<Option<Vec<_>>>() else { continue };
        let e = je.entry(grundform(nomen)).or_default();
        e.0.insert(staemme.join(" "));
        e.1.insert(name.to_lowercase());
    }
    je.into_iter()
        .filter(|(nomen, (adjektive, _))| adjektive.len() == 1 && allein.contains(nomen))
        .flat_map(|(nomen, (_, namen))| namen.into_iter().map(move |n| (n, nomen.clone())))
        .collect()
}

/// Sammelt Gegenstände aus bewerteten Abschnitten, nach Nennungen absteigend.
pub fn sammeln(abschnitte: &[Abschnitt], verfahren: &dyn Verfahren) -> Vec<Gegenstand> {
    let mut je: BTreeMap<String, Gegenstand> = BTreeMap::new();
    let genannt = verfahren.info().gegenstaende_genannt;
    let namen: Vec<&str> = if genannt {
        abschnitte.iter().flat_map(|a| a.belege.iter().filter_map(|b| b.gegenstand.as_deref())).collect()
    } else {
        abschnitte.iter().flat_map(|a| woerter(&a.text).into_iter().skip(1).map(|w| w.text).filter(|w| kandidat(w, verfahren))).collect()
    };
    // Nur einzelne Wörter: „warme Küche“ hat keine Grundform.
    let grundformen = crate::wortwolke::nomen_grundformen(namen.iter().copied().filter(|n| !n.contains(char::is_whitespace)));
    let grundform = |name: &str| grundformen.get(&crate::wortwolke::gefaltet(name)).cloned().unwrap_or_else(|| name.to_lowercase());
    let naeher = if genannt { naehere_bezeichnungen(&namen, &grundform) } else { BTreeMap::new() };
    let schluessel = |name: &str| naeher.get(&name.to_lowercase()).cloned().unwrap_or_else(|| grundform(name));
    // Eine neue Form merken; die Grundform (kürzeste, bei Gleichstand die erste) wird der Name.
    let form = |g: &mut Gegenstand, name: &str| {
        let bekannt = |f: &str| f.to_lowercase() == name.to_lowercase();
        if bekannt(&g.name) || g.formen.iter().any(|f| bekannt(f)) {
            return;
        }
        if name.chars().count() < g.name.chars().count() {
            g.formen.push(std::mem::replace(&mut g.name, name.to_string()));
        } else {
            g.formen.push(name.to_string());
        }
    };
    let neu = |name: &str| Gegenstand { name: name.to_string(), formen: Vec::new(), nennungen: 0, positiv: 0, neutral: 0, negativ: 0, gemischt: 0, saldo: 0.0 };
    if genannt {
        for a in abschnitte {
            // Je Gegenstand im Abschnitt: Richtungen seiner Belege.
            let mut hier: BTreeMap<String, (Vec<String>, bool, bool)> = BTreeMap::new();
            for b in &a.belege {
                let Some(name) = &b.gegenstand else { continue };
                let e = hier.entry(schluessel(name)).or_default();
                e.0.push(name.clone());
                e.1 |= b.richtung == Klasse::Positiv;
                e.2 |= b.richtung == Klasse::Negativ;
            }
            for (s, (namen, pos, neg)) in hier {
                let g = je.entry(s).or_insert_with(|| neu(&namen[0]));
                namen.iter().for_each(|n| form(g, n));
                g.nennungen += 1;
                match (pos, neg) {
                    (true, true) => g.gemischt += 1,
                    (true, false) => g.positiv += 1,
                    (false, true) => g.negativ += 1,
                    (false, false) => g.neutral += 1,
                }
            }
        }
        return ordnen(je);
    }
    for a in abschnitte {
        let mut gesehen: Vec<String> = Vec::new();
        for (i, w) in woerter(&a.text).iter().enumerate() {
            if i == 0 || !kandidat(w.text, verfahren) {
                continue;
            }
            let s = schluessel(w.text);
            let g = je.entry(s.clone()).or_insert_with(|| neu(w.text));
            form(g, w.text);
            if gesehen.contains(&s) {
                continue; // je Abschnitt einmal
            }
            gesehen.push(s);
            g.nennungen += 1;
            match a.klasse {
                Klasse::Positiv => g.positiv += 1,
                Klasse::Neutral => g.neutral += 1,
                Klasse::Negativ => g.negativ += 1,
                Klasse::Gemischt => g.gemischt += 1,
                Klasse::NichtBeurteilbar => {}
            }
        }
    }
    ordnen(je)
}

/// Saldo je Gegenstand, nach Nennungen absteigend, höchstens [`GEGENSTAENDE_MAX`].
fn ordnen(je: BTreeMap<String, Gegenstand>) -> Vec<Gegenstand> {
    let mut liste: Vec<Gegenstand> = je
        .into_values()
        .map(|mut g| {
            let bewertbar = g.positiv + g.neutral + g.negativ + g.gemischt;
            g.saldo = if bewertbar == 0 { 0.0 } else { (g.positiv as f64 - g.negativ as f64) / bewertbar as f64 };
            g
        })
        .collect();
    liste.sort_by(|a, b| b.nennungen.cmp(&a.nennungen).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    liste.truncate(GEGENSTAENDE_MAX);
    liste
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::{Beleg, VerfahrenInfo};
    use crate::verfahren::DemoWortliste;

    fn abschnitt(text: &str, klasse: Klasse) -> Abschnitt {
        Abschnitt { quelle_id: "q".into(), nr: 0, text: text.into(), klasse, belege: vec![], hinweise: vec![], zeile: None, datum: None, gruppe: None, zeit: None, entscheid: None }
    }

    #[test]
    fn namen_ohne_artikel_und_richtig_gebeugt() {
        let fall = |name: &str, text: &str, soll: &str| assert_eq!(benennen(name, text), soll, "{name} in „{text}“");
        fall("veganer Angebot", "Das vegane Angebot ist sehr dünn.", "veganes Angebot");
        fall("Das vegane Angebot", "Das vegane Angebot ist sehr dünn.", "veganes Angebot");
        fall("Das Café am Ufer", "Das Café am Ufer ist gemütlich.", "Café am Ufer");
        fall("Die alte Brücke", "Die alte Brücke ist schön.", "alte Brücke");
        fall("alten Brücke", "Ich war auf der alten Brücke.", "alte Brücke");
        fall("neue Bus", "Der neue Bus ist leise.", "neuer Bus");
        fall("neuen Tisch", "Wir finden den neuen Tisch gut.", "neuer Tisch");
        fall("neuen Fahrplan", "Es gibt einen neuen Fahrplan, prima.", "neuer Fahrplan");
        fall("neue kleine Haus", "Das neue kleine Haus ist hübsch.", "neues kleines Haus");
        fall("gutes vegetarisches Gericht", "Endlich gibt es ein gutes vegetarisches Gericht.", "gutes vegetarisches Gericht");
        fall("schlechten Wege", "Die schlechten Wege nerven.", "schlechte Wege");
        // Mehrdeutig, ohne Artikel im Text oder kein Adjektiv: Die Form des Modells bleibt.
        fall("neuen Wagen", "In den neuen Wagen ist es laut.", "neuen Wagen");
        fall("neuen Haus", "Vor dem neuen Haus steht ein Baum.", "neuen Haus");
        fall("frisches Brot", "Frisches Brot am Morgen, herrlich.", "frisches Brot");
        fall("zwei Züge", "Die zwei Züge fielen aus.", "zwei Züge");
        fall("Person", "Er war sehr freundlich.", "Person");
        fall("Die", "Die war gut.", "Die");
        // Der Artikel gehört zum Namen, wenn er mitten im Satz großgeschrieben ist.
        fall("Die Laterne", "Gestern in Die Laterne gelesen, sehr gut.", "Die Laterne");
        fall("Die Laterne", "Die Laterne flackert. Die Laterne stört.", "Laterne");
    }

    #[test]
    fn gegenstaende_mit_bewertung() {
        let a = vec![
            abschnitt("Der Kaffee war heiß und der Kuchen frisch.", Klasse::Positiv),
            abschnitt("Leider war der Kaffee am Montag kalt, Kaffee!", Klasse::Negativ),
            abschnitt("Kaffee ist ein Getränk aus der EU.", Klasse::Neutral),
        ];
        let g = sammeln(&a, &DemoWortliste);
        let namen: Vec<&str> = g.iter().map(|x| x.name.as_str()).collect();
        // „Kaffee“ am Satzanfang zählt nicht; je Abschnitt einmal; Wochentag, Abkürzung und
        // Wertungswort („Leider“ steht ohnehin vorn) bleiben außen vor.
        assert_eq!(namen, vec!["Kaffee", "Getränk", "Kuchen"]);
        let kaffee = &g[0];
        assert_eq!((kaffee.nennungen, kaffee.positiv, kaffee.negativ), (2, 1, 1));
        assert_eq!(kaffee.saldo, 0.0);
        assert_eq!(g[2].saldo, 1.0);
    }

    #[test]
    fn wortformen_zaehlen_zusammen() {
        let a = vec![
            abschnitt("Hier sind die Preise hoch.", Klasse::Negativ),
            abschnitt("Für den Preis ist das Essen gut.", Klasse::Positiv),
            abschnitt("Wegen des Preises kommt hier jeder Spieler zum Spiel.", Klasse::Neutral),
        ];
        let g = sammeln(&a, &DemoWortliste);
        assert_eq!((g[0].name.as_str(), g[0].nennungen, g[0].positiv, g[0].negativ), ("Preis", 3, 1, 1));
        assert_eq!(g[0].formen, vec!["Preise", "Preises"]);
        // „Spieler“ ist kein „Spiel“.
        assert!(g.iter().any(|x| x.name == "Spieler") && g.iter().any(|x| x.name == "Spiel"));
    }

    /// Ein Verfahren, das die Gegenstände selbst nennt (wie das Sprachmodell).
    struct Nennt;
    impl Verfahren for Nennt {
        fn info(&self) -> VerfahrenInfo {
            VerfahrenInfo { gegenstaende_genannt: true, ..DemoWortliste.info() }
        }
        fn bewerten(&self, a: &str) -> crate::verfahren::Bewertung {
            DemoWortliste.bewerten(a)
        }
        fn ist_wertungswort(&self, _: &str) -> bool {
            false
        }
    }

    fn b(g: &str, r: Klasse) -> Beleg {
        Beleg { von: 0, bis: 1, wort: "x".into(), richtung: r, verneint: false, gegenstand: Some(g.into()) }
    }

    #[test]
    fn mit_und_ohne_adjektiv_ist_ein_gegenstand() {
        let zaehlen = |namen: &[&str]| -> Vec<(String, usize)> {
            let a: Vec<Abschnitt> = namen
                .iter()
                .map(|n| {
                    let mut a = abschnitt("x", Klasse::Positiv);
                    a.belege = vec![b(n, Klasse::Positiv)];
                    a
                })
                .collect();
            sammeln(&a, &Nennt).into_iter().map(|g| (g.name, g.nennungen)).collect()
        };
        let soll = |x: &[(&str, usize)]| x.iter().map(|(n, z)| (n.to_string(), *z)).collect::<Vec<_>>();
        assert_eq!(zaehlen(&["alte Brücke", "Brücke", "alte Brücke", "Geländer aus Beton"]), soll(&[("Brücke", 3), ("Geländer aus Beton", 1)]));
        // Unterscheidet das Adjektiv, bleibt alles getrennt.
        assert_eq!(zaehlen(&["alte Brücke", "neue Brücke", "Brücke"]), soll(&[("alte Brücke", 1), ("Brücke", 1), ("neue Brücke", 1)]));
        // Das Nomen steht nie allein: Der genauere Name bleibt.
        assert_eq!(zaehlen(&["veganes Angebot", "Suppe"]), soll(&[("Suppe", 1), ("veganes Angebot", 1)]));
    }

    #[test]
    fn gegenstaende_aus_den_belegen() {
        let mut a1 = abschnitt("Kuchen gut, Kaffee kalt, aber der Kaffee duftet.", Klasse::Gemischt);
        a1.belege = vec![b("Kuchen", Klasse::Positiv), b("Kaffee", Klasse::Negativ), b("kaffee", Klasse::Positiv)];
        let mut a2 = abschnitt("Der Kaffee war heiß.", Klasse::Positiv);
        a2.belege = vec![b("Kaffee", Klasse::Positiv)];
        let a3 = abschnitt("Die Bibliothek öffnet um neun.", Klasse::Neutral);
        let g = sammeln(&[a1, a2, a3], &Nennt);
        // Nur benannte Gegenstände; „Bibliothek“ ohne Wertung erscheint nicht.
        assert_eq!(g.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["Kaffee", "Kuchen"]);
        assert_eq!((g[0].nennungen, g[0].positiv, g[0].gemischt, g[0].negativ), (2, 1, 1, 0));
        assert_eq!(g[0].saldo, 0.5);
    }
}
