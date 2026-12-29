//! Training: kurze Runden mit Karten, in denen du Textstellen selbst einordnest.
//!
//! Drei Arten von Karten:
//!
//! - **Entscheiden:** eine Stelle aus deinen Analysen, bei der die Modelle uneinig blieben. Deine
//!   Antwort entscheidet sie ([`crate::entscheidung`]); in der Analyse ist sie als „von dir
//!   entschieden“ gekennzeichnet.
//! - **Prüfen:** eine Stelle, die das gemessene Verfahren (oder die App mit deinen Beispielen)
//!   schon entschieden hat, in fester Zufallsreihenfolge ([`crate::pruefung::stichprobe`]). Du
//!   ordnest sie ein, bevor du das Urteil siehst. Das misst ehrlich, wie gut die App zu dir passt;
//!   am Ergebnis des Verfahrens ändert es nichts.
//! - **Lernen:** ein frei erfundener Satz mit der Lösung nach den Regeln der App und einer kurzen
//!   Erklärung. Die Lösung ist kein Fachurteil, sondern die Regel, nach der die App arbeitet.
//!
//! Eine Runde hat [`RUNDE`] Karten; von den Karten aus Analysen ist etwa jede vierte eine
//! Prüfkarte. „Weiß nicht“ ist immer erlaubt und zählt wie jede Antwort: Raten soll sich nicht
//! lohnen. Der Spielstand ([`Spielstand`], Datei `stimmungscheck.json` im Datenordner) enthält
//! keine Texte, nur Zählungen je Tag, die Kennungen gelöster Lernkarten und Prüfsummen der
//! Stellen, zu denen du „Weiß nicht“ gesagt hast.

use crate::entscheidung::{self, strittig_beim_verfahren, verfahrensurteil};
use crate::modell::{Abschnitt, Beleg, EntschiedenVon, Klasse, Projekt};
use crate::pruefung::{self, Uebereinstimmung};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// So viele Karten am Tag sind das Tagesziel.
pub const TAGESZIEL: u32 = 5;
/// So viele Karten hat eine Runde.
pub const RUNDE: usize = 5;
/// Bis so viele Karten insgesamt beginnt jede Runde mit einer Lernkarte.
const ANFANG: u32 = 15;
/// Zusammenhang vor und nach einer Stelle, höchstens so viele Zeichen.
const ZUSAMMENHANG: usize = 160;
/// So viele Tage bleiben im Spielstand (für die Serie reicht weniger; der Rest ist Rückblick).
const TAGE_HOECHSTENS: i64 = 400;

/// Stufen: ab so vielen Karten insgesamt, mit Namen.
pub const STUFEN: [(u32, &str); 7] =
    [(0, "Neugierig"), (10, "Aufmerksam"), (25, "Spürnase"), (50, "Zwischen den Zeilen"), (100, "Feines Gespür"), (200, "Kennerblick"), (400, "Meisterhaft")];

/// Art einer Karte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Art {
    Entscheiden,
    Pruefen,
    Lernen,
}

/// Eine Lernkarte: erfundener Satz, Lösung nach den Regeln der App, Erklärung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lernkarte {
    pub kennung: &'static str,
    pub text: &'static str,
    pub klasse: Klasse,
    pub erklaerung: &'static str,
}

const fn lk(kennung: &'static str, text: &'static str, klasse: Klasse, erklaerung: &'static str) -> Lernkarte {
    Lernkarte { kennung, text, klasse, erklaerung }
}

