//! Prüfung von Hand: Wie gut trifft das Verfahren, was ein Mensch sagt?
//!
//! In der Prüfansicht bewertet ein Mensch Abschnitte aus einer Zufallsstichprobe, ohne die
//! Antwort des Verfahrens zu sehen (blind). Daraus folgt die Übereinstimmung mit 95-%-Intervall.
//! Die Reihenfolge der Stichprobe ist zufällig, aber je Projekt fest (aus Projektkennung und
//! Text), damit nicht die ersten oder auffälligsten Abschnitte bevorzugt werden.
//!
//! Verglichen wird nur mit Urteilen des gemessenen Verfahrens. Ließ es einen Abschnitt strittig,
//! ist deine Bewertung dort eine Entscheidung (`crate::entscheidung`) und keine Prüfung. Hat die
//! App den Abschnitt mit deinen Beispielen entschieden, zählt deine Bewertung für die
//! Übereinstimmung der Beispiel-Urteile ([`mit_beispielen`]).

use crate::entscheidung;
use crate::modell::{Analyse, Klasse, Projekt};
use crate::statistik::wilson;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};

/// Ab so vielen Prüfungen gilt die Übereinstimmung nicht mehr als kleine Stichprobe.
pub const GENUG: usize = 30;

/// Wie oft von Hand `hand` gesagt wurde und das Verfahren `verfahren`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abweichung {
    pub hand: Klasse,
    pub verfahren: Klasse,
    pub anzahl: usize,
}

/// Übereinstimmung des Verfahrens mit den Prüfungen von Hand.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Uebereinstimmung {
    /// Prüfungen, die zu Abschnitten dieser Analyse gehören.
    pub geprueft: usize,
    pub gleich: usize,
    pub anteil: f64,
    pub unten: f64,
    pub oben: f64,
    pub kleine_stichprobe: bool,
    /// Abweichungen, häufigste zuerst.
    pub abweichungen: Vec<Abweichung>,
}

/// Paare aus deiner Bewertung und dem Urteil des gemessenen Verfahrens, je Text einmal.
fn paare_verfahren(p: &Projekt, a: &Analyse) -> Vec<(Klasse, Klasse)> {
    let verfahren: BTreeMap<&str, Klasse> =
        a.abschnitte.iter().filter(|x| !entscheidung::strittig_beim_verfahren(x)).map(|x| (x.text.trim(), entscheidung::verfahrensurteil(x).klasse)).collect();
    p.pruefungen.iter().filter_map(|pr| verfahren.get(pr.text.as_str()).map(|&v| (pr.klasse, v))).collect()
}

/// Paare aus deiner Bewertung und dem Urteil mit deinen Beispielen, je Text einmal.
fn paare_beispiele(p: &Projekt, a: &Analyse) -> Vec<(Klasse, Klasse)> {
    let beispiele: BTreeMap<&str, Klasse> =
        a.abschnitte.iter().filter_map(|x| x.entscheid.as_ref().and_then(|e| e.beispiele.as_ref()).map(|u| (x.text.trim(), u.klasse))).collect();
    p.pruefungen.iter().filter_map(|pr| beispiele.get(pr.text.as_str()).map(|&v| (pr.klasse, v))).collect()
}

/// Vergleicht die Analyse mit den Prüfungen des Projekts, nur an Urteilen des gemessenen
/// Verfahrens. `None` ohne passende Prüfung.
pub fn uebereinstimmung(p: &Projekt, a: &Analyse) -> Option<Uebereinstimmung> {
    vergleichen(paare_verfahren(p, a))
}

/// Wie oft das Urteil mit deinen Beispielen zu deiner (blinden) Bewertung passt. `None` ohne Paar.
pub fn mit_beispielen(p: &Projekt, a: &Analyse) -> Option<Uebereinstimmung> {
    vergleichen(paare_beispiele(p, a))
}

/// Übereinstimmung über alle Analysen mit dem Verfahren `kennung`, deren Quellen unverändert sind:
/// einmal mit dem gemessenen Verfahren, einmal mit den Urteilen mit deinen Beispielen.
pub fn ueber_alle(projekte: &[Projekt], kennung: &str) -> (Option<Uebereinstimmung>, Option<Uebereinstimmung>) {
    let (mut verfahren, mut beispiele) = (Vec::new(), Vec::new());
    for p in projekte {
        let Some(a) = p.analyse.as_ref().filter(|a| a.verfahren.kennung == kennung && p.analyse_aktuell(a)) else { continue };
        verfahren.extend(paare_verfahren(p, a));
        beispiele.extend(paare_beispiele(p, a));
    }
    (vergleichen(verfahren), vergleichen(beispiele))
}

/// Übereinstimmung aus Paaren (von Hand, Verfahren).
fn vergleichen(paare: Vec<(Klasse, Klasse)>) -> Option<Uebereinstimmung> {
    let geprueft = paare.len();
    let mut gleich = 0;
    let mut je: BTreeMap<(Klasse, Klasse), usize> = BTreeMap::new();
    for (hand, v) in paare {
        if v == hand {
            gleich += 1;
        } else {
            *je.entry((hand, v)).or_default() += 1;
        }
    }
    if geprueft == 0 {
        return None;
    }
    let (unten, oben) = wilson(gleich, geprueft);
    let mut abweichungen: Vec<Abweichung> = je.into_iter().map(|((hand, verfahren), anzahl)| Abweichung { hand, verfahren, anzahl }).collect();
    abweichungen.sort_by_key(|x| std::cmp::Reverse(x.anzahl));
    Some(Uebereinstimmung { geprueft, gleich, anteil: gleich as f64 / geprueft as f64, unten, oben, kleine_stichprobe: geprueft < GENUG, abweichungen })
}

