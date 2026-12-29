//! Sorgfaltsmodus: zwei starke Sprachmodelle verschiedener Hersteller prüfen sich gegenseitig.
//!
//! Das ist genau das Stufenverfahren, das in `docs/MESSPLAN-SORGFALT.md` vorab festgelegt und in
//! `docs/REFERENZMESSUNG.md` gemessen wurde (V4 mit Gemma 4 26B-A4B als erstem und Qwen3.6
//! 35B-A3B als zweitem Modell). Je Abschnitt:
//!
//! 1. **Erste Stufe, ohne Nachdenken:** Das erste Modell liest den Abschnitt zweimal, einmal mit
//!    der Anleitung der App und einmal mit derselben Anleitung in umgekehrter Reihenfolge
//!    (Beispiele rückwärts, Klassen und Richtungen umgekehrt aufgezählt); das zweite Modell liest
//!    ihn einmal. Sagen alle drei dieselbe Klasse, gilt sie.
//! 2. **Zweite Stufe, nur wo die erste uneinig ist:** Beide Modelle denken vor der Antwort
//!    höchstens [`DENKEN`] Token nach. Sagen beide dieselbe Klasse, gilt sie; sonst bleibt der
//!    Abschnitt strittig.
//!
//! „nicht beurteilbar“ zählt als strittig, „gemischt“ als Urteil. Es gibt keine Mehrheit: Eine
//! falsche Mehrheit wird nicht zu einem Beleg. Ändert sich etwas an diesen Regeln, an der
//! Anleitung oder an den Modelldateien, ist es ein anderes Verfahren mit anderer Kennung, und die
//! Messung gilt nicht mehr.
//!
//! **Mit deinen Beispielen** (außerhalb der Messung): Bleibt ein Abschnitt strittig, können beide
//! Modelle ihn noch einmal lesen, diesmal mit deinen eigenen Einordnungen ähnlicher Abschnitte in
//! der Anleitung ([`anleitung_mit_beispielen`]). Sind sich beide danach einig, entscheidet das den
//! Abschnitt, gekennzeichnet als „mit deinen Beispielen entschieden“ ([`crate::entscheidung`]).
//! Urteile, die das gemessene Verfahren selbst getroffen hat, ändern Beispiele nie.

use crate::modell::{Klasse, Projekt, Urteil, VerfahrenInfo};
use crate::sprachmodell::{self as sm, Anfrage, ANLEITUNG, ANLEITUNG_FASSUNG};
use crate::verfahren::Bewertung;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

/// Fassung dieser Regeln; gehört zur Kennung des Verfahrens.
pub const FASSUNG: &str = "1";
/// So viele Token darf ein Modell in der zweiten Stufe höchstens nachdenken.
pub const DENKEN: u32 = 1024;
/// So viele Abschnitte rechnet der Modellprozess gleichzeitig (wie in der Messung).
pub const PLAETZE: u32 = 8;
/// Kontext des Modellprozesses in der ersten Stufe (wie in der Messung).
pub const KONTEXT_SCHNELL: u32 = 8192;
/// Kontext des Modellprozesses in der zweiten Stufe, mit Platz für die Gedanken.
pub const KONTEXT_DENKEN: u32 = 16_384;
/// Das erste Modell (Kennung im [Katalog](crate::sprachmodell::KATALOG)).
pub const ERSTES: &str = "gemma-4-26b-a4b";
/// Das zweite Modell, von einem anderen Hersteller.
pub const ZWEITES: &str = "qwen3.6-35b-a3b";
/// So heißt die Wahl in der App, wenn beide Modelle zusammen arbeiten.
pub const KENNUNG: &str = "sorgfalt";
/// Gemessene Zeit je Abschnitt im Mittel (Hauptmessung: 231 Tweets in 8¼ Stunden auf vier
/// Rechenkernen ohne Grafikkarte, acht Abschnitte gleichzeitig). Nur zur Orientierung.
pub const SEKUNDEN_JE_ABSCHNITT: u32 = 129;

/// Ein Durchgang des Verfahrens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Durchgang {
    /// Erstes Modell, Anleitung der App, ohne Nachdenken.
    Erstes,
    /// Erstes Modell, Anleitung in umgekehrter Reihenfolge, ohne Nachdenken.
    ErstesVertauscht,
    /// Zweites Modell, Anleitung der App, ohne Nachdenken.
    Zweites,
    /// Erstes Modell mit Nachdenken (zweite Stufe).
    ErstesDenken,
    /// Zweites Modell mit Nachdenken (zweite Stufe).
    ZweitesDenken,
    /// Erstes Modell mit deinen Beispielen, ohne Nachdenken (außerhalb der Messung).
    ErstesBeispiele,
    /// Zweites Modell mit deinen Beispielen, ohne Nachdenken.
    ZweitesBeispiele,
}

