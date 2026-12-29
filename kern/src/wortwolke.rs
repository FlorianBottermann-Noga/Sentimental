//! Wortwolke: worüber geschrieben wird und mit welchen Wörtern gelobt oder kritisiert wird.
//!
//! Die Auswahl folgt für jede Analyse denselben Regeln, ohne Einstellungen:
//!
//! 1. **Wörter:** Buchstabenfolgen ab drei Zeichen ohne Ziffern. Füllwörter (Artikel, Pronomen,
//!    Hilfsverben …) fallen weg. Wortformen werden über Snowball-Stammformen zusammengefasst
//!    („Pfiffe“, „Pfiffen“); gezeigt wird die häufigste Form, die Tabelle nennt alle.
//! 2. **Themen:** Groß geschriebene Wörter mitten im Satz sind Nomen und Namen; ihre Formen werden
//!    vorsichtiger zusammengefasst als bei klein geschriebenen Wörtern (nur angehängte Endungen
//!    wie „Tor“, „Tore“, „Toren“, damit „Spieler“ nicht unter „Spiel“ fällt). Allerweltswörter
//!    ohne eigene Aussage (Zeit- und Maßangaben wie „Uhr“, „Minute“, „Woche“, Zahlwörter,
//!    Satzadverbien wie „später“) fallen weg. Folgt einem Namen meist derselbe („Malik Osei“), sind
//!    sie ein Begriff; der Vorname allein zählt dann mit.
//! 3. **Wertende Wörter:** Klein geschriebene Wörter (Eigenschaften, Tätigkeiten) bleiben nur,
//!    wenn das Verfahren sie in einer Wertung mit wörtlichem Beleg markiert hat: mindestens einmal
//!    in einem kurzen Beleg, in mindestens zwei Textstellen und meist in Belegen. Verstärker wie
//!    „sehr“ oder „einfach“ zählen nicht. Nach einer Verneinung ist das Wort ein eigener Begriff
//!    („nicht frisch“), damit „frisch“ nie für „nicht frisch“ steht.
//! 4. **Gewicht:** in wie vielen Textstellen (Abschnitten) ein Begriff vorkommt; mehrfach in
//!    einer Textstelle zählt einmal, damit ein Text, der sich wiederholt, nichts aufbläht.
//! 5. **Auswahl:** Themen und wertende Wörter getrennt, jeweils ab zwei Textstellen und ab einem
//!    Zehntel des gewichtigsten, höchstens [`HOECHSTENS_THEMEN`] und [`HOECHSTENS_WERTEND`].
//!    Wertende Wörter sind vielfältiger und wiederholen sich seltener als Themen; mit einer
//!    gemeinsamen Schwelle fielen sie zuerst heraus. Lieber wenige Begriffe mit Aussage als viele
//!    ohne.
//! 6. **Farbe:** Themen dunkel. Wertende Wörter grün, wenn mindestens drei Viertel ihrer Belege
//!    loben, rot, wenn mindestens drei Viertel kritisieren, sonst violett (ab drei Belegen; je
//!    einmal Lob und Kritik ist zu wenig und zeigt das Wort nicht). Nur klein geschriebene
//!    Wörter können farbig sein, Namen und Dinge nie: Die Wolke bewertet keine Menschen
//!    (docs/KONZEPT.md, Einsatzgrenzen).
//! 7. **Bild:** Schriftgröße mit der Wurzel des Gewichts (Fläche etwa im Verhältnis), alle Wörter
//!    waagrecht, die größten in kräftigerem Schnitt, wertende kursiv. Die Wörter füllen ein
//!    Rechteck im Format 1,9 : 1 (rechteckige Spirale von der Mitte, dann so groß wie möglich
//!    eingepasst), statt eine runde Wolke mit leeren Ecken zu bilden. Die Anordnung ist fest
//!    (keine Zufallszahlen): gleiche Daten, gleiches Bild, hell und dunkel gleich.

use crate::modell::{Analyse, Beleg, Klasse};
use crate::schrift::{self, Glyphen, Schnitt};
use rust_stemmers::{Algorithm, Stemmer};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;

/// Höchstens so viele Themen und so viele wertende Wörter in der Wolke.
pub const HOECHSTENS_THEMEN: usize = 28;
pub const HOECHSTENS_WERTEND: usize = 12;
/// Gezeigt wird ein Begriff ab diesem Bruchteil der Textstellen des häufigsten (1/10).
const BRUCHTEIL: usize = 10;
/// Ein klein geschriebenes Wort ist wertend, wenn mindestens so viele seiner Vorkommen in
/// Belegen stehen (Anteil, dazu mindestens zwei).
const IN_BELEGEN: f64 = 0.5;
/// Ab diesem Anteil lobender (kritischer) Belege ist ein wertendes Wort grün (rot).
const EINDEUTIG: f64 = 0.75;
/// Zwei Namen werden ein Begriff, wenn auf den ersten in mindestens diesem Anteil seiner
/// Vorkommen der zweite folgt (und das mindestens zweimal).
const ZUSAMMEN: f64 = 2.0 / 3.0;

/// Diese Begriffsbeschreibung steht im Bericht unter „Methode“.
pub const METHODE: &str = "Gezählt werden Themen, also Nomen und Namen (groß geschrieben mitten im Satz), und wertende Wörter: klein geschriebene Wörter, die das Verfahren in mindestens zwei Textstellen in Belegen markiert hat, mindestens einmal in einem kurzen Beleg (bis acht Wörter) und meist in Belegen. Füllwörter, Verstärker wie „sehr“ und Allerweltswörter wie Zeit- und Maßangaben fallen weg. Wortformen werden zusammengefasst (bei klein geschriebenen Wörtern über Snowball-Stammformen, bei Nomen nur über angehängte Endungen), Namen, die meist zusammen stehen, gelten als ein Begriff, und nach „nicht“ oder „kein“ zählt ein Wort als eigener Begriff („nicht frisch“). Die Größe richtet sich nach der Zahl der Textstellen, in denen ein Begriff vorkommt; die Schriftgröße wächst mit der Wurzel daraus, damit die Fläche etwa im Verhältnis steht, lange Wörter wirken dennoch größer. Themen und wertende Wörter werden getrennt ausgewählt, jeweils ab zwei Textstellen und ab einem Zehntel des gewichtigsten, höchstens 28 Themen und 12 wertende Wörter; reicht das nicht, steigt die Schwelle. Grün ist ein wertendes Wort, wenn mindestens drei Viertel seiner Belege loben, rot, wenn mindestens drei Viertel kritisieren, sonst violett (dafür braucht es mindestens drei Belege); Nomen und Namen sind nie farbig; wertende Wörter stehen kursiv. Die Wörter füllen ein Rechteck im Format 1,9 : 1; die Anordnung folgt festen Regeln ohne Zufall, gleiche Daten ergeben dasselbe Bild.";

