//! Messung des Sorgfaltsverfahrens an PotTS (Konsens) (Entwicklerwerkzeug). Der Messplan steht
//! vorab in `docs/MESSPLAN-SORGFALT.md`; dieses Werkzeug setzt ihn um.
//!
//! Aufrufe:
//! - `sorgfalt_messen ziehen <konsens.tsv>`: zählt die passenden Tweets je Klasse und zeigt die
//!   Größe beider Stichproben.
//! - `sorgfalt_messen messen <sentiment-sprachmodell> <modell.gguf> <konsens.tsv> <ausgabe.jsonl>
//!   --teil vorpruefung|haupt --durchgang 1|2 [--denken n] [--plaetze n] [--kontext n]
//!   [--threads n] [--nur <kennungen.txt>]`: ein Durchgang eines Modells; schreibt je Tweet eine
//!   Zeile. Mit `--nur` nur die Tweets mit diesen Kennungen (eine je Zeile), etwa die strittigen
//!   für die zweite Stufe. Eine abgebrochene Messung setzt beim nächsten Aufruf fort.
//! - `sorgfalt_messen auswerten <konsens.tsv> --teil vorpruefung|haupt <name>=<a.jsonl>[,<b.jsonl>…][+<c.jsonl>,<d.jsonl>…]…
//!   [--tabelle <datei.tsv>] [--strittig <name> <kennungen.txt>]`: Trefferquote und Abdeckung je
//!   Verfahren. Ein Urteil gibt es, wenn alle Durchgänge vor `+` gleich sind; sonst, wenn es eine
//!   zweite Stufe nach `+` gibt, wenn deren Durchgänge gleich sind. `--strittig` schreibt die
//!   Kennungen, bei denen die erste Stufe des Verfahrens `<name>` kein Urteil hat.
//! - `sorgfalt_messen referenz <konsens.tsv.json> <hauptmessung.tsv> <spalte> <ausgabe.json>`:
//!   die Messung für die App (`kern/daten/referenz/sorgfalt/`) aus der Tabelle der Hauptmessung:
//!   Güte an den entschiedenen Tweets, strittige als „nicht beurteilbar“ in der Verwechslung.
//!
//! `konsens.tsv` schreibt `werkzeuge/potts_konsens.py` (Kennung, Klasse, Text). Die Ausgaben
//! enthalten Antworten und Gedanken des Modells mit Wörtern aus den Tweets; sie gehören in einen
//! Ordner außerhalb des Repositorys. Ins Repository kommt nur `--tabelle`: je Tweet Kennung,
//! Klasse der Fachleute und die Klassen der Durchgänge, ohne Text.

use sentiment_kern::abschnitte::zerlegen;
use sentiment_kern::guete::{self, Zufall};
use sentiment_kern::referenz::{Datei, Referenzmessung, Verwechslung};
use sentiment_kern::sorgfalt::{urteil, vertauscht};
use sentiment_kern::sprachmodell::{anfrage, auswerten, vorab, Meldung, ANLEITUNG, KATALOG};
use sentiment_kern::Klasse;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

/// Startwert der Ziehung (im Messplan festgelegt).
const STARTWERT: u64 = 20_261_223;
/// Tweets je Klasse in der Vorprüfung.
const JE_KLASSE_VORPRUEFUNG: usize = 20;
/// Höchstens so viele Tweets je Klasse in der Hauptmessung.
const JE_KLASSE_HAUPT_HOECHSTENS: usize = 100;
/// Nachdenken je Antwort in Token, wenn nichts anderes angegeben ist.
const DENKEN: u32 = 1024;
const KLASSEN: [Klasse; 3] = [Klasse::Positiv, Klasse::Neutral, Klasse::Negativ];

struct Tweet {
    kennung: String,
    klasse: Klasse,
    text: String,
}

fn klasse(name: &str) -> Option<Klasse> {
    match name {
        "positiv" => Some(Klasse::Positiv),
        "neutral" => Some(Klasse::Neutral),
        "negativ" => Some(Klasse::Negativ),
        "gemischt" => Some(Klasse::Gemischt),
        "nicht_beurteilbar" | "nicht beurteilbar" => Some(Klasse::NichtBeurteilbar),
        _ => None,
    }
}

/// Bekommt das Modell den Tweet? Anders als bei den früheren Messungen auch Tweets aus mehreren
/// Sätzen: Die Fachleute haben den ganzen Tweet bewertet, also bewertet das Modell ihn auch als
/// Ganzes (siehe Messplan). Wie viele Sätze ein Tweet hat, steht in der Tabelle.
fn passt(text: &str) -> bool {
    text.chars().any(char::is_alphabetic) && vorab(text).is_none()
}

