//! Entscheidungen über strittige Abschnitte: von dir oder von der App mit deinen Beispielen.
//!
//! Das gemessene Verfahren lässt einen Abschnitt strittig, wenn die Modelle uneinig bleiben
//! ([`crate::sorgfalt`]). Dort darf jemand anderes entscheiden:
//!
//! 1. **du selbst**, im Training (deine Bewertung in
//!    `Projekt::pruefungen`);
//! 2. **die App mit deinen Beispielen**: Beide Modelle lesen, wie du ähnliche Stellen eingeordnet
//!    hast, und sind sich danach einig ([`crate::sorgfalt::beispiel_lauf`]).
//!
//! Deine Entscheidung geht vor die mit deinen Beispielen, beide vor „strittig“. Solche Urteile
//! zählen in den Anteilen mit, sind aber gekennzeichnet und gehören nicht zur Messung des
//! Verfahrens. Sein Urteil bleibt im Abschnitt erhalten ([`Entscheid::verfahren`]): So lässt sich
//! jede Entscheidung zurücknehmen. Wo das Verfahren selbst entschieden hat, ändert sich nichts;
//! deine Bewertung prüft es dort nur (Übereinstimmung) und ersetzt sein Urteil nicht.

use crate::modell::{Abschnitt, Analyse, Entscheid, EntschiedenVon, Klasse, Projekt, QuellenKennzahlen, Urteil};
use crate::sorgfalt::STRITTIG;
use crate::verfahren::{Bewertung, Verfahren};
use crate::{gegenstaende, statistik, zeit};
use std::collections::HashMap;

/// So beginnt der Hinweis an einem Abschnitt, über den du entschieden hast.
pub const VON_DIR: &str = "Von dir entschieden:";
/// So beginnt der Hinweis an einem Abschnitt, den die App mit deinen Beispielen entschieden hat.
pub const MIT_BEISPIELEN: &str = "Mit deinen Beispielen entschieden:";

/// Das Urteil des gemessenen Verfahrens über den Abschnitt (auch nach einer Entscheidung).
pub fn verfahrensurteil(a: &Abschnitt) -> Urteil {
    match &a.entscheid {
        Some(e) => e.verfahren.clone(),
        None => Urteil { klasse: a.klasse, belege: a.belege.clone(), hinweise: a.hinweise.clone() },
    }
}

/// Ließ das gemessene Verfahren den Abschnitt strittig?
pub fn strittig_beim_verfahren(a: &Abschnitt) -> bool {
    let u = verfahrensurteil(a);
    u.klasse == Klasse::NichtBeurteilbar && u.hinweise.iter().any(|h| h.starts_with(STRITTIG))
}

/// Strittige Abschnitte, über die noch niemand entschieden hat (Lage in `a.abschnitte`).
pub fn offen(a: &Analyse) -> Vec<usize> {
    (0..a.abschnitte.len()).filter(|&i| a.abschnitte[i].entscheid.is_none() && strittig_beim_verfahren(&a.abschnitte[i])).collect()
}

/// Wie viele Abschnitte strittig blieben und wie viele davon entschieden sind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zaehlung {
    /// Noch strittig.
    pub strittig: usize,
    /// Von dir entschieden.
    pub du: usize,
    /// Mit deinen Beispielen entschieden.
    pub beispiele: usize,
}

pub fn zaehlen(a: &Analyse) -> Zaehlung {
    let mut z = Zaehlung::default();
    for x in &a.abschnitte {
        match x.entscheid.as_ref().map(|e| e.von) {
            Some(EntschiedenVon::Du) => z.du += 1,
            Some(EntschiedenVon::Beispiele) => z.beispiele += 1,
            None if strittig_beim_verfahren(x) => z.strittig += 1,
            None => {}
        }
    }
    z
}

/// Der Hinweis an einem Abschnitt, über den du entschieden hast: warum das Verfahren ihn offenließ.
fn hinweis_von_dir(verfahren: &Urteil) -> String {
    let grund = verfahren.hinweise.iter().find_map(|h| h.strip_prefix(STRITTIG)).map(str::trim).unwrap_or("Das Verfahren blieb uneinig.");
    format!("{VON_DIR} {grund}")
}

/// Bringt die Abschnitte auf den Stand deiner Bewertungen und der Urteile mit deinen Beispielen
/// und zählt neu, wenn sich etwas geändert hat. Gibt zurück, ob sich etwas geändert hat.
pub fn anwenden(p: &Projekt, a: &mut Analyse) -> bool {
    let hand: HashMap<&str, Klasse> = p.pruefungen.iter().map(|x| (x.text.as_str(), x.klasse)).collect();
    let mut geaendert = false;
    for x in &mut a.abschnitte {
        if !strittig_beim_verfahren(x) {
            continue;
        }
        let verfahren = verfahrensurteil(x);
        let beispiele = x.entscheid.as_ref().and_then(|e| e.beispiele.clone());
        let neu = if let Some(&klasse) = hand.get(x.text.trim()) {
            let hinweise = vec![hinweis_von_dir(&verfahren)];
            (Urteil { klasse, belege: Vec::new(), hinweise }, Some(Entscheid { von: EntschiedenVon::Du, verfahren, beispiele }))
        } else if let Some(u) = beispiele {
            (u.clone(), Some(Entscheid { von: EntschiedenVon::Beispiele, verfahren, beispiele: Some(u) }))
        } else {
            (verfahren, None)
        };
        let (u, entscheid) = neu;
        if x.klasse != u.klasse || x.belege != u.belege || x.hinweise != u.hinweise || x.entscheid != entscheid {
            x.klasse = u.klasse;
            x.belege = u.belege;
            x.hinweise = u.hinweise;
            x.entscheid = entscheid;
            geaendert = true;
        }
    }
    if geaendert {
        neu_zaehlen(p, a);
    }
    geaendert
}