/// Die Lernkarten, frei erfunden. Jede zeigt eine Regel aus der Anleitung der App
/// ([`crate::sprachmodell::ANLEITUNG`]).
pub const LERNKARTEN: &[Lernkarte] = &[
    lk("pizza", "Die Pizza war heiß, knusprig und genau richtig gewürzt.", Klasse::Positiv, "Lauter gute Eigenschaften: heiß, knusprig, richtig gewürzt. Das ist Lob."),
    lk("zug", "Der Zug fährt um 7:42 Uhr von Gleis 3 ab.", Klasse::Neutral, "Eine reine Tatsache. Niemand sagt, ob das gut oder schlecht ist: neutral."),
    lk("nicht-schlecht", "Das Hotel war nicht schlecht.", Klasse::Positiv, "Eine Verneinung dreht die Richtung: „nicht schlecht“ ist ein vorsichtiges Lob."),
    lk(
        "drucker",
        "Na prima, der Drucker streikt schon wieder.",
        Klasse::Negativ,
        "Ironie: „Na prima“ klingt nach Lob, gemeint ist Ärger über den Drucker. Die App achtet darauf und kennzeichnet solche Stellen.",
    ),
    lk(
        "kamera",
        "Die Kamera macht tolle Fotos, aber der Akku hält kaum einen Tag.",
        Klasse::Gemischt,
        "Lob für die Fotos, Kritik am Akku: beides im selben Satz heißt „gemischt“.",
    ),
    lk(
        "forderung",
        "Der Elternbeirat fordert mehr Lehrkräfte für die Grundschule.",
        Klasse::Neutral,
        "Eine Meldung, dass jemand etwas fordert. Der Satz selbst urteilt nicht: neutral.",
    ),
    lk("besucher", "Viele Besucher lobten die freundliche Bedienung.", Klasse::Positiv, "Auch wiedergegebene Urteile zählen: Die Besucher loben die Bedienung, also Lob."),
    lk("danke", "Danke an das ganze Team, ihr seid spitze :)", Klasse::Positiv, "Dank, „spitze“ und ein lachender Smiley: eindeutig Lob."),
    lk("frage", "Wann öffnet das Schwimmbad am Sonntag?", Klasse::Neutral, "Eine Frage ohne Urteil. Sie sagt nichts Gutes oder Schlechtes: neutral."),
    lk("rhetorisch", "Die neue Umgehungsstraße wäre doch eine echte Entlastung, oder?", Klasse::Positiv, "Eine rhetorische Frage mit Urteil: „echte Entlastung“ lobt die Straße."),
    lk("kuchen", "Leider ist der Kuchen trocken geraten.", Klasse::Negativ, "„Leider“ und „trocken“ werten den Kuchen ab: Kritik."),
    lk("konzert", "Ich freue mich schon auf das Konzert im Mai!", Klasse::Positiv, "Vorfreude auf etwas Genanntes zählt als positive Haltung."),
    lk("radwege", "Die Stadt plant, im Herbst zwei neue Radwege zu bauen.", Klasse::Neutral, "Ein Plan wird gemeldet, ohne Urteil: neutral."),
    lk("lieferung", "Keine Probleme bei der Lieferung, alles kam pünktlich.", Klasse::Positiv, "„Keine Probleme“ ist verneinte Kritik und damit Lob; „pünktlich“ ebenso."),
    lk("display", "Das Display ist hell, das Gehäuse wirkt dagegen billig.", Klasse::Gemischt, "Das helle Display ist ein Plus, das billige Gehäuse ein Minus: gemischt."),
    lk("gruesse", "Schöne Grüße aus dem Urlaub!", Klasse::Neutral, "Grüße und Wünsche sind freundlich, bewerten aber nichts: neutral."),
    lk("warteschlange", "Die Warteschlange am Eingang war viel zu lang :(", Klasse::Negativ, "„viel zu lang“ und ein trauriger Smiley: Kritik an der Warteschlange."),
    lk("hersteller", "Laut Hersteller hält der Akku zwölf Stunden.", Klasse::Neutral, "Eine Angabe des Herstellers, kein Urteil: neutral."),
    lk(
        "ausstellung",
        "Die Ausstellung ist gelungen, auch wenn der Eintritt etwas teuer ist.",
        Klasse::Gemischt,
        "„gelungen“ lobt die Ausstellung, „etwas teuer“ kritisiert den Eintritt: gemischt.",
    ),
    lk("service", "Super Service, schnelle Antwort, gerne wieder!", Klasse::Positiv, "Lob für Service und Tempo, dazu „gerne wieder“: eindeutig positiv."),
    lk("software", "Die Software stürzt ständig ab und der Support antwortet nicht.", Klasse::Negativ, "Zwei Mängel, keine guten Seiten: Kritik."),
    lk(
        "neubau",
        "Der Bürgermeister nannte den Neubau einen „großen Fehler“.",
        Klasse::Negativ,
        "Ein wiedergegebenes Urteil: Kritik am Neubau. Bewertet wird, was im Text über den Neubau steht, nicht der Bürgermeister.",
    ),
];

/// Eine Karte einer Runde.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Karte {
    pub art: Art,
    /// Die Analyse, aus der die Stelle stammt (bei Lernkarten leer).
    #[serde(default)]
    pub projekt_id: Option<String>,
    #[serde(default)]
    pub projekt_name: Option<String>,
    /// Titel der Quelle.
    #[serde(default)]
    pub quelle: Option<String>,
    /// Die Stelle (bei Lernkarten der erfundene Satz).
    pub text: String,
    /// Der Abschnitt davor und danach als Zusammenhang, gekürzt.
    #[serde(default)]
    pub davor: Option<String>,
    #[serde(default)]
    pub danach: Option<String>,
    /// Kennung der Lernkarte.
    #[serde(default)]
    pub lernkarte: Option<String>,
}

/// Was nach deiner Antwort zu sehen ist.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Aufloesung {
    /// Wie die Karte am Ende zählte (eine Entscheiden-Karte, die inzwischen entschieden ist,
    /// wird zur Prüfkarte).
    pub art: Art,
    /// Deine Antwort; leer bei „Weiß nicht“.
    pub du: Option<Klasse>,
    /// Was die App sagt; leer, wenn die Modelle uneinig blieben.
    pub app: Option<Klasse>,
    /// Woher das Urteil der App stammt: `verfahren`, `beispiele` oder `regeln` (Lernkarte).
    pub von: Option<&'static str>,
    /// Belege der App im Text der Karte, für die Markierung.
    pub belege: Vec<Beleg>,
    /// Passt deine Antwort zur App? Leer, wenn es nichts zu vergleichen gibt.
    pub gleich: Option<bool>,
    /// Ein bis zwei Sätze dazu.
    pub erklaerung: String,
}

/// Dein Spielstand. Enthält keine Texte.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spielstand {
    /// Karten je Tag (`JJJJ-MM-TT`, Ortszeit).
    #[serde(default)]
    pub tage: BTreeMap<String, u32>,
    /// Karten insgesamt.
    #[serde(default)]
    pub gesamt: u32,
    /// Je Lernkarte: zuletzt richtig gelöst?
    #[serde(default)]
    pub lernkarten: BTreeMap<String, bool>,
    /// Prüfsummen der Stellen, zu denen du „Weiß nicht“ gesagt hast; sie kommen nicht wieder.
    #[serde(default)]
    pub weiss_nicht: BTreeSet<String>,
}

