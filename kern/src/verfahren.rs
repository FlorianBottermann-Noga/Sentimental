//! Analyseverfahren: die Schnittstelle und eine kleine Demo-Wortliste für Tests.
//!
//! Die App bewertet mit dem lokalen Sprachmodell (`src-tauri`, [`crate::sprachmodell`]) hinter
//! derselben Schnittstelle. Die Demo-Wortliste erscheint nicht in der Oberfläche; sie macht den
//! Kern ohne Modell testbar. Jedes Verfahren beschreibt sich selbst ([`VerfahrenInfo`]); das
//! steht in jeder Analyse und in jedem Bericht.

use crate::modell::{Beleg, Klasse, VerfahrenInfo};

/// Bewertung eines Abschnitts.
#[derive(Clone, Debug, PartialEq)]
pub struct Bewertung {
    pub klasse: Klasse,
    pub belege: Vec<Beleg>,
    pub hinweise: Vec<String>,
}

/// Warum eine Analyse nicht zu Ende kam.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Abbruch {
    /// Auf Wunsch abgebrochen.
    Abgebrochen,
    /// Das Verfahren ist als Ganzes gescheitert (etwa der Modellprozess); der Text sagt warum.
    Fehler(String),
}

impl std::fmt::Display for Abbruch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Abbruch::Abgebrochen => f.write_str("Analyse abgebrochen."),
            Abbruch::Fehler(t) => f.write_str(t),
        }
    }
}

impl std::error::Error for Abbruch {}

pub trait Verfahren: Send + Sync {
    fn info(&self) -> VerfahrenInfo;
    /// Bewertet einen Abschnitt (Text, wie er in der Quelle steht).
    fn bewerten(&self, abschnitt: &str) -> Bewertung;
    /// Ist ein Wort selbst ein Wertungswort dieses Verfahrens? (Für die Gegenstände: Ein
    /// Wertungswort ist kein Gegenstand.)
    fn ist_wertungswort(&self, wort: &str) -> bool;
    /// Bewertet viele Abschnitte in dieser Reihenfolge. `fortschritt(fertig)` wird nach jeder
    /// fertigen Bewertung gerufen; gibt es `false` zurück, bricht die Bewertung ab. Verfahren,
    /// die mehrere Abschnitte zugleich rechnen (Sprachmodell), überschreiben das.
    fn bewerten_alle(&self, abschnitte: &[&str], fortschritt: &mut dyn FnMut(usize) -> bool) -> Result<Vec<Bewertung>, Abbruch> {
        let mut aus = Vec::with_capacity(abschnitte.len());
        for a in abschnitte {
            aus.push(self.bewerten(a));
            if !fortschritt(aus.len()) {
                return Err(Abbruch::Abgebrochen);
            }
        }
        Ok(aus)
    }
}

/// Ein Wort mit seiner Lage im Abschnitt (UTF-16-Einheiten).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wort<'a> {
    pub text: &'a str,
    pub von: usize,
    pub bis: usize,
}

/// Zerlegt einen Abschnitt in Wörter (Buchstaben, Ziffern, Bindestrich innerhalb eines Worts).
pub fn woerter(abschnitt: &str) -> Vec<Wort<'_>> {
    let mut aus = Vec::new();
    let mut u16_pos = 0;
    let mut start: Option<(usize, usize)> = None; // (Byte, UTF-16)
    let zeichen: Vec<(usize, char)> = abschnitt.char_indices().collect();
    for (k, &(b, c)) in zeichen.iter().enumerate() {
        let im_wort = c.is_alphanumeric() || (c == '-' && start.is_some() && zeichen.get(k + 1).is_some_and(|x| x.1.is_alphanumeric()));
        match (im_wort, start) {
            (true, None) => start = Some((b, u16_pos)),
            (false, Some((sb, su))) => {
                aus.push(Wort { text: &abschnitt[sb..b], von: su, bis: u16_pos });
                start = None;
            }
            _ => {}
        }
        u16_pos += c.len_utf16();
    }
    if let Some((sb, su)) = start {
        aus.push(Wort { text: &abschnitt[sb..], von: su, bis: u16_pos });
    }
    aus
}

/// Demo-Wortliste: eine kleine, selbst geschriebene Liste deutscher Wertungswörter mit einfacher
/// Verneinung. Sie dient nur den automatischen Tests und den Beispielberichten der Entwicklung; die
/// App bietet sie nicht an. Belastbar ist sie nie.
#[derive(Clone, Copy, Debug, Default)]
pub struct DemoWortliste;

