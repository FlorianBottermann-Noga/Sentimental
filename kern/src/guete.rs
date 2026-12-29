//! Güte eines Verfahrens auf Texten mit bekannter Klasse.
//!
//! Ob ein Verfahren belastbar ist, entscheiden Trefferquote und Abdeckung ([`stufe`]): Wie oft
//! stimmt sein Urteil mit dem der Fachleute überein (mit Wilson-Intervall), und bei wie vielen
//! Texten legt es sich überhaupt fest? Ein Verfahren, das strittige Texte offen lässt, wird nur
//! an den entschiedenen gemessen; die Abdeckung sagt, wie viele das sind.
//!
//! Daneben steht der Makro-F1: der Mittelwert der F1-Werte aller Klassen, die in den bekannten
//! Bewertungen vorkommen. Seltene Klassen zählen so viel wie häufige; ein Verfahren, das nur die
//! häufigste Klasse sagt, schneidet schlecht ab. Sagt ein Verfahren eine Klasse, die dort nicht
//! vorkommt (etwa „gemischt“ oder „nicht beurteilbar“), ist das ein Fehler bei der richtigen
//! Klasse; als eigene Klasse mit F1 0 ginge es sonst mit vollem Gewicht in das Mittel ein. Die
//! Klassen stehen vor dem Bootstrap fest und gelten für jede Stichprobe. Das 95-%-Intervall
//! stammt aus einem Bootstrap (2000 Stichproben mit Zurücklegen, Perzentile 2,5 und 97,5) mit
//! festem Startwert: Dieselben Daten ergeben dasselbe Intervall.

use crate::modell::Klasse;
use crate::statistik::wilson;
use serde::{Deserialize, Serialize};

/// Zahl der Bootstrap-Stichproben.
pub const STICHPROBEN: usize = 2000;
/// Belastbar ist ein Verfahren ab so vielen gemessenen (entschiedenen) Texten …
pub const BELASTBAR_AB: usize = 30;
/// … wenn es mindestens so oft mit den Fachleuten übereinstimmt (Ziel der App) …
pub const ZIEL_TREFFERQUOTE: f64 = 0.80;
/// … die untere Grenze des 95-%-Intervalls mindestens hier liegt …
pub const MINDEST_UNTERGRENZE: f64 = 0.75;
/// … und es sich bei mindestens so vielen Texten festlegt.
pub const MINDEST_ABDECKUNG: f64 = 0.70;
/// Ab dieser Trefferquote (und mit genug Texten und Abdeckung) gilt ein Verfahren, das das Ziel
/// verfehlt, als vorläufig: für vorläufige Schlüsse brauchbar. Darunter ist es Vorschau. Zum
/// Vergleich: Wer bei drei gleich großen Klassen rät, trifft etwa ein Drittel.
pub const VORLAEUFIG_AB: f64 = 0.75;
/// Unter diesem F1 einer Klasse erkennt ein Verfahren sie oft nicht (Hinweis in der Auswahl).
pub const SCHWACH_F1: f64 = 0.5;

/// Wie weit die Ergebnisse eines Verfahrens tragen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stufe {
    /// Ziel erreicht: Aussagen sind belegt.
    Belastbar,
    /// Gemessen und nahe am Ziel, aber darunter: nur vorläufige Schlüsse.
    Vorlaeufig,
    /// Nicht oder schlecht gemessen: nur zum Ausprobieren.
    Vorschau,
}

/// Präzision, Trefferquote und F1 einer Klasse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KlassenGuete {
    pub klasse: Klasse,
    /// So oft von Hand vergeben.
    pub anzahl: usize,
    /// So oft vom Verfahren gesagt.
    pub gesagt: usize,
    pub praezision: f64,
    pub trefferquote: f64,
    pub f1: f64,
}

/// Güte eines Verfahrens auf einem Satz bewerteter Abschnitte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guete {
    pub anzahl: usize,
    pub makro_f1: f64,
    pub makro_f1_unten: f64,
    pub makro_f1_oben: f64,
    /// Anteil gleicher Klassen mit Wilson-Intervall.
    pub genauigkeit: f64,
    pub genauigkeit_unten: f64,
    pub genauigkeit_oben: f64,
    pub je_klasse: Vec<KlassenGuete>,
}

const ALLE: [Klasse; 5] = [Klasse::Positiv, Klasse::Neutral, Klasse::Negativ, Klasse::Gemischt, Klasse::NichtBeurteilbar];

