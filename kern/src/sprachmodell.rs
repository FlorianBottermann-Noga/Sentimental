//! Bewertung mit einem lokalen Sprachmodell: Anleitung, Grammatik der Antwort, Auswertung mit
//! Belegprüfung und der Katalog der Modelle, die die App anbietet.
//!
//! Das Modell selbst läuft in einem eigenen Prozess (Crate `sprachmodell`, llama.cpp). Hier liegt
//! alles, was sich ohne Modell prüfen lässt: Was das Modell gefragt wird, in welcher Form es
//! antworten muss und wie aus seiner Antwort eine Bewertung wird. Grundsatz: Eine Wertung zählt
//! nur, wenn ihr Beleg wörtlich im Abschnitt steht. Die Klasse folgt aus den geprüften Belegen,
//! nicht aus der Behauptung des Modells.

use crate::modell::{Beleg, Klasse, VerfahrenInfo};
use crate::verfahren::Bewertung;
use serde::{Deserialize, Serialize};

/// Fassung der Anleitung. Steigt bei jeder Änderung an [`ANLEITUNG`] oder [`GRAMMATIK`]; sie steht
/// in jeder Analyse, damit Ergebnisse nachvollziehbar bleiben.
pub const ANLEITUNG_FASSUNG: &str = "3";

/// Höchstzahl erzeugter Token je Abschnitt.
pub const MAX_TOKEN: u32 = 320;

/// Längster Abschnitt, der dem Modell gegeben wird (Zeichen). Längere werden nicht bewertet.
pub const ABSCHNITT_MAX_ZEICHEN: usize = 2000;

/// Die Anleitung an das Modell (Systemnachricht). Beispiele sind frei erfunden.
pub const ANLEITUNG: &str = r#"Du bestimmst die Haltung in einem Abschnitt eines deutschen Textes. Antworte nur mit JSON.

wertungen: jede Bewertung im Abschnitt, höchstens fünf. Je Wertung:
- gegenstand: worüber geurteilt wird, kurz und so, wie es im Abschnitt steht, zum Beispiel "Kaffee" oder "Wartezeit". Ist es eine namentlich genannte Person, schreibe "Person".
- richtung: "positiv" oder "negativ". Achte auf Verneinung: "nicht gut" ist negativ, "nicht schlecht" und "keine Probleme" sind positiv.
- beleg: die wertenden Wörter, Zeichen für Zeichen und zusammenhängend aus dem Abschnitt kopiert, zum Beispiel "leider kalt". Ein Name, eine Adresse oder die bloße Tatsache ist kein Beleg.
Wertungen sind:
- Eigenschaften, die gut oder schlecht sind ("geräumig", "gelungen", "unübersichtlich", "zu wenige");
- Lob, Dank, Zustimmung, Bewunderung, Vorfreude, Ablehnung, Spott oder Ärger über etwas ("danke für", "freue mich auf", "endlich", "besser meiden", "nervt"), auch umgangssprachlich und mit Emoticons wie :) <3 :( , wenn sie sich auf etwas Genanntes beziehen;
- Urteile anderer, die der Abschnitt wiedergibt ("lobten", "beschwerten sich"), und Urteile in rhetorischen Fragen ("wäre doch gut, oder?").
Keine Wertungen sind: Meldungen darüber, was jemand tut, fordert oder plant ("X fordert Y", "X setzt auf Y"), reine Tatsachen, Fragen ohne Urteil, Grüße und Wünsche.
Übernimm nichts aus den Beispielen.

unsicher: "ironie", wenn die Aussage ironisch gemeint sein kann; "zitat", wenn jemand anderes zitiert oder wiedergegeben wird; "kontext", wenn sich die Haltung ohne den umgebenden Text nicht bestimmen lässt. Sonst leer.

klasse: "positiv", "negativ", "gemischt" (beides), "neutral" (kein Urteil) oder "nicht_beurteilbar" (unverständlich, abgebrochen oder ohne Aussage).

Beispiele:
Abschnitt: Der Kuchen war hervorragend, der Kaffee leider kalt.
{"wertungen":[{"gegenstand":"Kuchen","richtung":"positiv","beleg":"hervorragend"},{"gegenstand":"Kaffee","richtung":"negativ","beleg":"leider kalt"}],"unsicher":[],"klasse":"gemischt"}
Abschnitt: Die Zimmer sind geräumig und sauber.
{"wertungen":[{"gegenstand":"Zimmer","richtung":"positiv","beleg":"geräumig und sauber"}],"unsicher":[],"klasse":"positiv"}
Abschnitt: Mehrere Gäste beschwerten sich über den Lärm am Abend.
{"wertungen":[{"gegenstand":"Lärm","richtung":"negativ","beleg":"beschwerten sich über den Lärm"}],"unsicher":["zitat"],"klasse":"negativ"}
Abschnitt: Danke an alle Helfer, ihr wart großartig :)
{"wertungen":[{"gegenstand":"Helfer","richtung":"positiv","beleg":"Danke"},{"gegenstand":"Helfer","richtung":"positiv","beleg":"großartig"}],"unsicher":[],"klasse":"positiv"}
Abschnitt: Stadtrat fordert längere Öffnungszeiten für das Freibad.
{"wertungen":[],"unsicher":[],"klasse":"neutral"}
Abschnitt: Die Bibliothek öffnet montags um neun Uhr.
{"wertungen":[],"unsicher":[],"klasse":"neutral"}
Abschnitt: Na toll, schon wieder zwanzig Minuten Verspätung.
{"wertungen":[{"gegenstand":"Verspätung","richtung":"negativ","beleg":"Na toll, schon wieder zwanzig Minuten Verspätung"}],"unsicher":["ironie"],"klasse":"negativ"}"#;