/// Die noch nicht geprüften Abschnitte der Analyse in der Reihenfolge der Stichprobe (Lage in
/// `a.abschnitte`). Jeder Text kommt einmal vor; Abschnitte ohne Wort fehlen.
pub fn stichprobe(p: &Projekt, a: &Analyse) -> Vec<usize> {
    let geprueft: HashSet<&str> = p.pruefungen.iter().map(|x| x.text.as_str()).collect();
    let mut gesehen: HashSet<&str> = HashSet::new();
    let mut aus: Vec<(String, usize)> = Vec::new();
    for (i, x) in a.abschnitte.iter().enumerate() {
        let t = x.text.trim();
        if !t.chars().any(char::is_alphabetic) || geprueft.contains(t) || !gesehen.insert(t) {
            continue;
        }
        aus.push((hex::encode(Sha256::digest(format!("{}\n{t}", p.id).as_bytes())), i));
    }
    aus.sort();
    aus.into_iter().map(|(_, i)| i).collect()
}

/// Anteil mit 95-%-Intervall, etwa „67 %, 95-%-Intervall 21–94 %“.
pub fn intervall(u: &Uebereinstimmung) -> String {
    use crate::statistik::{prozent, prozent_oben, prozent_unten};
    format!("{}, 95-%-Intervall {}–{}\u{a0}%", prozent(u.anteil), prozent_unten(u.unten), prozent_oben(u.oben))
}

/// Ein Satz zur Übereinstimmung für Berichte.
pub fn satz(u: &Uebereinstimmung) -> String {
    let mut s = format!(
        "Von Hand geprüft: {} aus einer Zufallsstichprobe, eingeordnet, bevor die Antwort des Modells zu sehen war (eine Korrektur mit „Rückgängig“ danach ist möglich). Übereinstimmung {} von {} ({}).",
        crate::bericht::abschnitte_text(u.geprueft),
        u.gleich,
        u.geprueft,
        intervall(u)
    );
    if let Some(x) = u.abweichungen.first() {
        s.push_str(&format!(" Häufigste Abweichung: von Hand „{}“, Modell „{}“ ({}×).", x.hand.anzeige(), x.verfahren.anzeige(), x.anzahl));
    }
    if u.kleine_stichprobe {
        s.push_str(&format!(" Weniger als {GENUG} Prüfungen: Der Wert schwankt noch stark."));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::QuellenArt;
    use crate::{analysieren, DemoWortliste};

    fn projekt() -> Projekt {
        let mut p = Projekt::neu("Prüfung").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "A", "Das Essen war gut. Der Kaffee war kalt. 123. Das Essen war gut. Die Bibliothek öffnet um neun.", None).unwrap();
        p
    }

    #[test]
    fn stichprobe_ohne_doppelte_und_ohne_gepruefte() {
        let mut p = projekt();
        let a = analysieren(&p, &DemoWortliste);
        let s = stichprobe(&p, &a);
        // Fünf Abschnitte, davon einer ohne Wort und einer doppelt.
        assert_eq!(s.len(), 3);
        assert_eq!(stichprobe(&p, &a), s, "Reihenfolge je Projekt fest");
        let erster = a.abschnitte[s[0]].text.clone();
        p.pruefen(&erster, Klasse::Neutral);
        assert_eq!(stichprobe(&p, &a), s[1..].to_vec());
        p.pruefung_entfernen(&erster);
        assert_eq!(stichprobe(&p, &a), s);
    }

    #[test]
    fn uebereinstimmung_mit_intervall_und_abweichung() {
        let mut p = projekt();
        let a = analysieren(&p, &DemoWortliste);
        assert!(uebereinstimmung(&p, &a).is_none());
        p.pruefen("Das Essen war gut.", Klasse::Positiv);
        p.pruefen(" Der Kaffee war kalt. ", Klasse::Negativ);
        p.pruefen("Die Bibliothek öffnet um neun.", Klasse::Positiv);
        p.pruefen("Gibt es nicht in der Analyse.", Klasse::Positiv);
        let u = uebereinstimmung(&p, &a).unwrap();
        assert_eq!((u.geprueft, u.gleich), (3, 2));
        assert!(u.unten < u.anteil && u.anteil < u.oben && u.kleine_stichprobe);
        assert_eq!(u.abweichungen, vec![Abweichung { hand: Klasse::Positiv, verfahren: Klasse::Neutral, anzahl: 1 }]);
        let s = satz(&u);
        assert!(s.contains("2 von 3") && s.contains("„Lob“, Modell „neutral“"), "{s}");
        // Neu bewertet ersetzt die alte Prüfung.
        p.pruefen("Die Bibliothek öffnet um neun.", Klasse::Neutral);
        assert_eq!(uebereinstimmung(&p, &a).unwrap().gleich, 3);
        assert_eq!(p.pruefungen.len(), 4);
    }
}