const FUELLWOERTER: &[&str] = &[
    // Artikel und Pronomen
    "der",
    "die",
    "das",
    "den",
    "dem",
    "des",
    "ein",
    "eine",
    "einer",
    "eines",
    "einem",
    "einen",
    "ich",
    "mich",
    "mir",
    "meine",
    "meiner",
    "meinen",
    "meinem",
    "meines",
    "mein",
    "wir",
    "uns",
    "unser",
    "unsere",
    "unserer",
    "unseren",
    "unserem",
    "unseres",
    "ihr",
    "euch",
    "euer",
    "eure",
    "euren",
    "eurem",
    "eures",
    "eurer",
    "sie",
    "ihre",
    "ihrer",
    "ihren",
    "ihrem",
    "ihres",
    "ihnen",
    "ihn",
    "ihm",
    "sein",
    "seine",
    "seiner",
    "seinen",
    "seinem",
    "seines",
    "sich",
    "man",
    "jemand",
    "niemand",
    "dies",
    "diese",
    "dieser",
    "diesen",
    "diesem",
    "dieses",
    "jene",
    "jener",
    "jenen",
    "jenem",
    "jenes",
    "welche",
    "welcher",
    "welchen",
    "welchem",
    "welches",
    "deren",
    "dessen",
    "denen",
    "selbst",
    "alle",
    "allem",
    "allen",
    "aller",
    "alles",
    "jede",
    "jeder",
    "jeden",
    "jedem",
    "jedes",
    "kein",
    "keine",
    "keiner",
    "keinen",
    "keinem",
    "keines",
    "etwas",
    "nichts",
    "viel",
    "viele",
    "vielen",
    "vieler",
    "vieles",
    "wenig",
    "wenige",
    "einige",
    "einigen",
    "einiger",
    "manche",
    "mancher",
    "manchen",
    "beide",
    "beiden",
    "andere",
    "anderen",
    "anderer",
    "anderes",
    "anderem",
    "solche",
    "solcher",
    "solchen",
    "solches",
    // Präpositionen
    "aus",
    "bei",
    "beim",
    "mit",
    "nach",
    "seit",
    "von",
    "vom",
    "zum",
    "zur",
    "für",
    "fürs",
    "gegen",
    "ohne",
    "durch",
    "um",
    "bis",
    "über",
    "unter",
    "vor",
    "hinter",
    "neben",
    "zwischen",
    "auf",
    "aufs",
    "ans",
    "ins",
    "im",
    "am",
    "an",
    "in",
    "zu",
    "während",
    "wegen",
    "trotz",
    "statt",
    "innerhalb",
    "außerhalb",
    "gemäß",
    "pro",
    "per",
    "via",
    "samt",
    "entlang",
    "gegenüber",
    "ab",
    // Konjunktionen und Partikel
    "und",
    "oder",
    "aber",
    "denn",
    "sondern",
    "doch",
    "dass",
    "daß",
    "weil",
    "wenn",
    "als",
    "ob",
    "obwohl",
    "damit",
    "sodass",
    "falls",
    "sowie",
    "sowohl",
    "weder",
    "noch",
    "entweder",
    "bzw",
    "usw",
    "etc",
    "also",
    "auch",
    "nur",
    "schon",
    "sehr",
    "mal",
    "eben",
    "halt",
    "ja",
    "nein",
    "nicht",
    "nie",
    "kaum",
    "fast",
    "ganz",
    "gar",
    "eher",
    "etwa",
    "immer",
    "wieder",
    "dann",
    "danach",
    "davor",
    "dabei",
    "dafür",
    "dagegen",
    "daher",
    "darum",
    "darauf",
    "daran",
    "darin",
    "darüber",
    "davon",
    "dazu",
    "hier",
    "dort",
    "da",
    "jetzt",
    "nun",
    "heute",
    "gestern",
    "bereits",
    "gerade",
    "sogar",
    "zwar",
    "jedoch",
    "allerdings",
    "trotzdem",
    "deshalb",
    "deswegen",
    "somit",
    "außerdem",
    "zudem",
    "ebenfalls",
    "ebenso",
    "genauso",
    "eigentlich",
    "wirklich",
    "ziemlich",
    "mehr",
    "meist",
    "meistens",
    "oft",
    "manchmal",
    "selten",
    "wohl",
    "vielleicht",
    "natürlich",
    "überhaupt",
    "insgesamt",
    "zusammen",
    "weiter",
    "weiterhin",
    "bisher",
    "inzwischen",
    "zuerst",
    "zuletzt",
    "endlich",
    "sofort",
    "bald",
    "wie",
    "was",
    "wer",
    "wen",
    "wem",
    "wo",
    "wann",
    "warum",
    "weshalb",
    "wieso",
    "woher",
    "wohin",
    "womit",
    "worauf",
    "so",
    "sonst",
    "oben",
    "unten",
    "vorne",
    "hinten",
    "drin",
    "raus",
    "rein",
    "her",
    "hin",
    "herein",
    "hinaus",
    "los",
    "mehrere",
    "zwei",
    "drei",
    "vier",
    "fünf",
    "sechs",
    "sieben",
    "acht",
    "neun",
    "zehn",
    "erste",
    "ersten",
    "erster",
    "zweite",
    "zweiten",
    "dritte",
    "dritten",
    "letzte",
    "letzten",
    "nächste",
    "nächsten",
    // Hilfs- und Modalverben
    "bin",
    "bist",
    "ist",
    "sind",
    "seid",
    "war",
    "warst",
    "waren",
    "wart",
    "gewesen",
    "wäre",
    "wären",
    "wärst",
    "sei",
    "habe",
    "hast",
    "hat",
    "haben",
    "habt",
    "hatte",
    "hattest",
    "hatten",
    "hattet",
    "gehabt",
    "hätte",
    "hätten",
    "hättest",
    "werde",
    "wirst",
    "wird",
    "werden",
    "werdet",
    "wurde",
    "wurdest",
    "wurden",
    "wurdet",
    "worden",
    "geworden",
    "würde",
    "würden",
    "würdest",
    "kann",
    "kannst",
    "können",
    "könnt",
    "konnte",
    "konnten",
    "könnte",
    "könnten",
    "muss",
    "musst",
    "müssen",
    "müsst",
    "musste",
    "mussten",
    "müsste",
    "müssten",
    "soll",
    "sollst",
    "sollen",
    "sollt",
    "sollte",
    "sollten",
    "will",
    "willst",
    "wollen",
    "wollt",
    "wollte",
    "wollten",
    "darf",
    "darfst",
    "dürfen",
    "dürft",
    "durfte",
    "durften",
    "dürfte",
    "dürften",
    "mag",
    "magst",
    "mögen",
    "mochte",
    "mochten",
    "möchte",
    "möchten",
    "möchtest",
    "gibt",
    "gab",
    "gaben",
    "geben",
    "gegeben",
    "geht",
    "ging",
    "gingen",
    "gehen",
    "gegangen",
    "macht",
    "machte",
    "machten",
    "machen",
    "gemacht",
    "kommt",
    "kam",
    "kamen",
    "kommen",
    "gekommen",
    "lässt",
    "ließ",
    "lassen",
    "gelassen",
    "sagt",
    "sagte",
    "sagen",
    "gesagt",
    "steht",
    "stand",
    "stehen",
    "gibt's",
    "geht's",
];

fn ist_fuellwort(klein: &str) -> bool {
    FUELLWOERTER.contains(&klein)
}

/// Verneinungen: Das folgende klein geschriebene Wort wird zu „nicht …“.
const VERNEINUNG: &[&str] = &["nicht", "kein", "keine", "keinen", "keinem", "keiner", "keines", "nie", "niemals"];

/// Verstärker und Abschwächer: Sie stehen oft in Belegen, sagen allein aber nichts.
const VERSTAERKER: &[&str] = &[
    "einfach",
    "total",
    "absolut",
    "echt",
    "extrem",
    "besonders",
    "recht",
    "leicht",
    "deutlich",
    "völlig",
    "komplett",
    "richtig",
    "ungemein",
    "äußerst",
    "höchst",
    "überaus",
    "enorm",
    "ausgesprochen",
    "unheimlich",
    "irre",
    "mega",
    "voll",
    "bisschen",
    "weniger",
    "relativ",
    "eindeutig",
    "klar",
    "definitiv",
    "durchaus",
    "teilweise",
    "stellenweise",
    "allgemein",
    "generell",
    "grundsätzlich",
    "wirklich",
    "ziemlich",
    "eher",
    "etwas",
    "noch",
    "schon",
    "immer",
    "pur",
    "rundum",
    "gleich",
    "genug",
];

/// Steigerungen, die zwischen Verneinung und Wort stehen dürfen („nicht sehr frisch“). „Immer“
/// oder „mehr“ gehören nicht dazu: „nicht immer frisch“ heißt nicht „nicht frisch“.
const STEIGERUNG: &[&str] = &["sehr", "so", "zu", "allzu", "ganz", "gar", "besonders", "sonderlich", "wirklich", "richtig", "total", "echt", "extrem", "übermäßig"];

/// Allerweltswörter ohne eigene Aussage: Zeit- und Maßangaben, Zahlwörter, sehr allgemeine
/// Nomen und Satzadverbien, die oft am Satzanfang stehen. Verglichen wird über die Stammform.
const ALLERWELTSWOERTER: &[&str] = &[
    // Zeit
    "uhr",
    "minute",
    "sekunde",
    "stunde",
    "tag",
    "woche",
    "monat",
    "jahr",
    "jahrzehnt",
    "jahrhundert",
    "zeit",
    "zeitpunkt",
    "moment",
    "augenblick",
    "mal",
    "weile",
    "ende",
    "anfang",
    "beginn",
    "mitte",
    "hälfte",
    "viertel",
    "viertelstunde",
    "abend",
    "morgen",
    "mittag",
    "nachmittag",
    "vormittag",
    "nacht",
    "wochenende",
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
    "juni",
    "juli",
    "august",
    "september",
    "oktober",
    "november",
    "dezember",
    // Maße und Zahlen
    "prozent",
    "euro",
    "cent",
    "meter",
    "kilometer",
    "kilogramm",
    "gramm",
    "liter",
    "stück",
    "zahl",
    "nummer",
    "anzahl",
    "drittel",
    "dutzend",
    "hundert",
    "tausend",
    "million",
    "milliarde",
    "null",
    "eins",
    "elf",
    "zwölf",
    "zwanzig",
    "dreißig",
    "vierzig",
    "fünfzig",
    "vierte",
    "fünfte",
    "zweimal",
    "dreimal",
    "einmal",
    "erstmals",
    // Sehr allgemeine Nomen
    "art",
    "weise",
    "fall",
    "teil",
    "seite",
    "stelle",
    "sache",
    "ding",
    "beispiel",
    "bereich",
    "grund",
    "frage",
    "thema",
    "leute",
    "mensch",
    "person",
    "herr",
    "folge",
    "reihe",
    "weg",
    "richtung",
    "ort",
    // Satzadverbien und Zeitwörter
    "leider",
    "kurz",
    "erst",
    "zunächst",
    "schließlich",
    "anschließend",
    "mittags",
    "abends",
    "morgens",
    "nachmittags",
    "vormittags",
    "nachts",
    "damals",
    "später",
    "früher",
    "mittlerweile",
    "dennoch",
    "gleichzeitig",
    "plötzlich",
    "vorher",
    "nachher",
    "rechts",
    "links",
    "überall",
    "nirgends",
    "drüben",
    "hoffentlich",
    "offenbar",
    "offensichtlich",
    "zumindest",
    "wenigstens",
    "immerhin",
    "wahrscheinlich",
    "tatsächlich",
    "ehrlich",
    "übrigens",
    "jedenfalls",
    "ansonsten",
    "stattdessen",
    "zurück",
    "vorbei",
    "direkt",
    "neu",
    "eigen",
    "erst",
    "letzt",
    "weit",
    "zweit",
    "dritt",
];

/// Stammformen der Allerweltswörter.
fn allerweltsstaemme() -> &'static HashSet<String> {
    static STAEMME: OnceLock<HashSet<String>> = OnceLock::new();
    STAEMME.get_or_init(|| {
        let s = Stemmer::create(Algorithm::German);
        ALLERWELTSWOERTER.iter().map(|w| s.stem(w).into_owned()).collect()
    })
}

/// Was ein Begriff der Wolke ist; bestimmt seine Farbe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Art {
    /// Nomen und Namen: worüber geschrieben wird. Nie farbig.
    Thema,
    /// Steht überwiegend in lobenden Belegen.
    Lob,
    /// Steht überwiegend in kritischen Belegen.
    Kritik,
    /// Steht in lobenden und kritischen Belegen.
    Gemischt,
}