/// Eine Stufe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stufe {
    pub nr: u32,
    pub name: &'static str,
    /// Ab so vielen Karten gilt sie.
    pub ab: u32,
    /// Ab so vielen Karten gilt die nächste; leer auf der letzten Stufe.
    pub naechste: Option<u32>,
}

/// Prüfsumme einer Stelle für „Weiß nicht“ (kein Text im Spielstand).
fn pruefsumme(text: &str) -> String {
    hex::encode(Sha256::digest(text.trim().as_bytes()))[..16].to_string()
}

impl Spielstand {
    fn tag(d: NaiveDate) -> String {
        d.format("%Y-%m-%d").to_string()
    }

    /// Karten heute.
    pub fn heute(&self, heute: NaiveDate) -> u32 {
        self.tage.get(&Self::tag(heute)).copied().unwrap_or(0)
    }

    /// Zählt eine Karte für heute.
    pub fn zaehlen(&mut self, heute: NaiveDate) {
        *self.tage.entry(Self::tag(heute)).or_default() += 1;
        self.gesamt += 1;
        let grenze = Self::tag(heute - chrono::Duration::days(TAGE_HOECHSTENS));
        self.tage.retain(|t, _| *t >= grenze);
    }

    /// Nimmt eine heute gezählte Karte zurück.
    pub fn abziehen(&mut self, heute: NaiveDate) {
        if let Some(n) = self.tage.get_mut(&Self::tag(heute)) {
            *n = n.saturating_sub(1);
        }
        self.gesamt = self.gesamt.saturating_sub(1);
    }

    /// Tage in Folge mit erreichtem Tagesziel, bis heute (oder bis gestern, solange das Ziel heute
    /// noch offen ist).
    pub fn serie(&self, heute: NaiveDate) -> u32 {
        let erreicht = |d: NaiveDate| self.heute(d) >= TAGESZIEL;
        let mut tag = if erreicht(heute) { Some(heute) } else { heute.pred_opt() };
        let mut n = 0;
        while let Some(d) = tag.filter(|&d| erreicht(d)) {
            n += 1;
            tag = d.pred_opt();
        }
        n
    }

    pub fn stufe(&self) -> Stufe {
        let i = STUFEN.iter().rposition(|(ab, _)| self.gesamt >= *ab).unwrap_or(0);
        Stufe { nr: i as u32 + 1, name: STUFEN[i].1, ab: STUFEN[i].0, naechste: STUFEN.get(i + 1).map(|s| s.0) }
    }

    fn weiss_nicht_zu(&self, text: &str) -> bool {
        self.weiss_nicht.contains(&pruefsumme(text))
    }
}

/// Die Analysen mit unveränderten Quellen, die neueste zuerst.
fn aktuelle(projekte: &[Projekt]) -> Vec<&Projekt> {
    let mut v: Vec<&Projekt> = projekte.iter().filter(|p| p.analyse.as_ref().is_some_and(|a| p.analyse_aktuell(a))).collect();
    v.sort_by(|a, b| b.analyse.as_ref().map(|x| x.erstellt).cmp(&a.analyse.as_ref().map(|x| x.erstellt)).then_with(|| a.id.cmp(&b.id)));
    v
}

/// Kann die Stelle eine Prüfkarte werden? Vom Verfahren bewertet oder mit deinen Beispielen
/// entschieden, aber nicht von dir.
fn pruefbar(x: &Abschnitt) -> bool {
    match x.entscheid.as_ref().map(|e| e.von) {
        Some(EntschiedenVon::Du) => false,
        Some(EntschiedenVon::Beispiele) => true,
        None => !strittig_beim_verfahren(x) && verfahrensurteil(x).klasse != Klasse::NichtBeurteilbar,
    }
}

/// Text gekürzt auf etwa `n` Zeichen, am Anfang (`vorne`) oder am Ende.
fn kuerzen(t: &str, n: usize, vorne: bool) -> String {
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let zeichen: Vec<char> = t.chars().collect();
    if zeichen.len() <= n {
        return t;
    }
    if vorne {
        format!("… {}", zeichen[zeichen.len() - n..].iter().collect::<String>().trim_start())
    } else {
        format!("{} …", zeichen[..n].iter().collect::<String>().trim_end())
    }
}

fn analysekarte(art: Art, p: &Projekt, i: usize) -> Karte {
    let a = p.analyse.as_ref().expect("Analyse");
    let x = &a.abschnitte[i];
    let nachbar = |j: Option<usize>| j.and_then(|j| a.abschnitte.get(j)).filter(|y| y.quelle_id == x.quelle_id && y.text.chars().any(char::is_alphabetic)).map(|y| y.text.as_str());
    Karte {
        art,
        projekt_id: Some(p.id.clone()),
        projekt_name: Some(p.name.clone()),
        quelle: p.quellen.iter().find(|q| q.id == x.quelle_id).map(|q| q.titel.clone()),
        text: x.text.trim().to_string(),
        davor: nachbar(i.checked_sub(1)).map(|t| kuerzen(t, ZUSAMMENHANG, true)),
        danach: nachbar(Some(i + 1)).map(|t| kuerzen(t, ZUSAMMENHANG, false)),
        lernkarte: None,
    }
}