/// Form der Antwort als GBNF-Grammatik (llama.cpp). Das Modell kann nichts anderes erzeugen.
pub const GRAMMATIK: &str = r#"root ::= "{" "\"wertungen\":" wertungen "," "\"unsicher\":" unsicher "," "\"klasse\":" klasse "}"
wertungen ::= "[]" | "[" wertung ("," wertung){0,4} "]"
wertung ::= "{" "\"gegenstand\":" text "," "\"richtung\":" richtung "," "\"beleg\":" text "}"
richtung ::= "\"positiv\"" | "\"negativ\""
unsicher ::= "[]" | "[" grund ("," grund){0,2} "]"
grund ::= "\"ironie\"" | "\"zitat\"" | "\"kontext\""
klasse ::= "\"positiv\"" | "\"negativ\"" | "\"gemischt\"" | "\"neutral\"" | "\"nicht_beurteilbar\""
text ::= "\"" zeichen{1,120} "\""
zeichen ::= [^"\\\x00-\x1f]
"#;

// ---------------------------------------------------------------------------------------------
// Verbindung zum Modellprozess: eine JSON-Zeile je Nachricht über stdin und stdout.

/// Eine Anfrage an den Modellprozess: mehrere Abschnitte mit derselben Anleitung. Der Prozess
/// rechnet bis zu acht davon gleichzeitig und meldet jede Antwort, sobald sie fertig ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anfrage {
    pub anleitung: String,
    pub grammatik: String,
    pub max_token: u32,
    pub abschnitte: Vec<Eingabe>,
    /// Sorgfaltsverfahren: das Modell denkt vor der Antwort höchstens so viele Token nach
    /// (`docs/MESSPLAN-SORGFALT.md`). Ohne: Antwort sofort, wie bisher.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub denken: Option<u32>,
    /// Zusammenfassung: das Modell schreibt ganze Sätze. Dann beginnt die Antwort genau so, wie
    /// der Hersteller sie ohne Nachdenken vorgibt (mit leeren Gedanken), und Endlosschleifen
    /// werden abgebrochen. Das gemessene Verfahren kommt ohne beides aus und bleibt, wie es ist.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub schreiben: bool,
}

/// Ein Abschnitt in einer [`Anfrage`]; `text` ist die Nachricht an das Modell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Eingabe {
    pub id: u64,
    pub text: String,
}

/// Eine Nachricht des Modellprozesses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meldung {
    /// Modell geladen; `name` aus der Datei, `kontext` in Token, `kerne` zum Rechnen.
    Bereit { name: String, kontext: u32, kerne: u32 },
    /// Antwort zu einem Abschnitt; `ms` seit Beginn der Anfrage. Mit Nachdenken: `gedacht`
    /// Token Gedanken, `gedanken` ihr Text, `abgebrochen`, wenn das Nachdenken an die Grenze kam
    /// und das Modell dann antworten musste.
    Antwort {
        id: u64,
        text: String,
        token: u32,
        ms: u64,
        #[serde(default, skip_serializing_if = "ist_null")]
        gedacht: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gedanken: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        abgebrochen: bool,
    },
    /// Ein Fehler; ohne `id` betrifft er den ganzen Prozess (er endet danach).
    Fehler { id: Option<u64>, text: String },
}

fn ist_null(n: &u32) -> bool {
    *n == 0
}

/// Die Anfrage für mehrere Abschnitte (Kennung und Text).
pub fn anfrage<'a>(abschnitte: impl IntoIterator<Item = (u64, &'a str)>) -> Anfrage {
    Anfrage {
        anleitung: ANLEITUNG.into(),
        grammatik: GRAMMATIK.into(),
        max_token: MAX_TOKEN,
        abschnitte: abschnitte.into_iter().map(|(id, t)| Eingabe { id, text: format!("Abschnitt: {}", t.trim()) }).collect(),
        denken: None,
        schreiben: false,
    }
}