impl Art {
    /// Kurzer Name für Legende und Tabellen.
    pub fn name(self) -> &'static str {
        match self {
            Art::Thema => "Thema",
            Art::Lob => "lobend",
            Art::Kritik => "kritisch",
            Art::Gemischt => "gemischt",
        }
    }
}

/// Ein Begriff der Wolke mit allen zusammengefassten Formen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wort {
    /// Die häufigste Form (bei Namen aus mehreren Wörtern die vollständige).
    pub wort: String,
    pub art: Art,
    /// In wie vielen Textstellen (Abschnitten) der Begriff vorkommt: das Gewicht.
    pub textstellen: usize,
    /// Wie oft er insgesamt vorkommt.
    pub nennungen: usize,
    /// Alle Formen, häufigste zuerst.
    pub formen: Vec<String>,
    /// Vorkommen in lobenden und in kritischen Belegen (bei Themen 0).
    pub lob: usize,
    pub kritik: usize,
}

/// Die gezählten Begriffe einer Wolke und ihre Grundlage.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wortzaehlung {
    /// Gezeigte Begriffe, gewichtigste zuerst (dann nach Nennungen, dann alphabetisch).
    pub woerter: Vec<Wort>,
    /// Die gezeigten Themen und wertenden Wörter kommen in mindestens so vielen Textstellen vor
    /// (0, wenn es keine gibt).
    pub ab_themen: usize,
    pub ab_wertend: usize,
    /// Anzahl der Quellen.
    pub quellen: usize,
    /// Alle Wörter der Quellen (vor jeder Auswahl).
    pub woerter_gesamt: usize,
    /// Alle Textstellen (Abschnitte) der Analyse.
    pub textstellen_gesamt: usize,
}

impl Wortzaehlung {
    /// Kurze Bildunterschrift: was die Größe zeigt und worauf die Wolke beruht.
    pub fn beschriftung(&self) -> String {
        if self.woerter.is_empty() {
            return "Kein Begriff kommt in genug Textstellen vor, um eine Wortwolke zu zeigen.".into();
        }
        format!("Größe nach Zahl der Textstellen · {}", self.grundlage())
    }

    /// Worauf die Auswahl beruht (ohne Hinweis auf die Größe, etwa für Text und Tabelle).
    pub fn grundlage(&self) -> String {
        let themen = self.woerter.iter().filter(|w| w.art == Art::Thema).count();
        let wertend = self.woerter.len() - themen;
        let mut teile = Vec::new();
        if themen > 0 {
            teile.push(format!("{themen} {} ab {} Textstellen", if themen == 1 { "Thema" } else { "Themen" }, self.ab_themen));
        }
        if wertend > 0 {
            teile.push(format!("{wertend} {} ab {}", if wertend == 1 { "wertendes Wort" } else { "wertende Wörter" }, self.ab_wertend));
        }
        format!(
            "{} · aus {} Textstellen in {} {} mit {} Wörtern",
            teile.join(", "),
            tausender(self.textstellen_gesamt),
            self.quellen,
            if self.quellen == 1 { "Quelle" } else { "Quellen" },
            tausender(self.woerter_gesamt)
        )
    }

    /// Die Arten, die in der Wolke vorkommen, in fester Reihenfolge (für die Legende).
    pub fn arten(&self) -> Vec<Art> {
        [Art::Thema, Art::Lob, Art::Kritik, Art::Gemischt].into_iter().filter(|a| self.woerter.iter().any(|w| w.art == *a)).collect()
    }
}

/// „12.345“
fn tausender(n: usize) -> String {
    let s = n.to_string();
    let mut aus = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            aus.push('.');
        }
        aus.push(c);
    }
    aus
}

/// Ein Wort im Text eines Abschnitts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stelle<'a> {
    wort: &'a str,
    /// Lage im Text in Bytes (zum Ausschneiden) und in UTF-16 (wie die Belege).
    byte: (usize, usize),
    utf16: (usize, usize),
    /// Beginnt einen Satz: Dort sagt ein großer Anfangsbuchstabe nichts über die Schreibung.
    satzanfang: bool,
    /// Folgt dem vorigen Wort nur durch Leerzeichen getrennt.
    dicht: bool,
    /// Nach dem Wort folgt ein Satzzeichen, bevor das nächste kommt.
    schluss: bool,
}

/// Zerlegt einen Text in Wörter: Buchstaben und Ziffern, Bindestriche nur im Wort.
fn stellen(text: &str) -> Vec<Stelle<'_>> {
    let mut aus: Vec<Stelle> = Vec::new();
    let mut satzanfang = true;
    let mut nur_leerzeichen = false;
    let mut beginn: Option<(usize, usize)> = None;
    let mut u16 = 0;
    // Ein Wort von `von` bis `bis` (Byte, UTF-16), ohne Bindestriche am Rand.
    let wort = |von: (usize, usize), bis: (usize, usize), satzanfang: bool, dicht: bool| {
        let roh = &text[von.0..bis.0];
        let vorne = roh.len() - roh.trim_start_matches('-').len();
        let wort = roh.trim_matches('-');
        let (b, u) = (von.0 + vorne, von.1 + vorne);
        (!wort.is_empty()).then(|| Stelle { wort, byte: (b, b + wort.len()), utf16: (u, u + wort.encode_utf16().count()), satzanfang, dicht, schluss: false })
    };
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() || c == '-' {
            beginn.get_or_insert((i, u16));
        } else {
            if let Some(von) = beginn.take() {
                let dicht = nur_leerzeichen && !aus.is_empty();
                aus.extend(wort(von, (i, u16), satzanfang, dicht));
                satzanfang = false;
                nur_leerzeichen = true;
            }
            if !matches!(c, ' ' | '\u{a0}' | '\t') {
                nur_leerzeichen = false;
                if !c.is_whitespace() || c == '\n' {
                    if let Some(l) = aus.last_mut() {
                        l.schluss = true;
                    }
                }
            }
            if matches!(c, '.' | '!' | '?' | ':' | '\n' | '•' | '–') {
                satzanfang = true;
            }
        }
        u16 += c.len_utf16();
    }
    if let Some(von) = beginn {
        let dicht = nur_leerzeichen && !aus.is_empty();
        aus.extend(wort(von, (text.len(), u16), satzanfang, dicht));
    }
    aus
}

/// Vergleich für Gleichstand: ohne Groß- und Kleinschreibung, dann genau.
fn alphabetisch(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

fn gross(w: &str) -> bool {
    w.chars().next().is_some_and(char::is_uppercase)
}

/// Ein Beleg bis zu so vielen Wörtern ist kurz. Nur ein kurzer Beleg macht ein Wort zum
/// wertenden Wort: Ist ein ganzer Satz der Beleg, sagt ein einzelnes Wort darin nichts.
const KURZER_BELEG: usize = 8;

/// Der Beleg, in dem eine Stelle liegt (der kürzeste), und ob er kurz ist.
fn beleg_von<'b>(s: &Stelle, belege: &'b [Beleg], alle: &[Stelle]) -> Option<(&'b Beleg, bool)> {
    belege
        .iter()
        .filter(|b| b.von <= s.utf16.0 && s.utf16.1 <= b.bis)
        .map(|b| (b, alle.iter().filter(|x| b.von <= x.utf16.0 && x.utf16.1 <= b.bis).count()))
        .min_by_key(|(_, n)| *n)
        .map(|(b, n)| (b, n <= KURZER_BELEG))
}

/// Prüft, ob ein klein geschriebenes Wort verneint ist, und gibt die Form mit Verneinung
/// zurück („nicht frisch“, „funktionierte nicht“).
fn verneinung(alle: &[Stelle], i: usize) -> Option<String> {
    let ist = |j: usize, liste: &[&str]| liste.contains(&alle[j].wort.to_lowercase().as_str());
    let davor = |j: usize| j < i && !alle[j].schluss;
    // „nicht frisch“, „nicht sehr frisch“
    if i >= 1 && davor(i - 1) && ist(i - 1, VERNEINUNG) {
        return Some(format!("{} {}", alle[i - 1].wort.to_lowercase(), alle[i].wort));
    }
    if i >= 2 && davor(i - 1) && davor(i - 2) && ist(i - 2, VERNEINUNG) && ist(i - 1, STEIGERUNG) {
        return Some(format!("{} {}", alle[i - 2].wort.to_lowercase(), alle[i].wort));
    }
    // „funktionierte nicht.“: Die Verneinung steht am Ende des Satzteils.
    if i + 1 < alle.len() && !alle[i].schluss && alle[i + 1].wort.eq_ignore_ascii_case("nicht") && (alle[i + 1].schluss || i + 2 == alle.len()) {
        return Some(format!("{} nicht", alle[i].wort));
    }
    None
}

/// Wie ein Wort im Text geschrieben wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Schreibung {
    Klein,
    Gross,
    /// Nur am Satzanfang groß gesehen.
    Unklar,
}

/// Was über einen Begriff gesammelt wird.
#[derive(Default)]
struct Sammlung {
    nennungen: usize,
    textstellen: BTreeSet<usize>,
    in_belegen: usize,
    /// Mindestens einmal in einem kurzen Beleg.
    kurz_belegt: bool,
    beleg_textstellen: BTreeSet<usize>,
    lob: usize,
    kritik: usize,
    formen: HashMap<String, usize>,
}