/// Adjektive: Grundform; gebeugte Formen (-e, -er, -es, -en, -em) zählen mit.
const POSITIV_ADJEKTIVE: &[&str] = &[
    "gut",
    "toll",
    "super",
    "hervorragend",
    "exzellent",
    "großartig",
    "grossartig",
    "schön",
    "wunderbar",
    "perfekt",
    "prima",
    "angenehm",
    "hilfreich",
    "zufrieden",
    "zuverlässig",
    "freundlich",
    "spannend",
    "beeindruckend",
    "genial",
    "wertvoll",
    "gelungen",
    "lecker",
    "fair",
    "schnell",
    "günstig",
    "herzlich",
    "kompetent",
    "sauber",
    "modern",
    "begeistert",
    "überzeugend",
    "positiv",
    "erfolgreich",
    "glücklich",
    "fantastisch",
    "ausgezeichnet",
    "sympathisch",
];
const NEGATIV_ADJEKTIVE: &[&str] = &[
    "schlecht",
    "schlimm",
    "furchtbar",
    "schrecklich",
    "enttäuschend",
    "enttäuscht",
    "ärgerlich",
    "wütend",
    "traurig",
    "schwach",
    "teuer",
    "langsam",
    "unzufrieden",
    "unfreundlich",
    "katastrophal",
    "negativ",
    "gefährlich",
    "nervig",
    "umständlich",
    "kaputt",
    "falsch",
    "unfair",
    "miserabel",
    "kalt",
    "laut",
    "schmutzig",
    "kompliziert",
    "unklar",
    "veraltet",
    "unzuverlässig",
    "fehlerhaft",
    "mangelhaft",
    "überteuert",
    "frustrierend",
    "unverschämt",
    "chaotisch",
];
/// Weitere Wörter in genau diesen Formen (Verben, Nomen, Adverbien).
const POSITIV_WOERTER: &[&str] = &[
    "lob",
    "lobe",
    "loben",
    "lobt",
    "lobte",
    "lobten",
    "freude",
    "freue",
    "freuen",
    "freut",
    "begeisterung",
    "empfehle",
    "empfehlen",
    "empfiehlt",
    "empfehlenswert",
    "liebe",
    "lieben",
    "liebt",
    "erfolg",
    "glück",
    "gerne",
    "gern",
    "danke",
    "dank",
    "highlight",
    "verbessert",
    "überzeugt",
    "genießen",
    "genossen",
    "spaß",
];
const NEGATIV_WOERTER: &[&str] = &[
    "kritik",
    "kritisiere",
    "kritisieren",
    "kritisiert",
    "problem",
    "probleme",
    "fehler",
    "mangel",
    "mängel",
    "leider",
    "ärger",
    "versagt",
    "verlust",
    "sorge",
    "sorgen",
    "angst",
    "beschwerde",
    "beschwerden",
    "enttäuschung",
    "katastrophe",
    "schade",
    "verschlechtert",
    "ausfall",
    "störung",
    "frust",
    "wartezeit",
];
const VERNEINUNGEN: &[&str] = &["nicht", "kein", "keine", "keinen", "keinem", "keiner", "keines", "nie", "niemals", "nichts", "weder", "ohne"];
/// So viele Wörter vor einem Wertungswort wirkt eine Verneinung.
const VERNEINUNG_REICHWEITE: usize = 3;
const ENDUNGEN: &[&str] = &["", "e", "er", "es", "en", "em"];

fn in_adjektiven(liste: &[&str], w: &str) -> bool {
    liste.iter().any(|stamm| ENDUNGEN.iter().any(|e| w.len() == stamm.len() + e.len() && w.starts_with(stamm) && w.ends_with(e)))
}

impl DemoWortliste {
    /// `Some(Klasse::Positiv)` oder `Some(Klasse::Negativ)` für ein Wertungswort.
    fn richtung(w: &str) -> Option<Klasse> {
        let w = w.to_lowercase();
        if in_adjektiven(POSITIV_ADJEKTIVE, &w) || POSITIV_WOERTER.contains(&w.as_str()) {
            Some(Klasse::Positiv)
        } else if in_adjektiven(NEGATIV_ADJEKTIVE, &w) || NEGATIV_WOERTER.contains(&w.as_str()) {
            Some(Klasse::Negativ)
        } else {
            None
        }
    }
}

impl Verfahren for DemoWortliste {
    fn info(&self) -> VerfahrenInfo {
        VerfahrenInfo {
            kennung: "demo-wortliste".into(),
            name: "Demo-Wortliste".into(),
            fassung: "0.1.0".into(),
            beschreibung: format!(
                "Zählt Wertungswörter aus einer kleinen, selbst erstellten Liste ({} positive und {} negative Einträge). Eine Verneinung bis zu {} Wörter davor kehrt die Richtung um. Lob und Kritik in derselben Textstelle ergibt „gemischt“, kein Wertungswort „neutral“, eine Frage mit Wertungswort „nicht einordenbar“.",
                POSITIV_ADJEKTIVE.len() + POSITIV_WOERTER.len(),
                NEGATIV_ADJEKTIVE.len() + NEGATIV_WOERTER.len(),
                VERNEINUNG_REICHWEITE
            ),
            belastbar: false,
            vorlaeufig: false,
            hinweis: "Ergebnis einer Demo-Wortliste: Ironie, Zusammenhang und die meisten Wörter erkennt sie nicht. Für Aussagen ist sie nicht geeignet.".into(),
            gegenstaende_genannt: false,
            referenz: None,
            weitere_referenzen: Vec::new(),
        }
    }