fn index(k: Klasse) -> usize {
    ALLE.iter().position(|x| *x == k).expect("Klasse")
}

/// Verwechslungstafel: `[hand][verfahren]`.
type Tafel = [[usize; 5]; 5];

fn tafel(paare: impl Iterator<Item = (Klasse, Klasse)>) -> Tafel {
    let mut t = [[0; 5]; 5];
    for (h, v) in paare {
        t[index(h)][index(v)] += 1;
    }
    t
}

/// Klassen, die von Hand vorkommen: über sie wird gemittelt.
type Klassen = [bool; 5];

fn klassen_von_hand(hand: impl Iterator<Item = Klasse>) -> Klassen {
    let mut k = [false; 5];
    for h in hand {
        k[index(h)] = true;
    }
    k
}

/// F1 je Klasse aus `klassen` und ihr Mittel. Eine Klasse, die in einer Bootstrap-Stichprobe
/// von Hand nicht vorkommt, fällt dort weg (ihr F1 ist nicht bestimmt).
fn f1_aus(t: &Tafel, klassen: &Klassen) -> (f64, Vec<KlassenGuete>) {
    let mut je = Vec::new();
    for (i, &k) in ALLE.iter().enumerate() {
        let anzahl: usize = t[i].iter().sum();
        let gesagt: usize = t.iter().map(|z| z[i]).sum();
        if !klassen[i] || anzahl == 0 {
            continue;
        }
        let tp = t[i][i] as f64;
        let praezision = if gesagt == 0 { 0.0 } else { tp / gesagt as f64 };
        let trefferquote = if anzahl == 0 { 0.0 } else { tp / anzahl as f64 };
        let f1 = if tp == 0.0 { 0.0 } else { 2.0 * tp / (anzahl + gesagt) as f64 };
        je.push(KlassenGuete { klasse: k, anzahl, gesagt, praezision, trefferquote, f1 });
    }
    let makro = if je.is_empty() { 0.0 } else { je.iter().map(|x| x.f1).sum::<f64>() / je.len() as f64 };
    (makro, je)
}

/// Kleiner, fester Zufallsgenerator (SplitMix64): wiederholbare Stichproben ohne zusätzliche
/// Abhängigkeit.
pub struct Zufall(u64);

impl Zufall {
    pub fn neu(start: u64) -> Zufall {
        Zufall(start)
    }