impl Sammlung {
    fn zaehlen(&mut self, nr: usize, form: String, beleg: Option<(&Beleg, bool)>) {
        self.nennungen += 1;
        self.textstellen.insert(nr);
        *self.formen.entry(form).or_default() += 1;
        if let Some((b, kurz)) = beleg {
            self.in_belegen += 1;
            self.kurz_belegt |= kurz;
            self.beleg_textstellen.insert(nr);
            match b.richtung {
                Klasse::Positiv => self.lob += 1,
                Klasse::Negativ => self.kritik += 1,
                _ => {}
            }
        }
    }

    /// Mindestens einmal in einem kurzen Beleg, in mindestens zwei Textstellen in Belegen und
    /// meist in Belegen.
    fn wertend(&self) -> bool {
        self.kurz_belegt && self.beleg_textstellen.len() >= 2 && self.in_belegen as f64 >= IN_BELEGEN * self.nennungen as f64
    }

    fn formen(&self) -> Vec<String> {
        let mut f: Vec<(&String, &usize)> = self.formen.iter().collect();
        f.sort_by(|a, b| b.1.cmp(a.1).then_with(|| alphabetisch(a.0, b.0)));
        f.into_iter().map(|(f, _)| f.clone()).collect()
    }
}

/// Einfache Vereinigung von Mengen (für Namen aus mehreren Wörtern).
fn wurzel(eltern: &mut HashMap<String, String>, k: &str) -> String {
    let mut k = k.to_string();
    while let Some(e) = eltern.get(&k) {
        if *e == k {
            break;
        }
        k = e.clone();
    }
    k
}

/// Wortenden, die nur Adjektive haben (vor der Beugungsendung).
const ADJEKTIVE: &[&str] = &["artig", "lich", "bar", "sam", "haft", "voll", "los"];

/// Die gezeigte Form eines wertenden Worts: möglichst die Grundform („gut“ statt „gutes“,
/// „stark“ für „starker“ und „starkes“). Nur die eindeutig adjektivischen Endungen „-es“ und
/// „-em“ werden abgetrennt; „-en“ oder „-e“ wären oft Teil eines Verbs („gewonnen“, „finde“).
fn grundform_zeigen(s: &Sammlung) -> String {
    let mut je_form: BTreeMap<String, usize> = BTreeMap::new();
    for (f, n) in &s.formen {
        // Eindeutige Adjektive verlieren jede Endung („großartigen“), andere nur „-es“ und „-em“:
        // „-en“ könnte auch ein Verb sein („kritisieren“).
        let adjektiv = |b: &&str| b.chars().count() >= 5 && ADJEKTIVE.iter().any(|e| b.ends_with(e));
        let kurz = ["en", "er", "es", "em", "e"]
            .iter()
            .find_map(|e| f.strip_suffix(e).filter(adjektiv))
            .or_else(|| ["es", "em"].iter().find_map(|e| f.strip_suffix(e).filter(|b| b.chars().count() >= 3 && !b.contains(' '))));
        *je_form.entry(kurz.unwrap_or(f).to_string()).or_default() += n;
    }
    let mut liste: Vec<(String, usize)> = je_form.into_iter().collect();
    liste.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| alphabetisch(&a.0, &b.0)));
    let beste = &liste[0].0;
    // Kommt eine kürzere Form vor, die darin steckt, ist sie die Grundform („lecker“ in „leckere“).
    liste.iter().map(|(f, _)| f).filter(|f| f.chars().count() >= 3 && beste.starts_with(f.as_str())).min_by_key(|f| f.len()).unwrap_or(beste).clone()
}

/// Kleingeschrieben und ohne Umlautpunkte, zum Vergleich von Nomenformen („Gäste“ und „Gast“).
pub(crate) fn gefaltet(w: &str) -> String {
    w.to_lowercase().replace('ä', "a").replace('ö', "o").replace('ü', "u")
}

/// Endungen, über die Nomenformen zusammengefasst werden („Tor“, „Tore“, „Toren“, „Spiels“).
/// „-er“ fehlt mit Absicht: „Spieler“ ist kein „Spiel“.
const NOMEN_ENDUNGEN: &[&str] = &["s", "es", "e", "en", "n", "ns", "nen"];

/// Fasst Nomenformen zusammen: Jede Form zeigt auf ihre kürzeste Grundform im Text.
pub(crate) fn nomen_grundformen<'a>(formen: impl Iterator<Item = &'a str>) -> HashMap<String, String> {
    let alle: BTreeSet<String> = formen.map(gefaltet).collect();
    let mut eltern: HashMap<String, String> = HashMap::new();
    for f in &alle {
        for e in NOMEN_ENDUNGEN {
            if let Some(basis) = f.strip_suffix(e).filter(|b| b.chars().count() >= 3 && alle.contains(*b)) {
                let (a, b) = (wurzel(&mut eltern, f), wurzel(&mut eltern, basis));
                if a != b {
                    // Die kürzere Form wird die Wurzel, damit das Ergebnis nicht von der Reihenfolge abhängt.
                    let (kurz, lang) = if (a.len(), &a) < (b.len(), &b) { (a, b) } else { (b, a) };
                    eltern.insert(lang, kurz);
                }
            }
        }
    }
    alle.iter().map(|f| (f.clone(), wurzel(&mut eltern, f))).collect()
}

/// Wählt aus einer nach Gewicht geordneten Liste aus: ab zwei Textstellen und ab einem Zehntel
/// des gewichtigsten, höchstens `hoechstens`; reicht das nicht, steigt die Schwelle. Haben
/// selbst die gewichtigsten zu viele Gleichstände, gibt es keine ehrliche Auswahl: dann keine.
/// Gibt die Schwelle zurück (0 bei leerer Liste).
fn auswaehlen(liste: &mut Vec<Wort>, hoechstens: usize) -> usize {
    liste.retain(|w| w.textstellen >= 2);
    let Some(hoechste) = liste.first().map(|w| w.textstellen) else { return 0 };
    let mindestens = |ab: usize| liste.iter().take_while(|w| w.textstellen >= ab).count();
    let mut ab = 2.max(hoechste.div_ceil(BRUCHTEIL));
    while ab < hoechste && mindestens(ab) > hoechstens {
        ab += 1;
    }
    let n = mindestens(ab);
    liste.truncate(if n > hoechstens { 0 } else { n });
    ab
}

fn nach_gewicht(a: &Wort, b: &Wort) -> std::cmp::Ordering {
    b.textstellen.cmp(&a.textstellen).then(b.nennungen.cmp(&a.nennungen)).then_with(|| alphabetisch(&a.wort, &b.wort))
}