/// So viele Abschnitte machte die App aus dem Tweet.
fn saetze(text: &str) -> usize {
    zerlegen(text).iter().filter(|a| a.chars().any(char::is_alphabetic)).count()
}

/// Passende Tweets je Klasse in der Reihenfolge der Ziehung (gleiche Texte einmal).
fn gezogen(pfad: &str) -> BTreeMap<Klasse, Vec<Tweet>> {
    let mut gesehen = HashSet::new();
    let mut je: BTreeMap<Klasse, Vec<Tweet>> = BTreeMap::new();
    for zeile in std::fs::read_to_string(pfad).expect("Konsensdatei lesbar").lines() {
        let [kennung, k, text] = zeile.splitn(3, '\t').collect::<Vec<_>>()[..] else { continue };
        let Some(k) = klasse(k) else { continue };
        let text = text.trim().to_string();
        if passt(&text) && gesehen.insert(text.clone()) {
            je.entry(k).or_default().push(Tweet { kennung: kennung.into(), klasse: k, text });
        }
    }
    let mut z = Zufall::neu(STARTWERT);
    for v in je.values_mut() {
        v.sort_by(|a, b| a.kennung.cmp(&b.kennung));
        for i in (1..v.len()).rev() {
            let j = z.bis(i + 1);
            v.swap(i, j);
        }
    }
    je
}

/// Tweets je Klasse in der Hauptmessung: was nach der Vorprüfung bleibt, höchstens 100, in allen
/// Klassen gleich viele.
fn je_klasse_haupt(je: &BTreeMap<Klasse, Vec<Tweet>>) -> usize {
    KLASSEN.iter().map(|k| je.get(k).map_or(0, Vec::len).saturating_sub(JE_KLASSE_VORPRUEFUNG)).min().unwrap_or(0).min(JE_KLASSE_HAUPT_HOECHSTENS)
}

fn teil(je: BTreeMap<Klasse, Vec<Tweet>>, name: &str) -> Vec<Tweet> {
    let haupt = je_klasse_haupt(&je);
    let mut aus = Vec::new();
    for (_, v) in je {
        let bereich = match name {
            "vorpruefung" => 0..JE_KLASSE_VORPRUEFUNG,
            "haupt" => JE_KLASSE_VORPRUEFUNG..JE_KLASSE_VORPRUEFUNG + haupt,
            anderer => panic!("unbekannter Teil: {anderer} (vorpruefung oder haupt)"),
        };
        aus.extend(v.into_iter().skip(bereich.start).take(bereich.len()));
    }
    aus.sort_by(|a, b| a.kennung.cmp(&b.kennung));
    aus
}

#[derive(Serialize, Deserialize)]
struct Ergebnis {
    kennung: String,
    referenz: String,
    klasse: String,
    antwort: String,
    gedacht: u32,
    abgebrochen: bool,
    #[serde(default)]
    fehler: Option<String>,
    #[serde(default)]
    gedanken: Option<String>,
}