fn lernkarte_als_karte(l: &Lernkarte) -> Karte {
    Karte { art: Art::Lernen, projekt_id: None, projekt_name: None, quelle: None, text: l.text.into(), davor: None, danach: None, lernkarte: Some(l.kennung.into()) }
}

/// Eine Runde mit bis zu [`RUNDE`] Karten. Mit `nur` nur Stellen dieser Analyse und keine
/// Lernkarten. Leer, wenn es nichts mehr zu tun gibt.
pub fn runde(projekte: &[Projekt], stand: &Spielstand, nur: Option<&str>) -> Vec<Karte> {
    let auswahl: Vec<&Projekt> = aktuelle(projekte).into_iter().filter(|p| nur.is_none_or(|id| p.id == id)).collect();
    let mut gesehen: HashSet<String> = HashSet::new();
    let mut frei = |p: &Projekt, i: usize| {
        let t = p.analyse.as_ref().expect("Analyse").abschnitte[i].text.trim().to_string();
        !stand.weiss_nicht_zu(&t) && !p.pruefungen.iter().any(|x| x.text == t) && gesehen.insert(t)
    };
    let mut entscheiden: Vec<Karte> = Vec::new();
    for p in &auswahl {
        for i in entscheidung::offen(p.analyse.as_ref().expect("Analyse")) {
            if entscheiden.len() < RUNDE && frei(p, i) {
                entscheiden.push(analysekarte(Art::Entscheiden, p, i));
            }
        }
    }
    let mut pruefen: Vec<Karte> = Vec::new();
    for p in &auswahl {
        let a = p.analyse.as_ref().expect("Analyse");
        for i in pruefung::stichprobe(p, a) {
            if pruefen.len() < RUNDE && pruefbar(&a.abschnitte[i]) && frei(p, i) {
                pruefen.push(analysekarte(Art::Pruefen, p, i));
            }
        }
    }
    let mut lernen: Vec<Karte> = Vec::new();
    if nur.is_none() {
        let neu = LERNKARTEN.iter().filter(|l| !stand.lernkarten.contains_key(l.kennung));
        let falsch = LERNKARTEN.iter().filter(|l| stand.lernkarten.get(l.kennung) == Some(&false));
        lernen = neu.chain(falsch).take(RUNDE).map(lernkarte_als_karte).collect();
    }
    let muster: [Art; RUNDE] = match nur {
        Some(_) => [Art::Entscheiden, Art::Entscheiden, Art::Entscheiden, Art::Pruefen, Art::Entscheiden],
        None if stand.gesamt < ANFANG => [Art::Lernen, Art::Entscheiden, Art::Entscheiden, Art::Pruefen, Art::Entscheiden],
        None => [Art::Entscheiden, Art::Entscheiden, Art::Lernen, Art::Entscheiden, Art::Pruefen],
    };
    let (mut e, mut pr, mut l) = (entscheiden.into_iter(), pruefen.into_iter(), lernen.into_iter());
    let mut aus = Vec::new();
    for art in muster {
        let karte = match art {
            Art::Entscheiden => e.next().or_else(|| pr.next()).or_else(|| l.next()),
            Art::Pruefen => pr.next().or_else(|| e.next()).or_else(|| l.next()),
            Art::Lernen => l.next().or_else(|| e.next()).or_else(|| pr.next()),
        };
        aus.extend(karte);
    }
    aus
}

/// Wörter der Belege für die Erklärung, etwa „„leider kalt““.
fn belegworte(belege: &[Beleg]) -> String {
    let w: Vec<String> = belege.iter().map(|b| format!("„{}“", b.wort)).collect();
    match w.len() {
        0 => String::new(),
        1 => w[0].clone(),
        n => format!("{} und {}", w[..n - 1].join(", "), w[n - 1]),
    }
}

/// Wie die Karten die Klassen nennen.
pub fn kartenname(k: Klasse) -> &'static str {
    match k {
        Klasse::Positiv => "Lob",
        Klasse::Neutral => "neutral",
        Klasse::Negativ => "Kritik",
        Klasse::Gemischt => "beides",
        Klasse::NichtBeurteilbar => "nicht einordenbar",
    }
}

/// Deine Antwort auf eine Karte: Bei Stellen aus Analysen wird sie in `p` gespeichert (und
/// entscheidet strittige Stellen), bei Lernkarten im Spielstand. `klasse` leer heißt „Weiß nicht“.
///
/// # Errors
/// Wenn die Stelle in der Analyse nicht mehr vorkommt oder die Lernkarte unbekannt ist.
pub fn antworten(p: Option<&mut Projekt>, karte: &Karte, klasse: Option<Klasse>, stand: &mut Spielstand, heute: NaiveDate) -> Result<Aufloesung, String> {
    let aufloesung = match (karte.art, p) {
        (Art::Lernen, _) => {
            let l = LERNKARTEN.iter().find(|l| Some(l.kennung) == karte.lernkarte.as_deref()).ok_or("Diese Lernkarte gibt es nicht mehr.")?;
            let gleich = klasse.map(|k| k == l.klasse);
            if let Some(g) = gleich {
                stand.lernkarten.insert(l.kennung.into(), g);
            }
            Aufloesung { art: Art::Lernen, du: klasse, app: Some(l.klasse), von: Some("regeln"), belege: Vec::new(), gleich, erklaerung: l.erklaerung.into() }
        }
        (_, Some(p)) => stelle_antworten(p, karte, klasse, stand)?,
        (_, None) => return Err("Diese Analyse gibt es nicht mehr.".into()),
    };
    stand.zaehlen(heute);
    Ok(aufloesung)
}