/// Zählt die Begriffe aller Abschnitte einer Analyse (Regeln im Kopf dieser Datei).
pub fn zaehlen(a: &Analyse) -> Wortzaehlung {
    let stemmer = Stemmer::create(Algorithm::German);
    let texte: Vec<Vec<Stelle>> = a.abschnitte.iter().map(|ab| stellen(&ab.text)).collect();
    let woerter_gesamt = texte.iter().map(Vec::len).sum();
    let stamm = |w: &str| stemmer.stem(&w.to_lowercase()).into_owned();
    let zaehlt = |w: &str| w.chars().count() >= 3 && !w.chars().any(char::is_numeric) && !ist_fuellwort(&w.to_lowercase());
    // Kurze Abkürzungen wie „FC“ zählen nur vor einem Namen.
    let abkuerzung = |w: &str| w.chars().count() == 2 && w.chars().all(char::is_uppercase);

    // 1. Wie wird jede Stammform mitten im Satz geschrieben?
    let mut klein_mitten: HashSet<String> = HashSet::new();
    let mut gross_mitten: HashSet<String> = HashSet::new();
    for s in texte.iter().flatten().filter(|s| !s.satzanfang && zaehlt(s.wort)) {
        if gross(s.wort) { &mut gross_mitten } else { &mut klein_mitten }.insert(stamm(s.wort));
    }
    let schreibung = |s: &Stelle| -> Schreibung {
        let st = stamm(s.wort);
        match (gross(s.wort), s.satzanfang) {
            (false, _) => Schreibung::Klein,
            (true, false) => Schreibung::Gross,
            (true, true) if gross_mitten.contains(&st) => Schreibung::Gross,
            (true, true) if klein_mitten.contains(&st) => Schreibung::Klein,
            (true, true) => Schreibung::Unklar,
        }
    };
    let namensteil = |s: &Stelle| gross(s.wort) && (abkuerzung(s.wort) || (zaehlt(s.wort) && schreibung(s) != Schreibung::Klein && !allerweltswort(s.wort, &stamm(s.wort))));
    let grundform = nomen_grundformen(texte.iter().flatten().filter(|s| namensteil(s)).map(|s| s.wort));
    let schluessel = |s: &Stelle| format!("{:?}:{}", schreibung(s), grundform[&gefaltet(s.wort)]);

    // 2. Namen aus mehreren Wörtern: Folgt einem Namen meist derselbe, gehören sie zusammen. Der
    // erste muss mitten im Satz groß stehen (oder eine Abkürzung sein): „Nettes Personal“ am
    // Satzanfang ist kein Name.
    let mut vorkommen: HashMap<String, usize> = HashMap::new();
    let mut paare: HashMap<(String, String), usize> = HashMap::new();
    for t in &texte {
        for (i, s) in t.iter().enumerate().filter(|(_, s)| namensteil(s)) {
            *vorkommen.entry(schluessel(s)).or_default() += 1;
            let vorn = abkuerzung(s.wort) || schreibung(s) == Schreibung::Gross;
            if let Some(n) = t.get(i + 1).filter(|n| vorn && n.dicht && !s.schluss && namensteil(n) && !abkuerzung(n.wort)) {
                *paare.entry((schluessel(s), schluessel(n))).or_default() += 1;
            }
        }
    }
    let mut eltern: HashMap<String, String> = HashMap::new();
    let mut paarliste: Vec<(&(String, String), &usize)> = paare.iter().collect();
    paarliste.sort();
    for ((vorn, hinten), &n) in paarliste {
        // Der häufigste Nachfolger, und das in mindestens zwei Dritteln der Fälle.
        let bester = paare.iter().filter(|((v, _), _)| v == vorn).map(|(_, &m)| m).max().unwrap_or(0);
        if n >= 2 && n == bester && n as f64 >= ZUSAMMEN * vorkommen[vorn] as f64 {
            let (a, b) = (wurzel(&mut eltern, vorn), wurzel(&mut eltern, hinten));
            if a != b {
                eltern.insert(a, b);
            }
        }
    }

    // 3. Zählen: Themen je Namensgruppe, wertende Wörter je Stammform (mit Verneinung eigen).
    let mut themen: HashMap<String, Sammlung> = HashMap::new();
    let mut unklar: HashSet<String> = HashSet::new();
    let mut klein: HashMap<String, Sammlung> = HashMap::new();
    for (nr, (ab, t)) in a.abschnitte.iter().zip(&texte).enumerate() {
        let mut i = 0;
        while i < t.len() {
            let s = &t[i];
            if namensteil(s) {
                // Ein Lauf: aufeinanderfolgende Wörter derselben Namensgruppe sind eine Nennung.
                let gruppe = wurzel(&mut eltern, &schluessel(s));
                let mut j = i;
                while j + 1 < t.len() && t[j + 1].dicht && !t[j].schluss && namensteil(&t[j + 1]) && wurzel(&mut eltern, &schluessel(&t[j + 1])) == gruppe {
                    j += 1;
                }
                // Abkürzungen allein sind kein Begriff.
                if !(i == j && abkuerzung(s.wort)) {
                    if schreibung(s) == Schreibung::Unklar && i == j {
                        unklar.insert(gruppe.clone());
                    }
                    let form = ab.text[s.byte.0..t[j].byte.1].to_string();
                    themen.entry(gruppe).or_default().zaehlen(nr, form, beleg_von(s, &ab.belege, t));
                }
                i = j + 1;
                continue;
            }
            if zaehlt(s.wort) && schreibung(s) == Schreibung::Klein {
                let st = stamm(s.wort);
                let k = s.wort.to_lowercase();
                if !allerweltswort(&k, &st) && !VERSTAERKER.contains(&k.as_str()) {
                    let form = if gross(s.wort) { k.clone() } else { s.wort.to_string() };
                    let (schl, form) = match verneinung(t, i) {
                        Some(f) if s.satzanfang || gross(&f) => (format!("¬{st}"), f.to_lowercase()),
                        Some(f) => (format!("¬{st}"), f),
                        None => (st, form),
                    };
                    klein.entry(schl).or_default().zaehlen(nr, form, beleg_von(s, &ab.belege, t));
                }
            }
            i += 1;
        }
    }

    // 4. Auswahl, Themen und wertende Wörter getrennt.
    let mut liste_themen: Vec<Wort> = Vec::new();
    for (gruppe, s) in &themen {
        // Nur am Satzanfang gesehen und meist in Belegen: vielleicht ein wertendes Wort, vielleicht
        // ein Name. Weder als Thema noch farbig sicher, also weg.
        if unklar.contains(gruppe) && s.in_belegen as f64 >= IN_BELEGEN * s.nennungen as f64 {
            continue;
        }
        let formen = s.formen();
        // Bei Namen aus mehreren Wörtern steht der vollständige Name vorn.
        let wort = formen.iter().find(|f| f.contains(' ')).unwrap_or(&formen[0]).clone();
        liste_themen.push(Wort { wort, art: Art::Thema, textstellen: s.textstellen.len(), nennungen: s.nennungen, formen, lob: 0, kritik: 0 });
    }
    let mut liste_wertend: Vec<Wort> = Vec::new();
    for s in klein.values().filter(|s| s.wertend()) {
        let summe = (s.lob + s.kritik).max(1) as f64;
        let art = if s.lob as f64 >= EINDEUTIG * summe {
            Art::Lob
        } else if s.kritik as f64 >= EINDEUTIG * summe {
            Art::Kritik
        } else if s.lob + s.kritik >= 3 {
            Art::Gemischt
        } else {
            // Je einmal lobend und kritisch ist zu wenig, um ein Wort „gemischt“ zu nennen; es
            // stand eher zufällig in beiden (etwa ein Verb in zwei langen Belegen).
            continue;
        };
        let formen = s.formen();
        let wort = grundform_zeigen(s);
        liste_wertend.push(Wort { wort, art, textstellen: s.textstellen.len(), nennungen: s.nennungen, formen, lob: s.lob, kritik: s.kritik });
    }
    liste_themen.sort_by(nach_gewicht);
    liste_wertend.sort_by(nach_gewicht);
    let ab_themen = auswaehlen(&mut liste_themen, HOECHSTENS_THEMEN);
    let ab_wertend = auswaehlen(&mut liste_wertend, HOECHSTENS_WERTEND);
    let mut woerter = liste_themen;
    woerter.append(&mut liste_wertend);
    woerter.sort_by(nach_gewicht);
    Wortzaehlung {
        ab_themen: if woerter.iter().any(|w| w.art == Art::Thema) { ab_themen } else { 0 },
        ab_wertend: if woerter.iter().any(|w| w.art != Art::Thema) { ab_wertend } else { 0 },
        woerter,
        quellen: a.je_quelle.len(),
        woerter_gesamt,
        textstellen_gesamt: a.abschnitte.len(),
    }
}

fn allerweltswort(w: &str, stamm: &str) -> bool {
    let k = w.to_lowercase();
    ALLERWELTSWOERTER.contains(&k.as_str()) || allerweltsstaemme().contains(stamm)
}

/// Ein Rechteck in Bildeinheiten (y nach unten).
#[derive(Clone, Copy, Debug)]
struct Kasten {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Kasten {
    fn schneidet(&self, o: &Kasten) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }

    fn mit_rand(&self, r: f64) -> Kasten {
        Kasten { x0: self.x0 - r, y0: self.y0 - r, x1: self.x1 + r, y1: self.y1 + r }
    }
}

/// FNV-1a: eine feste Streuung (unabhängig von Programmlauf und Rechner).
fn streuung(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Größte und kleinste Schriftgröße in Bildeinheiten vor dem Einpassen (das Verhältnis bleibt).
const GROESSTE: f64 = 60.0;
const KLEINSTE: f64 = 14.0;
/// Breite zu Höhe des Rahmens, den die Wolke füllt (wie das Teaserbild, 1200 × 630).
const SEITENVERHAELTNIS: f64 = 1.9;
/// Der Rahmen in Bildeinheiten.
const RAHMEN_BREITE: f64 = 1000.0;
const RAHMEN_HOEHE: f64 = RAHMEN_BREITE / SEITENVERHAELTNIS;
/// Das größte Wort ist höchstens so hoch (Anteil der Rahmenhöhe): Wenige Wörter werden nicht
/// riesig, sondern bleiben eine kleine Wolke in der Mitte.
const HOECHSTE_SCHRIFT: f64 = 0.26;

/// Die drei Tinten der Themen (gewichtigste zuerst) und die Farben wertender Wörter, hell.
/// Alle sind als Schrift auf Weiß lesbar (Kontrast mindestens 4,5 : 1); die wertenden sind
/// dunklere Stufen von Grün, Rot und Violett der App. Die Tinten bleiben dunkel (ein tiefes
/// Blau), damit sie sich auch bei Farbsehschwäche deutlich von den wertenden Farben abheben;
/// die Rangfolge zeigen Größe und Schnitt.
pub const TINTE: [&str; 3] = ["#14213a", "#24324d", "#36445e"];
pub const LOB: &str = "#13805e";
pub const KRITIK: &str = "#c8451f";
pub const GEMISCHT: &str = "#7553b0";
/// Dieselben Rollen im dunklen Modus (auf [`GRUND_DUNKEL`] mindestens 4,5 : 1).
pub const TINTE_DUNKEL: [&str; 3] = ["#f1f5fb", "#dbe3ee", "#c5d0e0"];
pub const LOB_DUNKEL: &str = "#2bb58b";
pub const KRITIK_DUNKEL: &str = "#f06a43";
pub const GEMISCHT_DUNKEL: &str = "#a184d6";
/// Hintergrund der Wolke als Bild: hell ein warmes Papierweiß, dunkel ein tiefes Nachtblau.
pub const GRUND_HELL: &str = "#fbfaf7";
pub const GRUND_DUNKEL: &str = "#0f1a2b";
/// Die Farben im dunklen Modus, für App und HTML-Bericht (wortgleich in `src/app.css`).
pub const DUNKEL_CSS: &str = ".wortwolke .ww-t1{fill:#f1f5fb}.wortwolke .ww-t2{fill:#dbe3ee}.wortwolke .ww-t3{fill:#c5d0e0}.wortwolke .ww-lob{fill:#2bb58b}.wortwolke .ww-kritik{fill:#f06a43}.wortwolke .ww-gemischt{fill:#a184d6}";

/// Hell (dunkle Schrift auf hellem Grund) oder dunkel: Die Anordnung ist in beiden gleich.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Farbschema {
    Hell,
    Dunkel,
}

/// Farbe und Klasse eines Begriffs: Themen nach Gewicht abgestuft, wertende nach Art.
pub fn farbe_in(art: Art, anteil: f64, schema: Farbschema) -> (&'static str, &'static str) {
    let (tinte, lob, kritik, gemischt) = match schema {
        Farbschema::Hell => (TINTE, LOB, KRITIK, GEMISCHT),
        Farbschema::Dunkel => (TINTE_DUNKEL, LOB_DUNKEL, KRITIK_DUNKEL, GEMISCHT_DUNKEL),
    };
    match art {
        Art::Thema if anteil >= 0.5 => (tinte[0], "ww-t1"),
        Art::Thema if anteil >= 0.2 => (tinte[1], "ww-t2"),
        Art::Thema => (tinte[2], "ww-t3"),
        Art::Lob => (lob, "ww-lob"),
        Art::Kritik => (kritik, "ww-kritik"),
        Art::Gemischt => (gemischt, "ww-gemischt"),
    }
}