fn wert<'a>(args: &'a [String], schalter: &str) -> Option<&'a str> {
    args.iter().position(|a| a == schalter).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn messen(args: &[String]) {
    let [programm, modell, konsens, ausgabe, ..] = args else { panic!("messen <sentiment-sprachmodell> <modell.gguf> <konsens.tsv> <ausgabe.jsonl> --teil … --durchgang …") };
    let teilname = wert(args, "--teil").expect("--teil vorpruefung|haupt");
    let durchgang = wert(args, "--durchgang").expect("--durchgang 1|2");
    let denken: u32 = wert(args, "--denken").map_or(DENKEN, |w| w.parse().expect("Zahl"));
    let anleitung = match durchgang {
        "1" => ANLEITUNG.to_string(),
        "2" => vertauscht(ANLEITUNG),
        anderer => panic!("unbekannter Durchgang: {anderer}"),
    };
    let mut tweets = teil(gezogen(konsens), teilname);
    // Zum Ausprobieren (nur mit den Lerndaten): die ersten n Tweets.
    if let Some(n) = wert(args, "--hoechstens") {
        tweets.truncate(n.parse().expect("Zahl"));
    }
    if let Some(pfad) = wert(args, "--nur") {
        let nur: HashSet<String> = std::fs::read_to_string(pfad).expect("Kennungen lesbar").lines().map(|z| z.trim().to_string()).collect();
        tweets.retain(|t| nur.contains(&t.kennung));
    }
    // Fortsetzen: schon bewertete Tweets bleiben.
    let mut fertig: HashSet<String> = HashSet::new();
    if let Ok(alt) = std::fs::read_to_string(ausgabe) {
        for z in alt.lines() {
            if let Ok(e) = serde_json::from_str::<Ergebnis>(z) {
                fertig.insert(e.kennung);
            }
        }
    }
    let offen: Vec<usize> = (0..tweets.len()).filter(|&i| !fertig.contains(&tweets[i].kennung)).collect();
    eprintln!("{teilname}, Durchgang {durchgang}: {} Tweets, davon {} offen", tweets.len(), offen.len());
    if offen.is_empty() {
        return;
    }
    let mut prozess = Command::new(programm);
    prozess.args(["--modell", modell]);
    for s in ["--plaetze", "--kontext", "--threads"] {
        if let Some(w) = wert(args, s) {
            prozess.args([s, w]);
        }
    }
    let mut kind = prozess.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("Modellprozess startet");
    let mut ein = kind.stdin.take().unwrap();
    let mut aus = BufReader::new(kind.stdout.take().unwrap()).lines();
    eprintln!("{}", aus.next().expect("Bereit").unwrap());
    let mut a = anfrage(offen.iter().map(|&i| (i as u64, tweets[i].text.as_str())));
    a.anleitung = anleitung;
    a.denken = (denken > 0).then_some(denken);
    writeln!(ein, "{}", serde_json::to_string(&a).unwrap()).unwrap();
    ein.flush().unwrap();
    let mut datei = std::fs::OpenOptions::new().create(true).append(true).open(ausgabe).expect("Ausgabe schreibbar");
    let start = std::time::Instant::now();
    for n in 1..=offen.len() {
        let zeile = aus.next().expect("Antwort des Modellprozesses").unwrap();
        let (id, e) = match serde_json::from_str::<Meldung>(&zeile).unwrap() {
            Meldung::Antwort { id, text, gedacht, gedanken, abgebrochen, .. } => {
                let t = &tweets[id as usize];
                let k = auswerten(&t.text, &text).klasse;
                (
                    id,
                    Ergebnis { kennung: t.kennung.clone(), referenz: t.klasse.name().into(), klasse: k.name().into(), antwort: text, gedacht, abgebrochen, fehler: None, gedanken },
                )
            }
            Meldung::Fehler { id: Some(id), text } => {
                let t = &tweets[id as usize];
                (
                    id,
                    Ergebnis {
                        kennung: t.kennung.clone(),
                        referenz: t.klasse.name().into(),
                        klasse: Klasse::NichtBeurteilbar.name().into(),
                        antwort: String::new(),
                        gedacht: 0,
                        abgebrochen: false,
                        fehler: Some(text),
                        gedanken: None,
                    },
                )
            }
            andere => panic!("unerwartet: {andere:?}"),
        };
        let _ = id;
        writeln!(datei, "{}", serde_json::to_string(&e).unwrap()).unwrap();
        datei.flush().unwrap();
        let s = start.elapsed().as_secs();
        eprintln!("{n}/{} nach {s} s ({} s je Tweet), {} Token gedacht{}", offen.len(), s / n as u64, e.gedacht, if e.abgebrochen { ", abgebrochen" } else { "" });
    }
    drop(ein);
    let _ = kind.wait();
}

/// Wilson-Intervall (95 %) eines Anteils.
fn wilson(treffer: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (z, n_, p) = (1.96_f64, n as f64, treffer as f64 / n as f64);
    let mitte = (p + z * z / (2.0 * n_)) / (1.0 + z * z / n_);
    let breite = z / (1.0 + z * z / n_) * (p * (1.0 - p) / n_ + z * z / (4.0 * n_ * n_)).sqrt();
    (mitte - breite, mitte + breite)
}

fn lesen(pfad: &str) -> HashMap<String, Klasse> {
    std::fs::read_to_string(pfad)
        .unwrap_or_else(|e| panic!("{pfad}: {e}"))
        .lines()
        .filter_map(|z| serde_json::from_str::<Ergebnis>(z).ok())
        .map(|e| (e.kennung, klasse(&e.klasse).expect("Klasse")))
        .collect()
}

