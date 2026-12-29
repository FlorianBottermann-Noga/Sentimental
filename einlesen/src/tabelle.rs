//! Tabellen (CSV, TSV, XLSX, XLS, ODS): eine Spalte mit Text, dazu auf Wunsch eine Spalte mit
//! Datum (für den Verlauf über die Zeit) und eine mit Gruppe (für den Vergleich).
//!
//! Die erste Zeile gilt als Kopfzeile. Jede weitere Zeile mit Text wird ein Beitrag. Zuerst
//! zeigt [`vorschau`] die Spalten mit Beispielen und einem Vorschlag, dann liest [`lesen`] die
//! Zeilen mit der gewählten [`Zuordnung`].

use crate::datum::{ohne_uhrzeit, Datum};
use crate::{fehler, text, Fehler, Format};
use calamine::{Data, Reader};
use chrono::Datelike;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Höchstens so viele Zeilen je Tabelle.
pub const TABELLE_MAX_ZEILEN: usize = 50_000;
/// So viele Zeilen zeigt die Vorschau.
const VORSCHAU_ZEILEN: usize = 5;
/// Längster Wert einer Zelle in der Vorschau.
const VORSCHAU_ZEICHEN: usize = 160;
/// Höchstens so viele verschiedene Werte hat eine vorgeschlagene Gruppenspalte.
const GRUPPEN_MAX: usize = 12;
/// So viele nicht lesbare Datumsangaben nennt der Hinweis als Beispiel.
const BEISPIELE_DATUM: usize = 3;
/// Ein bloßes Jahr gilt nur in diesem Bereich als Datum: Vierstellige Zahlen sind sonst oft
/// Nummern oder Beträge.
const JAHRE: std::ops::RangeInclusive<i32> = 1000..=2100;
/// Eine Spalte nur aus Jahren gilt von selbst nur dann als Datum, wenn ihr Name danach klingt
/// (wählen lässt sie sich immer).
const JAHRESNAMEN: &[&str] = &["jahr", "year", "datum", "date", "zeit", "erschien"];

/// Was in einer Spalte überwiegend steht (Datum ab 70 %, Zahl ab 80 % der Werte).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Spaltenart {
    Text,
    Datum,
    Zahl,
    Leer,
}

/// Eine Spalte der Tabelle, wie die Vorschau sie zeigt.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spalte {
    pub name: String,
    pub art: Spaltenart,
    /// Zeilen mit einem Wert in dieser Spalte.
    pub gefuellt: usize,
    /// Verschiedene Werte (höchstens bis 1000 gezählt).
    pub verschiedene: usize,
    /// Mittlere Länge der Werte in Zeichen.
    pub mittlere_laenge: f64,
}

/// Welche Spalte was enthält (Nummern ab 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Zuordnung {
    pub text: usize,
    pub datum: Option<usize>,
    pub gruppe: Option<usize>,
}

/// Vorschau einer Tabelle für die Wahl der Spalten.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vorschau {
    pub format: String,
    /// Namen der Tabellenblätter (leer bei CSV).
    pub blaetter: Vec<String>,
    /// Das gezeigte Blatt.
    pub blatt: Option<String>,
    pub spalten: Vec<Spalte>,
    /// Zeilen unter der Kopfzeile, die nicht ganz leer sind.
    pub zeilen: usize,
    /// Die ersten Zeilen zur Ansicht (gekürzt).
    pub beispiele: Vec<Vec<String>>,
    pub vorschlag: Option<Zuordnung>,
}

/// Eine eingelesene Zeile.
#[derive(Clone, Debug, PartialEq)]
pub struct Tabellenzeile {
    /// Zeilennummer wie im Tabellenprogramm (Kopfzeile ist 1).
    pub nr: usize,
    pub text: String,
    /// So genau wie angegeben: `JJJJ-MM-TT`, `JJJJ-MM` oder `JJJJ`.
    pub datum: Option<String>,
    pub gruppe: Option<String>,
}

/// Ergebnis von [`lesen`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tabelle {
    pub blatt: Option<String>,
    pub textspalte: String,
    pub datumsspalte: Option<String>,
    pub gruppenspalte: Option<String>,
    pub zeilen: Vec<Tabellenzeile>,
    pub hinweise: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
enum Zelle {
    Leer,
    Text(String),
    Zahl(f64),
    Datum(Datum),
}

impl Zelle {
    fn anzeige(&self) -> String {
        match self {
            Zelle::Leer => String::new(),
            Zelle::Text(t) => t.trim().to_string(),
            Zelle::Zahl(z) if z.fract() == 0.0 && z.abs() < 1e15 => format!("{}", *z as i64),
            Zelle::Zahl(z) => format!("{z}").replace('.', ","),
            Zelle::Datum(d) => d.kurz(),
        }
    }

