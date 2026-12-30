//! Analysekern von Sentimental.
//!
//! Der Kern kennt keine Oberfläche und kein Betriebssystem. Er nimmt Quellen eines Projekts
//! (Texte), zerlegt sie lückenlos in Abschnitte, bewertet jeden Abschnitt mit einem
//! [`Verfahren`](verfahren::Verfahren), fasst die Ergebnisse statistisch zusammen und schreibt
//! Berichte. Die Desktop-App (`src-tauri`) ruft ihn auf; Tests prüfen ihn ohne App.
//!
//! Grundsätze (docs/KONZEPT.md):
//! - Jede Bewertung zeigt ihre Belege (die Wörter, auf denen sie beruht).
//! - Unsicheres wird als unsicher ausgewiesen, nicht geraten („nicht beurteilbar“).
//! - Jede Kennzahl nennt ihre Grundlage (Anzahl) und ihre Unsicherheit (95-%-Intervall).
//! - Bewertet werden Texte, nie Menschen (Einsatzgrenzen).

pub mod abschnitte;
pub mod bericht;
/// Datumsangaben (Tag, Monat oder Jahr genau). Sie liegen in einer eigenen kleinen Crate, damit
/// auch das Einlesen sie nutzen kann.
pub use sentiment_datum as datum;
pub mod entscheidung;
pub mod erzaehlung;
pub mod gegenstaende;
pub mod grafik;
pub mod guete;
pub mod modell;
pub mod pruefung;
pub mod referenz;
pub mod schrift;
pub mod sorgfalt;
pub mod sprachmodell;
pub mod statistik;
pub mod stimmungscheck;
pub mod tacho;
pub mod typst;
pub mod verfahren;
pub mod wortwolke;
pub mod zeit;
pub mod zeitbild;
pub mod zusammenfassung;

pub use modell::{Abschnitt, Analyse, Klasse, Projekt, Quelle, QuellenArt};
pub use verfahren::{Abbruch, Bewertung, DemoWortliste, Verfahren};

use std::collections::{HashMap, HashSet};

/// Analysiert alle Quellen eines Projekts mit einem Verfahren, das nicht als Ganzes scheitern
/// kann (wie die Demo-Wortliste). Für alle anderen: [`analysieren_mit`].
///
/// # Panics
/// Wenn das Verfahren als Ganzes scheitert.
/// Die Teile einer Quelle, die getrennt zerlegt werden: der ganze Text oder je Tabellenzeile ihr
/// Text samt der Leerzeile danach (lückenlos, in Reihenfolge).
fn stuecke(q: &Quelle) -> Vec<&str> {
    if q.zeilen.is_empty() {
        return vec![&q.text];
    }
    let mut grenzen: Vec<usize> = q.zeilen.iter().map(|z| z.von).filter(|&v| v > 0 && v < q.text.len()).collect();
    grenzen.push(q.text.len());
    let mut start = 0;
    let mut aus = Vec::with_capacity(grenzen.len());
    for g in grenzen {
        if g > start && q.text.is_char_boundary(g) {
            aus.push(&q.text[start..g]);
            start = g;
        }
    }
    aus
}

pub fn analysieren(projekt: &Projekt, verfahren: &dyn Verfahren) -> Analyse {
    analysieren_mit(projekt, verfahren, None, &mut |_, _| true).expect("Verfahren scheitert nicht als Ganzes")
}

/// Alle Abschnitte eines Projekts mit ihrer Lage: (Quelle, Nummer, Beginn im Quelltext, Text).
fn teile(projekt: &Projekt) -> Vec<(&Quelle, usize, usize, &str)> {
    let mut teile = Vec::new();
    for quelle in &projekt.quellen {
        let (mut beginn, mut nr) = (0, 0);
        // Tabellen Zeile für Zeile zerlegen, damit kein Abschnitt über eine Zeile hinausreicht.
        for stueck in stuecke(quelle) {
            for teil in abschnitte::zerlegen(stueck) {
                nr += 1;
                teile.push((quelle, nr, beginn, teil));
                beginn += teil.len();
            }
        }
    }
    teile
}

/// Die Texte, die noch zu bewerten sind, jeder nur einmal.
fn noch_offen<'a>(teile: &[(&Quelle, usize, usize, &'a str)], bekannt: impl Fn(&str) -> bool) -> Vec<&'a str> {
    let mut gesehen: HashSet<&str> = HashSet::new();
    teile.iter().map(|t| t.3).filter(|t| !bekannt(t.trim_end()) && gesehen.insert(t.trim_end())).collect()
}