fn auswerten_(args: &[String]) {
    let konsens = args.first().expect("<konsens.tsv>");
    let teilname = wert(args, "--teil").expect("--teil vorpruefung|haupt");
    let tweets = teil(gezogen(konsens), teilname);
    // Laufende Nummern statt der Kennungen: Die Tabelle steht im Repository und soll nicht auf
    // einzelne Tweets und damit auf Personen verweisen.
    let mut tabelle = String::from("nr\tfachleute\tsaetze");
    // Je Verfahren die Durchgänge der ersten und (falls vorhanden) der zweiten Stufe.
    type Stufe = Vec<HashMap<String, Klasse>>;
    let mut spalten: Vec<(String, Stufe, Stufe)> = Vec::new();
    for a in args.iter().skip(1).filter(|a| a.contains('=') && !a.starts_with("--")) {
        let (name, dateien) = a.split_once('=').unwrap();
        let (eins, zwei) = dateien.split_once('+').unwrap_or((dateien, ""));
        let stufe = |d: &str| -> Stufe { d.split(',').filter(|x| !x.is_empty()).map(lesen).collect() };
        spalten.push((name.to_string(), stufe(eins), stufe(zwei)));
        tabelle.push_str(&format!("\t{name}"));
    }
    let mut strittig_erste: HashMap<String, Vec<String>> = HashMap::new();
    println!("{teilname}: {} Tweets ({} je Klasse)", tweets.len(), tweets.len() / 3);
    println!("{:<28} {:>9} {:>14} {:>22}  je Klasse (Treffer/Urteile)", "Verfahren", "Abdeckung", "Trefferquote", "95 %");
    let mut urteile: Vec<Vec<Option<Klasse>>> = Vec::new();
    for (name, erste, zweite) in &spalten {
        let mut u = Vec::new();
        let (mut entschieden, mut treffer) = (0, 0);
        let mut je: BTreeMap<Klasse, (usize, usize)> = BTreeMap::new();
        let mut fehlt = 0;
        for t in &tweets {
            let klassen: Option<Vec<Klasse>> = erste.iter().map(|l| l.get(&t.kennung).copied()).collect();
            let Some(klassen) = klassen else {
                fehlt += 1;
                u.push(None);
                continue;
            };
            let mut v = urteil(&klassen);
            if v.is_none() {
                strittig_erste.entry(name.clone()).or_default().push(t.kennung.clone());
                if !zweite.is_empty() {
                    let klassen: Option<Vec<Klasse>> = zweite.iter().map(|l| l.get(&t.kennung).copied()).collect();
                    match klassen {
                        Some(k) => v = urteil(&k),
                        None => fehlt += 1,
                    }
                }
            }
            if let Some(k) = v {
                entschieden += 1;
                let e = je.entry(t.klasse).or_default();
                e.1 += 1;
                if k == t.klasse {
                    treffer += 1;
                    e.0 += 1;
                }
            }
            u.push(v);
        }
        let (unten, oben) = wilson(treffer, entschieden);
        let quote = if entschieden == 0 { 0.0 } else { treffer as f64 / entschieden as f64 };
        let je_text: Vec<String> = KLASSEN.iter().map(|k| je.get(k).map_or(format!("{} 0/0", k.name()), |(t, n)| format!("{} {t}/{n}", k.name()))).collect();
        println!(
            "{name:<28} {:>8.1} % {:>12.1} % {:>10.1} – {:>5.1} %  {}{}",
            100.0 * entschieden as f64 / tweets.len() as f64,
            100.0 * quote,
            100.0 * unten,
            100.0 * oben,
            je_text.join(", "),
            if fehlt > 0 { format!("  (fehlt bei {fehlt})") } else { String::new() }
        );
        urteile.push(u);
    }
    if let Some(i) = args.iter().position(|a| a == "--strittig") {
        let (name, pfad) = (&args[i + 1], &args[i + 2]);
        let liste = strittig_erste.get(name).cloned().unwrap_or_default();
        std::fs::write(pfad, liste.join("\n") + "\n").expect("Liste schreibbar");
        println!("{} strittige Tweets nach der ersten Stufe von {name} in {pfad}", liste.len());
    }
    if let Some(pfad) = wert(args, "--tabelle") {
        tabelle.push('\n');
        for (i, t) in tweets.iter().enumerate() {
            tabelle.push_str(&format!("{}\t{}\t{}", i + 1, t.klasse.name(), saetze(&t.text)));
            for u in &urteile {
                tabelle.push_str(&format!("\t{}", u[i].map_or("strittig", Klasse::name)));
            }
            tabelle.push('\n');
        }
        std::fs::write(pfad, tabelle).expect("Tabelle schreibbar");
    }
}