/// Lässt sich der Abschnitt dem Modell geben? Sonst gleich „nicht beurteilbar“ mit Grund.
pub fn vorab(abschnitt: &str) -> Option<Bewertung> {
    let t = abschnitt.trim();
    if !t.chars().any(char::is_alphabetic) {
        return Some(Bewertung { klasse: Klasse::NichtBeurteilbar, belege: vec![], hinweise: vec!["Kein Wort im Abschnitt".into()] });
    }
    if t.chars().count() > ABSCHNITT_MAX_ZEICHEN {
        return Some(Bewertung { klasse: Klasse::NichtBeurteilbar, belege: vec![], hinweise: vec![format!("Länger als {ABSCHNITT_MAX_ZEICHEN} Zeichen, nicht bewertet")] });
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Auswertung der Antwort.

#[derive(Deserialize)]
struct Roh {
    wertungen: Vec<RohWertung>,
    unsicher: Vec<String>,
    klasse: String,
}

#[derive(Deserialize)]
struct RohWertung {
    gegenstand: String,
    richtung: String,
    beleg: String,
}

/// Macht aus der Antwort des Modells eine Bewertung des Abschnitts.
///
/// - Jeder Beleg muss im Abschnitt stehen (genau oder bis auf Groß- und Kleinschreibung und
///   Leerraum); sonst wird die Wertung verworfen und das als Hinweis vermerkt.
/// - Die Klasse folgt aus den geprüften Belegen: positiv und negativ ergibt „gemischt“. Ohne
///   Beleg bleibt „neutral“ oder „nicht beurteilbar“, wie das Modell sagt; behauptet es eine
///   Wertung ohne gültigen Beleg, wird der Abschnitt „nicht beurteilbar“.
/// - Unsicherheiten (Ironie, Zitat, fehlender Kontext) werden zu Hinweisen.
pub fn auswerten(abschnitt: &str, antwort: &str) -> Bewertung {
    let Ok(roh) = serde_json::from_str::<Roh>(antwort.trim()) else {
        return Bewertung { klasse: Klasse::NichtBeurteilbar, belege: vec![], hinweise: vec!["Antwort des Sprachmodells nicht lesbar".into()] };
    };
    let mut belege: Vec<Beleg> = Vec::new();
    let mut verworfen = 0;
    for w in roh.wertungen {
        let richtung = match w.richtung.as_str() {
            "positiv" => Klasse::Positiv,
            "negativ" => Klasse::Negativ,
            _ => {
                verworfen += 1;
                continue;
            }
        };
        let belegt: Vec<(usize, usize)> = belege.iter().map(|b| (b.von, b.bis)).collect();
        let Some((von, bis)) = finden(abschnitt, w.beleg.trim(), &belegt) else {
            verworfen += 1;
            continue;
        };
        if belege.iter().any(|b| b.von == von && b.bis == bis && b.richtung == richtung) {
            continue;
        }
        let gegenstand = gegenstand_saeubern(&w.gegenstand, abschnitt);
        let wort = utf16_ausschnitt(abschnitt, von, bis);
        belege.push(Beleg { von, bis, wort, richtung, verneint: false, gegenstand });
    }
    belege.sort_by_key(|b| (b.von, b.bis));

    let pos = belege.iter().any(|b| b.richtung == Klasse::Positiv);
    let neg = belege.iter().any(|b| b.richtung == Klasse::Negativ);
    let mut hinweise = Vec::new();
    let klasse = match (pos, neg) {
        (true, true) => Klasse::Gemischt,
        (true, false) => Klasse::Positiv,
        (false, true) => Klasse::Negativ,
        (false, false) => match roh.klasse.as_str() {
            "neutral" => Klasse::Neutral,
            "nicht_beurteilbar" => Klasse::NichtBeurteilbar,
            _ => {
                hinweise.push("Wertung ohne Beleg im Text".to_string());
                Klasse::NichtBeurteilbar
            }
        },
    };
    for u in roh.unsicher {
        let h = match u.as_str() {
            "ironie" => "Ironie möglich",
            "zitat" => "Zitat oder Wiedergabe",
            "kontext" => "Kontext fehlt",
            _ => continue,
        };
        if !hinweise.iter().any(|x| x == h) {
            hinweise.push(h.to_string());
        }
    }
    if verworfen > 0 {
        hinweise.push(if verworfen == 1 { "1 Beleg nicht im Text gefunden, verworfen".to_string() } else { format!("{verworfen} Belege nicht im Text gefunden, verworfen") });
    }
    Bewertung { klasse, belege, hinweise }
}

/// Kurz, ohne Anführungszeichen, Leerraum am Rand und Artikel; leer wird `None`.
fn gegenstand_saeubern(g: &str, abschnitt: &str) -> Option<String> {
    let g: String = g.split_whitespace().collect::<Vec<_>>().join(" ");
    let g = g.trim_matches(|c: char| matches!(c, '"' | '„' | '“' | '”' | '\'' | '‚' | '‘' | '’' | '.' | ',' | ':' | ';')).trim();
    if g.is_empty() {
        None
    } else {
        Some(crate::gegenstaende::benennen(g, abschnitt).chars().take(60).collect())
    }
}

/// Sucht `beleg` im Abschnitt und liefert die Lage in UTF-16-Einheiten. Zuerst genau (steht der
/// Beleg mehrfach da, die erste Stelle, die keinen schon gefundenen Beleg aus `belegt` überlappt),
/// dann ohne Rücksicht auf Groß- und Kleinschreibung und mit beliebigem Leerraum zwischen den
/// Wörtern, zuletzt bei Belegen ab zehn Zeichen mit einem abweichenden Zeichen je volle zehn
/// (Abschreibfehler des Modells wie „hervorrangend“ für „hervorragend“). Der Beleg ist dann immer
/// die Stelle aus dem Abschnitt. Die Lage ändert nie die Klasse, nur, was markiert wird.
pub(crate) fn finden(abschnitt: &str, beleg: &str, belegt: &[(usize, usize)]) -> Option<(usize, usize)> {
    if beleg.is_empty() {
        return None;
    }
    let lage = |b: usize| (utf16_laenge(&abschnitt[..b]), utf16_laenge(&abschnitt[..b + beleg.len()]));
    let frei = |(von, bis): (usize, usize)| !belegt.iter().any(|&(v, b)| von < b && v < bis);
    let mut stellen = abschnitt.match_indices(beleg).map(|(b, _)| lage(b));
    if let Some(erste) = stellen.next() {
        return Some(std::iter::once(erste).chain(stellen).find(|&l| frei(l)).unwrap_or(erste));
    }
    // Vergleich Zeichen für Zeichen, Leerraum zählt als ein Zeichen.
    let normal = |s: &str| -> Vec<(char, usize, usize)> {
        // (Zeichen klein, UTF-16-Beginn, UTF-16-Ende) je Zeichen; Leerraum zusammengefasst.
        let mut aus: Vec<(char, usize, usize)> = Vec::new();
        let mut pos = 0;
        for c in s.chars() {
            let n = c.len_utf16();
            if c.is_whitespace() {
                match aus.last_mut() {
                    Some(l) if l.0 == ' ' => l.2 = pos + n,
                    _ => aus.push((' ', pos, pos + n)),
                }
            } else {
                // Nur Zeichen, deren Kleinschreibung ein Zeichen bleibt; sonst unverändert.
                let mut k = c.to_lowercase();
                let klein = match (k.next(), k.next()) {
                    (Some(x), None) => x,
                    _ => c,
                };
                aus.push((klein, pos, pos + n));
            }
            pos += n;
        }
        aus
    };
    let a = normal(abschnitt);
    let mut b = normal(beleg.trim());
    while b.last().is_some_and(|x| x.0 == ' ') {
        b.pop();
    }
    if b.is_empty() || b.len() > a.len() {
        return None;
    }
    if let Some(i) = (0..=a.len() - b.len()).find(|&i| a[i..i + b.len()].iter().zip(&b).all(|(x, y)| x.0 == y.0)) {
        return Some((a[i].1, a[i + b.len() - 1].2));
    }
    if b.len() < 10 {
        return None;
    }
    let (s, e) = ungefaehr(&a, &b, b.len() / 10)?;
    // Leerraum am Rand der gefundenen Stelle gehört nicht zum Beleg.
    let s = (s..=e).find(|&i| a[i].0 != ' ')?;
    let e = (s..=e).rev().find(|&i| a[i].0 != ' ')?;
    Some((a[s].1, a[e].2))
}

/// Ungefähre Suche (Sellers): die erste Stelle in `a` mit den wenigsten Abweichungen zu `b`,
/// höchstens `grenze` (Levenshtein). Liefert Beginn und Ende als Lage in `a`.
fn ungefaehr<T: Copy>(a: &[(char, T, T)], b: &[(char, T, T)], grenze: usize) -> Option<(usize, usize)> {
    let m = b.len();
    // Kosten und Beginn für die Teile b[..i] in der aktuellen Spalte.
    let mut kosten: Vec<usize> = (0..=m).collect();
    let mut beginn: Vec<usize> = vec![0; m + 1];
    let mut beste: Option<(usize, usize, usize)> = None;
    for (j, x) in a.iter().enumerate() {
        let (mut diag_k, mut diag_b) = (kosten[0], beginn[0]);
        kosten[0] = 0;
        beginn[0] = j + 1;
        for i in 1..=m {
            let (alt_k, alt_b) = (kosten[i], beginn[i]);
            let mut wahl = (diag_k + usize::from(b[i - 1].0 != x.0), diag_b);
            if alt_k + 1 < wahl.0 {
                wahl = (alt_k + 1, alt_b);
            }
            if kosten[i - 1] + 1 < wahl.0 {
                wahl = (kosten[i - 1] + 1, beginn[i - 1]);
            }
            (diag_k, diag_b) = (alt_k, alt_b);
            (kosten[i], beginn[i]) = wahl;
        }
        if kosten[m] <= grenze && beginn[m] <= j && beste.is_none_or(|(k, ..)| kosten[m] < k) {
            beste = Some((kosten[m], beginn[m], j));
        }
    }
    beste.map(|(_, s, e)| (s, e))
}

fn utf16_laenge(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// Der Text zwischen zwei UTF-16-Lagen.
fn utf16_ausschnitt(s: &str, von: usize, bis: usize) -> String {
    let mut pos = 0;
    let mut aus = String::new();
    for c in s.chars() {
        if pos >= von && pos < bis {
            aus.push(c);
        }
        pos += c.len_utf16();
    }
    aus
}

// ---------------------------------------------------------------------------------------------
// Verfahren und Katalog.

/// Beschreibung des Verfahrens für Analyse und Bericht. `sha256` ist die Prüfsumme der
/// Modelldatei; mit Anleitung und Grammatik legt sie das Verfahren fest. Gibt es dafür eine
/// [Referenzmessung](crate::referenz), hängt sie daran.
pub fn verfahren_info(name: &str, sha256: &str) -> VerfahrenInfo {
    let kurz = &sha256[..sha256.len().min(12)];
    crate::referenz::anwenden(VerfahrenInfo {
        kennung: verfahren_kennung(sha256),
        name: format!("{name} (lokales Sprachmodell)"),
        fassung: format!("Anleitung {ANLEITUNG_FASSUNG}, Modelldatei {kurz}"),
        beschreibung: format!(
            "Ein Sprachmodell auf diesem Rechner liest jeden Abschnitt für sich und nennt jede Wertung mit Gegenstand, Richtung und wörtlichem Beleg. Die Antwortform ist durch eine Grammatik festgelegt, gewählt wird stets das wahrscheinlichste Wort (keine Zufallsauswahl). Eine Wertung zählt nur, wenn ihr Beleg im Abschnitt steht (bis auf Groß- und Kleinschreibung und ein abweichendes Zeichen je zehn); angezeigt wird immer die Textstelle selbst. Die Klasse folgt aus den geprüften Belegen. Mögliche Ironie, Zitate und fehlender Kontext werden als Hinweis vermerkt. Gleiche Abschnitte werden einmal bewertet; wer dieselben Quellen erneut analysiert, erhält dasselbe Ergebnis, weil unveränderte Abschnitte übernommen werden. Neu bewertet können Grenzfälle je nach Hardware und danach, welche Abschnitte gleichzeitig bewertet werden, anders ausfallen. Prüfsumme der Modelldatei (SHA-256): {sha256}."
        ),
        belastbar: false,
        vorlaeufig: false,
        hinweis: "Bewertet von einem Sprachmodell, dessen Genauigkeit für diese Texte nicht gemessen ist. Wer im Training eine Stichprobe abgleicht, findet die Übereinstimmung danach im Bericht.".into(),
        gegenstaende_genannt: true,
        referenz: None,
        weitere_referenzen: Vec::new(),
    })
}

/// Kennung des Verfahrens mit dieser Modelldatei und der aktuellen Anleitung: Ändert sich eines
/// davon, ist es ein anderes Verfahren (und eine Messung gilt nicht mehr).
pub fn verfahren_kennung(sha256: &str) -> String {
    format!("sprachmodell:{}:{ANLEITUNG_FASSUNG}", &sha256[..sha256.len().min(12)])
}

/// Größenklasse eines Modells im Katalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Groesse {
    /// Schneller, braucht weniger Arbeitsspeicher.
    Kompakt,
    /// Langsamer und größer, meist genauer.
    Gross,
}

/// Ein Modell, das die App zum Herunterladen anbietet. Alle kommen aus dem offiziellen
/// Repository ihres Herstellers bei Hugging Face oder von ggml-org (den Entwicklern der
/// eingebauten Laufzeit llama.cpp), in einer festen Fassung (Commit) mit Prüfsumme, damit sich
/// die Datei nicht unbemerkt ändert, und alle stehen unter Apache-2.0 (jede Nutzung erlaubt).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Katalogmodell {
    pub kennung: &'static str,
    pub name: &'static str,
    /// Modellfamilie, nach der die Auswahl gruppiert (Qwen, Gemma, Ministral).
    pub familie: &'static str,
    /// Hersteller mit Sitz, wie er in der Auswahl steht.
    pub hersteller: &'static str,
    pub groesse: Groesse,
    /// Ein Satz für die Auswahl.
    pub beschreibung: &'static str,
    /// Repository bei Hugging Face (`Hersteller/Name`).
    pub repo: &'static str,
    /// Commit, aus dem die Datei stammt.
    pub fassung: &'static str,
    pub datei: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    pub lizenz: &'static str,
    /// Empfohlener Arbeitsspeicher in GB.
    pub arbeitsspeicher_gb: u32,
    /// Gemessene Zeit je Abschnitt in Sekunden (Referenzmessung, 4 Rechenkerne, ohne
    /// Grafikkarte); nur zur Orientierung, andere Rechner sind schneller oder langsamer.
    pub sekunden_je_abschnitt: f32,
}

impl Katalogmodell {
    /// Die feste Adresse der Datei (Commit statt „main“).
    pub fn adresse(&self) -> String {
        adresse(self.repo, self.fassung, self.datei)
    }
}

/// Adresse einer Datei bei Hugging Face in einer festen Fassung.
pub fn adresse(repo: &str, fassung: &str, datei: &str) -> String {
    format!("https://huggingface.co/{repo}/resolve/{fassung}/{datei}")
}

/// Die Modelle der App: die beiden Modelle des [Sorgfaltsmodus](crate::sorgfalt), die nur
/// zusammen arbeiten. Gewählt in einer vorab festgelegten Vorprüfung (docs/REFERENZMESSUNG.md)
/// unter Modellen mit Apache-2.0, offizieller GGUF-Datei und Platz in 16 GB Arbeitsspeicher. Ob
/// das Verfahren belastbar ist, entscheidet allein seine [Referenzmessung](crate::referenz).
pub const KATALOG: [Katalogmodell; 2] = [
    Katalogmodell {
        kennung: "gemma-4-26b-a4b",
        name: "Gemma 4 26B-A4B",
        familie: "Gemma",
        hersteller: "Google, USA",
        groesse: Groesse::Gross,
        beschreibung: "Liest jeden Abschnitt zweimal und denkt bei strittigen nach. Rechnet je Wort nur mit 4 der 26 Milliarden Parameter.",
        repo: "google/gemma-4-26B-A4B-it-qat-q4_0-gguf",
        fassung: "d1c082be9cf3c8a514acf63b8761f4b41935842e",
        datei: "gemma-4-26B_q4_0-it.gguf",
        sha256: "3eca3b8f6d7baf218a7dd6bba5fb59a56ee25fe2d567b6f5f589b4f697eca51d",
        bytes: 14_439_363_584,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 16,
        sekunden_je_abschnitt: 0.0,
    },
    Katalogmodell {
        kennung: "qwen3.6-35b-a3b",
        name: "Qwen3.6 35B-A3B",
        familie: "Qwen",
        hersteller: "Alibaba Cloud, China",
        groesse: Groesse::Gross,
        beschreibung: "Prüft gegen und denkt bei strittigen Abschnitten nach. Rechnet je Wort nur mit 3 der 35 Milliarden Parameter; mit 16 GB Arbeitsspeicher liest es einen Teil der Datei von der Festplatte (SSD empfohlen).",
        repo: "ggml-org/Qwen3.6-35B-A3B-GGUF",
        fassung: "52f9f9b8052fb9c8b69bba4a95eda0f319ac3d2a",
        datei: "Qwen3.6-35B-A3B-Q4_K_M.gguf",
        sha256: "f4ffe03c9139e6a905a5d346f77d9fabdd179367c3280dfd005d1e75ca5ed8c8",
        bytes: 20_542_732_576,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 16,
        sekunden_je_abschnitt: 0.0,
    },
];

/// Modelle, die frühere Fassungen der App angeboten haben (bis 0.11). Die App lädt sie nicht
/// mehr; sie erkennt geladene Dateien daran und ordnet sie und ältere Analysen nach ihrer
/// damaligen Messung ein. Sie werden wie eigene Modelldateien behandelt: nutzbar, aber nicht
/// belastbar.
pub const FRUEHERE: [Katalogmodell; 6] = [
    Katalogmodell {
        kennung: "qwen3-4b-q4km",
        name: "Qwen3 4B",
        familie: "Qwen",
        hersteller: "Alibaba Cloud, China",
        groesse: Groesse::Kompakt,
        beschreibung: "Schnell und sparsam, läuft auf den meisten Rechnern.",
        repo: "Qwen/Qwen3-4B-GGUF",
        fassung: "bc640142c66e1fdd12af0bd68f40445458f3869b",
        datei: "Qwen3-4B-Q4_K_M.gguf",
        sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        bytes: 2_497_280_256,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 8,
        sekunden_je_abschnitt: 4.2,
    },
    Katalogmodell {
        kennung: "qwen3-8b-q4km",
        name: "Qwen3 8B",
        familie: "Qwen",
        hersteller: "Alibaba Cloud, China",
        groesse: Groesse::Gross,
        beschreibung: "Doppelt so groß wie Qwen3 4B, im Test aber nicht genauer und deutlich langsamer.",
        repo: "Qwen/Qwen3-8B-GGUF",
        fassung: "7c41481f57cb95916b40956ab2f0b139b296d974",
        datei: "Qwen3-8B-Q4_K_M.gguf",
        sha256: "d98cdcbd03e17ce47681435b5150e34c1417f50b5c0019dd560e4882c5745785",
        bytes: 5_027_783_488,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 12,
        sekunden_je_abschnitt: 10.4,
    },
    Katalogmodell {
        kennung: "gemma-4-e4b-q4",
        name: "Gemma 4 E4B",
        familie: "Gemma",
        hersteller: "Google DeepMind, USA und Großbritannien",
        groesse: Groesse::Kompakt,
        beschreibung: "Für Laptops gebaut; rechnet wie ein 4B-Modell, die Datei ist größer.",
        repo: "google/gemma-4-E4B-it-qat-q4_0-gguf",
        fassung: "4b4a2c1d584be7264f87aac328a1bc739ce81b6c",
        datei: "gemma-4-E4B_q4_0-it.gguf",
        sha256: "676c35070db6dbe52f93e9c864ee0fba4eddea94b9c875d9cb10daff453fbaee",
        bytes: 5_154_941_280,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 12,
        sekunden_je_abschnitt: 3.6,
    },
    Katalogmodell {
        kennung: "gemma-4-12b-q4",
        name: "Gemma 4 12B",
        familie: "Gemma",
        hersteller: "Google DeepMind, USA und Großbritannien",
        groesse: Groesse::Gross,
        beschreibung: "Das größte Modell, im Test knapp am genauesten; braucht viel Arbeitsspeicher.",
        repo: "google/gemma-4-12B-it-qat-q4_0-gguf",
        fassung: "29d097773436b69ff9feafd636ab4cf873786537",
        datei: "gemma-4-12b-it-qat-q4_0.gguf",
        sha256: "93567e57a8fe10b23569b9d9ec38cd005deedf71e29477c421a4b83f418a538b",
        bytes: 6_975_879_296,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 16,
        sekunden_je_abschnitt: 9.5,
    },
    Katalogmodell {
        kennung: "ministral-3-3b-q4km",
        name: "Ministral 3 3B",
        familie: "Ministral",
        hersteller: "Mistral AI, Frankreich",
        groesse: Groesse::Kompakt,
        beschreibung: "Das kleinste Modell der Auswahl, aus Europa.",
        repo: "mistralai/Ministral-3-3B-Instruct-2512-GGUF",
        fassung: "eb599d408350ea2bb60452cb86be7c7b2fc28227",
        datei: "Ministral-3-3B-Instruct-2512-Q4_K_M.gguf",
        sha256: "9ed150d4367e68df0ac8e1540f6ddc65b42d0ee26378329d1ecbca60f93fc5f8",
        bytes: 2_147_023_008,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 8,
        sekunden_je_abschnitt: 2.5,
    },
    Katalogmodell {
        kennung: "ministral-3-8b-q4km",
        name: "Ministral 3 8B",
        familie: "Ministral",
        hersteller: "Mistral AI, Frankreich",
        groesse: Groesse::Gross,
        beschreibung: "Das größere europäische Modell.",
        repo: "mistralai/Ministral-3-8B-Instruct-2512-GGUF",
        fassung: "0102285ad796bd99af90f58de616092e5630e970",
        datei: "Ministral-3-8B-Instruct-2512-Q4_K_M.gguf",
        sha256: "33e7a72cf5e6e2cfc2f2847075acc013d68bba023e35310cef86b5cf8fdca761",
        bytes: 5_198_911_904,
        lizenz: "Apache-2.0",
        arbeitsspeicher_gb: 12,
        sekunden_je_abschnitt: 7.7,
    },
];

/// Ein Modell des Katalogs nach seiner Kennung.
pub fn katalogmodell(kennung: &str) -> Option<&'static Katalogmodell> {
    KATALOG.iter().find(|m| m.kennung == kennung)
}