/// Die Farben der Wolke als CSS-Regeln unter `auswahl`: So zeigt eine Fläche die Wolke hell
/// oder dunkel, gleich welchen Modus App oder Leser gerade haben.
pub fn farben_css(schema: Farbschema, auswahl: &str) -> String {
    [(Art::Thema, 1.0), (Art::Thema, 0.3), (Art::Thema, 0.0), (Art::Lob, 1.0), (Art::Kritik, 1.0), (Art::Gemischt, 1.0)]
        .iter()
        .map(|(art, anteil)| {
            let (farbe, klasse) = farbe_in(*art, *anteil, schema);
            format!("{auswahl} .wortwolke .{klasse}{{fill:{farbe}}}")
        })
        .collect()
}

/// Farbe (hell) und Klasse eines Begriffs.
pub fn farbe(art: Art, anteil: f64) -> (&'static str, &'static str) {
    farbe_in(art, anteil, Farbschema::Hell)
}

/// Die Legende: Farbe (hell), Klasse und Beschriftung je vorkommender Art. Sie steht in jedem
/// Format unter der Wolke (nicht im Bild, damit sie überall gleich groß und scharf ist).
pub fn legende(z: &Wortzaehlung) -> Vec<(&'static str, &'static str, &'static str)> {
    legende_in(z, Farbschema::Hell)
}

/// Die Legende im gewünschten Farbschema.
pub fn legende_in(z: &Wortzaehlung, schema: Farbschema) -> Vec<(&'static str, &'static str, &'static str)> {
    let arten = z.arten();
    // Nur Themen: Die Farbe sagt nichts, also keine Legende.
    if arten.iter().all(|a| *a == Art::Thema) {
        return Vec::new();
    }
    arten
        .into_iter()
        .map(|a| {
            let (f, k) = farbe_in(a, 1.0, schema);
            let name = match a {
                Art::Thema => "Thema oder Name",
                Art::Lob => "lobend",
                Art::Kritik => "kritisch",
                Art::Gemischt => "lobend und kritisch",
            };
            (f, k, name)
        })
        .collect()
}

/// Was ein Begriff im Hinweis beim Zeigen sagt: „in 7 Textstellen“, bei wertenden Wörtern mit
/// den Belegen.
pub fn hinweis(w: &Wort) -> String {
    let mut s = format!("in {} {}", w.textstellen, if w.textstellen == 1 { "Textstelle" } else { "Textstellen" });
    if w.art != Art::Thema {
        let mal = |n: usize, wie: &str| if n == 1 { format!("einmal {wie}") } else { format!("{n}-mal {wie}") };
        let teile: Vec<String> = [(w.lob, "lobend"), (w.kritik, "kritisch")].iter().filter(|(n, _)| *n > 0).map(|(n, wie)| mal(*n, wie)).collect();
        s.push_str(&format!(" · {}", teile.join(", ")));
    }
    s
}

/// Ein gesetztes Wort vor dem Einpassen: Schnitt, Grundgröße und Maße in Schrifteinheiten.
struct Gesetzt {
    lauf: schrift::Lauf,
    /// Schriftgröße vor dem Einpassen.
    groesse: f64,
}

/// Wo ein Wort steht: Kasten im Bild und Schriftgröße.
struct Platz {
    kasten: Kasten,
    groesse: f64,
}

/// Abstand zwischen zwei Wörtern bei einer Schriftgröße (kleine Wörter brauchen etwas Luft,
/// große etwas mehr).
fn luft(groesse: f64) -> f64 {
    0.8 + 0.028 * groesse
}

/// Setzt alle Wörter (größte zuerst, das ist die Reihenfolge der Zählung): wertende kursiv,
/// große kräftiger und enger, kleine offener.
fn setzen(z: &Wortzaehlung) -> Vec<Gesetzt> {
    let Some(hoechste) = z.woerter.first().map(|w| w.textstellen as f64) else { return Vec::new() };
    z.woerter
        .iter()
        .map(|w| {
            let anteil = w.textstellen as f64 / hoechste;
            // Fläche etwa im Verhältnis zum Gewicht: Schriftgröße mit der Wurzel.
            let groesse = (GROESSTE * anteil.sqrt()).max(KLEINSTE);
            let (schnitt, sperrung) = match groesse {
                g if g >= 40.0 => (Schnitt::Extrafett, -0.025),
                g if g >= 24.0 => (Schnitt::Fett, -0.012),
                _ => (Schnitt::Halbfett, 0.0),
            };
            let schnitt = if w.art == Art::Thema { schnitt } else { schnitt.kursiv() };
            Gesetzt { lauf: schrift::lauf_gesperrt(schnitt, &w.wort, sperrung), groesse }
        })
        .collect()
}

/// Sucht für jedes Wort (in der Reihenfolge) den ersten freien Platz auf einer rechteckigen
/// Spirale von der Mitte nach außen, innerhalb des Rahmens. `None`, wenn eines nicht passt.
fn anordnen(woerter: &[Gesetzt], namen: &[&str], skala: f64) -> Option<Vec<Platz>> {
    let em = schrift::einheiten();
    let (halb_b, halb_h) = (RAHMEN_BREITE / 2.0, RAHMEN_HOEHE / 2.0);
    // Ringabstand: in der Höhe fein, in der Breite im Seitenverhältnis des Rahmens.
    let (dy, dx) = (2.4, 2.4 * SEITENVERHAELTNIS);
    let schritt = 3.0;
    let mut belegt: Vec<Kasten> = Vec::with_capacity(woerter.len());
    let mut plaetze = Vec::with_capacity(woerter.len());
    let mut zuletzt = 0usize;
    for (w, name) in woerter.iter().zip(namen) {
        let groesse = w.groesse * skala;
        let (breite, hoehe) = (w.lauf.breite / em * groesse, (w.lauf.oben - w.lauf.unten) / em * groesse);
        let rand = luft(groesse);
        // Wo die Mitte des Wortes liegen darf, damit es ganz im Rahmen steht.
        let (frei_x, frei_y) = (halb_b - breite / 2.0, halb_h - hoehe / 2.0);
        if frei_x < 0.0 || frei_y < 0.0 {
            return None;
        }
        // Jedes Wort beginnt seinen Umlauf an einer festen, eigenen Stelle.
        let anfang = (streuung(&name.to_lowercase()) % 1000) as f64 / 1000.0;
        let passt = |cx: f64, cy: f64, zuletzt: &mut usize| -> Option<Kasten> {
            let k = Kasten { x0: cx - breite / 2.0, y0: cy - hoehe / 2.0, x1: cx + breite / 2.0, y1: cy + hoehe / 2.0 };
            let mit = k.mit_rand(rand);
            // Den zuletzt getroffenen Kasten zuerst prüfen: Nachbarn treffen sich oft wieder.
            if belegt.get(*zuletzt).is_some_and(|b| b.schneidet(&mit)) {
                return None;
            }
            if let Some(i) = belegt.iter().position(|b| b.schneidet(&mit)) {
                *zuletzt = i;
                return None;
            }
            Some(k)
        };
        let mut gefunden = passt(0.0, 0.0, &mut zuletzt);
        let mut ring = 1usize;
        while gefunden.is_none() {
            let (a, b) = (ring as f64 * dx, ring as f64 * dy);
            // Der Ring liegt ganz außerhalb des erlaubten Bereichs: kein Platz mehr.
            if a > frei_x + dx && b > frei_y + dy {
                return None;
            }
            let umfang = 4.0 * (a + b);
            let punkte = (umfang / schritt).ceil().max(8.0) as usize;
            for i in 0..punkte {
                let u = ((i as f64 / punkte as f64 + anfang) % 1.0) * umfang;
                let (x, y) = rechteckpunkt(a, b, u);
                // Punkte außerhalb rücken an den Rand: So füllen Wörter auch Ecken und Kanten.
                let (cx, cy) = (x.clamp(-frei_x, frei_x), y.clamp(-frei_y, frei_y));
                if let Some(k) = passt(cx, cy, &mut zuletzt) {
                    gefunden = Some(k);
                    break;
                }
            }
            ring += 1;
        }
        let kasten = gefunden?;
        belegt.push(kasten.mit_rand(rand));
        plaetze.push(Platz { kasten, groesse });
    }
    Some(plaetze)
}

/// Ein Punkt auf dem Umfang des Rechtecks [-a, a] × [-b, b], `u` von der rechten oberen Ecke im
/// Uhrzeigersinn gemessen.
fn rechteckpunkt(a: f64, b: f64, u: f64) -> (f64, f64) {
    let (breit, hoch) = (2.0 * a, 2.0 * b);
    if u < hoch {
        (a, -b + u)
    } else if u < hoch + breit {
        (a - (u - hoch), b)
    } else if u < 2.0 * hoch + breit {
        (-a, b - (u - hoch - breit))
    } else {
        (-a + (u - 2.0 * hoch - breit), -b)
    }
}