    fn ist_leer(&self) -> bool {
        match self {
            Zelle::Leer => true,
            Zelle::Text(t) => t.trim().is_empty(),
            _ => false,
        }
    }
}

/// Die Zellen eines Blatts mit der Nummer der ersten Zeile.
struct Raster {
    blaetter: Vec<String>,
    blatt: Option<String>,
    erste_zeile: usize,
    zeilen: Vec<Vec<Zelle>>,
}

fn raster(daten: &[u8], format: Format, blatt: Option<&str>) -> Result<Raster, Fehler> {
    match format {
        Format::Csv => csv_raster(daten),
        Format::Xlsx | Format::Xls | Format::Ods => blatt_raster(daten, blatt),
        _ => Err(fehler("Das ist keine Tabelle.")),
    }
}

fn csv_raster(daten: &[u8]) -> Result<Raster, Fehler> {
    let (s, _) = text::dekodieren(daten, None);
    let erste = s.lines().find(|z| !z.trim().is_empty()).unwrap_or("");
    // Der häufigste Trenner der ersten Zeile; hat sie keinen, ist es eine einzige Spalte.
    let trenner = b";,\t|".iter().copied().map(|t| (erste.bytes().filter(|b| *b == t).count(), t)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map_or(0x1f, |(_, t)| t);
    let mut leser = csv::ReaderBuilder::new().delimiter(trenner).has_headers(false).flexible(true).from_reader(s.as_bytes());
    let mut zeilen = Vec::new();
    for satz in leser.records() {
        let satz = satz.map_err(|e| fehler(format!("Die CSV-Datei ist fehlerhaft ({e}).")))?;
        zeilen.push(satz.iter().map(|f| if f.trim().is_empty() { Zelle::Leer } else { Zelle::Text(f.to_string()) }).collect());
        if zeilen.len() > TABELLE_MAX_ZEILEN + 1 {
            return Err(zu_viele());
        }
    }
    Ok(Raster { blaetter: Vec::new(), blatt: None, erste_zeile: 1, zeilen })
}

fn blatt_raster(daten: &[u8], blatt: Option<&str>) -> Result<Raster, Fehler> {
    let mut mappe = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(daten)).map_err(|e| fehler(format!("Die Tabelle lässt sich nicht öffnen ({e}).")))?;
    let blaetter = mappe.sheet_names();
    let name = match blatt {
        Some(b) if blaetter.iter().any(|x| x == b) => b.to_string(),
        Some(b) => return Err(fehler(format!("Das Blatt „{b}“ gibt es in dieser Tabelle nicht."))),
        None => blaetter.first().cloned().ok_or_else(|| fehler("Die Tabelle hat keine Blätter."))?,
    };
    let bereich = mappe.worksheet_range(&name).map_err(|e| fehler(format!("Das Blatt „{name}“ lässt sich nicht lesen ({e}).")))?;
    if bereich.height() > TABELLE_MAX_ZEILEN + 1 {
        return Err(zu_viele());
    }
    let erste_zeile = bereich.start().map_or(1, |(z, _)| z as usize + 1);
    let zeilen = bereich
        .rows()
        .map(|z| {
            z.iter()
                .map(|d| match d {
                    Data::Empty | Data::Error(_) => Zelle::Leer,
                    Data::String(s) => Zelle::Text(s.clone()),
                    Data::Int(i) => Zelle::Zahl(*i as f64),
                    Data::Float(f) => Zelle::Zahl(*f),
                    Data::Bool(b) => Zelle::Text(if *b { "wahr" } else { "falsch" }.into()),
                    Data::DateTime(dt) => dt.as_datetime().and_then(|t| Datum::tag(t.year(), t.month(), t.day())).map_or(Zelle::Leer, Zelle::Datum),
                    Data::DateTimeIso(s) => datum_lesen(s, true).map_or_else(|| Zelle::Text(s.clone()), Zelle::Datum),
                    Data::DurationIso(s) => Zelle::Text(s.clone()),
                })
                .collect()
        })
        .collect();
    Ok(Raster { blaetter, blatt: Some(name), erste_zeile, zeilen })
}

fn zu_viele() -> Fehler {
    fehler(format!("Die Tabelle hat mehr als {} Zeilen. Bitte in kleinere Tabellen teilen.", crate::zahl(TABELLE_MAX_ZEILEN)))
}

/// Spaltennamen aus der Kopfzeile; leere Köpfe heißen nach ihrem Buchstaben.
fn spaltennamen(r: &Raster) -> Vec<String> {
    let breite = r.zeilen.iter().map(Vec::len).max().unwrap_or(0);
    let kopf = r.zeilen.first();
    (0..breite)
        .map(|i| {
            let n = kopf.and_then(|k| k.get(i)).map(Zelle::anzeige).unwrap_or_default();
            if n.is_empty() {
                format!("Spalte {}", buchstabe(i))
            } else {
                n.chars().take(80).collect()
            }
        })
        .collect()
}