/// Die Messung für die App aus der Tabelle der Hauptmessung (Spalte `spalte`).
fn referenz(args: &[String]) {
    let [kopf, tabelle, spalte, ausgabe, ..] = args else { panic!("referenz <konsens.tsv.json> <hauptmessung.tsv> <spalte> <ausgabe.json>") };
    #[derive(Deserialize)]
    struct Kopf {
        fassung_fachperson_1: String,
        dateien: Vec<Datei>,
    }
    let kopf: Kopf = serde_json::from_str(&std::fs::read_to_string(kopf).expect("Kopf lesbar")).expect("Kopf ist JSON");
    let text = std::fs::read_to_string(tabelle).expect("Tabelle lesbar");
    let mut zeilen = text.lines();
    let namen: Vec<&str> = zeilen.next().expect("Kopfzeile").split('\t').collect();
    let i = namen.iter().position(|n| n == spalte).expect("Spalte in der Tabelle");
    let mut paare = Vec::new();
    let mut tafel: BTreeMap<Klasse, BTreeMap<Klasse, usize>> = BTreeMap::new();
    for z in zeilen.filter(|z| !z.is_empty()) {
        let f: Vec<&str> = z.split('\t').collect();
        let fachleute = klasse(f[1]).expect("Klasse der Fachleute");
        let gesagt = if f[i] == "strittig" { Klasse::NichtBeurteilbar } else { klasse(f[i]).expect("Klasse des Verfahrens") };
        *tafel.entry(fachleute).or_default().entry(gesagt).or_default() += 1;
        if gesagt != Klasse::NichtBeurteilbar {
            paare.push((fachleute, gesagt));
        }
    }
    let gesamt: usize = tafel.values().flat_map(BTreeMap::values).sum();
    let m = Referenzmessung {
        verfahren: sentiment_kern::sorgfalt::verfahren_kennung(KATALOG[0].sha256, KATALOG[1].sha256),
        datensatz: "PotTS (Konsens)".into(),
        textsorte: "Tweets aus Alltag und Politik von 2013".into(),
        urheber: "Uladzimir Sidarenka".into(),
        lizenz: "MIT".into(),
        adresse: format!("https://github.com/WladimirSidorenko/PotTS/tree/{}", kopf.fassung_fachperson_1),
        dateien: kopf.dateien,
        auswahl: format!(
            "Nur Tweets, bei denen zwei Fachleute unabhängig voneinander zur selben Klasse kamen (keine markierte Meinung: neutral; nur positive oder nur negative Meinungen: positiv oder negativ; Tweets mit ironischen Meinungen oder Vergleichen fallen weg), aus den Entwicklungs- und Testdaten, als ganze Tweets und ohne doppelte. Daraus wurden zufällig mit festem Startwert je {} positive, neutrale und negative gezogen, getrennt von den Tweets der Vorprüfung, in der das Verfahren ausgewählt wurde.",
            gesamt / 3
        ),
        einordnung: "Verfahren, Stichprobe und alle Schwellen standen vor der Messung fest. Gezählt werden nur klare Fälle, über die sich Menschen einig sind; bei strittigeren Texten trifft das Verfahren vermutlich seltener.".into(),
        gemessen_am: "2026-12-24".into(),
        verwechslung: KLASSEN.iter().map(|k| Verwechslung { klasse: *k, gesagt: tafel.remove(k).unwrap_or_default() }).collect(),
        guete: guete::guete(&paare).expect("entschiedene Tweets"),
        ohne_strittige: true,
    };
    std::fs::write(ausgabe, serde_json::to_string_pretty(&m).expect("JSON") + "\n").expect("Ausgabe schreibbar");
    eprintln!("{} von {gesamt} entschieden, Trefferquote {}", m.guete.anzahl, guete::treffer_text(&m.guete));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("ziehen") => {
            let je = gezogen(args.get(1).expect("<konsens.tsv>"));
            for k in KLASSEN {
                println!("{}: {} passende Tweets", k.name(), je.get(&k).map_or(0, Vec::len));
            }
            println!("Vorprüfung: {JE_KLASSE_VORPRUEFUNG} je Klasse; Hauptmessung: {} je Klasse", je_klasse_haupt(&je));
        }
        Some("messen") => messen(&args[1..]),
        Some("auswerten") => auswerten_(&args[1..]),
        Some("referenz") => referenz(&args[1..]),
        _ => eprintln!("Aufruf: sorgfalt_messen ziehen|messen|auswerten|referenz … (siehe Kopf der Datei)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_wie_erwartet() {
        let (u, o) = wilson(80, 100);
        assert!((u - 0.711).abs() < 0.002 && (o - 0.867).abs() < 0.002, "{u} {o}");
    }
}