/// Belege mit Lagen im gekürzten Text der Karte (der Abschnitt kann mit Leerraum beginnen; die
/// Lagen zählen UTF-16-Einheiten wie in [`Beleg`]).
fn im_kartentext(text: &str, belege: Vec<Beleg>) -> Vec<Beleg> {
    let vorne = text[..text.len() - text.trim_start().len()].encode_utf16().count();
    let laenge = text.trim().encode_utf16().count();
    belege.into_iter().filter(|b| b.von >= vorne && b.bis - vorne <= laenge).map(|b| Beleg { von: b.von - vorne, bis: b.bis - vorne, ..b }).collect()
}

fn stelle_antworten(p: &mut Projekt, karte: &Karte, klasse: Option<Klasse>, stand: &mut Spielstand) -> Result<Aufloesung, String> {
    let fehlt = "Diese Stelle gibt es in der Analyse nicht mehr. Weiter mit der nächsten Karte.";
    let a = p.analyse.as_ref().ok_or(fehlt)?;
    let x = a.abschnitte.iter().find(|x| x.text.trim() == karte.text.trim()).ok_or(fehlt)?;
    let verfahren = verfahrensurteil(x);
    let beispiele = x.entscheid.as_ref().filter(|e| e.von == EntschiedenVon::Beispiele).and_then(|e| e.beispiele.clone());
    let offen = strittig_beim_verfahren(x) && x.entscheid.is_none();
    let aufloesung = if offen {
        let grund = verfahren.hinweise.iter().find_map(|h| h.strip_prefix(crate::sorgfalt::STRITTIG)).map_or("Die Modelle blieben uneinig.", str::trim).to_string();
        let erklaerung = match klasse {
            Some(k) => format!("{grund} Deine Antwort „{}“ entscheidet die Stelle; in der Analyse ist sie als „von dir entschieden“ markiert.", kartenname(k)),
            None => format!("{grund} Die Stelle bleibt strittig und kommt nicht wieder."),
        };
        Aufloesung { art: Art::Entscheiden, du: klasse, app: None, von: None, belege: Vec::new(), gleich: None, erklaerung }
    } else {
        let (u, von) = match &beispiele {
            Some(u) => (u.clone(), "beispiele"),
            None => (verfahren, "verfahren"),
        };
        let wer = if von == "beispiele" { "Mit deinen Beispielen sagte die App" } else { "Die App sagt" };
        let warum = match belegworte(&u.belege) {
            w if w.is_empty() => String::new(),
            w => format!(" wegen {w}"),
        };
        let mut erklaerung = format!("{wer} „{}“{warum}.", kartenname(u.klasse));
        erklaerung.push_str(match (klasse.is_some(), von) {
            (false, _) => " Die Stelle kommt nicht wieder.",
            (true, "beispiele") => " Ab jetzt gilt deine Antwort; beide zählen für die Übereinstimmung deiner Beispiele.",
            (true, _) => " Deine Antwort zählt für die Übereinstimmung mit dir; am Ergebnis der Analyse ändert sie nichts.",
        });
        Aufloesung {
            art: Art::Pruefen,
            du: klasse,
            app: Some(u.klasse),
            von: Some(von),
            belege: im_kartentext(&x.text, u.belege),
            gleich: klasse.map(|k| k == u.klasse),
            erklaerung,
        }
    };
    match klasse {
        Some(k) => p.pruefen(&karte.text, k),
        None => {
            stand.weiss_nicht.insert(pruefsumme(&karte.text));
        }
    }
    let mut a = p.analyse.take().expect("Analyse");
    entscheidung::anwenden(p, &mut a);
    p.analyse = Some(a);
    Ok(aufloesung)
}

/// Nimmt deine letzte Antwort auf diese Karte zurück (Taste „Rückgängig“).
pub fn zuruecknehmen(p: Option<&mut Projekt>, karte: &Karte, stand: &mut Spielstand, heute: NaiveDate) {
    match (karte.art, p) {
        (Art::Lernen, _) => {
            if let Some(k) = &karte.lernkarte {
                stand.lernkarten.remove(k);
            }
        }
        (_, Some(p)) => {
            stand.weiss_nicht.remove(&pruefsumme(&karte.text));
            p.pruefung_entfernen(&karte.text);
            if let Some(mut a) = p.analyse.take() {
                entscheidung::anwenden(p, &mut a);
                p.analyse = Some(a);
            }
        }
        (_, None) => {}
    }
    stand.abziehen(heute);
}

/// Eine Analyse, deren strittige Stellen mit deinen Beispielen nachgerechnet werden können.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Nachrechnen {
    pub id: String,
    pub name: String,
    /// So viele Stellen würden nachgerechnet.
    pub stellen: usize,
}