    pub fn naechste(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Gleichverteilt in `0..n`.
    pub fn bis(&mut self, n: usize) -> usize {
        (self.naechste() % n as u64) as usize
    }
}

fn perzentile(mut werte: Vec<f64>) -> (f64, f64) {
    werte.sort_by(f64::total_cmp);
    let stelle = |p: f64| werte[((p * (werte.len() - 1) as f64).round() as usize).min(werte.len() - 1)];
    (stelle(0.025), stelle(0.975))
}

/// Güte aus Paaren (von Hand, Verfahren). `None` ohne Paare.
pub fn guete(paare: &[(Klasse, Klasse)]) -> Option<Guete> {
    if paare.is_empty() {
        return None;
    }
    let n = paare.len();
    let klassen = klassen_von_hand(paare.iter().map(|p| p.0));
    let (makro_f1, je_klasse) = f1_aus(&tafel(paare.iter().copied()), &klassen);
    let mut z = Zufall::neu(0x5EED);
    let werte = (0..STICHPROBEN).map(|_| f1_aus(&tafel((0..n).map(|_| paare[z.bis(n)])), &klassen).0).collect();
    let (makro_f1_unten, makro_f1_oben) = perzentile(werte);
    let gleich = paare.iter().filter(|(h, v)| h == v).count();
    let (genauigkeit_unten, genauigkeit_oben) = wilson(gleich, n);
    Some(Guete { anzahl: n, makro_f1, makro_f1_unten, makro_f1_oben, genauigkeit: gleich as f64 / n as f64, genauigkeit_unten, genauigkeit_oben, je_klasse })
}

/// Die Stufe einer Messung mit dieser Güte (an den entschiedenen Texten) und Abdeckung (Anteil
/// entschiedener Texte, 1 bei Verfahren, die immer urteilen).
pub fn stufe(g: &Guete, abdeckung: f64) -> Stufe {
    let genug = g.anzahl >= BELASTBAR_AB && abdeckung >= MINDEST_ABDECKUNG;
    if genug && g.genauigkeit >= ZIEL_TREFFERQUOTE && g.genauigkeit_unten >= MINDEST_UNTERGRENZE {
        Stufe::Belastbar
    } else if genug && g.genauigkeit >= VORLAEUFIG_AB {
        Stufe::Vorlaeufig
    } else {
        Stufe::Vorschau
    }
}

/// Warum eine Messung das Ziel verfehlt; `None`, wenn sie belastbar ist.
pub fn grund(g: &Guete, abdeckung: f64) -> Option<String> {
    use crate::statistik::prozent;
    if g.anzahl < BELASTBAR_AB {
        Some(format!("gemessen an erst {} Texten (nötig: {BELASTBAR_AB})", g.anzahl))
    } else if abdeckung < MINDEST_ABDECKUNG {
        Some(format!("entschieden bei nur {} der Texte (nötig: {})", prozent(abdeckung), prozent(MINDEST_ABDECKUNG)))
    } else if stufe(g, abdeckung) != Stufe::Belastbar {
        Some(format!("Trefferquote {}, Ziel: mindestens {} mit unterer Grenze ab {}", treffer_text(g), prozent(ZIEL_TREFFERQUOTE), prozent(MINDEST_UNTERGRENZE)))
    } else {
        None
    }
}

/// „79 % (95-%-Intervall 72–85 %)“; die Grenzen nach außen gerundet.
pub fn treffer_text(g: &Guete) -> String {
    use crate::statistik::{prozent, prozent_oben, prozent_unten};
    format!("{} (95-%-Intervall {}–{}\u{a0}%)", prozent(g.genauigkeit), prozent_unten(g.genauigkeit_unten), prozent_oben(g.genauigkeit_oben))
}

/// Die Regel als Satz, für den Abschnitt „Methode“ der Berichte.
pub fn regel() -> String {
    use crate::statistik::prozent;
    format!(
        "Als belastbar gilt ein Verfahren, wenn es in der Messung bei mindestens {} der Texte zu einem Urteil kommt und bei mindestens {BELASTBAR_AB} entschiedenen Texten in mindestens {} der Fälle mit den Fachleuten übereinstimmt; die untere Grenze des 95-%-Intervalls muss dabei bei mindestens {} liegen. Ab {} Übereinstimmung gilt es als vorläufig, darunter als Vorschau.",
        prozent(MINDEST_ABDECKUNG),
        prozent(ZIEL_TREFFERQUOTE),
        prozent(MINDEST_UNTERGRENZE),
        prozent(VORLAEUFIG_AB)
    )
}

/// „0,71 (95-%-Intervall 0,62–0,79)“; die Grenzen nach außen gerundet, damit etwa eine untere
/// Grenze von 0,4996 nicht als 0,50 erscheint, wenn sie die Schwelle 0,50 verfehlt.
pub fn f1_text(g: &Guete) -> String {
    format!("{} (95-%-Intervall {}–{})", komma(g.makro_f1), komma((g.makro_f1_unten * 100.0 + 1e-9).floor() / 100.0), komma((g.makro_f1_oben * 100.0 - 1e-9).ceil() / 100.0))
}

/// Zahl mit zwei Nachkommastellen, Komma und echtem Minuszeichen.
pub fn komma(x: f64) -> String {
    let t = format!("{x:.2}").replace('.', ",");
    if t == "-0,00" {
        "0,00".into()
    } else {
        t.replace('-', "\u{2212}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Klasse::*;

    #[test]
    fn f1_je_klasse_und_makro() {
        // 4 positiv (3 erkannt), 4 negativ (2 erkannt, 1 als positiv), 2 neutral (1 erkannt).
        let paare = [
            (Positiv, Positiv),
            (Positiv, Positiv),
            (Positiv, Positiv),
            (Positiv, Neutral),
            (Negativ, Negativ),
            (Negativ, Negativ),
            (Negativ, Positiv),
            (Negativ, Neutral),
            (Neutral, Neutral),
            (Neutral, Negativ),
        ];
        let g = guete(&paare).unwrap();
        let pos = &g.je_klasse[0];
        assert_eq!((pos.klasse, pos.anzahl, pos.gesagt), (Positiv, 4, 4));
        assert!((pos.f1 - 0.75).abs() < 1e-9);
        let neu = g.je_klasse.iter().find(|k| k.klasse == Neutral).unwrap();
        assert!((neu.praezision - 1.0 / 3.0).abs() < 1e-9 && (neu.trefferquote - 0.5).abs() < 1e-9);
        // F1: positiv 0,75; neutral 0,4; negativ 2·2/(4+3) = 0,571…
        assert!((g.makro_f1 - (0.75 + 0.4 + 4.0 / 7.0) / 3.0).abs() < 1e-9);
        assert!(g.makro_f1_unten < g.makro_f1 && g.makro_f1 < g.makro_f1_oben);
        assert_eq!(guete(&paare), Some(g.clone()), "fester Startwert: gleiches Intervall");
        assert!((g.genauigkeit - 0.6).abs() < 1e-9 && g.genauigkeit_unten < 0.6);
        assert_eq!(f1_text(&g).split(' ').next(), Some("0,57"));
        assert!(guete(&[]).is_none());
    }

    #[test]
    fn klasse_nur_vom_verfahren_ist_ein_fehler_aber_keine_klasse() {
        // „gemischt“ nur vom Verfahren gesagt: ein Fehler bei „negativ“, keine dritte Klasse mit F1 0.
        let g = guete(&[(Positiv, Positiv), (Negativ, Gemischt)]).unwrap();
        assert_eq!(g.je_klasse.iter().map(|k| k.klasse).collect::<Vec<_>>(), [Positiv, Negativ]);
        assert!((g.makro_f1 - 0.5).abs() < 1e-9, "{g:?}");
        // 43 von 46 richtig, zweimal „nicht beurteilbar“: Makro-F1 nahe der Übereinstimmung, und der
        // Punktwert liegt im Intervall.
        let hand: Vec<Klasse> = (0..46).map(|i| [Positiv, Neutral, Negativ, Gemischt][i % 4]).collect();
        let mut paare: Vec<(Klasse, Klasse)> = hand.iter().map(|&h| (h, h)).collect();
        paare[0].1 = NichtBeurteilbar;
        paare[1].1 = NichtBeurteilbar;
        paare[2].1 = Positiv;
        let g = guete(&paare).unwrap();
        assert_eq!(g.je_klasse.len(), 4);
        assert!(g.makro_f1 > 0.9 && g.makro_f1_unten <= g.makro_f1 && g.makro_f1 <= g.makro_f1_oben, "{g:?}");
    }

    /// `richtig` von `n` Paaren stimmen überein.
    fn messung(richtig: usize, n: usize) -> Guete {
        let paare: Vec<(Klasse, Klasse)> = (0..n).map(|i| if i < richtig { (Positiv, Positiv) } else { (Positiv, Negativ) }).collect();
        guete(&paare).unwrap()
    }

    #[test]
    fn stufen_nach_trefferquote_untergrenze_und_abdeckung() {
        // 196 von 200: 98 %, untere Grenze weit über 75 %.
        let gut = messung(196, 200);
        assert_eq!(stufe(&gut, 1.0), Stufe::Belastbar);
        assert!(grund(&gut, 1.0).is_none());
        // Zu wenig Texte: auch bei 100 % Vorschau.
        let wenig = messung(8, 8);
        assert_eq!(stufe(&wenig, 1.0), Stufe::Vorschau);
        assert_eq!(grund(&wenig, 1.0).as_deref(), Some("gemessen an erst 8 Texten (nötig: 30)"));
        // Zu geringe Abdeckung: Vorschau, und das ist der Grund.
        assert_eq!(stufe(&gut, 0.6), Stufe::Vorschau);
        assert!(grund(&gut, 0.6).unwrap().starts_with("entschieden bei nur 60\u{a0}%"));
        // Wie der Sorgfaltsmodus: 162 von 205 (79 %, untere Grenze 72,9 %) bei 89 % Abdeckung.
        let knapp = messung(162, 205);
        assert_eq!(stufe(&knapp, 205.0 / 231.0), Stufe::Vorlaeufig);
        assert_eq!(
            grund(&knapp, 205.0 / 231.0).as_deref(),
            Some("Trefferquote 79\u{a0}% (95-%-Intervall 72–85\u{a0}%), Ziel: mindestens 80\u{a0}% mit unterer Grenze ab 75\u{a0}%")
        );
        // 80 % reichen nicht, wenn die untere Grenze unter 75 % liegt.
        let schmal = messung(40, 50);
        assert_eq!(stufe(&schmal, 1.0), Stufe::Vorlaeufig);
        // Unter 75 %: Vorschau.
        assert_eq!(stufe(&messung(140, 200), 1.0), Stufe::Vorschau);
        assert!(regel().contains("mindestens 80\u{a0}%") && regel().contains("vorläufig"));
    }
}