impl Durchgang {
    /// Die Durchgänge der ersten Stufe; das erste Modell rechnet beide in einem Prozess.
    pub const STUFE_EINS: [Durchgang; 3] = [Durchgang::Erstes, Durchgang::ErstesVertauscht, Durchgang::Zweites];
    /// Die Durchgänge der zweiten Stufe.
    pub const STUFE_ZWEI: [Durchgang; 2] = [Durchgang::ErstesDenken, Durchgang::ZweitesDenken];

    /// Rechnet das zweite Modell diesen Durchgang?
    pub fn zweites_modell(self) -> bool {
        matches!(self, Durchgang::Zweites | Durchgang::ZweitesDenken | Durchgang::ZweitesBeispiele)
    }

    /// Nachdenken in Token, oder keines.
    pub fn denken(self) -> Option<u32> {
        matches!(self, Durchgang::ErstesDenken | Durchgang::ZweitesDenken).then_some(DENKEN)
    }

    /// Kontext des Modellprozesses für diesen Durchgang.
    pub fn kontext(self) -> u32 {
        if self.denken().is_some() {
            KONTEXT_DENKEN
        } else {
            KONTEXT_SCHNELL
        }
    }

    /// Kurzname, etwa für den Zwischenspeicher.
    pub fn name(self) -> &'static str {
        match self {
            Durchgang::Erstes => "erstes",
            Durchgang::ErstesVertauscht => "erstes-vertauscht",
            Durchgang::Zweites => "zweites",
            Durchgang::ErstesDenken => "erstes-denken",
            Durchgang::ZweitesDenken => "zweites-denken",
            Durchgang::ErstesBeispiele => "erstes-beispiele",
            Durchgang::ZweitesBeispiele => "zweites-beispiele",
        }
    }

    /// Die Anleitung an das Modell.
    pub fn anleitung(self) -> String {
        if self == Durchgang::ErstesVertauscht {
            vertauscht(ANLEITUNG)
        } else {
            ANLEITUNG.to_string()
        }
    }

    /// Die Anfrage an den Modellprozess für diese Abschnitte (Kennung und Text).
    pub fn anfrage<'a>(self, abschnitte: impl IntoIterator<Item = (u64, &'a str)>) -> Anfrage {
        self.anfrage_mit(self.anleitung(), abschnitte)
    }

    /// Ebenso mit einer anderen Anleitung (mit deinen Beispielen).
    pub fn anfrage_mit<'a>(self, anleitung: String, abschnitte: impl IntoIterator<Item = (u64, &'a str)>) -> Anfrage {
        let mut a = sm::anfrage(abschnitte);
        a.anleitung = anleitung;
        a.denken = self.denken();
        a
    }
}

/// Die Anleitung mit vertauschter Reihenfolge: Beispiele rückwärts, Klassen und Richtungen in
/// umgekehrter Reihenfolge. Inhalt und Regeln bleiben gleich. Ein Urteil, das von der
/// Reihenfolge abhängt, ist nicht belastbar.
///
/// # Panics
/// Wenn sich die Anleitung so geändert hat, dass die Vertauschung nicht mehr passt (ein Test
/// prüft das).
pub fn vertauscht(anleitung: &str) -> String {
    let (kopf, beispiele) = anleitung.split_once("Beispiele:\n").expect("Anleitung hat Beispiele");
    let zeilen: Vec<&str> = beispiele.lines().collect();
    assert!(zeilen.len().is_multiple_of(2), "Beispiele sind Paare aus Abschnitt und Antwort");
    let paare: Vec<String> = zeilen.chunks(2).rev().map(|p| format!("{}\n{}", p[0], p[1])).collect();
    let alt_klasse = r#"klasse: "positiv", "negativ", "gemischt" (beides), "neutral" (kein Urteil) oder "nicht_beurteilbar" (unverständlich, abgebrochen oder ohne Aussage)."#;
    let neu_klasse = r#"klasse: "nicht_beurteilbar" (unverständlich, abgebrochen oder ohne Aussage), "neutral" (kein Urteil), "gemischt" (beides), "negativ" oder "positiv"."#;
    let alt_richtung = r#"- richtung: "positiv" oder "negativ"."#;
    let neu_richtung = r#"- richtung: "negativ" oder "positiv"."#;
    assert!(kopf.contains(alt_klasse) && kopf.contains(alt_richtung), "Anleitung geändert: Vertauschung anpassen");
    format!("{}Beispiele:\n{}", kopf.replace(alt_klasse, neu_klasse).replace(alt_richtung, neu_richtung), paare.join("\n"))
}