    fn ist_wertungswort(&self, wort: &str) -> bool {
        Self::richtung(wort).is_some()
    }

    fn bewerten(&self, abschnitt: &str) -> Bewertung {
        let ws = woerter(abschnitt);
        if ws.iter().all(|w| !w.text.chars().any(char::is_alphabetic)) {
            return Bewertung { klasse: Klasse::NichtBeurteilbar, belege: Vec::new(), hinweise: vec!["kein Text".into()] };
        }
        let mut belege = Vec::new();
        let mut hinweise = Vec::new();
        for (i, w) in ws.iter().enumerate() {
            let Some(richtung) = Self::richtung(w.text) else { continue };
            let davor = &ws[i.saturating_sub(VERNEINUNG_REICHWEITE)..i];
            let verneint = davor.iter().any(|x| VERNEINUNGEN.contains(&x.text.to_lowercase().as_str()));
            let richtung = match (verneint, richtung) {
                (true, Klasse::Positiv) => Klasse::Negativ,
                (true, Klasse::Negativ) => Klasse::Positiv,
                (_, r) => r,
            };
            if verneint && !hinweise.iter().any(|h| h == "Verneinung") {
                hinweise.push("Verneinung".into());
            }
            belege.push(Beleg { von: w.von, bis: w.bis, wort: w.text.to_string(), richtung, verneint, gegenstand: None });
        }
        let pos = belege.iter().any(|b| b.richtung == Klasse::Positiv);
        let neg = belege.iter().any(|b| b.richtung == Klasse::Negativ);
        let mut klasse = match (pos, neg) {
            (true, true) => Klasse::Gemischt,
            (true, false) => Klasse::Positiv,
            (false, true) => Klasse::Negativ,
            (false, false) => Klasse::Neutral,
        };
        if abschnitt.trim_end().ends_with('?') && !belege.is_empty() {
            klasse = Klasse::NichtBeurteilbar;
            hinweise.push("Frage".into());
        }
        Bewertung { klasse, belege, hinweise }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn klasse(t: &str) -> Klasse {
        DemoWortliste.bewerten(t).klasse
    }

    #[test]
    fn woerter_mit_utf16_lage() {
        let ws = woerter("Ölpreis 😀 hoch-gut, ok");
        let texte: Vec<&str> = ws.iter().map(|w| w.text).collect();
        assert_eq!(texte, vec!["Ölpreis", "hoch-gut", "ok"]);
        // „😀“ zählt in UTF-16 zwei Einheiten.
        assert_eq!((ws[1].von, ws[1].bis), (11, 19));
        let u16: Vec<u16> = "Ölpreis 😀 hoch-gut, ok".encode_utf16().collect();
        assert_eq!(String::from_utf16(&u16[ws[1].von..ws[1].bis]).unwrap(), "hoch-gut");
    }

    #[test]
    fn klassen() {
        assert_eq!(klasse("Der Kuchen war hervorragend."), Klasse::Positiv);
        assert_eq!(klasse("Der Kaffee war leider kalt."), Klasse::Negativ);
        assert_eq!(klasse("Schöner Garten, aber laute Straße."), Klasse::Gemischt);
        assert_eq!(klasse("Wir kamen um zehn Uhr an."), Klasse::Neutral);
        assert_eq!(klasse("War das Essen gut?"), Klasse::NichtBeurteilbar);
        assert_eq!(klasse("12345 ---"), Klasse::NichtBeurteilbar);
        // Gebeugte Formen ja, längere Wörter mit gleichem Anfang nein.
        assert_eq!(klasse("Ein gutes Gutachten."), Klasse::Positiv);
        assert!(DemoWortliste.bewerten("Ein Gutachten.").belege.is_empty());
    }

    #[test]
    fn verneinung_kehrt_um() {
        let b = DemoWortliste.bewerten("Das Essen war nicht gut.");
        assert_eq!(b.klasse, Klasse::Negativ);
        assert!(b.belege[0].verneint);
        assert_eq!(b.hinweise, vec!["Verneinung".to_string()]);
        assert_eq!(klasse("Das war gar nicht so schlecht."), Klasse::Positiv);
        // Außerhalb der Reichweite wirkt sie nicht.
        assert_eq!(klasse("Nicht alle Gäste fanden den sehr ruhigen Garten schön."), Klasse::Positiv);
    }

    #[test]
    fn info_nennt_grenzen() {
        let i = DemoWortliste.info();
        assert!(!i.belastbar);
        assert!(i.hinweis.contains("nicht geeignet"));
        assert!(DemoWortliste.ist_wertungswort("Freude"));
        assert!(!DemoWortliste.ist_wertungswort("Kaffee"));
    }
}