/// Die größte Skala, bei der alle Wörter in den Rahmen passen, und ihre Plätze. Gleiche Daten
/// ergeben dieselbe Anordnung (keine Zufallszahlen, feste Schritte der Suche).
fn einpassen(woerter: &[Gesetzt], namen: &[&str]) -> Option<Vec<Platz>> {
    let em = schrift::einheiten();
    let erstes = woerter.first()?;
    // Obergrenzen: das größte Wort nicht höher als ein Teil des Rahmens und nicht breiter als
    // er, alle Wörter zusammen nicht größer als der Rahmen.
    let hoehe = (erstes.lauf.oben - erstes.lauf.unten) / em * erstes.groesse;
    let flaeche: f64 = woerter.iter().map(|w| w.lauf.breite / em * w.groesse * (w.lauf.oben - w.lauf.unten) / em * w.groesse).sum();
    let mut oben =
        (HOECHSTE_SCHRIFT * RAHMEN_HOEHE / hoehe).min(RAHMEN_BREITE / (erstes.lauf.breite / em * erstes.groesse)).min((RAHMEN_BREITE * RAHMEN_HOEHE / flaeche.max(1.0)).sqrt());
    if let Some(p) = anordnen(woerter, namen, oben) {
        return Some(p);
    }
    let mut unten = oben / 8.0;
    let mut bester = loop {
        match anordnen(woerter, namen, unten) {
            Some(p) => break p,
            None if unten > 1e-3 => unten /= 2.0,
            None => return None,
        }
    };
    for _ in 0..11 {
        let mitte = (unten + oben) / 2.0;
        match anordnen(woerter, namen, mitte) {
            Some(p) => (unten, bester) = (mitte, p),
            None => oben = mitte,
        }
    }
    Some(bester)
}

/// Die Wolke als SVG (hell) oder `None`, wenn es keine Begriffe gibt. `vorsilbe` hält die IDs
/// der Glyphen eindeutig, wenn mehrere Bilder in einem Dokument stehen.
pub fn svg(z: &Wortzaehlung, vorsilbe: &'static str) -> Option<String> {
    svg_in(z, vorsilbe, Farbschema::Hell)
}