/// Das gemeinsame Urteil mehrerer Durchgänge: alle gleich und kein „nicht beurteilbar“, sonst
/// strittig (`None`).
pub fn urteil(klassen: &[Klasse]) -> Option<Klasse> {
    let erste = *klassen.first()?;
    (erste != Klasse::NichtBeurteilbar && klassen.iter().all(|k| *k == erste)).then_some(erste)
}

/// Braucht der Abschnitt nach der ersten Stufe die zweite?
pub fn strittig(stufe_eins: [&Bewertung; 3]) -> bool {
    urteil(&stufe_eins.map(|b| b.klasse)).is_none()
}

/// Hinweis bei Abschnitten, die erst nach Nachdenken entschieden wurden.
pub const ABGEWOGEN: &str = "Abgewogen: Die schnellen Durchgänge waren sich uneinig; nach Nachdenken kamen beide Modelle zum selben Urteil.";

/// Die Bewertung eines Abschnitts aus seinen Durchgängen. Belege und Hinweise stammen aus dem
/// ersten Durchgang der Stufe, die entschieden hat (erstes Modell); ist der Abschnitt strittig,
/// gibt es keine Belege, und der Hinweis nennt die Urteile beider Modelle.
pub fn entscheiden(stufe_eins: [&Bewertung; 3], stufe_zwei: Option<[&Bewertung; 2]>) -> Bewertung {
    if urteil(&stufe_eins.map(|b| b.klasse)).is_some() {
        return stufe_eins[0].clone();
    }
    let Some(zwei) = stufe_zwei else {
        return strittig_bewertung(stufe_eins[0].klasse, stufe_eins[2].klasse);
    };
    if urteil(&zwei.map(|b| b.klasse)).is_some() {
        let mut b = zwei[0].clone();
        b.hinweise.push(ABGEWOGEN.into());
        return b;
    }
    strittig_bewertung(zwei[0].klasse, zwei[1].klasse)
}

/// So beginnt der Hinweis an jedem strittigen Abschnitt.
pub const STRITTIG: &str = "Strittig:";

/// Wie viele Abschnitte einer Analyse strittig blieben (nur im Sorgfaltsmodus mehr als 0).
pub fn strittige(a: &crate::modell::Analyse) -> usize {
    a.abschnitte.iter().filter(|x| x.klasse == Klasse::NichtBeurteilbar && x.hinweise.iter().any(|h| h.starts_with(STRITTIG))).count()
}

/// Wie viele davon strittig sind, weil die Modelle verschieden urteilten (und nicht, weil beide
/// den Abschnitt für nicht beurteilbar hielten).
pub fn uneinige(a: &crate::modell::Analyse) -> usize {
    a.abschnitte
        .iter()
        .filter(|x| {
            x.klasse == Klasse::NichtBeurteilbar && x.hinweise.iter().any(|h| h.starts_with(STRITTIG) && !h.ends_with(BEIDE_OHNE_URTEIL) && !h.ends_with(BEIDE_OHNE_URTEIL_ALT))
        })
        .count()
}

/// So endet der Hinweis, wenn beide Modelle „nicht beurteilbar“ sagten.
const BEIDE_OHNE_URTEIL: &str = "Keines der beiden Modelle konnte die Textstelle einordnen.";
/// Derselbe Hinweis in Analysen vor Fassung 0.14.
const BEIDE_OHNE_URTEIL_ALT: &str = "Keines der beiden Modelle konnte den Abschnitt beurteilen.";

fn strittig_bewertung(erstes: Klasse, zweites: Klasse) -> Bewertung {
    let hinweis = if erstes == zweites {
        // Beide „nicht beurteilbar“.
        format!("{STRITTIG} {BEIDE_OHNE_URTEIL}")
    } else {
        format!("{STRITTIG} Die beiden Modelle kommen zu verschiedenen Urteilen ({} und {}).", erstes.anzeige(), zweites.anzeige())
    };
    Bewertung { klasse: Klasse::NichtBeurteilbar, belege: Vec::new(), hinweise: vec![hinweis] }
}