/// Ein früher angebotenes Modell nach seiner Kennung.
pub fn frueheres_modell(kennung: &str) -> Option<&'static Katalogmodell> {
    FRUEHERE.iter().find(|m| m.kennung == kennung)
}

/// Prüft den Anfang einer Datei: ist es ein GGUF-Sprachmodell, das die App laden kann? Gibt
/// Architektur und Namen aus den Metadaten zurück oder eine verständliche Fehlermeldung. Ob
/// llama.cpp es wirklich ausführt, zeigt erst ein Probelauf im Modellprozess (`--pruefen`).
pub fn gguf_pruefen(kopf: &[u8]) -> Result<(String, Option<String>), String> {
    if kopf.len() < 24 || &kopf[..4] != b"GGUF" {
        return Err("Das ist keine GGUF-Datei. Die App kann nur Sprachmodelle im Format GGUF laden (Dateiendung .gguf), wie llama.cpp sie verwendet.".into());
    }
    let fassung = u32::from_le_bytes(kopf[4..8].try_into().expect("4 Bytes"));
    if !(2..=3).contains(&fassung) {
        return Err(format!("Diese GGUF-Datei hat die Fassung {fassung}; die App kann die Fassungen 2 und 3 lesen."));
    }
    let lesen = gguf_metadaten(kopf);
    let architektur = lesen.get("general.architecture").cloned().ok_or("In der Datei fehlt die Angabe der Modellarchitektur; sie ist vermutlich unvollständig oder beschädigt.")?;
    if ["clip", "mmproj"].contains(&architektur.as_str()) || lesen.contains_key("clip.has_vision_encoder") {
        return Err("Das ist eine Zusatzdatei für Bilder (mmproj), kein Sprachmodell. Wähle die Datei mit dem Modell selbst.".into());
    }
    if !lesen.contains_key("tokenizer.chat_template") {
        return Err(
            "Dieses Modell hat keine Chatvorlage. Die App braucht ein Modell, das auf Anweisungen trainiert ist (meist „Instruct“ oder „it“ im Namen), kein Basismodell.".into()
        );
    }
    Ok((architektur, lesen.get("general.name").cloned()))
}