/// Wie viele Texte [`analysieren_mit`] noch bewerten muss, wenn das Verfahren `kennung` rechnet
/// und die Analyse des Projekts als `vorher` dient (für die Anzeige, wie lange es dauert).
pub fn zu_bewerten(projekt: &Projekt, kennung: &str) -> usize {
    let bekannt: HashSet<&str> = projekt.analyse.iter().filter(|a| a.verfahren.kennung == kennung).flat_map(|a| &a.abschnitte).map(|a| a.text.trim_end()).collect();
    noch_offen(&teile(projekt), |t| bekannt.contains(t)).len()
}

/// Analysiert alle Quellen eines Projekts mit einem Verfahren.
///
/// - Gleiche Abschnittstexte werden einmal bewertet (Leerraum am Ende zählt nicht mit; er gehört
///   zum Abschnitt, ändert aber nichts an der Lage der Belege).
/// - Stammt `vorher` vom selben Verfahren (gleiche Kennung), werden seine Bewertungen für
///   unveränderte Abschnittstexte übernommen; bewertet wird nur Neues. Das spart beim
///   Sprachmodell viel Zeit und hält das Ergebnis über Wiederholungen gleich.
/// - `fortschritt(fertig, gesamt)` zählt die zu bewertenden Texte; `false` bricht ab.
pub fn analysieren_mit(
    projekt: &Projekt,
    verfahren: &dyn Verfahren,
    vorher: Option<&Analyse>,
    fortschritt: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Analyse, verfahren::Abbruch> {
    let info = verfahren.info();
    let teile = teile(projekt);
    let mut bekannt: HashMap<&str, Bewertung> = HashMap::new();
    if let Some(v) = vorher.filter(|v| v.verfahren.kennung == info.kennung) {
        for a in &v.abschnitte {
            // Nur das Urteil des Verfahrens; Entscheidungen von dir oder mit deinen Beispielen
            // kommen danach wieder hinzu (`entscheidung::anwenden`).
            let u = entscheidung::verfahrensurteil(a);
            bekannt.insert(a.text.trim_end(), Bewertung { klasse: u.klasse, belege: u.belege, hinweise: u.hinweise });
        }
    }
    let neu = noch_offen(&teile, |t| bekannt.contains_key(t));
    let gesamt = neu.len();
    if !fortschritt(0, gesamt) {
        return Err(verfahren::Abbruch::Abgebrochen);
    }
    let bewertungen = verfahren.bewerten_alle(&neu, &mut |fertig| fortschritt(fertig, gesamt))?;
    if bewertungen.len() != neu.len() {
        return Err(verfahren::Abbruch::Fehler("Das Verfahren hat nicht jeden Abschnitt bewertet.".into()));
    }
    let mut bewertet: HashMap<&str, Bewertung> = neu.into_iter().map(str::trim_end).zip(bewertungen).collect();
    bewertet.extend(bekannt);

    let mut alle = Vec::with_capacity(teile.len());
    for (quelle, nr, beginn, teil) in teile {
        let b = bewertet[teil.trim_end()].clone();
        // Bei Tabellen: die Zeile, in der der Abschnitt beginnt.
        let zeile = quelle.zeilen.partition_point(|z| z.von <= beginn).checked_sub(1).map(|i| &quelle.zeilen[i]);
        alle.push(Abschnitt {
            quelle_id: quelle.id.clone(),
            nr,
            text: teil.to_string(),
            klasse: b.klasse,
            belege: b.belege,
            hinweise: b.hinweise,
            zeile: zeile.map(|z| z.nr),
            datum: match quelle.tabelle.as_ref().and_then(|t| t.datumsspalte.as_ref()) {
                // Mit Datumsspalte zählt nur das Datum der Zeile; fehlt es dort, bleibt es offen.
                Some(_) => zeile.and_then(|z| z.datum.clone()),
                None => quelle.datum.clone(),
            },
            gruppe: zeile.and_then(|z| z.gruppe.clone()),
            zeit: quelle.zeitmarken.partition_point(|z| z.von <= beginn).checked_sub(1).map(|i| quelle.zeitmarken[i].sekunde),
            entscheid: None,
        });
    }
    let (kennzahlen, je_quelle, zeitraum, gruppen) = entscheidung::zaehlen_aus(projekt, &alle);
    let gegenstaende = gegenstaende::sammeln(&alle, verfahren);
    Ok(Analyse {
        erstellt: chrono::Utc::now(),
        verfahren: info,
        pruefsummen: projekt.quellen.iter().map(|q| (q.id.clone(), q.sha256.clone())).collect(),
        abschnitte: alle,
        kennzahlen,
        je_quelle,
        gegenstaende,
        zeitraum,
        gruppen,
        beispiele: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ganzes_projekt_wird_analysiert() {
        let mut p = Projekt::neu("Café-Bewertungen").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Gast 1", "Der Kuchen war hervorragend. Der Kaffee leider kalt.", None).unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "Gast 2", "Die Bedienung war freundlich.", None).unwrap();
        let a = analysieren(&p, &DemoWortliste);
        assert_eq!(a.abschnitte.len(), 3);
        assert_eq!(a.abschnitte.iter().map(|x| x.klasse).collect::<Vec<_>>(), vec![Klasse::Positiv, Klasse::Negativ, Klasse::Positiv]);
        assert_eq!(a.je_quelle.len(), 2);
        assert_eq!(a.kennzahlen.bewertbar, 3);
        assert!(p.analyse_aktuell(&a));
        assert!(a.gegenstaende.iter().any(|g| g.name == "Kaffee"));
        assert!(a.zeitraum.is_none() && a.gruppen.is_none());
    }

    /// Zählt, wie oft bewertet wird, und bricht auf Wunsch ab.
    struct Zaehler(std::sync::atomic::AtomicUsize, &'static str);
    impl Verfahren for Zaehler {
        fn info(&self) -> modell::VerfahrenInfo {
            modell::VerfahrenInfo { kennung: self.1.into(), ..DemoWortliste.info() }
        }
        fn bewerten(&self, a: &str) -> Bewertung {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            DemoWortliste.bewerten(a)
        }
        fn ist_wertungswort(&self, w: &str) -> bool {
            DemoWortliste.ist_wertungswort(w)
        }
    }

    #[test]
    fn gleiches_wird_einmal_bewertet_und_uebernommen() {
        let mut p = Projekt::neu("Wiederholung").unwrap();
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "A", "Danke. Das Essen war gut. Danke.", None).unwrap();
        let v = Zaehler(Default::default(), "zaehler");
        let mut schritte = Vec::new();
        let a = analysieren_mit(&p, &v, None, &mut |f, g| {
            schritte.push((f, g));
            true
        })
        .unwrap();
        assert_eq!(a.abschnitte.len(), 3);
        assert_eq!(v.0.load(std::sync::atomic::Ordering::SeqCst), 2, "„Danke.“ nur einmal");
        assert_eq!(schritte, vec![(0, 2), (1, 2), (2, 2)]);
        // Neue Quelle: nur ihr Abschnitt wird bewertet, der Rest übernommen.
        p.quelle_hinzufuegen(QuellenArt::Eingabe, "B", "Der Kaffee war kalt.", None).unwrap();
        let b = analysieren_mit(&p, &v, Some(&a), &mut |_, _| true).unwrap();
        assert_eq!(v.0.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert_eq!(b.abschnitte.len(), 4);
        // Anderes Verfahren: nichts übernommen.
        let w = Zaehler(Default::default(), "anderes");
        analysieren_mit(&p, &w, Some(&b), &mut |_, _| true).unwrap();
        assert_eq!(w.0.load(std::sync::atomic::Ordering::SeqCst), 3);
        // Abbruch.
        let r = analysieren_mit(&p, &w, None, &mut |f, _| f < 1);
        assert_eq!(r.unwrap_err(), Abbruch::Abgebrochen);
    }

    #[test]
    fn tabelle_ohne_datumsspalte_nimmt_das_datum_der_quelle() {
        use modell::{NeueZeile, TabellenInfo};
        let mut p = Projekt::neu("Umfrage").unwrap();
        let info = TabellenInfo { blatt: None, textspalte: "Antwort".into(), datumsspalte: None, gruppenspalte: None };
        let z = |nr, t: &str| NeueZeile { nr, text: t.into(), datum: None, gruppe: None };
        p.tabelle_hinzufuegen(QuellenArt::Datei, "umfrage.csv", None, info, vec![z(2, "Alles gut."), z(3, "Leider schlecht.")]).unwrap();
        let id = p.quellen[0].id.clone();
        p.datum_setzen(&id, "Mai 2026").unwrap();
        p.analyse = Some(analysieren(&p, &DemoWortliste));
        let daten = |p: &Projekt| p.analyse.as_ref().unwrap().abschnitte.iter().map(|x| x.datum.clone()).collect::<Vec<_>>();
        assert_eq!(daten(&p), vec![Some("2026-05".into()), Some("2026-05".into())]);
        // Auch nach der Analyse gilt die neue Angabe sofort.
        p.datum_setzen(&id, "2025").unwrap();
        assert_eq!(daten(&p), vec![Some("2025".into()), Some("2025".into())]);
    }

    #[test]
    fn tabellenzeilen_mit_datum_und_gruppe() {
        use modell::{NeueZeile, TabellenInfo};
        let mut p = Projekt::neu("Umfrage").unwrap();
        let info = TabellenInfo { blatt: None, textspalte: "Antwort".into(), datumsspalte: Some("Datum".into()), gruppenspalte: Some("Filiale".into()) };
        let z = |nr, t: &str, d: &str, g: Option<&str>| NeueZeile { nr, text: t.into(), datum: Some(d.into()), gruppe: g.map(Into::into) };
        p.tabelle_hinzufuegen(
            QuellenArt::Datei,
            "umfrage.csv",
            None,
            info,
            vec![
                z(2, "Der Service war freundlich. Das Essen war kalt.", "2026-11-28", Some("Nord")),
                z(3, "Alles gut.", "2026-11-29", Some("Süd")),
                z(4, "Leider schlecht.\nNie wieder.", "2026-11-29", None),
            ],
        )
        .unwrap();
        let w = p.quelle_hinzufuegen(QuellenArt::Adresse, "Artikel", "Ein hervorragender Abend.", None).unwrap();
        w.datum = Some("2026-11-30".into());
        let a = analysieren(&p, &DemoWortliste);
        let lage: Vec<(Option<usize>, Option<&str>, Option<&str>)> = a.abschnitte.iter().map(|x| (x.zeile, x.datum.as_deref(), x.gruppe.as_deref())).collect();
        assert_eq!(
            lage,
            vec![
                (Some(2), Some("2026-11-28"), Some("Nord")),
                (Some(2), Some("2026-11-28"), Some("Nord")),
                (Some(3), Some("2026-11-29"), Some("Süd")),
                (Some(4), Some("2026-11-29"), None),
                (Some(4), Some("2026-11-29"), None),
                (None, Some("2026-11-30"), None),
            ]
        );
        let z = a.zeitraum.unwrap();
        // Wenige Abschnitte: die gröbste Einheit mit zwei belegten Zeiträumen (KW 48 und KW 49).
        assert_eq!((z.einheit, z.punkte.len()), (modell::Zeiteinheit::Woche, 2));
        let g = a.gruppen.unwrap();
        assert_eq!(g.je_gruppe.iter().map(|x| (x.gruppe.as_str(), x.beitraege, x.kennzahlen.abschnitte)).collect::<Vec<_>>(), vec![("Nord", 1, 2), ("Süd", 1, 1)]);
        // Mit Datumsspalte nimmt die Tabelle kein Datum von Hand an.
        let id = p.quellen[0].id.clone();
        assert!(p.datum_setzen(&id, "2026").is_err());
        assert_eq!((g.spalte.as_deref(), g.ohne_gruppe, g.zusammengefasst), (Some("Filiale"), 2, 0));
    }

    #[test]
    fn zeile_ohne_buchstaben_bleibt_eigener_abschnitt() {
        use modell::{NeueZeile, TabellenInfo};
        let mut p = Projekt::neu("Umfrage").unwrap();
        let info = TabellenInfo { blatt: None, textspalte: "Antwort".into(), datumsspalte: None, gruppenspalte: Some("Filiale".into()) };
        let z = |nr, t: &str, g: &str| NeueZeile { nr, text: t.into(), datum: None, gruppe: Some(g.into()) };
        p.tabelle_hinzufuegen(QuellenArt::Datei, "umfrage.csv", None, info, vec![z(2, "Das Essen war gut.", "Nord"), z(3, "😡", "Süd"), z(4, "Schlecht.", "Nord")]).unwrap();
        let a = analysieren(&p, &DemoWortliste);
        let teile: Vec<(&str, Option<usize>, Option<&str>)> = a.abschnitte.iter().map(|x| (x.text.trim_end(), x.zeile, x.gruppe.as_deref())).collect();
        assert_eq!(teile, vec![("Das Essen war gut.", Some(2), Some("Nord")), ("😡", Some(3), Some("Süd")), ("Schlecht.", Some(4), Some("Nord"))]);
        assert_eq!(a.abschnitte[1].klasse, Klasse::NichtBeurteilbar);
        assert_eq!(a.abschnitte.iter().map(|x| x.text.as_str()).collect::<String>(), p.quellen[0].text);
    }

    #[test]
    fn abschrift_mit_zeiten() {
        use modell::Zeitmarke;
        let mut p = Projekt::neu("Hotel").unwrap();
        let q = p.quelle_hinzufuegen(QuellenArt::Datei, "interview.mp3", "Guten Tag. Das Zimmer war schön.\nDas Essen war kalt.", None).unwrap();
        q.zeitmarken = vec![Zeitmarke { von: 0, sekunde: 0.4 }, Zeitmarke { von: 11, sekunde: 2.5 }, Zeitmarke { von: 34, sekunde: 75.0 }];
        let a = analysieren(&p, &DemoWortliste);
        assert_eq!(a.abschnitte.iter().map(|x| x.zeit).collect::<Vec<_>>(), vec![Some(0.4), Some(2.5), Some(75.0)]);
        // Ältere Projekte ohne Zeitmarken lassen sich weiter laden.
        let mut alt = serde_json::to_value(&p).unwrap();
        alt["quellen"][0].as_object_mut().unwrap().remove("zeitmarken");
        assert!(serde_json::from_value::<Projekt>(alt).unwrap().quellen[0].zeitmarken.is_empty());
    }
}