// ---------------------------------------------------------------------------------------------
// Mit deinen Beispielen

/// Ab so vielen eigenen Einordnungen lesen die Modelle sie bei strittigen Abschnitten mit.
pub const MIN_BEISPIELE: usize = 5;
/// Höchstens so viele Beispiele je Lauf.
pub const MAX_BEISPIELE: usize = 8;
/// Höchstens so viele Beispiele derselben Klasse, damit keine Klasse die Anleitung beherrscht.
const JE_KLASSE: usize = 3;
/// Längstes Beispiel in Zeichen; längere werden gekürzt.
const BEISPIEL_MAX_ZEICHEN: usize = 300;

/// So beginnt die Ergänzung der Anleitung um deine Beispiele.
const BEISPIELE_KOPF: &str = "So hat die Person, für die du arbeitest, ähnliche Abschnitte eingeordnet. Halte dich bei der klasse an ihren Maßstab, wenn ein Abschnitt vergleichbar ist; die Regeln oben gelten weiter. Übernimm aus diesen Abschnitten keine Wörter als Beleg.";

/// Der Hinweis an einem Abschnitt, den beide Modelle mit deinen Beispielen gleich einordnen.
pub const MIT_BEISPIELEN_HINWEIS: &str =
    "Mit deinen Beispielen entschieden: Ohne Beispiele blieben die Modelle uneinig; nachdem sie gelesen hatten, wie du ähnliche Stellen einordnest, kamen beide zum selben Urteil.";

/// Eine deiner Einordnungen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beispiel {
    pub text: String,
    pub klasse: Klasse,
}

/// Deine Einordnungen aus allen Analysen, die neueste zuerst; je Text einmal (die neueste), ohne
/// „nicht beurteilbar“ (das sagt nichts über deinen Maßstab).
pub fn beispiele_sammeln(projekte: &[Projekt]) -> Vec<Beispiel> {
    let mut alle: Vec<&crate::modell::Pruefung> = projekte.iter().flat_map(|p| &p.pruefungen).filter(|x| x.klasse != Klasse::NichtBeurteilbar).collect();
    alle.sort_by(|a, b| b.zeit.cmp(&a.zeit).then_with(|| a.text.cmp(&b.text)));
    let mut gesehen = HashSet::new();
    alle.into_iter().filter(|x| gesehen.insert(x.text.trim())).map(|x| Beispiel { text: x.text.trim().to_string(), klasse: x.klasse }).collect()
}

/// Wörter für den Vergleich: klein geschrieben, ab vier Buchstaben.
fn woerter(t: &str) -> HashSet<String> {
    t.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() >= 4).map(str::to_lowercase).collect()
}

/// Anteil gemeinsamer Wörter (Jaccard).
fn aehnlichkeit(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let gemeinsam = a.intersection(b).count();
    if gemeinsam == 0 {
        return 0.0;
    }
    gemeinsam as f64 / (a.len() + b.len() - gemeinsam) as f64
}

/// Wählt höchstens [`MAX_BEISPIELE`] Beispiele für diese Abschnitte: die ähnlichsten zuerst (bei
/// Gleichstand die neueren), höchstens [`JE_KLASSE`] je Klasse. Ein Beispiel mit demselben Text
/// wie einer der Abschnitte fällt weg: Kein Abschnitt entscheidet über sich selbst.
pub fn beispiele_waehlen(alle: &[Beispiel], abschnitte: &[&str]) -> Vec<Beispiel> {
    let selbst: HashSet<&str> = abschnitte.iter().map(|t| t.trim()).collect();
    let ziele: Vec<HashSet<String>> = abschnitte.iter().map(|t| woerter(t)).collect();
    let mut kandidaten: Vec<(f64, usize)> = alle
        .iter()
        .enumerate()
        .filter(|(_, b)| !selbst.contains(b.text.trim()))
        .map(|(i, b)| {
            let w = woerter(&b.text);
            (ziele.iter().map(|z| aehnlichkeit(&w, z)).fold(0.0, f64::max), i)
        })
        .collect();
    kandidaten.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut je: HashMap<Klasse, usize> = HashMap::new();
    let mut aus = Vec::new();
    for (_, i) in kandidaten {
        let n = je.entry(alle[i].klasse).or_default();
        if *n < JE_KLASSE {
            *n += 1;
            aus.push(alle[i].clone());
            if aus.len() == MAX_BEISPIELE {
                break;
            }
        }
    }
    aus
}