/// Überblick für die Startseite des Trainings.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Uebersicht {
    pub heute: u32,
    pub tagesziel: u32,
    pub serie: u32,
    pub gesamt: u32,
    pub stufe: Stufe,
    /// Strittige Stellen in deinen Analysen, über die noch niemand entschieden hat.
    pub offen: usize,
    pub lernkarten_richtig: usize,
    pub lernkarten_geloest: usize,
    pub lernkarten_alle: usize,
    /// Deine Einordnungen, die als Beispiele dienen können.
    pub beispiele: usize,
    pub min_beispiele: usize,
    /// Übereinstimmung des aktiven Verfahrens mit dir, über alle aktuellen Analysen.
    pub uebereinstimmung: Option<Uebereinstimmung>,
    /// Übereinstimmung der Urteile mit deinen Beispielen mit deiner späteren Einordnung.
    pub mit_beispielen: Option<Uebereinstimmung>,
    /// Analysen, die mit deinen Beispielen nachgerechnet werden können.
    pub nachrechnen: Vec<Nachrechnen>,
}

/// Der Überblick. `kennung`: das aktive Verfahren; nur seine Analysen zählen für die
/// Übereinstimmung und können nachgerechnet werden (`sorgfalt` im Namen: nur der Sorgfaltsmodus).
pub fn uebersicht(projekte: &[Projekt], stand: &Spielstand, heute: NaiveDate, kennung: Option<&str>) -> Uebersicht {
    let mut gesehen = HashSet::new();
    let offen = aktuelle(projekte)
        .iter()
        .flat_map(|p| {
            let a = p.analyse.as_ref().expect("Analyse");
            entscheidung::offen(a).into_iter().map(move |i| a.abschnitte[i].text.trim().to_string())
        })
        .filter(|t| !stand.weiss_nicht_zu(t) && gesehen.insert(t.clone()))
        .count();
    let (uebereinstimmung, mit_beispielen) = kennung.map(|k| pruefung::ueber_alle(projekte, k)).unwrap_or_default();
    let nachrechnen = match kennung.filter(|k| k.starts_with(crate::sorgfalt::KENNUNG)) {
        Some(k) => aktuelle(projekte)
            .into_iter()
            .filter(|p| p.analyse.as_ref().is_some_and(|a| a.verfahren.kennung == k))
            .filter_map(|p| crate::sorgfalt::beispiel_lauf(projekte, p).map(|l| Nachrechnen { id: p.id.clone(), name: p.name.clone(), stellen: l.abschnitte.len() }))
            .collect(),
        None => Vec::new(),
    };
    Uebersicht {
        heute: stand.heute(heute),
        tagesziel: TAGESZIEL,
        serie: stand.serie(heute),
        gesamt: stand.gesamt,
        stufe: stand.stufe(),
        offen,
        lernkarten_richtig: stand.lernkarten.values().filter(|&&g| g).count(),
        lernkarten_geloest: stand.lernkarten.len(),
        lernkarten_alle: LERNKARTEN.len(),
        beispiele: crate::sorgfalt::beispiele_sammeln(projekte).len(),
        min_beispiele: crate::sorgfalt::MIN_BEISPIELE,
        uebereinstimmung,
        mit_beispielen,
        nachrechnen,
    }
}

#[cfg(test)]
mod tests_kartentext {
    use super::*;