/// Liest die Textangaben am Anfang einer GGUF-Datei (nur so weit, wie `kopf` reicht).
fn gguf_metadaten(kopf: &[u8]) -> std::collections::HashMap<String, String> {
    let mut aus = std::collections::HashMap::new();
    let mut pos = 24usize; // Kennung, Fassung, Zahl der Tensoren, Zahl der Angaben
    let Some(anzahl) = kopf.get(16..24).map(|b| u64::from_le_bytes(b.try_into().expect("8 Bytes"))) else { return aus };
    let u64_bei = |p: usize| kopf.get(p..p.checked_add(8)?).map(|b| u64::from_le_bytes(b.try_into().expect("8 Bytes")));
    let u32_bei = |p: usize| kopf.get(p..p.checked_add(4)?).map(|b| u32::from_le_bytes(b.try_into().expect("4 Bytes")));
    // Alle Längen stammen aus der Datei: `weiter` rechnet geprüft und endet spätestens am Ende von
    // `kopf`. Sonst hielte eine Länge nahe 2^64 das Lesen an derselben Stelle fest.
    let weiter = |p: usize, n: u64| usize::try_from(n).ok().and_then(|n| p.checked_add(n)).filter(|e| *e <= kopf.len());
    // Anfang und Ende einer Zeichenkette (Länge, dann Inhalt).
    let kette = |p: usize| {
        let von = weiter(p, 8)?;
        Some((von, weiter(von, u64_bei(p)?)?))
    };
    // Größe eines Werts ohne Zeichenketten und Listen.
    let feste = |typ: u32| -> Option<u64> {
        Some(match typ {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4..=6 => 4,
            10..=12 => 8,
            _ => return None,
        })
    };
    for _ in 0..anzahl.min(100_000) {
        let Some((von, bis)) = kette(pos) else { break };
        let schluessel = String::from_utf8_lossy(&kopf[von..bis]).into_owned();
        let Some(typ) = u32_bei(bis) else { break };
        pos = bis + 4;
        let danach = match typ {
            8 => kette(pos).map(|(von, bis)| {
                aus.insert(schluessel, String::from_utf8_lossy(&kopf[von..bis]).into_owned());
                bis
            }),
            9 => match (u32_bei(pos), u64_bei(pos + 4)) {
                // Jeder Eintrag braucht mindestens acht Bytes; die Schleife endet mit `kopf`.
                (Some(8), Some(n)) => (0..n).try_fold(pos + 12, |p, _| kette(p).map(|(_, bis)| bis)),
                (Some(t), Some(n)) => feste(t).and_then(|g| g.checked_mul(n)).and_then(|n| weiter(pos + 12, n)),
                _ => None,
            },
            t => feste(t).and_then(|g| weiter(pos, g)),
        };
        let Some(p) = danach else { break };
        pos = p;
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "Der Kuchen war hervorragend, der Kaffee leider kalt.";

    #[test]
    fn beleg_an_freier_stelle() {
        let a = r#"{"klasse":"gemischt","wertungen":[{"richtung":"negativ","beleg":"nicht gut","gegenstand":"Essen"},{"richtung":"positiv","beleg":"gut","gegenstand":"Service"}],"unsicher":[]}"#;
        let b = auswerten("Das Essen war nicht gut, der Service aber gut.", a);
        let lagen: Vec<(usize, usize, &str)> = b.belege.iter().map(|x| (x.von, x.bis, x.wort.as_str())).collect();
        assert_eq!(lagen, vec![(14, 23, "nicht gut"), (42, 45, "gut")]);
        assert_eq!(b.klasse, Klasse::Gemischt);
    }

    #[test]
    fn belege_werden_im_text_gefunden() {
        let b = auswerten(
            A,
            r#"{"wertungen":[{"gegenstand":"Kuchen","richtung":"positiv","beleg":"hervorragend"},{"gegenstand":"„Kaffee“","richtung":"negativ","beleg":"Leider  kalt"}],"unsicher":[],"klasse":"gemischt"}"#,
        );
        assert_eq!(b.klasse, Klasse::Gemischt);
        assert_eq!(b.belege.len(), 2);
        assert_eq!((b.belege[0].von, b.belege[0].bis, b.belege[0].wort.as_str()), (15, 27, "hervorragend"));
        assert_eq!(b.belege[0].gegenstand.as_deref(), Some("Kuchen"));
        // Groß- und Kleinschreibung und doppelter Leerraum: der Beleg steht so im Text.
        assert_eq!(b.belege[1].wort, "leider kalt");
        assert_eq!(b.belege[1].gegenstand.as_deref(), Some("Kaffee"));
        assert!(b.hinweise.is_empty());
    }

    #[test]
    fn klasse_folgt_aus_den_belegen() {
        // Das Modell sagt „positiv“, belegt aber nur Negatives.
        let b = auswerten(A, r#"{"wertungen":[{"gegenstand":"Kaffee","richtung":"negativ","beleg":"kalt"}],"unsicher":[],"klasse":"positiv"}"#);
        assert_eq!(b.klasse, Klasse::Negativ);
        // Erfundener Beleg: verworfen, Wertung ohne Beleg wird „nicht beurteilbar“.
        let b = auswerten(A, r#"{"wertungen":[{"gegenstand":"Kaffee","richtung":"negativ","beleg":"ungenießbar"}],"unsicher":[],"klasse":"negativ"}"#);
        assert_eq!(b.klasse, Klasse::NichtBeurteilbar);
        assert!(b.belege.is_empty());
        assert_eq!(b.hinweise, vec!["Wertung ohne Beleg im Text".to_string(), "1 Beleg nicht im Text gefunden, verworfen".to_string()]);
        // Kein Urteil.
        let b = auswerten("Die Bibliothek öffnet um neun.", r#"{"wertungen":[],"unsicher":[],"klasse":"neutral"}"#);
        assert_eq!((b.klasse, b.belege.len()), (Klasse::Neutral, 0));
        let b = auswerten("Hm.", r#"{"wertungen":[],"unsicher":["kontext"],"klasse":"nicht_beurteilbar"}"#);
        assert_eq!(b.klasse, Klasse::NichtBeurteilbar);
        assert_eq!(b.hinweise, vec!["Kontext fehlt".to_string()]);
    }

    #[test]
    fn unsicherheiten_und_kaputte_antworten() {
        let b = auswerten(
            "Na toll, schon wieder Verspätung.",
            r#"{"wertungen":[{"gegenstand":"Verspätung","richtung":"negativ","beleg":"Na toll"}],"unsicher":["ironie","zitat","ironie"],"klasse":"negativ"}"#,
        );
        assert_eq!(b.klasse, Klasse::Negativ);
        assert_eq!(b.hinweise, vec!["Ironie möglich".to_string(), "Zitat oder Wiedergabe".to_string()]);
        let b = auswerten(A, "{\"wertungen\":[");
        assert_eq!(b.klasse, Klasse::NichtBeurteilbar);
        assert_eq!(b.hinweise, vec!["Antwort des Sprachmodells nicht lesbar".to_string()]);
    }

    #[test]
    fn kleine_abschreibfehler_werden_toleriert() {
        let t = "Alex Beispiel hat den Vortrag großartig gehalten.";
        let b = auswerten(t, r#"{"wertungen":[{"gegenstand":"Vortrag","richtung":"positiv","beleg":"grosartig gehalten"}],"unsicher":[],"klasse":"positiv"}"#);
        assert_eq!(b.klasse, Klasse::Positiv);
        assert_eq!(b.belege[0].wort, "großartig gehalten");
        assert!(b.hinweise.is_empty());
        // Zu viele Abweichungen: verworfen.
        let b = auswerten(
            "Keine Probleme mit der Installation, alles lief reibungslos.",
            r#"{"wertungen":[{"gegenstand":"Installation","richtung":"positiv","beleg":"allein reibungslos"}],"unsicher":[],"klasse":"positiv"}"#,
        );
        assert_eq!(b.klasse, Klasse::NichtBeurteilbar);
        // Kurze Belege nur genau.
        assert_eq!(finden("Das ist gut.", "gur", &[]), None);
        // Ein fehlendes Zeichen, Lage stimmt.
        assert_eq!(finden("Der Kaffee war eiskalt und bitter.", "eiskalt und biter", &[]), Some((15, 33)));
    }

    #[test]
    fn lage_in_utf16_auch_mit_emoji() {
        let t = "Top 👍 und günstig!";
        let b = auswerten(t, r#"{"wertungen":[{"gegenstand":"Preis","richtung":"positiv","beleg":"günstig"}],"unsicher":[],"klasse":"positiv"}"#);
        // „Top “ = 4, Emoji = 2, „ und “ = 5 → 11
        assert_eq!((b.belege[0].von, b.belege[0].bis), (11, 18));
        assert_eq!(b.belege[0].wort, "günstig");
        assert_eq!(finden(t, "UND GÜNSTIG", &[]), Some((7, 18)));
        assert_eq!(finden(t, "", &[]), None);
    }

    #[test]
    fn vorab_und_anfrage() {
        assert!(vorab("1234 !!").is_some());
        assert!(vorab(&"a".repeat(ABSCHNITT_MAX_ZEICHEN + 1)).is_some());
        assert!(vorab("Gut so.").is_none());
        let a = anfrage([(7, "  Gut so. "), (8, "Schlecht.")]);
        assert_eq!(a.abschnitte[0], Eingabe { id: 7, text: "Abschnitt: Gut so.".into() });
        assert_eq!(a.abschnitte.len(), 2);
        let z = serde_json::to_string(&Meldung::Antwort { id: 7, text: "{}".into(), token: 3, ms: 10, gedacht: 0, gedanken: None, abgebrochen: false }).unwrap();
        assert_eq!(z, r#"{"antwort":{"id":7,"text":"{}","token":3,"ms":10}}"#);
        // Ohne Nachdenken bleibt die Anfrage, wie sie war; ältere Antworten lassen sich lesen.
        assert!(!serde_json::to_string(&a).unwrap().contains("denken"));
        let m: Meldung = serde_json::from_str(r#"{"antwort":{"id":1,"text":"{}","token":2,"ms":3,"gedacht":40,"abgebrochen":true}}"#).unwrap();
        assert!(matches!(m, Meldung::Antwort { gedacht: 40, abgebrochen: true, gedanken: None, .. }));
    }

    #[test]
    fn beispiele_der_anleitung_passen_zur_auswertung() {
        // Jede Beispielantwort in der Anleitung ist gültig und führt zur genannten Klasse.
        let zeilen: Vec<&str> = ANLEITUNG.lines().collect();
        let mut n = 0;
        for (i, z) in zeilen.iter().enumerate() {
            if let Some(abschnitt) = z.strip_prefix("Abschnitt: ") {
                let antwort = zeilen[i + 1];
                let b = auswerten(abschnitt, antwort);
                let erwartet: serde_json::Value = serde_json::from_str(antwort).unwrap();
                assert_eq!(b.klasse.name().replace(' ', "_"), erwartet["klasse"].as_str().unwrap(), "{abschnitt}");
                assert!(b.hinweise.iter().all(|h| !h.contains("verworfen")), "{abschnitt}");
                n += 1;
            }
        }
        assert_eq!(n, 7);
    }

    #[test]
    fn katalog_ist_vollstaendig() {
        let mut kennungen = std::collections::HashSet::new();
        for m in KATALOG.iter().chain(&FRUEHERE) {
            assert!(kennungen.insert(m.kennung), "{} doppelt", m.kennung);
            assert_eq!(m.sha256.len(), 64, "{}", m.name);
            assert_eq!(m.fassung.len(), 40, "{}", m.name);
            assert!(m.adresse().starts_with("https://huggingface.co/") && m.adresse().ends_with(m.datei), "{}", m.name);
            assert!(m.datei.ends_with(".gguf"));
            assert_eq!(m.lizenz, "Apache-2.0", "nur Lizenzen, die jede Nutzung erlauben");
        }
        // Der Sorgfaltsmodus: zwei Modelle verschiedener Hersteller, das erste und das zweite.
        assert_eq!(KATALOG.map(|m| m.kennung), [crate::sorgfalt::ERSTES, crate::sorgfalt::ZWEITES]);
        assert_ne!(KATALOG[0].hersteller, KATALOG[1].hersteller);
        assert!(katalogmodell("qwen3-4b-q4km").is_none() && frueheres_modell("qwen3-4b-q4km").is_some());
        let m = frueheres_modell("qwen3-4b-q4km").unwrap();
        let i = verfahren_info(m.name, m.sha256);
        assert_eq!(i.kennung, "sprachmodell:7485fe6f11af:3");
        assert!(i.beschreibung.contains(m.sha256));
    }

    /// Baut den Anfang einer GGUF-Datei mit den gegebenen Textangaben.
    fn gguf(angaben: &[(&str, &str)]) -> Vec<u8> {
        let mut d = b"GGUF".to_vec();
        d.extend(3u32.to_le_bytes());
        d.extend(0u64.to_le_bytes());
        d.extend((angaben.len() as u64 + 1).to_le_bytes());
        // Eine Zahl vorweg, damit auch das Überspringen geprüft ist.
        d.extend(19u64.to_le_bytes());
        d.extend(b"general.quantize_ok");
        d.extend(4u32.to_le_bytes());
        d.extend(7u32.to_le_bytes());
        for (k, v) in angaben {
            d.extend((k.len() as u64).to_le_bytes());
            d.extend(k.as_bytes());
            d.extend(8u32.to_le_bytes());
            d.extend((v.len() as u64).to_le_bytes());
            d.extend(v.as_bytes());
        }
        d
    }

    #[test]
    fn gguf_mit_unsinnigen_laengen() {
        let anfang = |typ: u32| {
            let mut d = gguf(&[("general.architecture", "llama")]);
            d[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
            d.extend(1u64.to_le_bytes());
            d.push(b'x');
            d.extend(typ.to_le_bytes());
            d
        };
        let mut faelle = Vec::new();
        for l in [u64::MAX, u64::MAX - 7, u64::MAX - 8, 1 << 63, 1 << 40] {
            // Liste aus Zeichenketten: Die Länge schöbe die Stelle zurück oder hielte sie an.
            let mut d = anfang(9);
            d.extend(8u32.to_le_bytes());
            d.extend(u64::MAX.to_le_bytes());
            d.extend(l.to_le_bytes());
            faelle.push(d);
            // Liste aus Zahlen: Anzahl mal Größe läuft über.
            let mut d = anfang(9);
            d.extend(10u32.to_le_bytes());
            d.extend(l.to_le_bytes());
            faelle.push(d);
            // Zeichenkette und Schlüssel mit unsinniger Länge.
            let mut d = anfang(8);
            d.extend(l.to_le_bytes());
            faelle.push(d);
            let mut d = anfang(0);
            d.push(1);
            d.extend(l.to_le_bytes());
            faelle.push(d);
        }
        for d in faelle {
            for ende in [0, 64] {
                let mut d = d.clone();
                d.resize(d.len() + ende, 0);
                // Was davor steht, gilt; danach bricht das Lesen ab.
                assert_eq!(gguf_metadaten(&d).get("general.architecture").map(String::as_str), Some("llama"));
            }
        }
    }

    #[test]
    fn gguf_wird_geprueft() {
        let gut = gguf(&[("general.architecture", "qwen3"), ("general.name", "Mein Modell"), ("tokenizer.chat_template", "{{ x }}")]);
        assert_eq!(gguf_pruefen(&gut).unwrap(), ("qwen3".into(), Some("Mein Modell".into())));
        assert!(gguf_pruefen(b"PK\x03\x04 kein Modell, sondern ein Archiv").unwrap_err().contains("keine GGUF-Datei"));
        let bild = gguf(&[("general.architecture", "clip"), ("tokenizer.chat_template", "x")]);
        assert!(gguf_pruefen(&bild).unwrap_err().contains("mmproj"));
        let basis = gguf(&[("general.architecture", "llama")]);
        assert!(gguf_pruefen(&basis).unwrap_err().contains("Chatvorlage"));
        let mut alt = gut.clone();
        alt[4] = 1;
        assert!(gguf_pruefen(&alt).unwrap_err().contains("Fassung 1"));
        // Abgeschnitten: keine Architektur lesbar.
        assert!(gguf_pruefen(&gut[..40]).is_err());
    }
}
