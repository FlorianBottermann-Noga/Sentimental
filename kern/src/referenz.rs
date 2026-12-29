//! Referenzmessung: die Güte eines Verfahrens an Texten mit bekannter Bewertung.
//!
//! Die App bringt für ihre Verfahren Messungen mit. So nennt jede Analyse von Anfang an ihre
//! Güte, ohne dass jemand erst Abschnitte von Hand bewertet. Gemessen wird bei der Entwicklung
//! an frei lizenzierten Datensätzen (`kern/examples/sorgfalt_messen.rs` für den Sorgfaltsmodus,
//! `kern/examples/referenz_messen.rs` für die früheren Einzelmodelle); die Ergebnisse liegen in
//! `kern/daten/referenz/`. Die erste Messung eines Verfahrens ist seine Hauptmessung: Nur sie
//! entscheidet, wie weit seine Ergebnisse tragen. Die weiteren stehen zum Vergleich in App und
//! Bericht. Welche Messung warum entscheidet, steht in `docs/REFERENZMESSUNG.md`. Eigene
//! Modelldateien haben keine Messung und bleiben Vorschau.
//!
//! Eine Messung gilt nur für genau das Verfahren, an dem sie entstanden ist: Die Kennung enthält
//! die Prüfsummen der Modelldateien und die Fassung der Anleitung. Ändert sich eines davon, fällt
//! die Messung weg, bis neu gemessen ist. Ein Test sorgt dafür, dass das nicht unbemerkt passiert.
//! Die Stufe (belastbar, vorläufig, Vorschau) folgt allein aus [`guete::stufe`].

use crate::guete::{self, Guete, Stufe};
use crate::modell::{Klasse, VerfahrenInfo};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Die mitgelieferten Messungen (JSON), je Verfahren die Hauptmessung zuerst: der
/// Sorgfaltsmodus, dann die früheren Einzelmodelle (für ältere Analysen und geladene Dateien).
pub const MESSUNGEN: &[&str] = &[
    include_str!("../daten/referenz/sorgfalt/potts-konsens.json"),
    include_str!("../daten/referenz/qwen3-4b-q4km/potts-meinungen.json"),
    include_str!("../daten/referenz/qwen3-4b-q4km/potts.json"),
    include_str!("../daten/referenz/qwen3-4b-q4km/germeval2017.json"),
    include_str!("../daten/referenz/gemma-4-e4b-q4/potts-meinungen.json"),
    include_str!("../daten/referenz/ministral-3-3b-q4km/potts-meinungen.json"),
    include_str!("../daten/referenz/qwen3-8b-q4km/potts-meinungen.json"),
    include_str!("../daten/referenz/ministral-3-8b-q4km/potts-meinungen.json"),
    include_str!("../daten/referenz/gemma-4-12b-q4/potts-meinungen.json"),
];

/// Eine Messung an einem Datensatz mit bekannter Bewertung.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Referenzmessung {
    /// Kennung des gemessenen Verfahrens.
    pub verfahren: String,
    /// Name des Datensatzes, wie er im Bericht steht.
    pub datensatz: String,
    /// Welche Texte der Datensatz enthält (für den Hinweis, dass andere Texte abweichen können).
    pub textsorte: String,
    pub urheber: String,
    pub lizenz: String,
    pub adresse: String,
    /// Die gelesenen Dateien mit Prüfsumme, damit sich die Messung wiederholen lässt.
    pub dateien: Vec<Datei>,
    /// Wie die Texte ausgewählt wurden, als Satz.
    pub auswahl: String,
    /// Wie die Bewertungen des Datensatzes zu dem passen, was die App bewertet, als Satz.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub einordnung: String,
    /// Datum der Messung (JJJJ-MM-TT).
    pub gemessen_am: String,
    /// Je Klasse des Datensatzes: wie oft das Verfahren welche Klasse sagte.
    pub verwechslung: Vec<Verwechslung>,
    /// Die Güte. Mit [`ohne_strittige`](Self::ohne_strittige) nur an den entschiedenen Texten.
    pub guete: Guete,
    /// Lässt das Verfahren strittige Texte offen (in der Verwechslung „nicht beurteilbar“)? Dann
    /// zählt die Güte nur die übrigen, und die Abdeckung sagt, wie viele das sind. Sonst ist
    /// „nicht beurteilbar“ ein Fehler wie jede falsche Klasse.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ohne_strittige: bool,
}