    #[test]
    fn belege_passen_zum_gekuerzten_text() {
        let b = |von, bis, wort: &str| Beleg { von, bis, wort: wort.into(), richtung: Klasse::Positiv, verneint: false, gegenstand: None };
        let text = "\n  Schön ist es.\n";
        let k = im_kartentext(text, vec![b(3, 8, "Schön")]);
        let t: Vec<u16> = text.trim().encode_utf16().collect();
        assert_eq!(String::from_utf16(&t[k[0].von..k[0].bis]).unwrap(), "Schön");
        assert!(im_kartentext("Gut", vec![b(0, 9, "Gut und mehr")]).is_empty(), "über das Ende hinaus fällt weg");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::{QuellenArt, Urteil};
    use crate::sorgfalt::STRITTIG;
    use crate::{analysieren, DemoWortliste};

    fn tag(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    /// Eine Analyse mit zwei strittigen und mehreren entschiedenen Stellen.
    fn projekt() -> Projekt {
        let mut p = Projekt::neu("Kantine").unwrap();
        p.quelle_hinzufuegen(
            QuellenArt::Eingabe,
            "Umfrage",
            "Das Essen war gut. Mal sehen, ob es hilft. Die Kantine öffnet um neun. Der Kaffee war schlecht. Wer weiß das schon. Die Suppe war lecker.",
            None,
        )
        .unwrap();
        let mut a = analysieren(&p, &DemoWortliste);
        for i in [1, 4] {
            let x = &mut a.abschnitte[i];
            x.klasse = Klasse::NichtBeurteilbar;
            x.belege.clear();
            x.hinweise = vec![format!("{STRITTIG} Die beiden Modelle kommen zu verschiedenen Urteilen (neutral und negativ).")];
        }
        entscheidung::neu_zaehlen(&p, &mut a);
        p.analyse = Some(a);
        p
    }

    #[test]
    fn lernkarten_folgen_den_regeln_und_sind_eindeutig() {
        let kennungen: HashSet<&str> = LERNKARTEN.iter().map(|l| l.kennung).collect();
        assert_eq!(kennungen.len(), LERNKARTEN.len());
        for k in Klasse::BEWERTBAR {
            assert!(LERNKARTEN.iter().filter(|l| l.klasse == k).count() >= 3, "{k:?}");
        }
        assert!(LERNKARTEN.iter().all(|l| l.erklaerung.ends_with('.') && !l.text.is_empty()));
    }

    #[test]
    fn erste_runde_beginnt_mit_lernkarte_dann_strittiges_und_eine_pruefkarte() {
        let p = projekt();
        let r = runde(std::slice::from_ref(&p), &Spielstand::default(), None);
        let arten: Vec<Art> = r.iter().map(|k| k.art).collect();
        // Zwei strittige Stellen: der dritte Platz für Entscheiden fällt an eine Prüfkarte.
        assert_eq!(arten, vec![Art::Lernen, Art::Entscheiden, Art::Entscheiden, Art::Pruefen, Art::Pruefen]);
        assert_eq!(r[0].lernkarte.as_deref(), Some("pizza"));
        assert_eq!(r[1].text, "Mal sehen, ob es hilft.");
        assert_eq!(r[1].davor.as_deref(), Some("Das Essen war gut."));
        assert_eq!(r[1].danach.as_deref(), Some("Die Kantine öffnet um neun."));
        assert_eq!((r[1].projekt_name.as_deref(), r[1].quelle.as_deref()), (Some("Kantine"), Some("Umfrage")));
        let texte: HashSet<&str> = r.iter().map(|k| k.text.as_str()).collect();
        assert_eq!(texte.len(), RUNDE, "keine Stelle doppelt");
        assert!(r[3..].iter().all(|k| !["Mal sehen, ob es hilft.", "Wer weiß das schon."].contains(&k.text.as_str())));
        // Nur diese Analyse: keine Lernkarten.
        let r = runde(std::slice::from_ref(&p), &Spielstand::default(), Some(&p.id));
        assert!(r.iter().all(|k| k.art != Art::Lernen) && r.len() == RUNDE);
        // Später: Lernkarte in der Mitte.
        let stand = Spielstand { gesamt: ANFANG, ..Default::default() };
        let r = runde(std::slice::from_ref(&p), &stand, None);
        assert_eq!(r[2].art, Art::Lernen);
    }

    #[test]
    fn entscheiden_zaehlt_und_laesst_sich_zuruecknehmen() {
        let mut p = projekt();
        let mut stand = Spielstand::default();
        let heute = tag("2026-12-25");
        let karte = runde(std::slice::from_ref(&p), &stand, Some(&p.id)).remove(0);
        assert_eq!(karte.art, Art::Entscheiden);
        let a = antworten(Some(&mut p), &karte, Some(Klasse::Negativ), &mut stand, heute).unwrap();
        assert_eq!((a.art, a.app, a.gleich), (Art::Entscheiden, None, None));
        assert_eq!(a.erklaerung, "Die beiden Modelle kommen zu verschiedenen Urteilen (neutral und negativ). Deine Antwort „Kritik“ entscheidet die Stelle; in der Analyse ist sie als „von dir entschieden“ markiert.");
        let x = &p.analyse.as_ref().unwrap().abschnitte[1];
        assert_eq!((x.klasse, x.entscheid.as_ref().unwrap().von), (Klasse::Negativ, EntschiedenVon::Du));
        assert_eq!((stand.heute(heute), stand.gesamt), (1, 1));
        assert!(runde(std::slice::from_ref(&p), &stand, Some(&p.id)).iter().all(|k| k.text != karte.text), "kommt nicht wieder");
        zuruecknehmen(Some(&mut p), &karte, &mut stand, heute);
        assert_eq!(p.analyse.as_ref().unwrap().abschnitte[1].klasse, Klasse::NichtBeurteilbar);
        assert_eq!((stand.heute(heute), stand.gesamt), (0, 0));
        // „Weiß nicht“: bleibt strittig, kommt nicht wieder, zählt aber.
        let a = antworten(Some(&mut p), &karte, None, &mut stand, heute).unwrap();
        assert!(a.erklaerung.ends_with("Die Stelle bleibt strittig und kommt nicht wieder."));
        assert!(p.pruefungen.is_empty());
        assert_eq!(stand.gesamt, 1);
        assert!(runde(std::slice::from_ref(&p), &stand, Some(&p.id)).iter().all(|k| k.text != karte.text));
        assert!(!serde_json::to_string(&stand).unwrap().contains("Mal sehen"), "kein Text im Spielstand");
    }

    #[test]
    fn pruefkarte_zeigt_urteil_und_aendert_das_ergebnis_nicht() {
        let mut p = projekt();
        let mut stand = Spielstand::default();
        let karte = Karte { art: Art::Pruefen, ..analysekarte(Art::Pruefen, &p, 3) };
        assert_eq!(karte.text, "Der Kaffee war schlecht.");
        let vorher = p.analyse.as_ref().unwrap().kennzahlen.clone();
        let a = antworten(Some(&mut p), &karte, Some(Klasse::Neutral), &mut stand, tag("2026-12-25")).unwrap();
        assert_eq!((a.app, a.von, a.gleich), (Some(Klasse::Negativ), Some("verfahren"), Some(false)));
        assert_eq!(a.erklaerung, "Die App sagt „Kritik“ wegen „schlecht“. Deine Antwort zählt für die Übereinstimmung mit dir; am Ergebnis der Analyse ändert sie nichts.");
        assert_eq!(p.analyse.as_ref().unwrap().kennzahlen, vorher);
        let u = pruefung::uebereinstimmung(&p, p.analyse.as_ref().unwrap()).unwrap();
        assert_eq!((u.geprueft, u.gleich), (1, 0));
    }

    #[test]
    fn pruefkarte_mit_beispielen_misst_die_beispiele() {
        let mut p = projekt();
        let mut a = p.analyse.take().unwrap();
        let urteil = Urteil { klasse: Klasse::Neutral, belege: vec![], hinweise: vec![crate::sorgfalt::MIT_BEISPIELEN_HINWEIS.into()] };
        entscheidung::beispiele_uebernehmen(&p, &mut a, &[("Mal sehen, ob es hilft.".to_string(), Some(urteil))].into());
        p.analyse = Some(a);
        assert!(pruefbar(&p.analyse.as_ref().unwrap().abschnitte[1]), "kann Prüfkarte werden");
        assert!(entscheidung::offen(p.analyse.as_ref().unwrap()) == vec![4], "nicht mehr offen");
        let karte = analysekarte(Art::Pruefen, &p, 1);
        let mut stand = Spielstand::default();
        let a = antworten(Some(&mut p), &karte, Some(Klasse::Neutral), &mut stand, tag("2026-12-25")).unwrap();
        assert_eq!((a.von, a.gleich), (Some("beispiele"), Some(true)));
        let mb = pruefung::mit_beispielen(&p, p.analyse.as_ref().unwrap()).unwrap();
        assert_eq!((mb.geprueft, mb.gleich), (1, 1));
        assert!(pruefung::uebereinstimmung(&p, p.analyse.as_ref().unwrap()).is_none(), "keine Prüfung des Verfahrens");
    }

    #[test]
    fn lernkarte_richtig_falsch_und_wiederholung() {
        let mut stand = Spielstand::default();
        let heute = tag("2026-12-25");
        let karte = lernkarte_als_karte(&LERNKARTEN[2]);
        let a = antworten(None, &karte, Some(Klasse::Negativ), &mut stand, heute).unwrap();
        assert_eq!((a.app, a.gleich, a.von), (Some(Klasse::Positiv), Some(false), Some("regeln")));
        assert!(a.erklaerung.contains("nicht schlecht"));
        // Falsch gelöste Karten kommen nach den neuen wieder.
        let r = runde(&[], &stand, None);
        assert_eq!(r.len(), RUNDE);
        assert!(r.iter().all(|k| k.art == Art::Lernen && k.lernkarte.as_deref() != Some("nicht-schlecht")));
        for l in LERNKARTEN {
            stand.lernkarten.entry(l.kennung.into()).or_insert(true);
        }
        assert_eq!(runde(&[], &stand, None).iter().map(|k| k.lernkarte.clone().unwrap()).collect::<Vec<_>>(), vec!["nicht-schlecht".to_string()]);
        antworten(None, &karte, Some(Klasse::Positiv), &mut stand, heute).unwrap();
        assert!(runde(&[], &stand, None).is_empty(), "alles gelöst, keine Analyse: nichts zu tun");
    }

    #[test]
    fn tagesziel_serie_und_stufen() {
        let mut s = Spielstand::default();
        assert_eq!(s.stufe(), Stufe { nr: 1, name: "Neugierig", ab: 0, naechste: Some(10) });
        for (t, n) in [("2026-12-22", 5), ("2026-12-23", 6), ("2026-12-24", 5), ("2026-12-25", 2)] {
            for _ in 0..n {
                s.zaehlen(tag(t));
            }
        }
        assert_eq!(s.serie(tag("2026-12-25")), 3, "heute noch offen: bis gestern");
        for _ in 0..3 {
            s.zaehlen(tag("2026-12-25"));
        }
        assert_eq!(s.serie(tag("2026-12-25")), 4);
        assert_eq!(s.serie(tag("2026-12-27")), 0, "ein Tag ausgelassen");
        assert_eq!(s.stufe(), Stufe { nr: 2, name: "Aufmerksam", ab: 10, naechste: Some(25) }, "21 Karten");
        for _ in 0..4 {
            s.zaehlen(tag("2026-12-25"));
        }
        assert_eq!(s.stufe(), Stufe { nr: 3, name: "Spürnase", ab: 25, naechste: Some(50) });
        s.zaehlen(tag("2028-03-01"));
        assert!(!s.tage.contains_key("2026-12-22"), "alte Tage fallen weg");
        assert_eq!(Spielstand { gesamt: 9999, ..Default::default() }.stufe().naechste, None);
    }

    #[test]
    fn uebersicht_zaehlt_offenes_und_nachrechenbares() {
        let mut p = projekt();
        p.analyse.as_mut().unwrap().verfahren.kennung = "sorgfalt:x".into();
        let mut andere = Projekt::neu("Beispiele").unwrap();
        for i in 0..5 {
            andere.pruefen(&format!("Beispiel {i}"), Klasse::BEWERTBAR[i % 4]);
        }
        let stand = Spielstand::default();
        let u = uebersicht(&[p.clone(), andere.clone()], &stand, tag("2026-12-25"), Some("sorgfalt:x"));
        assert_eq!((u.offen, u.beispiele, u.tagesziel), (2, 5, TAGESZIEL));
        assert_eq!(u.nachrechnen, vec![Nachrechnen { id: p.id.clone(), name: "Kantine".into(), stellen: 2 }]);
        assert!(uebersicht(&[p, andere], &stand, tag("2026-12-25"), Some("anderes")).nachrechnen.is_empty());
    }
}