/// Die Klasse so, wie die Antwort des Modells sie schreibt.
fn klasse_json(k: Klasse) -> &'static str {
    match k {
        Klasse::NichtBeurteilbar => "nicht_beurteilbar",
        k => k.name(),
    }
}

/// Die Anleitung der App, ergänzt um deine Beispiele (nur die Klasse, keine Belege).
pub fn anleitung_mit_beispielen(beispiele: &[Beispiel]) -> String {
    let mut s = format!("{ANLEITUNG}\n\n{BEISPIELE_KOPF}\n");
    for b in beispiele {
        let mut t: String = b.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.chars().count() > BEISPIEL_MAX_ZEICHEN {
            t = format!("{} …", t.chars().take(BEISPIEL_MAX_ZEICHEN).collect::<String>().trim_end());
        }
        let _ = write!(s, "Abschnitt: {t}\nklasse: \"{}\"\n", klasse_json(b.klasse));
    }
    s.trim_end().to_string()
}

/// Das Urteil mit deinen Beispielen: Beide Modelle nennen dieselbe Klasse (nicht „nicht
/// beurteilbar“), sonst bleibt der Abschnitt strittig (`None`). Belege und Hinweise stammen vom
/// ersten Modell.
pub fn urteil_mit_beispielen(erstes: &Bewertung, zweites: &Bewertung) -> Option<Urteil> {
    let klasse = urteil(&[erstes.klasse, zweites.klasse])?;
    let mut hinweise: Vec<String> = erstes.hinweise.clone();
    hinweise.push(MIT_BEISPIELEN_HINWEIS.into());
    Some(Urteil { klasse, belege: erstes.belege.clone(), hinweise })
}

/// Ein Lauf mit deinen Beispielen über eine Analyse.
#[derive(Clone, Debug, PartialEq)]
pub struct BeispielLauf {
    /// Die Texte der Abschnitte, die strittig blieben und über die du nicht selbst entschieden
    /// hast, je Text einmal.
    pub abschnitte: Vec<String>,
    /// Die Anleitung mit den gewählten Beispielen.
    pub anleitung: String,
    /// Prüfsumme der Anleitung: Ist sie seit dem letzten Lauf gleich, gibt es nichts Neues.
    pub stand: String,
    /// So viele Beispiele liest das Modell mit.
    pub beispiele: usize,
}

/// Was ein Lauf mit deinen Beispielen über die Analyse von `p` rechnen würde; `None`, wenn es
/// nichts zu tun gibt (nichts strittig, zu wenige Beispiele oder dieselben Beispiele wie beim
/// letzten Lauf). `projekte` sind alle Analysen, aus denen deine Beispiele stammen.
pub fn beispiel_lauf(projekte: &[Projekt], p: &Projekt) -> Option<BeispielLauf> {
    use crate::modell::EntschiedenVon;
    let a = p.analyse.as_ref()?;
    let mut gesehen = HashSet::new();
    let abschnitte: Vec<String> = a
        .abschnitte
        .iter()
        .filter(|x| crate::entscheidung::strittig_beim_verfahren(x) && x.entscheid.as_ref().is_none_or(|e| e.von != EntschiedenVon::Du))
        .map(|x| x.text.trim().to_string())
        .filter(|t| gesehen.insert(t.clone()))
        .collect();
    if abschnitte.is_empty() {
        return None;
    }
    let texte: Vec<&str> = abschnitte.iter().map(String::as_str).collect();
    let gewaehlt = beispiele_waehlen(&beispiele_sammeln(projekte), &texte);
    if gewaehlt.len() < MIN_BEISPIELE {
        return None;
    }
    let anleitung = anleitung_mit_beispielen(&gewaehlt);
    let stand = {
        use sha2::{Digest, Sha256};
        hex::encode(Sha256::digest(anleitung.as_bytes()))[..16].to_string()
    };
    if a.beispiele.as_deref() == Some(stand.as_str()) {
        return None;
    }
    Some(BeispielLauf { abschnitte, anleitung, stand, beispiele: gewaehlt.len() })
}