/// Übernimmt Urteile mit deinen Beispielen: je Abschnittstext (ohne Leerraum am Rand) ein Urteil
/// oder `None`, wenn die Modelle auch mit deinen Beispielen uneinig blieben. Nur strittige
/// Abschnitte nehmen sie an. Gibt zurück, ob sich etwas geändert hat.
pub fn beispiele_uebernehmen(p: &Projekt, a: &mut Analyse, urteile: &HashMap<String, Option<Urteil>>) -> bool {
    let mut geaendert = false;
    for x in &mut a.abschnitte {
        let Some(neu) = urteile.get(x.text.trim()) else { continue };
        if !strittig_beim_verfahren(x) {
            continue;
        }
        let alt = x.entscheid.as_ref().and_then(|e| e.beispiele.clone());
        if alt == *neu {
            continue;
        }
        let verfahren = verfahrensurteil(x);
        match (neu, &mut x.entscheid) {
            (_, Some(e)) => e.beispiele = neu.clone(),
            (Some(u), None) => x.entscheid = Some(Entscheid { von: EntschiedenVon::Beispiele, verfahren, beispiele: Some(u.clone()) }),
            (None, None) => continue,
        }
        geaendert = true;
    }
    // `anwenden` setzt Klasse, Belege und Hinweise nach dem Vorrang und zählt neu.
    anwenden(p, a) || geaendert
}

/// Zählt Kennzahlen, Quellen, Gegenstände, Zeitverlauf und Gruppen aus den Abschnitten neu.
pub fn neu_zaehlen(p: &Projekt, a: &mut Analyse) {
    let (kennzahlen, je_quelle, zeitraum, gruppen) = zaehlen_aus(p, &a.abschnitte);
    a.kennzahlen = kennzahlen;
    a.je_quelle = je_quelle;
    a.zeitraum = zeitraum;
    a.gruppen = gruppen;
    if a.verfahren.gegenstaende_genannt {
        a.gegenstaende = gegenstaende::sammeln(&a.abschnitte, &NurInfo(a.verfahren.clone()));
    }
}

type Gezaehlt = (crate::modell::Kennzahlen, Vec<QuellenKennzahlen>, Option<crate::modell::Zeitreihe>, Option<crate::modell::Gruppen>);

/// Kennzahlen gesamt und je Quelle, Zeitverlauf und Gruppen aus den Abschnitten.
pub(crate) fn zaehlen_aus(p: &Projekt, alle: &[Abschnitt]) -> Gezaehlt {
    let kennzahlen = statistik::kennzahlen(alle.iter().map(|a| a.klasse));
    let mut je_id: HashMap<&str, Vec<Klasse>> = HashMap::new();
    for a in alle {
        je_id.entry(a.quelle_id.as_str()).or_default().push(a.klasse);
    }
    let je_quelle = p
        .quellen
        .iter()
        .map(|q| QuellenKennzahlen { quelle_id: q.id.clone(), titel: q.titel.clone(), kennzahlen: statistik::kennzahlen(je_id.remove(q.id.as_str()).unwrap_or_default()) })
        .collect();
    (kennzahlen, je_quelle, zeit::zeitreihe(alle), zeit::gruppen(p, alle))
}

/// Für das Neuzählen der Gegenstände: Verfahren, die Gegenstände nennen, brauchen nur ihre
/// Beschreibung, nicht das Modell.
struct NurInfo(crate::modell::VerfahrenInfo);

impl Verfahren for NurInfo {
    fn info(&self) -> crate::modell::VerfahrenInfo {
        self.0.clone()
    }
    fn bewerten(&self, _: &str) -> Bewertung {
        Bewertung { klasse: Klasse::NichtBeurteilbar, belege: Vec::new(), hinweise: Vec::new() }
    }
    fn ist_wertungswort(&self, _: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modell::{Beleg, QuellenArt};
    use crate::{analysieren, DemoWortliste};

    /// Eine Analyse mit einem strittigen Abschnitt, so wie der Sorgfaltsmodus sie hinterlässt.
    fn mit_strittigem() -> (Projekt, Analyse) {
        let mut p = Projekt::neu("Entscheiden").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "A", "Das Essen war gut. Mal sehen, ob es hilft. Die Bibliothek öffnet um neun.", None).unwrap();
        let mut a = analysieren(&p, &DemoWortliste);
        let x = &mut a.abschnitte[1];
        x.klasse = Klasse::NichtBeurteilbar;
        x.belege.clear();
        x.hinweise = vec![format!("{STRITTIG} Die beiden Modelle kommen zu verschiedenen Urteilen (neutral und negativ).")];
        a.verfahren.gegenstaende_genannt = true;
        neu_zaehlen(&p, &mut a);
        (p, a)
    }