impl Referenzmessung {
    /// Alle gemessenen Texte, auch strittige.
    pub fn gesamt(&self) -> usize {
        self.verwechslung.iter().map(|v| v.gesagt.values().sum::<usize>()).sum()
    }

    /// Anteil der Texte, zu denen das Verfahren ein Urteil hat.
    pub fn abdeckung(&self) -> f64 {
        let n = self.gesamt();
        if n == 0 {
            0.0
        } else {
            self.guete.anzahl as f64 / n as f64
        }
    }

    /// Wie weit Ergebnisse des Verfahrens tragen.
    pub fn stufe(&self) -> Stufe {
        guete::stufe(&self.guete, self.abdeckung())
    }

    /// Warum die Messung das Ziel verfehlt; `None`, wenn sie belastbar ist.
    pub fn grund(&self) -> Option<String> {
        guete::grund(&self.guete, self.abdeckung())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Datei {
    pub name: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verwechslung {
    pub klasse: Klasse,
    pub gesagt: BTreeMap<Klasse, usize>,
}

/// Alle mitgelieferten Messungen, je Modell die Hauptmessung zuerst.
///
/// # Panics
/// Wenn eine Datei kein gültiges JSON ist (ein Test prüft das).
pub fn messungen() -> Vec<Referenzmessung> {
    static GELESEN: std::sync::LazyLock<Vec<Referenzmessung>> =
        std::sync::LazyLock::new(|| MESSUNGEN.iter().map(|m| serde_json::from_str(m).expect("Referenzmessung ist gültiges JSON")).collect());
    GELESEN.clone()
}

/// Die Hauptmessung für genau dieses Verfahren, wenn es eine gibt.
pub fn fuer(kennung: &str) -> Option<Referenzmessung> {
    messungen().into_iter().find(|m| m.verfahren == kennung)
}

/// Die weiteren Messungen für genau dieses Verfahren (zum Vergleich).
pub fn weitere_fuer(kennung: &str) -> Vec<Referenzmessung> {
    messungen().into_iter().filter(|m| m.verfahren == kennung).skip(1).collect()
}

/// Die Güte eines Verfahrens kurz, für die Auswahl in der App.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kurzguete {
    /// Übereinstimmung mit den Fachleuten an den entschiedenen Texten, mit 95-%-Intervall.
    pub trefferquote: f64,
    pub unten: f64,
    pub oben: f64,
    /// Anteil der Texte mit Urteil (1 bei Verfahren, die immer urteilen).
    pub abdeckung: f64,
    pub stufe: Stufe,
    /// Wie viele Texte entschieden und wie viele gemessen wurden, und woran.
    pub anzahl: usize,
    pub gesamt: usize,
    pub datensatz: String,
    /// Gesetzt, wenn das Verfahren Lob, Kritik oder sachliche Texte oft nicht erkennt (F1 dieser
    /// Klasse unter [`guete::SCHWACH_F1`]): Dann fehlen wertende Wörter in Wortwolke und
    /// Bericht, oder der Bericht zeigt zu wenig Neutrales.
    pub schwaeche: Option<String>,
}

/// Die Güte eines Verfahrens aus seiner Hauptmessung; `None`, wenn es keine gibt.
pub fn kurz(kennung: &str) -> Option<Kurzguete> {
    let m = fuer(kennung)?;
    let f1 = |k: Klasse| m.guete.je_klasse.iter().find(|x| x.klasse == k).map_or(0.0, |x| x.f1);
    let schwach = |k: Klasse| f1(k) < guete::SCHWACH_F1;
    let wertend = match (schwach(Klasse::Positiv), schwach(Klasse::Negativ)) {
        (true, true) => Some("Erkennt Lob und Kritik oft nicht; Wortwolke und Bericht zeigen dann kaum wertende Wörter."),
        (true, false) => Some("Erkennt Lob oft nicht; Wortwolke und Bericht zeigen dann weniger lobende Wörter."),
        (false, true) => Some("Erkennt Kritik oft nicht; Wortwolke und Bericht zeigen dann weniger kritische Wörter."),
        (false, false) => None,
    };
    let sachlich = schwach(Klasse::Neutral).then_some("Erkennt sachliche Texte oft nicht als neutral; der Bericht zeigt dann zu wenig Neutrales.");
    let schwaeche = match (wertend, sachlich) {
        (Some(a), Some(b)) => Some(format!("{a} {b}")),
        (a, b) => a.or(b).map(String::from),
    };
    Some(Kurzguete {
        trefferquote: m.guete.genauigkeit,
        unten: m.guete.genauigkeit_unten,
        oben: m.guete.genauigkeit_oben,
        abdeckung: m.abdeckung(),
        stufe: m.stufe(),
        anzahl: m.guete.anzahl,
        gesamt: m.gesamt(),
        datensatz: m.datensatz.clone(),
        schwaeche,
    })
}

/// Setzt Stufe und Hinweis eines Verfahrens nach seiner Messung.
fn einstufen(info: &mut VerfahrenInfo, m: &Referenzmessung, vorne: &str) {
    let stufe = m.stufe();
    info.belastbar = stufe == Stufe::Belastbar;
    info.vorlaeufig = stufe == Stufe::Vorlaeufig;
    // Der Datensatz trägt oft schon eine Klammer („PotTS (Konsens)“); die Textsorte folgt deshalb
    // nach einem Komma statt in einer zweiten Klammer.
    let wo = format!("{vorne}{}, {}", m.datensatz, m.textsorte);
    info.hinweis = match (stufe, m.grund()) {
        (Stufe::Belastbar, _) | (_, None) => {
            format!("{wo}; bei anderen Textsorten kann die Güte abweichen. Wer will, gleicht im Training eine Stichprobe der eigenen Texte ab.")
        }
        (Stufe::Vorlaeufig, Some(g)) => format!("{wo}: {g}. Das Ergebnis taugt deshalb nur für vorläufige Schlüsse."),
        (Stufe::Vorschau, Some(g)) => format!("{wo}: {g}. Für Aussagen ist das Ergebnis deshalb nicht belastbar."),
    };
}

/// Hängt die Messung an das Verfahren, wenn es eine gibt, und stuft es danach ein
/// ([`guete::stufe`]); der Hinweis nennt Datensatz und, wenn es das Ziel verfehlt, den Grund.
pub fn anwenden(mut info: VerfahrenInfo) -> VerfahrenInfo {
    let Some(m) = fuer(&info.kennung) else {
        return info;
    };
    einstufen(&mut info, &m, "Gemessen an ");
    info.referenz = Some(m);
    info.weitere_referenzen = weitere_fuer(&info.kennung);
    info
}

/// Bringt die Angaben zur Güte einer gespeicherten Analyse auf den Stand der mitgelieferten
/// Messungen und der aktuellen Regel. Die Güte gehört zum Verfahren, nicht zum Zeitpunkt der
/// Analyse: Wird die Messung erneuert oder die Regel strenger, zeigen auch ältere Analysen die
/// neue Einstufung. Analysen mit einem Verfahren, das die App nicht mehr kennt, behalten ihre
/// damalige Messung, werden aber nach der aktuellen Regel eingestuft und sagen, dass eine neue
/// Analyse das aktuelle Verfahren verwendet. Ohne Messung (etwa das eigene Modell aus 0.6) sind
/// sie Vorschau.
pub fn auffrischen(info: &mut VerfahrenInfo) {
    if fuer(&info.kennung).is_some() {
        *info = anwenden(info.clone());
    } else if let Some(m) = info.referenz.clone() {
        einstufen(info, &m, "Analysiert mit einem Verfahren, das diese Fassung der App nicht mehr verwendet, gemessen an ");
        info.hinweis += " Eine neue Analyse verwendet das aktuelle Verfahren.";
    } else if info.belastbar || info.vorlaeufig {
        info.belastbar = false;
        info.vorlaeufig = false;
        info.hinweis =
            "Analysiert mit einem Modell aus einer früheren Fassung der App; seine Güte ist hier nicht mehr belegt. Eine neue Analyse verwendet das aktuelle Verfahren.".into();
    }
}

/// Der Text zu den Messungen für den Abschnitt „Methode“: die Hauptmessung ausführlich, die
/// weiteren kurz zum Vergleich, dann die Regel für „belastbar“.
pub fn satz(m: &Referenzmessung, weitere: &[Referenzmessung]) -> String {
    let g = &m.guete;
    let je = g.je_klasse.iter().map(|k| format!("{} {}", k.klasse.anzeige(), guete::komma(k.f1))).collect::<Vec<_>>().join(" · ");
    let kopf = format!(
        "Gemessen am {} an {} Texten aus {} ({}; {}, Lizenz {}). {}{}",
        datum(&m.gemessen_am),
        m.gesamt(),
        m.datensatz,
        m.textsorte,
        m.urheber,
        m.lizenz,
        m.auswahl,
        mit_leerzeichen(&m.einordnung)
    );
    let ergebnis = if m.ohne_strittige {
        let strittig = m.gesamt() - g.anzahl;
        format!(
            " Bei {strittig} der {} Texte blieb das Verfahren strittig; es kam also bei {} zu einem Urteil (Abdeckung). Bei den {} entschiedenen stimmte es in {} der Fälle mit den Fachleuten überein (Trefferquote); Makro-F1 {}. F1 je Klasse: {je}. „gemischt“ zählt als Fehler, weil sich die Fachleute bei diesen Texten auf positiv, neutral oder negativ geeinigt haben.",
            m.gesamt(),
            crate::statistik::prozent(m.abdeckung()),
            g.anzahl,
            guete::treffer_text(g),
            guete::f1_text(g)
        )
    } else {
        format!(
            " Übereinstimmung mit den Fachleuten (Trefferquote) {}, Makro-F1 {}. F1 je Klasse: {je}. Der Datensatz kennt „gemischt“ nicht; sagt das Modell „gemischt“ oder „nicht einordenbar“, zählt das als Fehler.",
            guete::treffer_text(g),
            guete::f1_text(g)
        )
    };
    let mut s = kopf
        + &ergebnis
        + " Bei anderen Textsorten kann die Güte abweichen. Ob die Modelle diese Texte beim Training gesehen haben, ist nicht bekannt. Die Anleitung an die Modelle wurde nur an Lerndaten abgestimmt, nie an den gemessenen Texten.";
    for w in weitere {
        s += &format!(
            " Zum Vergleich an {} Texten aus {} ({}; {}, Lizenz {}): Trefferquote {}, Makro-F1 {}.{}",
            w.gesamt(),
            w.datensatz,
            w.textsorte,
            w.urheber,
            w.lizenz,
            guete::treffer_text(&w.guete),
            guete::f1_text(&w.guete),
            mit_leerzeichen(&w.einordnung),
        );
    }
    s + " " + &guete::regel()
}

/// Wie oft das Verfahren neutrale Texte der Messung als negativ und als positiv las (Anteile).
pub fn neutral_verlesen(m: &Referenzmessung) -> Option<(f64, f64)> {
    let neutral = m.verwechslung.iter().find(|v| v.klasse == Klasse::Neutral)?;
    let n: usize = neutral.gesagt.iter().filter(|(k, _)| !m.ohne_strittige || **k != Klasse::NichtBeurteilbar).map(|(_, n)| n).sum();
    let anteil = |k: Klasse| neutral.gesagt.get(&k).copied().unwrap_or(0) as f64 / n as f64;
    (n > 0).then(|| (anteil(Klasse::Negativ), anteil(Klasse::Positiv)))
}

/// Was die Intervalle nicht erfassen, als Satz: wie oft das Verfahren in der Messung neutrale
/// Texte als positiv oder negativ einstufte (bei Verfahren, die strittige Texte offen lassen:
/// unter den entschiedenen). `None`, wenn die Messung keine neutralen Texte hat.
pub fn fehlerbild(m: &Referenzmessung) -> Option<String> {
    let (neg, pos) = neutral_verlesen(m)?;
    let richtung = if crate::statistik::prozent(neg) == crate::statistik::prozent(pos) {
        ""
    } else if neg > pos {
        " negativer"
    } else {
        " positiver"
    };
    Some(format!(
        "Die Intervalle erfassen nur den Zufall der Stichprobe, nicht die Fehler des Verfahrens. In der Messung an {} stufte es neutrale Texte{} zu {} als negativ und zu {} als positiv ein. Vor allem ein knapper{richtung} Überhang kann deshalb auch vom Verfahren stammen.",
        m.datensatz,
        if m.ohne_strittige { ", bei denen es zu einem Urteil kam," } else { "" },
        crate::statistik::prozent(neg),
        crate::statistik::prozent(pos)
    ))
}

fn mit_leerzeichen(satz: &str) -> String {
    if satz.is_empty() {
        String::new()
    } else {
        format!(" {satz}")
    }
}

/// „2026-12-18“ → „18.12.2026“
fn datum(iso: &str) -> String {
    let t: Vec<&str> = iso.split('-').collect();
    match t[..] {
        [j, m, d] => format!("{d}.{m}.{j}"),
        _ => iso.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sprachmodell::{frueheres_modell, verfahren_info, verfahren_kennung, FRUEHERE, KATALOG};

    fn sorgfalt() -> VerfahrenInfo {
        crate::sorgfalt::verfahren_info((KATALOG[0].name, KATALOG[0].sha256), (KATALOG[1].name, KATALOG[1].sha256))
    }

    fn qwen() -> VerfahrenInfo {
        let m = frueheres_modell("qwen3-4b-q4km").expect("früheres Modell");
        verfahren_info(m.name, m.sha256)
    }

    #[test]
    fn messungen_gehoeren_zu_verfahren_der_app() {
        // Schlägt fehl, wenn sich Modelldateien, Anleitung oder Regeln ändern, ohne dass neu
        // gemessen wurde: kern/examples/sorgfalt_messen.rs erneut laufen lassen.
        let alle = messungen();
        let sorgfalt_kennung = crate::sorgfalt::verfahren_kennung(KATALOG[0].sha256, KATALOG[1].sha256);
        let einzeln: Vec<String> = FRUEHERE.iter().map(|m| verfahren_kennung(m.sha256)).collect();
        for x in &alle {
            assert!(x.verfahren == sorgfalt_kennung || einzeln.contains(&x.verfahren), "Messung an {} ({}) gehört zu keinem Verfahren", x.datensatz, x.verfahren);
        }
        assert_eq!(fuer(&sorgfalt_kennung).map(|m| m.datensatz), Some("PotTS (Konsens)".into()), "Hauptmessung des Sorgfaltsmodus");
        // Frühere Einzelmodelle: Tempo und Hauptmessung gehören zusammen.
        for (m, k) in FRUEHERE.iter().zip(&einzeln) {
            assert_eq!(m.sekunden_je_abschnitt > 0.0, fuer(k).is_some(), "{}", m.name);
        }
        // Die Zahlen passen zueinander; jede Messung nennt Urheber, Lizenz und Adresse.
        for x in &alle {
            let strittig: usize = x.verwechslung.iter().map(|v| v.gesagt.get(&Klasse::NichtBeurteilbar).copied().unwrap_or(0)).sum();
            assert_eq!(x.guete.anzahl, if x.ohne_strittige { x.gesamt() - strittig } else { x.gesamt() }, "{}", x.datensatz);
            for k in &x.guete.je_klasse {
                let v = x.verwechslung.iter().find(|v| v.klasse == k.klasse).expect("Klasse in der Verwechslung");
                let n: usize = v.gesagt.iter().filter(|(g, _)| !x.ohne_strittige || **g != Klasse::NichtBeurteilbar).map(|(_, n)| n).sum();
                assert_eq!(n, k.anzahl);
                assert_eq!(v.gesagt.get(&k.klasse).copied().unwrap_or(0) as f64 / k.anzahl as f64, k.trefferquote);
            }
            assert!(["CC BY 4.0", "MIT"].contains(&x.lizenz.as_str()) && !x.urheber.is_empty() && x.adresse.starts_with("https://"), "{}", x.datensatz);
        }
        // Qwen3 4B: erst PotTS (Meinungen), dann zum Vergleich PotTS und GermEval (Messplan in docs/REFERENZMESSUNG.md).
        let q: Vec<&str> = alle.iter().filter(|x| x.verfahren == qwen().kennung).map(|x| x.datensatz.as_str()).collect();
        assert_eq!(q, ["PotTS (Meinungen)", "PotTS", "GermEval 2017"]);
    }

    #[test]
    fn sorgfaltsmodus_ist_vorlaeufig() {
        let info = sorgfalt();
        let m = info.referenz.as_ref().expect("Messung");
        assert_eq!((m.gesamt(), m.guete.anzahl), (231, 205));
        assert_eq!(m.stufe(), Stufe::Vorlaeufig);
        assert!(info.vorlaeufig && !info.belastbar);
        assert!(info.weitere_referenzen.is_empty());
        assert_eq!(
            info.hinweis,
            "Gemessen an PotTS (Konsens), Tweets aus Alltag und Politik von 2013: Trefferquote 79\u{a0}% (95-%-Intervall 72–85\u{a0}%), Ziel: mindestens 80\u{a0}% mit unterer Grenze ab 75\u{a0}%. Das Ergebnis taugt deshalb nur für vorläufige Schlüsse."
        );
    }

    #[test]
    fn fruehere_einzelmodelle_sind_vorschau() {
        for m in &FRUEHERE {
            let info = verfahren_info(m.name, m.sha256);
            if info.referenz.is_some() {
                assert!(!info.belastbar && !info.vorlaeufig, "{}", m.name);
                assert!(info.hinweis.contains("nicht belastbar") && info.hinweis.contains("Trefferquote"), "{}", info.hinweis);
            }
        }
        let info = qwen();
        assert_eq!(info.referenz.as_ref().map(|m| m.datensatz.as_str()), Some("PotTS (Meinungen)"));
        assert_eq!(info.weitere_referenzen, weitere_fuer(&info.kennung));
    }

    #[test]
    fn kurzguete_fuer_die_auswahl() {
        let k = kurz(&sorgfalt().kennung).expect("gemessen");
        assert_eq!((k.anzahl, k.gesamt, k.stufe), (205, 231, Stufe::Vorlaeufig));
        assert!((k.trefferquote - 162.0 / 205.0).abs() < 1e-12 && (k.abdeckung - 205.0 / 231.0).abs() < 1e-12);
        assert!(k.unten < 0.75 && k.oben > 0.8);
        assert_eq!(k.datensatz, "PotTS (Konsens)");
        assert_eq!(k.schwaeche, None);
        assert!(kurz("sprachmodell:000000000000:3").is_none());
    }

    #[test]
    fn schwaechen_aus_der_messung_je_klasse() {
        let schwaeche = |kennung: &str| kurz(&verfahren_kennung(frueheres_modell(kennung).expect("früheres Modell").sha256)).expect("gemessen").schwaeche;
        assert_eq!(schwaeche("qwen3-4b-q4km"), None);
        assert!(schwaeche("ministral-3-3b-q4km").is_some_and(|s| s.starts_with("Erkennt Lob und Kritik oft nicht") && !s.contains("sachliche")));
        assert!(schwaeche("ministral-3-8b-q4km").is_some_and(|s| s.starts_with("Erkennt sachliche Texte oft nicht als neutral")));
    }

    #[test]
    fn andere_verfahren_bekommen_keine_messung() {
        let info = verfahren_info("Unbekannt", &"0".repeat(64));
        assert!(info.referenz.is_none() && info.weitere_referenzen.is_empty() && !info.belastbar && !info.vorlaeufig);
    }

    #[test]
    fn gespeicherte_analysen_werden_nach_der_aktuellen_regel_eingestuft() {
        let aktuell = sorgfalt();
        let mut alt = VerfahrenInfo { belastbar: true, vorlaeufig: false, hinweis: "alter Hinweis".into(), referenz: None, ..aktuell.clone() };
        auffrischen(&mut alt);
        assert_eq!(serde_json::to_value(&alt).unwrap(), serde_json::to_value(&aktuell).unwrap());

        let mut vorschau = VerfahrenInfo { kennung: "anderes".into(), belastbar: false, vorlaeufig: false, hinweis: "bleibt".into(), referenz: None, ..aktuell.clone() };
        auffrischen(&mut vorschau);
        assert!(!vorschau.belastbar && vorschau.hinweis == "bleibt" && vorschau.referenz.is_none());

        // Qwen3 4B war nach der früheren Regel belastbar; nach der aktuellen ist es Vorschau.
        let mut qwen_alt = VerfahrenInfo { belastbar: true, ..qwen() };
        auffrischen(&mut qwen_alt);
        assert!(!qwen_alt.belastbar && !qwen_alt.vorlaeufig && qwen_alt.hinweis.contains("nicht belastbar"), "{}", qwen_alt.hinweis);

        // Ein Verfahren, das die App nicht mehr kennt, mit damaliger Messung: nach der aktuellen
        // Regel eingestuft, mit dem Rat zur neuen Analyse.
        let mut alte_anleitung = VerfahrenInfo { kennung: "sprachmodell:7485fe6f11af:2".into(), belastbar: true, ..qwen() };
        auffrischen(&mut alte_anleitung);
        assert!(!alte_anleitung.belastbar && alte_anleitung.referenz == qwen().referenz, "Messung bleibt");
        assert!(
            alte_anleitung.hinweis.contains("nicht mehr verwendet") && alte_anleitung.hinweis.ends_with("Eine neue Analyse verwendet das aktuelle Verfahren."),
            "{}",
            alte_anleitung.hinweis
        );
        let vorher = alte_anleitung.clone();
        auffrischen(&mut alte_anleitung);
        assert_eq!(alte_anleitung, vorher, "zweimal auffrischen ändert nichts");

        // Belastbar ohne Messung, die diese Fassung kennt (etwa das eigene Modell aus 0.6): Vorschau.
        let mut frueher = VerfahrenInfo { kennung: "eigenes-modell:01baaedef102:1".into(), belastbar: true, referenz: None, ..aktuell };
        auffrischen(&mut frueher);
        assert!(!frueher.belastbar && frueher.hinweis.contains("früheren Fassung"), "{}", frueher.hinweis);
    }

    #[test]
    fn satz_nennt_datensatz_lizenz_abdeckung_und_regel() {
        let haupt = fuer(&sorgfalt().kennung).unwrap();
        let s = satz(&haupt, &[]);
        assert!(s.starts_with("Gemessen am 24.12.2026 an 231 Texten aus PotTS (Konsens) (Tweets aus Alltag und Politik von 2013; Uladzimir Sidarenka, Lizenz MIT)."), "{s}");
        assert!(s.contains("Bei 26 der 231 Texte blieb das Verfahren strittig; es kam also bei 89\u{a0}% zu einem Urteil (Abdeckung)."), "{s}");
        assert!(s.contains(&crate::guete::treffer_text(&haupt.guete)) && s.contains(&haupt.einordnung) && s.contains("anderen Textsorten"), "{s}");
        assert!(s.ends_with(&crate::guete::regel()), "{s}");
        let q = qwen();
        let s = satz(q.referenz.as_ref().unwrap(), &q.weitere_referenzen);
        assert!(s.contains("Zum Vergleich an 300 Texten aus GermEval 2017") && s.contains("Lizenz CC BY 4.0") && !s.contains("strittig"), "{s}");
        assert_eq!(datum("2026-12-18"), "18.12.2026");
    }

    #[test]
    fn fehlerbild_aus_der_hauptmessung() {
        let f = fehlerbild(&fuer(&sorgfalt().kennung).unwrap()).expect("die Hauptmessung hat neutrale Texte");
        assert!(f.contains("neutrale Texte, bei denen es zu einem Urteil kam, zu 21\u{a0}% als negativ und zu 16\u{a0}% als positiv"), "{f}");
        assert!(f.contains("knapper negativer Überhang"), "{f}");
        let f = fehlerbild(&fuer(&qwen().kennung).unwrap()).unwrap();
        assert!(f.contains("neutrale Texte zu 25\u{a0}% als negativ und zu 9\u{a0}% als positiv"), "{f}");
    }
}