/// Kennung des Verfahrens mit diesen beiden Modelldateien, der aktuellen Anleitung und diesen
/// Regeln. Ändert sich eines davon, ist es ein anderes Verfahren.
pub fn verfahren_kennung(sha_erstes: &str, sha_zweites: &str) -> String {
    format!("sorgfalt:{}+{}:{ANLEITUNG_FASSUNG}:{FASSUNG}", kurz(sha_erstes), kurz(sha_zweites))
}

fn kurz(sha: &str) -> &str {
    &sha[..sha.len().min(12)]
}

/// Beschreibung des Verfahrens für Analyse und Bericht, mit der Messung, wenn es eine gibt.
pub fn verfahren_info(erstes: (&str, &str), zweites: (&str, &str)) -> VerfahrenInfo {
    let ((name_a, sha_a), (name_b, sha_b)) = (erstes, zweites);
    crate::referenz::anwenden(VerfahrenInfo {
        kennung: verfahren_kennung(sha_a, sha_b),
        name: format!("Sorgfaltsmodus ({name_a} und {name_b}, lokal)"),
        fassung: format!("Anleitung {ANLEITUNG_FASSUNG}, Sorgfalt {FASSUNG}, Modelldateien {} und {}", kurz(sha_a), kurz(sha_b)),
        beschreibung: format!(
            "Zwei Sprachmodelle verschiedener Hersteller auf diesem Rechner prüfen sich gegenseitig. Zuerst liest {name_a} jede Textstelle zweimal, einmal mit der Anleitung und einmal mit derselben Anleitung in umgekehrter Reihenfolge, und {name_b} liest sie einmal; gewählt wird dabei stets das wahrscheinlichste Wort. Sagen alle drei dieselbe Klasse, gilt sie. Sonst denken beide Modelle vor der Antwort nach (höchstens {DENKEN} Token, Temperatur 0,6 mit festem Startwert je Textstelle); sagen sie dann dieselbe Klasse, gilt sie, sonst bleibt die Textstelle strittig und zählt als nicht einordenbar. Eine Mehrheit gibt es nicht. Jedes Modell nennt jede Wertung mit Thema, Richtung und wörtlichem Beleg; eine Wertung zählt nur, wenn ihr Beleg in der Textstelle steht, und die Klasse folgt aus den geprüften Belegen. Gleiche Textstellen werden einmal bewertet; wer dieselben Quellen erneut analysiert, erhält dasselbe Ergebnis, weil unveränderte Textstellen übernommen werden. Prüfsummen der Modelldateien (SHA-256): {sha_a} und {sha_b}."
        ),
        belastbar: false,
        hinweis: "Bewertet im Sorgfaltsmodus, dessen Genauigkeit für diese Texte nicht gemessen ist. Wer im Training eine Stichprobe abgleicht, findet die Übereinstimmung danach im Bericht.".into(),
        gegenstaende_genannt: true,
        vorlaeufig: false,
        referenz: None,
        weitere_referenzen: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::Beleg;

    fn b(k: Klasse) -> Bewertung {
        Bewertung { klasse: k, belege: Vec::new(), hinweise: Vec::new() }
    }

    #[test]
    fn urteil_nur_bei_einigkeit() {
        use Klasse::*;
        assert_eq!(urteil(&[Positiv, Positiv, Positiv]), Some(Positiv));
        assert_eq!(urteil(&[Gemischt, Gemischt]), Some(Gemischt));
        assert_eq!(urteil(&[Positiv, Positiv, Neutral]), None);
        assert_eq!(urteil(&[NichtBeurteilbar, NichtBeurteilbar, NichtBeurteilbar]), None);
        assert_eq!(urteil(&[]), None);
    }

    #[test]
    fn erste_stufe_entscheidet_wenn_einig() {
        let mut a = b(Klasse::Negativ);
        a.belege.push(Beleg { von: 0, bis: 4, wort: "kalt".into(), richtung: Klasse::Negativ, verneint: false, gegenstand: Some("Kaffee".into()) });
        let (x, y) = (b(Klasse::Negativ), b(Klasse::Negativ));
        assert!(!strittig([&a, &x, &y]));
        let e = entscheiden([&a, &x, &y], None);
        assert_eq!(e, a);
    }

    #[test]
    fn zweite_stufe_entscheidet_oder_strittig() {
        let (a, x, y) = (b(Klasse::Positiv), b(Klasse::Positiv), b(Klasse::Neutral));
        assert!(strittig([&a, &x, &y]));
        let (p, q) = (b(Klasse::Neutral), b(Klasse::Neutral));
        let e = entscheiden([&a, &x, &y], Some([&p, &q]));
        assert_eq!(e.klasse, Klasse::Neutral);
        assert_eq!(e.hinweise, vec![ABGEWOGEN.to_string()]);
        let r = b(Klasse::Negativ);
        let e = entscheiden([&a, &x, &y], Some([&p, &r]));
        assert_eq!(e.klasse, Klasse::NichtBeurteilbar);
        assert!(e.belege.is_empty());
        assert!(e.hinweise[0].contains("neutral und Kritik"), "{:?}", e.hinweise);
        // Ohne zweite Stufe (etwa abgebrochen): strittig.
        assert_eq!(entscheiden([&a, &x, &y], None).klasse, Klasse::NichtBeurteilbar);
    }

    #[test]
    fn vertauschte_anleitung_hat_dieselben_teile() {
        let v = vertauscht(ANLEITUNG);
        assert_ne!(v, ANLEITUNG);
        assert_eq!(v.len(), ANLEITUNG.len());
        let mut a: Vec<&str> = ANLEITUNG.lines().collect();
        let mut b: Vec<&str> = v.lines().collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_ne!(a, b, "Klassen und Richtungen sind umgekehrt aufgezählt");
        assert!(v.ends_with(ANLEITUNG.split("Beispiele:\n").nth(1).unwrap().lines().take(2).collect::<Vec<_>>().join("\n").as_str()));
    }

    #[test]
    fn durchgaenge_wie_gemessen() {
        assert_eq!(Durchgang::Erstes.kontext(), 8192);
        assert_eq!(Durchgang::ZweitesDenken.kontext(), 16_384);
        assert_eq!(Durchgang::ZweitesDenken.denken(), Some(1024));
        assert!(Durchgang::Zweites.zweites_modell() && !Durchgang::ErstesDenken.zweites_modell());
        let a = Durchgang::ErstesVertauscht.anfrage([(1, "Gut.")]);
        assert_eq!(a.anleitung, vertauscht(ANLEITUNG));
        assert_eq!(a.denken, None);
        assert_eq!(verfahren_kennung(&"a".repeat(64), &"b".repeat(64)), format!("sorgfalt:{}+{}:{ANLEITUNG_FASSUNG}:1", "a".repeat(12), "b".repeat(12)));
    }

    fn bsp(text: &str, klasse: Klasse) -> Beispiel {
        Beispiel { text: text.into(), klasse }
    }

    #[test]
    fn beispiele_sind_deine_neuesten_einordnungen_ohne_nicht_beurteilbar() {
        let mut p = Projekt::neu("A").unwrap();
        p.pruefen("Der Bus kam pünktlich.", Klasse::Positiv);
        p.pruefen("Was soll das?", Klasse::NichtBeurteilbar);
        let mut q = Projekt::neu("B").unwrap();
        q.pruefen("  Der Bus kam pünktlich. ", Klasse::Neutral); // später: gilt
        let alle = beispiele_sammeln(&[p, q]);
        assert_eq!(alle, vec![bsp("Der Bus kam pünktlich.", Klasse::Neutral)]);
    }

    #[test]
    fn aehnlichste_beispiele_zuerst_hoechstens_drei_je_klasse_nie_der_abschnitt_selbst() {
        let mut alle = vec![bsp("Die Kantine schließt früher.", Klasse::Neutral), bsp("Das Wetter war schön.", Klasse::Positiv)];
        for i in 0..5 {
            alle.push(bsp(&format!("Die Kantine ist teuer, Nummer {i}."), Klasse::Negativ));
        }
        alle.push(bsp("Die Kantine kocht wieder gut.", Klasse::Positiv));
        let gewaehlt = beispiele_waehlen(&alle, &["Die Kantine kocht wieder gut.", "Kantine teuer?"]);
        assert!(!gewaehlt.iter().any(|b| b.text == "Die Kantine kocht wieder gut."), "nie der Abschnitt selbst");
        assert_eq!(gewaehlt.iter().filter(|b| b.klasse == Klasse::Negativ).count(), JE_KLASSE);
        assert_eq!(gewaehlt[0].text, "Die Kantine ist teuer, Nummer 0.", "ähnlichste zuerst, bei Gleichstand die neuere");
        assert_eq!(gewaehlt.len(), 5);
        assert_eq!(gewaehlt.last().unwrap().text, "Das Wetter war schön.", "unähnliche zuletzt");
        let viele: Vec<Beispiel> = (0..20).map(|i| bsp(&format!("Satz {i}"), Klasse::BEWERTBAR[i % 4])).collect();
        assert_eq!(beispiele_waehlen(&viele, &["x"]).len(), MAX_BEISPIELE);
    }

    #[test]
    fn anleitung_mit_beispielen_haengt_klassen_an() {
        let a = anleitung_mit_beispielen(&[bsp("Na  super,\nwieder zu.", Klasse::Negativ), bsp(&"x".repeat(400), Klasse::NichtBeurteilbar)]);
        assert!(a.starts_with(ANLEITUNG));
        assert!(a.contains("\n\nSo hat die Person, für die du arbeitest, ähnliche Abschnitte eingeordnet."));
        assert!(a.contains("Abschnitt: Na super, wieder zu.\nklasse: \"negativ\"\n"));
        assert!(a.ends_with(&format!("Abschnitt: {} …\nklasse: \"nicht_beurteilbar\"", "x".repeat(BEISPIEL_MAX_ZEICHEN))));
        let d = Durchgang::ZweitesBeispiele;
        assert!(d.zweites_modell() && d.denken().is_none() && d.kontext() == KONTEXT_SCHNELL);
        assert_eq!(d.anfrage_mit(a.clone(), [(1, "Text")]).anleitung, a);
    }

    #[test]
    fn mit_beispielen_entscheidet_nur_einigkeit() {
        let mut eins = b(Klasse::Negativ);
        eins.hinweise = vec!["Ironie möglich".into()];
        let u = urteil_mit_beispielen(&eins, &b(Klasse::Negativ)).unwrap();
        assert_eq!(u.klasse, Klasse::Negativ);
        assert_eq!(u.belege, eins.belege);
        assert_eq!(u.hinweise, vec!["Ironie möglich".to_string(), MIT_BEISPIELEN_HINWEIS.to_string()]);
        assert!(MIT_BEISPIELEN_HINWEIS.starts_with(crate::entscheidung::MIT_BEISPIELEN));
        assert_eq!(urteil_mit_beispielen(&b(Klasse::Negativ), &b(Klasse::Neutral)), None);
        assert_eq!(urteil_mit_beispielen(&b(Klasse::NichtBeurteilbar), &b(Klasse::NichtBeurteilbar)), None);
    }

    #[test]
    fn beispiel_lauf_nur_mit_genug_beispielen_und_nur_einmal_je_stand() {
        use crate::modell::QuellenArt;
        let mut p = Projekt::neu("Lauf").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "A", "Gut so. Mal sehen. Mal sehen. Wer weiß.", None).unwrap();
        let mut a = crate::analysieren(&p, &crate::DemoWortliste);
        for x in &mut a.abschnitte[1..] {
            x.klasse = Klasse::NichtBeurteilbar;
            x.hinweise = vec![format!("{STRITTIG} Die beiden Modelle kommen zu verschiedenen Urteilen (neutral und negativ).")];
        }
        p.analyse = Some(a);
        let mut andere = Projekt::neu("Beispiele").unwrap();
        for i in 0..4 {
            andere.pruefen(&format!("Beispiel Nummer {i}"), Klasse::BEWERTBAR[i]);
        }
        assert_eq!(beispiel_lauf(&[andere.clone()], &p), None, "vier Beispiele reichen nicht");
        andere.pruefen("Wer weiß das schon", Klasse::Neutral);
        let lauf = beispiel_lauf(&[andere.clone()], &p).unwrap();
        assert_eq!(lauf.abschnitte, vec!["Mal sehen.".to_string(), "Wer weiß.".to_string()], "je Text einmal");
        assert_eq!((lauf.beispiele, lauf.stand.len()), (5, 16));
        // Du entscheidest selbst: Dieser Abschnitt fällt aus dem Lauf.
        p.pruefen("Wer weiß.", Klasse::Neutral);
        let mut a = p.analyse.take().unwrap();
        crate::entscheidung::anwenden(&p, &mut a);
        p.analyse = Some(a);
        let lauf = beispiel_lauf(&[andere.clone()], &p).unwrap();
        assert_eq!(lauf.abschnitte, vec!["Mal sehen.".to_string()]);
        // Schon mit genau diesen Beispielen gerechnet: nichts zu tun.
        p.analyse.as_mut().unwrap().beispiele = Some(lauf.stand.clone());
        assert_eq!(beispiel_lauf(&[andere], &p), None);
    }
}