    fn beleg() -> Beleg {
        Beleg { von: 0, bis: 8, wort: "Mal sehen".into(), richtung: Klasse::Negativ, verneint: false, gegenstand: Some("Leitsystem".into()) }
    }

    #[test]
    fn deine_entscheidung_zaehlt_und_laesst_sich_zuruecknehmen() {
        let (mut p, mut a) = mit_strittigem();
        let anfang = a.clone();
        assert_eq!(zaehlen(&a), Zaehlung { strittig: 1, du: 0, beispiele: 0 });
        assert_eq!(offen(&a), vec![1]);
        let vorher = a.kennzahlen.bewertbar;
        p.pruefen("Mal sehen, ob es hilft.", Klasse::Negativ);
        assert!(anwenden(&p, &mut a));
        let x = &a.abschnitte[1];
        assert_eq!(x.klasse, Klasse::Negativ);
        assert_eq!(x.hinweise, vec!["Von dir entschieden: Die beiden Modelle kommen zu verschiedenen Urteilen (neutral und negativ).".to_string()]);
        assert_eq!(x.entscheid.as_ref().unwrap().von, EntschiedenVon::Du);
        assert_eq!(a.kennzahlen.bewertbar, vorher + 1);
        assert_eq!(zaehlen(&a), Zaehlung { strittig: 0, du: 1, beispiele: 0 });
        assert!(offen(&a).is_empty());
        assert!(!anwenden(&p, &mut a), "nichts mehr zu tun");
        // Zurückgenommen: wieder strittig, genau wie vorher.
        p.pruefung_entfernen("Mal sehen, ob es hilft.");
        assert!(anwenden(&p, &mut a));
        assert_eq!(a, anfang);
    }

    #[test]
    fn bewertung_ersetzt_kein_urteil_des_verfahrens() {
        let (mut p, mut a) = mit_strittigem();
        p.pruefen("Das Essen war gut.", Klasse::Negativ);
        assert!(!anwenden(&p, &mut a));
        assert_eq!(a.abschnitte[0].klasse, Klasse::Positiv);
        assert!(a.abschnitte[0].entscheid.is_none());
    }

    #[test]
    fn beispiele_entscheiden_nur_strittiges_und_du_gehst_vor() {
        let (mut p, mut a) = mit_strittigem();
        let urteil = Urteil { klasse: Klasse::Negativ, belege: vec![beleg()], hinweise: vec![format!("{MIT_BEISPIELEN} …")] };
        let urteile: HashMap<String, Option<Urteil>> = [
            ("Mal sehen, ob es hilft.".to_string(), Some(urteil.clone())),
            ("Das Essen war gut.".to_string(), Some(Urteil { klasse: Klasse::Negativ, belege: vec![], hinweise: vec![] })),
        ]
        .into();
        assert!(beispiele_uebernehmen(&p, &mut a, &urteile));
        assert_eq!(a.abschnitte[0].klasse, Klasse::Positiv, "Urteil des Verfahrens bleibt");
        assert_eq!(a.abschnitte[1].klasse, Klasse::Negativ);
        assert_eq!(a.abschnitte[1].belege, vec![beleg()]);
        assert_eq!(zaehlen(&a), Zaehlung { strittig: 0, du: 0, beispiele: 1 });
        assert!(a.gegenstaende.iter().any(|g| g.name == "Leitsystem"), "Gegenstände neu gezählt");
        // Du entscheidest anders: deine Entscheidung gilt, das Urteil mit Beispielen bleibt für die Übereinstimmung.
        p.pruefen("Mal sehen, ob es hilft.", Klasse::Neutral);
        assert!(anwenden(&p, &mut a));
        let x = &a.abschnitte[1];
        assert_eq!((x.klasse, x.belege.len()), (Klasse::Neutral, 0));
        assert_eq!(x.entscheid.as_ref().unwrap().beispiele.as_ref().unwrap().klasse, Klasse::Negativ);
        assert!(!a.gegenstaende.iter().any(|g| g.name == "Leitsystem"));
        // Ohne deine Bewertung gilt wieder das Urteil mit Beispielen.
        p.pruefung_entfernen("Mal sehen, ob es hilft.");
        assert!(anwenden(&p, &mut a));
        assert_eq!(a.abschnitte[1].entscheid.as_ref().unwrap().von, EntschiedenVon::Beispiele);
        // Mit neuen Beispielen wieder uneinig: zurück zu strittig.
        assert!(beispiele_uebernehmen(&p, &mut a, &[("Mal sehen, ob es hilft.".to_string(), None)].into()));
        assert_eq!(zaehlen(&a), Zaehlung { strittig: 1, du: 0, beispiele: 0 });
    }
}