/// Die Wolke als SVG im gewünschten Farbschema: dieselbe Anordnung, nur andere Farben. Die
/// Klassen (`ww-t1` …) bleiben, damit App und HTML-Bericht im dunklen Modus umfärben können.
pub fn svg_in(z: &Wortzaehlung, vorsilbe: &'static str, schema: Farbschema) -> Option<String> {
    let gesetzt = setzen(z);
    let namen: Vec<&str> = z.woerter.iter().map(|w| w.wort.as_str()).collect();
    let plaetze = einpassen(&gesetzt, &namen)?;
    let hoechste = z.woerter.first()?.textstellen as f64;
    let em = schrift::einheiten();
    let mut glyphen = Glyphen::neu(vorsilbe);
    let mut teile = String::new();
    for (nr, ((w, g), p)) in z.woerter.iter().zip(&gesetzt).zip(&plaetze).enumerate() {
        let (fuellung, klasse) = farbe_in(w.art, w.textstellen as f64 / hoechste, schema);
        // Titel für Hinweise beim Zeigen; die unsichtbare Fläche macht das ganze Wort zeigbar,
        // nicht nur die Striche der Buchstaben.
        let titel = format!(
            r#"<title>{}: {}</title><rect y="{:.0}" width="{:.0}" height="{:.0}" fill="none" pointer-events="all"/>"#,
            esc(&w.wort),
            esc(&hinweis(w)),
            g.lauf.unten,
            g.lauf.breite,
            g.lauf.oben - g.lauf.unten
        );
        let grundlinie = p.kasten.y0 + g.lauf.oben / em * p.groesse;
        teile.push_str(&glyphen.wort(&g.lauf, (p.kasten.x0, grundlinie), p.groesse, false, &format!(r#" class="{klasse}" fill="{fuellung}" data-nr="{nr}""#), &titel));
    }
    // Das Bild umfasst die Wörter mit gleichem Rand ringsum: Ist der Rahmen voll, ist es der
    // Rahmen; bei wenigen Wörtern eine kleinere Wolke ohne leere Fläche.
    let (x0, y0) = plaetze.iter().fold((f64::MAX, f64::MAX), |(x, y), p| (x.min(p.kasten.x0), y.min(p.kasten.y0)));
    let (x1, y1) = plaetze.iter().fold((f64::MIN, f64::MIN), |(x, y), p| (x.max(p.kasten.x1), y.max(p.kasten.y1)));
    let rand = 6.0;
    let liste: Vec<&str> = namen.iter().take(10).copied().collect();
    let mut aus = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" class="wortwolke" viewBox="{:.1} {:.1} {:.1} {:.1}" role="img" aria-label="Wortwolke. Gewichtigste Begriffe: {}">"#,
        x0 - rand,
        y0 - rand,
        x1 - x0 + 2.0 * rand,
        y1 - y0 + 2.0 * rand,
        esc(&liste.join(", "))
    );
    aus.push_str(&glyphen.defs());
    aus.push_str(&teile);
    aus.push_str("</svg>");
    Some(aus)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Seitenverhältnis (Breite / Höhe) eines SVG aus seiner `viewBox`.
pub fn seitenverhaeltnis(svg: &str) -> Option<f64> {
    let rest = &svg[svg.find("viewBox=\"")? + 9..];
    let zahlen: Vec<f64> = rest[..rest.find('"')?].split_whitespace().filter_map(|z| z.parse().ok()).collect();
    (zahlen.len() == 4 && zahlen[3] > 0.0).then(|| zahlen[2] / zahlen[3])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::{Projekt, QuellenArt};

    fn analyse(texte: &[&str]) -> Analyse {
        let mut p = Projekt::neu("Wolke").unwrap();
        for (i, t) in texte.iter().enumerate() {
            p.quelle_hinzufuegen(QuellenArt::Eingabe, &format!("Quelle {i}"), t, None).unwrap();
        }
        crate::analysieren(&p, &crate::DemoWortliste)
    }

    /// Ersetzt die Belege: je Abschnitt, der `stelle` enthält, ein Beleg genau über `stelle`.
    fn belege(a: &mut Analyse, liste: &[(&str, Klasse)]) {
        for ab in &mut a.abschnitte {
            ab.belege.clear();
            for (stelle, richtung) in liste {
                if let Some(b) = ab.text.find(stelle) {
                    let von = ab.text[..b].encode_utf16().count();
                    let bis = von + stelle.encode_utf16().count();
                    ab.belege.push(Beleg { von, bis, wort: stelle.to_string(), richtung: *richtung, verneint: false, gegenstand: None });
                }
            }
        }
    }

    fn finde<'a>(z: &'a Wortzaehlung, s: &str) -> Option<&'a Wort> {
        z.woerter.iter().find(|w| w.wort == s)
    }

    #[test]
    fn woerter_mit_stellen() {
        let t = "Gut. „Sehr gut“: Na ja, FC Rheinau – Malik Osei";
        let s = stellen(t);
        let w: Vec<(&str, bool, bool, bool)> = s.iter().map(|s| (s.wort, s.satzanfang, s.dicht, s.schluss)).collect();
        assert_eq!(
            w,
            vec![
                ("Gut", true, false, true),
                ("Sehr", true, false, false),
                ("gut", false, true, true),
                ("Na", true, false, false),
                ("ja", false, true, true),
                ("FC", false, false, false),
                ("Rheinau", false, true, true),
                ("Malik", true, false, false),
                ("Osei", false, true, false),
            ]
        );
        // Stellen in UTF-16 wie die Belege: „ zählt eine Einheit.
        let gut = s[2];
        assert_eq!(&t[gut.byte.0..gut.byte.1], "gut");
        assert_eq!(gut.utf16, (t[..gut.byte.0].encode_utf16().count(), t[..gut.byte.0].encode_utf16().count() + 3));
        assert_eq!(stellen("-Wort- x")[0].wort, "Wort");
    }

    #[test]
    fn themen_ohne_allerweltswoerter() {
        let a = analyse(&[
            "Das Stadion war um 15 Uhr voll. Nach einer Minute fiel das Tor. Am Samstag spielt der Verein wieder.",
            "Im Stadion standen alle um 18 Uhr. In der Minute danach traf der Verein. In dieser Woche gab es Bratwurst.",
            "Bis zum Ende der Woche bleibt das Stadion offen. Der Verein feierte. Die Bratwurst war aus.",
        ]);
        let z = zaehlen(&a);
        assert_eq!(finde(&z, "Stadion").map(|w| (w.art, w.textstellen)), Some((Art::Thema, 3)), "{:?}", z.woerter);
        assert_eq!(finde(&z, "Verein").map(|w| w.textstellen), Some(3));
        assert_eq!(finde(&z, "Bratwurst").map(|w| w.textstellen), Some(2));
        for weg in ["Uhr", "Minute", "Samstag", "Woche", "Ende", "Tor", "voll", "standen", "traf", "15"] {
            assert!(finde(&z, weg).is_none(), "{weg} gehört nicht in die Wolke: {:?}", z.woerter);
        }
        assert_eq!(z.textstellen_gesamt, 9);
        assert!(z.beschriftung().starts_with("Größe nach Zahl der Textstellen · 3 Themen ab 2 Textstellen · aus 9 Textstellen in 3 Quellen mit"), "{}", z.beschriftung());
    }

    #[test]
    fn wertende_woerter_nur_aus_belegen() {
        let mut a = analyse(&[
            "Das Personal war freundlich. Die Kasse war freundlich besetzt. Das Essen war kalt. Die Suppe war kalt.",
            "Der Saal war hell. Die Halle war hell. Die Theke war laut. Die Bedienung war schnell. Der Kaffee kam schnell.",
            "Das Brot war nicht frisch. Die Brötchen waren nicht frisch. Das Obst war frisch. Der Salat war frisch.",
            "Der Automat funktionierte nicht. Auch der zweite Automat funktionierte nicht. Das Angebot war ordentlich.",
            "Der Preis war ordentlich, aber das Essen nicht immer ordentlich. Die Auswahl war ordentlich.",
            "Die Abwehr war solide. Der Sturm war solide.",
        ]);
        belege(
            &mut a,
            &[
                ("freundlich", Klasse::Positiv),
                ("kalt", Klasse::Negativ),
                ("laut", Klasse::Negativ),
                ("schnell", Klasse::Positiv),
                ("nicht frisch", Klasse::Negativ),
                ("war frisch", Klasse::Positiv),
                ("funktionierte nicht", Klasse::Negativ),
                ("Angebot war ordentlich", Klasse::Positiv),
                ("Preis war ordentlich", Klasse::Negativ),
                ("Auswahl war ordentlich", Klasse::Positiv),
                ("Abwehr war solide", Klasse::Positiv),
                ("Sturm war solide", Klasse::Negativ),
            ],
        );
        let z = zaehlen(&a);
        let art = |s: &str| finde(&z, s).map(|w| w.art);
        assert_eq!(art("freundlich"), Some(Art::Lob), "{:?}", z.woerter);
        assert_eq!(art("kalt"), Some(Art::Kritik));
        assert_eq!(art("schnell"), Some(Art::Lob));
        // Kein Beleg: kein wertendes Wort, auch wenn es oft vorkommt. Nur ein Beleg: zu wenig.
        assert_eq!((art("hell"), art("laut")), (None, None));
        // Die Verneinung ist ein eigener Begriff, „frisch“ steht nie für „nicht frisch“.
        assert_eq!(art("frisch"), Some(Art::Lob));
        assert_eq!(finde(&z, "frisch").unwrap().textstellen, 2);
        assert_eq!(art("nicht frisch"), Some(Art::Kritik));
        assert_eq!(art("funktionierte nicht"), Some(Art::Kritik));
        // Lob und Kritik: gemischt. „nicht immer ordentlich“ ist keine Verneinung von „ordentlich“
        // und steht außerhalb der Belege; zweimal in einer Textstelle zählt dort einmal.
        let o = finde(&z, "ordentlich").unwrap_or_else(|| panic!("{:?}", z.woerter));
        assert_eq!((o.art, o.lob, o.kritik, o.textstellen, o.nennungen), (Art::Gemischt, 2, 1, 3, 4));
        assert_eq!(hinweis(o), "in 3 Textstellen · 2-mal lobend, einmal kritisch");
        // Je einmal Lob und Kritik reicht für „gemischt“ nicht.
        assert_eq!(art("solide"), None);
        assert_eq!(hinweis(finde(&z, "kalt").unwrap()), "in 2 Textstellen · 2-mal kritisch");
        // Füllwörter und Verben ohne Beleg fehlen.
        for weg in ["war", "besetzt", "kam", "immer", "aber"] {
            assert!(finde(&z, weg).is_none(), "{weg}: {:?}", z.woerter);
        }
        assert_eq!(z.arten(), vec![Art::Thema, Art::Lob, Art::Kritik, Art::Gemischt]);
        assert_eq!(legende(&z).iter().map(|l| l.2).collect::<Vec<_>>(), vec!["Thema oder Name", "lobend", "kritisch", "lobend und kritisch"]);
    }

    #[test]
    fn namen_nie_farbig() {
        let mut a = analyse(&[
            "Abendroth war überragend. Abendroth war überragend. Abendroth war wieder überragend.",
            "Lindner spielte stark. Wir lobten Lindner. Lindner spielte stark. Gut gemacht, Lindner.",
        ]);
        belege(
            &mut a,
            &[
                ("Abendroth war überragend", Klasse::Positiv),
                ("Abendroth war wieder überragend", Klasse::Positiv),
                ("Lindner spielte stark", Klasse::Positiv),
                ("lobten Lindner", Klasse::Positiv),
            ],
        );
        let z = zaehlen(&a);
        // Mitten im Satz groß: ein Name, auch wenn er in Belegen steht, und nie farbig.
        assert_eq!(finde(&z, "Lindner").map(|w| w.art), Some(Art::Thema), "{:?}", z.woerter);
        // Nur am Satzanfang und fast nur in Belegen: unklar, ob Name oder Wertung, also weg.
        assert!(finde(&z, "Abendroth").is_none(), "{:?}", z.woerter);
        assert_eq!(finde(&z, "überragend").map(|w| w.art), Some(Art::Lob));
        assert_eq!(finde(&z, "stark").map(|w| w.art), Some(Art::Lob));
        assert!(z.woerter.iter().all(|w| w.art == Art::Thema || !gross(&w.wort)), "{:?}", z.woerter);
    }

    #[test]
    fn lange_belege_zaehlen_nicht_fuer_einzelne_woerter() {
        let satz = "Besonders gelungen ist der Lesesaal im obersten Stock mit Blick über die Altstadt.";
        let mut a = analyse(&[&format!("{satz} {satz} Der Lesesaal ist voll.")]);
        belege(&mut a, &[(satz, Klasse::Positiv)]);
        let z = zaehlen(&a);
        assert_eq!(finde(&z, "Lesesaal").map(|w| w.textstellen), Some(3));
        assert!(finde(&z, "gelungen").is_none() && finde(&z, "obersten").is_none(), "{:?}", z.woerter);
    }

    #[test]
    fn namen_aus_mehreren_woertern() {
        let a = analyse(&[
            "Malik Osei traf früh. Danach jubelte Malik Osei. Am Ende rannte Osei allein. Der Trainer lobte Malik Osei.",
            "Der FC Lindenhorst verlor. Beim FC Lindenhorst blieb es still. Borussia Mönchengladbach gewann. Gegen Borussia Mönchengladbach.",
            "Borussia Dortmund spielte. Auch Borussia Dortmund kam.",
        ]);
        let z = zaehlen(&a);
        let osei = finde(&z, "Malik Osei").unwrap_or_else(|| panic!("{:?}", z.woerter));
        assert_eq!((osei.textstellen, osei.nennungen, osei.formen.clone()), (4, 4, vec!["Malik Osei".to_string(), "Osei".into()]));
        assert!(finde(&z, "Malik").is_none() && finde(&z, "Osei").is_none());
        assert_eq!(finde(&z, "FC Lindenhorst").map(|w| w.textstellen), Some(2), "{:?}", z.woerter);
        // „Borussia“ steht vor zwei Namen: nicht zusammengefasst.
        assert_eq!(finde(&z, "Borussia").map(|w| w.textstellen), Some(4));
        assert!(finde(&z, "FC").is_none());
    }

    #[test]
    fn mindestzahl_und_hoechstzahl() {
        let name = |i: usize| format!("Zebra{}{}", char::from(b'a' + (i % 26) as u8), char::from(b'a' + (i / 26) as u8));
        // 20 Themen in je drei Textstellen, 30 in je zwei: ab 3 Textstellen, nur die 20.
        let mut t = String::new();
        for i in 0..50 {
            for _ in 0..(if i < 20 { 3 } else { 2 }) {
                t.push_str(&format!("Heute kam {}. ", name(i)));
            }
        }
        let z = zaehlen(&analyse(&[&t]));
        assert_eq!((z.ab_themen, z.ab_wertend, z.woerter.len()), (3, 0, 20));
        assert!(z.woerter.iter().all(|w| w.textstellen >= z.ab_themen));
        // Alle gleich gewichtig und zu viele: keine ehrliche Auswahl, keine Wolke.
        let mut t = String::new();
        for i in 0..45 {
            t.push_str(&format!("Heute kam {0}. Gestern kam {0}. ", name(i)));
        }
        let z = zaehlen(&analyse(&[&t]));
        assert!(z.woerter.is_empty() && svg(&z, "t-").is_none());
        assert!(z.beschriftung().starts_with("Kein Begriff"));
        // Eine Nennung reicht nie.
        assert!(zaehlen(&analyse(&["Heute kam Zebra."])).woerter.is_empty());
        assert_eq!(tausender(1234567), "1.234.567");
    }

    #[test]
    fn bild_ist_fest_und_ohne_ueberlappung() {
        let a = analyse(&[
            include_str!("../../docs/beispiele/bibliothek-bericht.txt"),
            include_str!("../../docs/beispiele/bibliothek-leserbrief.txt"),
            include_str!("../../docs/beispiele/bibliothek-stimmen.txt"),
        ]);
        let z = zaehlen(&a);
        assert!(z.woerter.len() >= 5, "{:?}", z.woerter);
        let b = svg(&z, "w-").unwrap();
        assert_eq!(b, svg(&z, "w-").unwrap(), "gleiche Daten, gleiches Bild");
        assert!(b.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" class="wortwolke" viewBox=""#));
        assert_eq!(b.matches("<title>").count(), z.woerter.len());
        assert!(b.contains(&format!(r#"class="ww-t1" fill="{}" data-nr="0""#, TINTE[0])), "{}", &b[..400]);
        let v = seitenverhaeltnis(&b).unwrap();
        assert!((1.1..3.2).contains(&v), "breiter als hoch: {v}");
        assert!(!b.contains("NaN") && !b.contains("inf"));
        // Die Farben im dunklen Modus stehen wortgleich in der App.
        let css = include_str!("../../src/app.css");
        assert!(css.contains(DUNKEL_CSS));
        // Die Wahl Hell/Dunkel in der App nutzt dieselben Farben wie Bericht und Bilder.
        assert!(css.contains(&farben_css(Farbschema::Hell, ".buehne-hell")), "{}", farben_css(Farbschema::Hell, ".buehne-hell"));
        assert!(css.contains(&farben_css(Farbschema::Dunkel, ".buehne-dunkel")), "{}", farben_css(Farbschema::Dunkel, ".buehne-dunkel"));
        assert!(css.contains(&format!("--ww-grund-hell: {GRUND_HELL}")) && css.contains(&format!("--ww-grund-dunkel: {GRUND_DUNKEL}")));
    }
}