/// A, B, … Z, AA, AB …
fn buchstabe(mut i: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push((b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    s.iter().rev().collect()
}

/// Datenzeilen (ohne Kopfzeile) mit ihrer Nummer, ganz leere Zeilen ausgelassen.
fn datenzeilen(r: &Raster) -> impl Iterator<Item = (usize, &Vec<Zelle>)> {
    r.zeilen.iter().enumerate().skip(1).filter(|(_, z)| z.iter().any(|c| !c.ist_leer())).map(move |(i, z)| (r.erste_zeile + i, z))
}

fn zelle(z: &[Zelle], i: usize) -> &Zelle {
    z.get(i).unwrap_or(&Zelle::Leer)
}

/// Liest Tag zuerst, wenn Angaben mit Schrägstrich vorkommen und eine Angabe es verlangt
/// (erster Teil über 12) oder keine dagegen spricht. Der zweite Wert sagt, ob die Reihenfolge
/// offen blieb.
fn tag_zuerst(werte: &[&Zelle]) -> (bool, bool) {
    let (mut tag, mut monat, mut angaben) = (false, false, false);
    for w in werte {
        if let Zelle::Text(t) = w {
            let kopf = t.split_whitespace().next().unwrap_or("");
            let teile: Vec<&str> = kopf.split('/').collect();
            if teile.len() == 3 && teile[0].len() <= 2 {
                let a: u32 = teile[0].parse().unwrap_or(0);
                let b: u32 = teile[1].parse().unwrap_or(0);
                angaben |= a > 0 && b > 0;
                tag |= a > 12;
                monat |= b > 12;
            }
        }
    }
    (tag || !monat, angaben && !tag && !monat)
}

fn als_datum(z: &Zelle, tag_vorn: bool) -> Option<Datum> {
    match z {
        Zelle::Datum(d) => Some(*d),
        Zelle::Text(t) => datum_lesen(t, tag_vorn),
        Zelle::Zahl(z) if z.fract() == 0.0 && (f64::from(*JAHRE.start())..=f64::from(*JAHRE.end())).contains(z) => Datum::jahr(*z as i32),
        _ => None,
    }
}

/// Liest ein Datum: was [`Datum::lesen`] kennt („14. Mai 2026“, „Mai 2026“, `05/2026`, `2026-05`,
/// `1863`, `2026/11/28`), auch mit Uhrzeit, dazu zweistellige Jahre (`28.11.26`) und Monat vor
/// Tag (`11/28/2026`, wenn nicht `tag_vorn`). Was mehreres heißen kann, bleibt ungelesen:
/// `26-11-28` und `5.2026` (auch eine Zahl mit Punkt).
pub(crate) fn datum_lesen(s: &str, tag_vorn: bool) -> Option<Datum> {
    let s = ohne_uhrzeit(s).trim_end_matches(['.', ',']);
    // Text hinter dem Datum („28.11.2026 vormittags“) stört nicht.
    dreiteilig(s, tag_vorn).or_else(|| dreiteilig(s.split_whitespace().next()?.trim_end_matches(['.', ',']), tag_vorn)).or_else(|| {
        let nur_punkte = s.contains('.') && s.chars().all(|c| c.is_ascii_digit() || c == '.');
        let nur_ziffern = s.chars().all(|c| c.is_ascii_digit());
        let d = Datum::lesen(s).filter(|_| !nur_punkte)?;
        let gueltig = if nur_ziffern { JAHRE.contains(&d.jahreszahl()) } else { d.jahreszahl() <= *JAHRE.end() };
        gueltig.then_some(d)
    })
}

/// Tag, Monat und Jahr als Zahlen mit demselben Trennzeichen.
fn dreiteilig(s: &str, tag_vorn: bool) -> Option<Datum> {
    let trenner = ['-', '.', '/'].into_iter().find(|t| s.contains(*t))?;
    let teile: Vec<&str> = s.split(trenner).collect();
    if teile.len() != 3 || teile.iter().any(|t| t.is_empty() || !t.bytes().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let n: Vec<u32> = teile.iter().map(|t| t.parse().ok()).collect::<Option<_>>()?;
    let (jahr, m, t) = if teile[0].len() == 4 {
        (n[0], n[1], n[2])
    } else {
        // `26-11-28` beginnt mal mit dem Jahr, mal mit dem Tag: nicht raten.
        let jahr = match teile[2].len() {
            4 => n[2],
            2 if trenner != '-' => n[2] + if n[2] < 70 { 2000 } else { 1900 },
            _ => return None,
        };
        if trenner == '/' && !tag_vorn {
            (jahr, n[0], n[1])
        } else {
            (jahr, n[1], n[0])
        }
    };
    let jahr = i32::try_from(jahr).ok().filter(|j| j <= JAHRE.end())?;
    Datum::tag(jahr, m, t)
}

/// Eine bloße Jahreszahl, die auch etwas anderes sein kann?
fn nur_jahr(z: &Zelle) -> bool {
    match z {
        Zelle::Zahl(_) => true,
        Zelle::Text(t) => t.trim().bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

fn zahl_lesen(t: &str) -> bool {
    let t = t.trim().replace(['\u{a0}', ' '], "");
    !t.is_empty() && t.replace(['.', ','], "").trim_start_matches(['-', '+']).chars().all(|c| c.is_ascii_digit()) && t.chars().any(|c| c.is_ascii_digit())
}

fn spalte_auswerten(r: &Raster, i: usize, name: String) -> Spalte {
    let werte: Vec<&Zelle> = datenzeilen(r).map(|(_, z)| zelle(z, i)).filter(|c| !c.ist_leer()).collect();
    let (tag_vorn, _) = tag_zuerst(&werte);
    let n = werte.len();
    let lesbar: Vec<&&Zelle> = werte.iter().filter(|w| als_datum(w, tag_vorn).is_some()).collect();
    let daten = lesbar.len();
    let klein = name.to_lowercase();
    let jahre_gemeint = lesbar.iter().filter(|w| nur_jahr(w)).count() * 2 <= daten || JAHRESNAMEN.iter().any(|w| klein.contains(w));
    let zahlen = werte.iter().filter(|w| matches!(w, Zelle::Zahl(_)) || matches!(w, Zelle::Text(t) if zahl_lesen(t))).count();
    let mut verschieden = HashSet::new();
    let mut laenge = 0usize;
    for w in &werte {
        let a = w.anzeige();
        laenge += a.chars().count();
        if verschieden.len() < 1000 {
            verschieden.insert(a);
        }
    }
    let art = if n == 0 {
        Spaltenart::Leer
    } else if daten * 10 >= n * 7 && jahre_gemeint {
        Spaltenart::Datum
    } else if zahlen * 10 >= n * 8 {
        Spaltenart::Zahl
    } else {
        Spaltenart::Text
    };
    Spalte { name, art, gefuellt: n, verschiedene: verschieden.len(), mittlere_laenge: if n == 0 { 0.0 } else { laenge as f64 / n as f64 } }
}

/// Vorschlag: Text ist die Textspalte mit den längsten Werten, Datum die erste Datumsspalte,
/// Gruppe eine kurze Textspalte mit 2 bis 12 verschiedenen Werten.
fn vorschlagen(spalten: &[Spalte]) -> Option<Zuordnung> {
    let text = spalten.iter().enumerate().filter(|(_, s)| s.art == Spaltenart::Text).max_by(|a, b| a.1.mittlere_laenge.total_cmp(&b.1.mittlere_laenge))?.0;
    let datum = spalten.iter().position(|s| s.art == Spaltenart::Datum);
    let gruppe = spalten
        .iter()
        .enumerate()
        .find(|(i, s)| *i != text && s.art == Spaltenart::Text && (2..=GRUPPEN_MAX).contains(&s.verschiedene) && s.mittlere_laenge <= 40.0 && s.verschiedene * 2 <= s.gefuellt)
        .map(|(i, _)| i);
    Some(Zuordnung { text, datum, gruppe })
}

/// Zeigt Blätter, Spalten, die ersten Zeilen und einen Vorschlag für die Zuordnung.
pub fn vorschau(daten: &[u8], format: Format, blatt: Option<&str>) -> Result<Vorschau, Fehler> {
    let r = raster(daten, format, blatt)?;
    let namen = spaltennamen(&r);
    if namen.is_empty() || r.zeilen.len() < 2 {
        return Err(fehler("Die Tabelle hat keine Zeilen unter der Kopfzeile."));
    }
    let spalten: Vec<Spalte> = namen.into_iter().enumerate().map(|(i, n)| spalte_auswerten(&r, i, n)).collect();
    let beispiele = datenzeilen(&r)
        .take(VORSCHAU_ZEILEN)
        .map(|(_, z)| {
            (0..spalten.len())
                .map(|i| {
                    let a = zelle(z, i).anzeige();
                    if a.chars().count() > VORSCHAU_ZEICHEN {
                        format!("{} …", a.chars().take(VORSCHAU_ZEICHEN - 2).collect::<String>())
                    } else {
                        a
                    }
                })
                .collect()
        })
        .collect();
    Ok(Vorschau {
        format: format.kennung().to_string(),
        blaetter: r.blaetter.clone(),
        blatt: r.blatt.clone(),
        zeilen: datenzeilen(&r).count(),
        vorschlag: vorschlagen(&spalten),
        spalten,
        beispiele,
    })
}

/// Liest die Zeilen mit der gewählten Zuordnung. Zeilen ohne Text werden übersprungen.
pub fn lesen(daten: &[u8], format: Format, blatt: Option<&str>, zuordnung: &Zuordnung) -> Result<Tabelle, Fehler> {
    let r = raster(daten, format, blatt)?;
    let namen = spaltennamen(&r);
    let name = |i: usize| namen.get(i).cloned().ok_or_else(|| fehler("Diese Spalte gibt es nicht."));
    let textspalte = name(zuordnung.text)?;
    let datumsspalte = zuordnung.datum.map(name).transpose()?;
    let gruppenspalte = zuordnung.gruppe.map(name).transpose()?;
    let datumswerte: Vec<&Zelle> = zuordnung.datum.map(|d| datenzeilen(&r).map(|(_, z)| zelle(z, d)).filter(|c| !c.ist_leer()).collect()).unwrap_or_default();
    let (tag_vorn, mehrdeutig) = tag_zuerst(&datumswerte);
    let mut zeilen = Vec::new();
    let (mut ohne_text, mut ohne_datum) = (0, 0);
    let mut beispiele = Vec::new();
    for (nr, z) in datenzeilen(&r) {
        let t = zelle(z, zuordnung.text).anzeige();
        if t.is_empty() {
            ohne_text += 1;
            continue;
        }
        let datumszelle = zuordnung.datum.map(|d| zelle(z, d));
        let datum = datumszelle.and_then(|c| als_datum(c, tag_vorn));
        if let (Some(c), None) = (datumszelle, datum) {
            ohne_datum += 1;
            if !c.ist_leer() && beispiele.len() < BEISPIELE_DATUM {
                beispiele.push(format!("Zeile {nr}: „{}“", kurzer_wert(&c.anzeige())));
            }
        }
        let gruppe = zuordnung.gruppe.map(|g| zelle(z, g).anzeige()).filter(|g| !g.is_empty()).map(|g| g.chars().take(80).collect());
        zeilen.push(Tabellenzeile { nr, text: t.replace("\r\n", "\n"), datum: datum.map(|d| d.iso()), gruppe });
    }
    if zeilen.is_empty() {
        return Err(fehler(format!("In der Spalte „{textspalte}“ steht in keiner Zeile Text.")));
    }
    let mut hinweise = Vec::new();
    if ohne_text > 0 {
        hinweise.push(format!("{} ohne Text in „{textspalte}“ übersprungen.", zeilen_text(ohne_text)));
    }
    if ohne_datum > 0 {
        let etwa = if beispiele.is_empty() { String::new() } else { format!(" (etwa {})", beispiele.join(", ")) };
        hinweise.push(format!("{} ohne lesbares Datum in „{}“{etwa}; sie fehlen im Verlauf über die Zeit.", zeilen_text(ohne_datum), datumsspalte.as_deref().unwrap_or("")));
    }
    if mehrdeutig && zuordnung.datum.is_some() {
        hinweise.push("Datumsangaben mit Schrägstrich sind mehrdeutig; gelesen als Tag/Monat/Jahr.".into());
    }
    Ok(Tabelle { blatt: r.blatt, textspalte, datumsspalte, gruppenspalte, zeilen, hinweise })
}

/// Ein Zellwert für einen Hinweis: eine Zeile, höchstens 30 Zeichen.
fn kurzer_wert(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 30 {
        format!("{} …", s.chars().take(28).collect::<String>().trim_end())
    } else {
        s
    }
}

fn zeilen_text(n: usize) -> String {
    if n == 1 {
        "1 Zeile".into()
    } else {
        format!("{} Zeilen", crate::zahl(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UMFRAGE: &str = "Nr;Datum;Filiale;Antwort\n\
        1;28.11.2026;Nord;Der Service war freundlich und schnell.\n\
        2;29.11.2026;Süd;\"Leider zu lange gewartet; das Essen war kalt.\"\n\
        3;;Nord;Alles in Ordnung.\n\
        4;30.11.2026;Süd;\n\
        ;;;\n\
        5;kein Datum;Nord;\"Mehrere\nZeilen in einer Zelle\"\n";

    #[test]
    fn csv_vorschau_mit_vorschlag() {
        let v = vorschau(UMFRAGE.as_bytes(), Format::Csv, None).unwrap();
        assert_eq!(v.spalten.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["Nr", "Datum", "Filiale", "Antwort"]);
        assert_eq!(v.spalten.iter().map(|s| s.art).collect::<Vec<_>>(), vec![Spaltenart::Zahl, Spaltenart::Datum, Spaltenart::Text, Spaltenart::Text]);
        assert_eq!(v.zeilen, 5);
        assert_eq!(v.vorschlag, Some(Zuordnung { text: 3, datum: Some(1), gruppe: Some(2) }));
        assert_eq!(v.beispiele[0], vec!["1", "28.11.2026", "Nord", "Der Service war freundlich und schnell."]);
        assert!(v.blaetter.is_empty());
    }

    #[test]
    fn csv_lesen() {
        let t = lesen(UMFRAGE.as_bytes(), Format::Csv, None, &Zuordnung { text: 3, datum: Some(1), gruppe: Some(2) }).unwrap();
        assert_eq!(t.zeilen.len(), 4);
        assert_eq!(t.zeilen[0], Tabellenzeile { nr: 2, text: "Der Service war freundlich und schnell.".into(), datum: Some("2026-11-28".into()), gruppe: Some("Nord".into()) });
        assert_eq!(t.zeilen[1].text, "Leider zu lange gewartet; das Essen war kalt.");
        assert_eq!(t.zeilen[2].datum, None);
        assert_eq!(t.zeilen[3].text, "Mehrere\nZeilen in einer Zelle");
        assert_eq!(t.zeilen[3].nr, 7);
        assert_eq!(
            t.hinweise,
            vec![
                "1 Zeile ohne Text in „Antwort“ übersprungen.".to_string(),
                "2 Zeilen ohne lesbares Datum in „Datum“ (etwa Zeile 7: „kein Datum“); sie fehlen im Verlauf über die Zeit.".to_string()
            ]
        );
        assert_eq!((t.textspalte.as_str(), t.datumsspalte.as_deref(), t.gruppenspalte.as_deref()), ("Antwort", Some("Datum"), Some("Filiale")));
        assert!(lesen(UMFRAGE.as_bytes(), Format::Csv, None, &Zuordnung { text: 9, datum: None, gruppe: None }).is_err());
        assert!(lesen(UMFRAGE.as_bytes(), Format::Csv, None, &Zuordnung { text: 1, datum: None, gruppe: None }).is_ok());
    }

    #[test]
    fn trenner_und_zeichensatz() {
        let komma = b"text,quelle\n\"Gut, sehr gut\",A\nSchlecht,B\n";
        let v = vorschau(komma, Format::Csv, None).unwrap();
        assert_eq!(v.spalten.len(), 2);
        assert_eq!(v.beispiele[0][0], "Gut, sehr gut");
        let tab = "Kommentar\tLand\nSchön\tAT\n".as_bytes();
        assert_eq!(vorschau(tab, Format::Csv, None).unwrap().beispiele[0], vec!["Schön", "AT"]);
        let eine = "Antwort\nGut, aber teuer | sagt der Test\n".as_bytes();
        assert_eq!(vorschau(eine, Format::Csv, None).unwrap().beispiele[0], vec!["Gut, aber teuer | sagt der Test"]);
        let latin = b"Text\nGr\xfc\xdfe\n";
        assert_eq!(vorschau(latin, Format::Csv, None).unwrap().beispiele[0][0], "Grüße");
    }

    #[test]
    fn datumsformate() {
        let iso = |s: &str, tag_vorn: bool| datum_lesen(s, tag_vorn).map(|d| d.iso());
        for (ein, tag_vorn, aus) in [
            ("2026-11-28", true, "2026-11-28"),
            ("2026-11-28T09:30:00+01:00", true, "2026-11-28"),
            ("2026/11/28 10:00", true, "2026-11-28"),
            ("28.11.2026", true, "2026-11-28"),
            ("28.11.2026 vormittags", true, "2026-11-28"),
            ("28.11.2026, 10:15 Uhr", true, "2026-11-28"),
            ("1.2.26", true, "2026-02-01"),
            ("1.2.75", true, "1975-02-01"),
            ("28/11/2026", true, "2026-11-28"),
            ("11/28/2026", false, "2026-11-28"),
            ("28-11-2026", true, "2026-11-28"),
            ("19.11.1863", true, "1863-11-19"),
            // Grobe Angaben bleiben grob.
            ("14. Mai 2026", true, "2026-05-14"),
            ("14. Mai 2026 10:30", true, "2026-05-14"),
            ("Mai 2026", true, "2026-05"),
            ("05/2026", true, "2026-05"),
            ("05/2026", false, "2026-05"),
            ("2026-05", true, "2026-05"),
            ("2026", true, "2026"),
            ("1863", true, "1863"),
        ] {
            assert_eq!(iso(ein, tag_vorn).as_deref(), Some(aus), "{ein}");
        }
        for ein in ["31.02.2026", "Nr. 12", "12.5", "1.000.000", "26-11-28", "28-11-26", "3.1415", "5.2026", "12", "800", "4711", "0999", "1.1.4000", "12.500", "", "."] {
            assert_eq!(datum_lesen(ein, true), None, "{ein}");
        }
        assert_eq!(als_datum(&Zelle::Zahl(1863.0), true).map(|d| d.iso()).as_deref(), Some("1863"));
        for z in [999.0, 2101.0, 1863.5, -1863.0, f64::NAN] {
            assert_eq!(als_datum(&Zelle::Zahl(z), true), None, "{z}");
        }
    }

    #[test]
    fn grobe_daten_in_der_spalte() {
        let csv = "Erschienen;Text\nMai 2026;a\n14. Juni 2026;b\n1863;c\n26-11-28;d\nbald;e\nsehr lange Angabe ohne jedes Datum darin;f\nx;g\n07/2026;h\n2026-08;i\n2025;j\n2024;k\n2023;l\n2022;m\n2021;n\n";
        let v = vorschau(csv.as_bytes(), Format::Csv, None).unwrap();
        assert_eq!(v.spalten[0].art, Spaltenart::Datum);
        let t = lesen(csv.as_bytes(), Format::Csv, None, &v.vorschlag.unwrap()).unwrap();
        let daten: Vec<Option<&str>> = t.zeilen.iter().map(|z| z.datum.as_deref()).collect();
        assert_eq!(&daten[..9], [Some("2026-05"), Some("2026-06-14"), Some("1863"), None, None, None, None, Some("2026-07"), Some("2026-08")]);
        assert_eq!(
            t.hinweise,
            vec!["4 Zeilen ohne lesbares Datum in „Erschienen“ (etwa Zeile 5: „26-11-28“, Zeile 6: „bald“, Zeile 7: „sehr lange Angabe ohne jedes …“); sie fehlen im Verlauf über die Zeit."]
        );
    }

    #[test]
    fn jahre_nur_mit_passendem_namen() {
        let art = |kopf: &str| vorschau(format!("{kopf};Text\n1863;a\n1909;b\n2024;c\n").as_bytes(), Format::Csv, None).unwrap().spalten[0].art;
        assert_eq!(art("Jahr"), Spaltenart::Datum);
        assert_eq!(art("Erscheinungsjahr"), Spaltenart::Datum);
        // Nummern und Beträge sehen genauso aus.
        assert_eq!(art("Bestellnummer"), Spaltenart::Zahl);
        // Gewählt wird die Spalte trotzdem gelesen.
        let t = lesen("Nr;Text\n1863;a\n".as_bytes(), Format::Csv, None, &Zuordnung { text: 1, datum: Some(0), gruppe: None }).unwrap();
        assert_eq!(t.zeilen[0].datum.as_deref(), Some("1863"));
    }

    #[test]
    fn schraegstrich_nach_spalte() {
        let us = "Datum,Text\n11/28/2026,a\n12/01/2026,b\n";
        let t = lesen(us.as_bytes(), Format::Csv, None, &Zuordnung { text: 1, datum: Some(0), gruppe: None }).unwrap();
        assert_eq!(t.zeilen[0].datum.as_deref(), Some("2026-11-28"));
        assert_eq!(t.zeilen[1].datum.as_deref(), Some("2026-12-01"));
        let mehrdeutig = "Datum,Text\n01/02/2026,a\n";
        let t = lesen(mehrdeutig.as_bytes(), Format::Csv, None, &Zuordnung { text: 1, datum: Some(0), gruppe: None }).unwrap();
        assert_eq!(t.zeilen[0].datum.as_deref(), Some("2026-02-01"));
        assert!(t.hinweise.iter().any(|h| h.contains("mehrdeutig")));
        // Monat und Jahr oder das Jahr vorn sind eindeutig.
        let eindeutig = "Datum,Text\n02/2026,a\n2026/02/03,b\n";
        let t = lesen(eindeutig.as_bytes(), Format::Csv, None, &Zuordnung { text: 1, datum: Some(0), gruppe: None }).unwrap();
        assert!(t.hinweise.is_empty(), "{:?}", t.hinweise);
    }

    fn zip(dateien: &[(&str, &str)]) -> Vec<u8> {
        use std::io::Write;
        let mut puffer = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut puffer);
        for (name, inhalt) in dateien {
            let o: zip::write::SimpleFileOptions =
                if *name == "mimetype" { zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored) } else { Default::default() };
            z.start_file(*name, o).unwrap();
            z.write_all(inhalt.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        puffer.into_inner()
    }

    /// Kleine XLSX mit zwei Blättern; Spalte A ist ein Datum (Excel-Seriennummer, Format 14).
    pub(crate) fn xlsx() -> Vec<u8> {
        let zelle = |r: &str, t: &str| format!(r#"<c r="{r}" t="inlineStr"><is><t>{t}</t></is></c>"#);
        let blatt1 = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1">{}{}{}</row><row r="2"><c r="A2" s="1"><v>46354</v></c>{}{}</row><row r="3"><c r="A3" s="1"><v>46355</v></c>{}{}</row><row r="4"><c r="A4" s="1"><v>46356</v></c>{}{}</row></sheetData></worksheet>"#,
            zelle("A1", "Datum"),
            zelle("B1", "Kanal"),
            zelle("C1", "Kommentar"),
            zelle("B2", "Mail"),
            zelle("C2", "Die Lieferung kam pünktlich und gut verpackt."),
            zelle("B3", "Mail"),
            zelle("C3", "Der Preis ist zu hoch für diese Qualität."),
            zelle("B4", "Telefon"),
            zelle("C4", "Freundliche Beratung am Telefon, danke."),
        );
        let blatt2 = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="3">{}</row><row r="4">{}</row></sheetData></worksheet>"#,
            zelle("B3", "Notiz"),
            zelle("B4", "Nur ein Test.")
        );
        zip(&[
            (
                "[Content_Types].xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Umfrage" sheetId="1" r:id="rId1"/><sheet name="Notizen" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
            ),
            (
                "xl/styles.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14" applyNumberFormat="1"/></cellXfs></styleSheet>"#,
            ),
            ("xl/worksheets/sheet1.xml", &blatt1),
            ("xl/worksheets/sheet2.xml", &blatt2),
        ])
    }

    pub(crate) fn ods() -> Vec<u8> {
        let inhalt = r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3"><office:body><office:spreadsheet><table:table table:name="Antworten"><table:table-row><table:table-cell office:value-type="string"><text:p>Text</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Datum</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>Sehr gutes Buch.</text:p></table:table-cell><table:table-cell office:value-type="date" office:date-value="2026-11-28"><text:p>28.11.2026</text:p></table:table-cell></table:table-row><table:table-row><table:table-cell office:value-type="string"><text:p>Langweilig.</text:p></table:table-cell><table:table-cell office:value-type="date" office:date-value="2026-12-02T10:00:00"><text:p>02.12.2026</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#;
        zip(&[
            ("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
            (
                "META-INF/manifest.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.spreadsheet"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>"#,
            ),
            ("content.xml", inhalt),
        ])
    }

    #[test]
    fn xlsx_mit_blaettern_und_datum() {
        let d = xlsx();
        assert_eq!(crate::format_bestimmen(&d, Some(Format::Text)), Some(Format::Xlsx));
        let v = vorschau(&d, Format::Xlsx, None).unwrap();
        assert_eq!(v.blaetter, vec!["Umfrage", "Notizen"]);
        assert_eq!(v.blatt.as_deref(), Some("Umfrage"));
        assert_eq!(v.spalten.iter().map(|s| s.art).collect::<Vec<_>>(), vec![Spaltenart::Datum, Spaltenart::Text, Spaltenart::Text]);
        // Zu wenige Zeilen, um „Kanal“ sicher als Gruppe vorzuschlagen.
        assert_eq!(v.vorschlag, Some(Zuordnung { text: 2, datum: Some(0), gruppe: None }));
        assert_eq!(v.beispiele[0][0], "28.11.2026");
        let t = lesen(&d, Format::Xlsx, Some("Umfrage"), &Zuordnung { text: 2, datum: Some(0), gruppe: Some(1) }).unwrap();
        assert_eq!(
            t.zeilen.iter().map(|z| (z.nr, z.datum.as_deref().unwrap(), z.gruppe.as_deref().unwrap())).collect::<Vec<_>>(),
            vec![(2, "2026-11-28", "Mail"), (3, "2026-11-29", "Mail"), (4, "2026-11-30", "Telefon")]
        );
        let n = vorschau(&d, Format::Xlsx, Some("Notizen")).unwrap();
        assert_eq!(n.spalten[0].name, "Notiz");
        let t = lesen(&d, Format::Xlsx, Some("Notizen"), &Zuordnung { text: 0, datum: None, gruppe: None }).unwrap();
        assert_eq!((t.zeilen[0].nr, t.zeilen[0].text.as_str()), (4, "Nur ein Test."));
        assert!(vorschau(&d, Format::Xlsx, Some("Fehlt")).is_err());
    }

    #[test]
    fn ods_mit_datum() {
        let d = ods();
        assert_eq!(crate::format_bestimmen(&d, None), Some(Format::Ods));
        let v = vorschau(&d, Format::Ods, None).unwrap();
        assert_eq!(v.blaetter, vec!["Antworten"]);
        assert_eq!(v.vorschlag, Some(Zuordnung { text: 0, datum: Some(1), gruppe: None }));
        let t = lesen(&d, Format::Ods, None, &v.vorschlag.unwrap()).unwrap();
        assert_eq!(t.zeilen.iter().map(|z| z.datum.clone().unwrap()).collect::<Vec<_>>(), vec!["2026-11-28", "2026-12-02"]);
    }

    #[test]
    fn leere_und_kaputte_tabellen() {
        assert!(vorschau(b"Nur Kopf\n", Format::Csv, None).is_err());
        assert!(vorschau(b"", Format::Csv, None).is_err());
        assert!(vorschau(b"PK kaputt", Format::Xlsx, None).is_err());
        assert_eq!(buchstabe(0), "A");
        assert_eq!(buchstabe(25), "Z");
        assert_eq!(buchstabe(26), "AA");
        let ohne_kopf = ";Text\n1;Gut.\n";
        assert_eq!(vorschau(ohne_kopf.as_bytes(), Format::Csv, None).unwrap().spalten[0].name, "Spalte A");
    }
}
