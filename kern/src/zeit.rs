//! Zeitraum der Quellen, Verlauf über die Zeit und Vergleich nach Gruppen.
//!
//! **Zeitraum.** Der Zeitraum einer Analyse ist die Zeit, aus der ihre Texte stammen: vom
//! frühesten bis zum spätesten Datum der Quellen (bei Tabellen mit Datumsspalte: der Zeilen). Er
//! wird nicht eigens festgelegt, er ergibt sich aus den Quellen. Das Datum sagt, wann ein Text
//! entstanden oder erschienen ist; es sagt nicht, über welche Zeit er spricht, und nicht, wann
//! die Analyse lief. So trägt dieselbe Regel einen Spielbericht (Quellen aus fünf Tagen) wie
//! eine Sammlung zu einer historischen Person (Quellen aus zwei Jahrhunderten). Angaben können
//! einen Tag, einen Monat oder nur ein Jahr meinen ([`crate::datum`]); der Zeitraum ist so grob
//! wie die gröbste von ihnen.
//!
//! **Verlauf.** Die Zeiteinheit ist die feinste, die zu allen Angaben passt, höchstens
//! [`ZEITRAEUME_MAX`] Plätze auf der Achse braucht und in einem belegten Zeitraum im Mittel
//! mindestens [`JE_ZEITRAUM_MIN`] bewertbare Abschnitte hat; reicht keine dafür, gilt die
//! gröbste, die noch zwei belegte Zeiträume hat. Liegen zwischen zwei belegten Zeiträumen
//! mindestens [`LUECKE_MIN`] leere, wird die Achse dort unterbrochen: So bleiben Quellen von 1863
//! und von 2024 in einem Bild lesbar. Was zwischen zwei Unterbrechungen liegt, ist ein
//! Zeitabschnitt.
//!
//! **Stichtag.** Ein Ereignis mit Datum (freiwillig) teilt die datierten Abschnitte in „davor“
//! und „ab dann“. Angaben, die zu grob sind, um sie einer Seite zuzuordnen, zählen zu keiner.
//!
//! Alles beruht auf denselben Kennzahlen wie die Gesamtauswertung (Anteile mit 95-%-Intervall).

use crate::datum::{Datum, Genauigkeit, Spanne};
use crate::modell::{Abschnitt, Analyse, Gruppen, GruppenKennzahlen, Kennzahlen, Projekt, Zeiteinheit, Zeitpunkt, Zeitreihe};
use crate::statistik::kennzahlen;
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Höchstens so viele Plätze auf der Zeitachse (außer bei Jahrhunderten).
pub const ZEITRAEUME_MAX: usize = 40;
/// Angestrebte bewertbare Abschnitte je belegtem Zeitraum.
pub const JE_ZEITRAUM_MIN: usize = 10;
/// Ab so vielen leeren Zeiträumen in Folge wird die Achse unterbrochen.
pub const LUECKE_MIN: usize = 3;
/// Höchstens so viele Gruppen einzeln; der Rest heißt „Übrige“.
pub const GRUPPEN_MAX: usize = 12;

/// Je Gruppe: die Zeilen (Quelle, Nummer) und die Klassen ihrer Abschnitte.
type JeGruppe<'a> = HashMap<&'a str, (HashSet<(&'a str, usize)>, Vec<crate::Klasse>)>;

const MONATE: [&str; 12] = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];

const EINHEITEN: [Zeiteinheit; 6] = [Zeiteinheit::Tag, Zeiteinheit::Woche, Zeiteinheit::Monat, Zeiteinheit::Jahr, Zeiteinheit::Jahrzehnt, Zeiteinheit::Jahrhundert];

fn neujahr(jahr: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(jahr, 1, 1).expect("gültig")
}

/// Eine Einheit passt nur zu Angaben, die mindestens so genau sind: Tage und Wochen brauchen
/// einen Tag, Monate einen Monat.
fn passt(e: Zeiteinheit, grob: Genauigkeit) -> bool {
    match e {
        Zeiteinheit::Tag | Zeiteinheit::Woche => grob == Genauigkeit::Tag,
        Zeiteinheit::Monat => grob <= Genauigkeit::Monat,
        _ => true,
    }
}

/// Erster Tag des Zeitraums, in dem `d` liegt. Jahrhunderte zählen wie üblich von 1 bis 100
/// (das 19. Jahrhundert reicht von 1801 bis 1900).
fn beginn(d: NaiveDate, e: Zeiteinheit) -> NaiveDate {
    match e {
        Zeiteinheit::Tag => d,
        Zeiteinheit::Woche => d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64),
        Zeiteinheit::Monat => NaiveDate::from_ymd_opt(d.year(), d.month(), 1).expect("gültig"),
        Zeiteinheit::Jahr => neujahr(d.year()),
        Zeiteinheit::Jahrzehnt => neujahr(d.year() - d.year().rem_euclid(10)),
        Zeiteinheit::Jahrhundert => neujahr((d.year() - 1).div_euclid(100) * 100 + 1),
    }
}

/// Beginn des folgenden Zeitraums.
fn naechster(d: NaiveDate, e: Zeiteinheit) -> NaiveDate {
    match e {
        Zeiteinheit::Tag => d + chrono::Duration::days(1),
        Zeiteinheit::Woche => d + chrono::Duration::days(7),
        Zeiteinheit::Monat => d.checked_add_months(chrono::Months::new(1)).expect("gültig"),
        Zeiteinheit::Jahr => neujahr(d.year() + 1),
        Zeiteinheit::Jahrzehnt => neujahr(d.year() + 10),
        Zeiteinheit::Jahrhundert => neujahr(d.year() + 100),
    }
}

fn bezeichnung(d: NaiveDate, e: Zeiteinheit) -> String {
    match e {
        Zeiteinheit::Tag => d.format("%d.%m.%Y").to_string(),
        Zeiteinheit::Woche => {
            let w = d.iso_week();
            format!("KW {}/{}", w.week(), w.year())
        }
        Zeiteinheit::Monat => format!("{} {}", MONATE[d.month0() as usize], d.year()),
        Zeiteinheit::Jahr => d.year().to_string(),
        Zeiteinheit::Jahrzehnt => format!("{}er", d.year()),
        Zeiteinheit::Jahrhundert => format!("{}. Jh.", (d.year() - 1).div_euclid(100) + 1),
    }
}

/// Wie viele Zeiträume `b` hinter `a` liegt (beides Anfänge von Zeiträumen, `a <= b`).
fn abstand(a: NaiveDate, b: NaiveDate, e: Zeiteinheit) -> usize {
    (match e {
        Zeiteinheit::Tag => (b - a).num_days(),
        Zeiteinheit::Woche => (b - a).num_days() / 7,
        Zeiteinheit::Monat => ((b.year() - a.year()) * 12 + b.month() as i32 - a.month() as i32) as i64,
        Zeiteinheit::Jahr => (b.year() - a.year()) as i64,
        Zeiteinheit::Jahrzehnt => ((b.year() - a.year()) / 10) as i64,
        Zeiteinheit::Jahrhundert => ((b.year() - a.year()) / 100) as i64,
    })
    .max(0) as usize
}

/// Plätze auf der Achse: belegte Zeiträume, einzelne leere dazwischen und je Unterbrechung einer.
fn plaetze(belegt: &[NaiveDate], e: Zeiteinheit) -> usize {
    belegt.len()
        + belegt
            .windows(2)
            .map(|w| match abstand(w[0], w[1], e).saturating_sub(1) {
                leer if leer >= LUECKE_MIN => 1,
                leer => leer,
            })
            .sum::<usize>()
}

/// Wählt die Zeiteinheit (siehe Moduldokumentation). `daten`: Datum und ob der Abschnitt
/// bewertbar ist.
fn einheit_waehlen(daten: &[(Datum, bool)]) -> Option<Zeiteinheit> {
    let grob = daten.iter().map(|d| d.0.genauigkeit()).max()?;
    let bewertbar = daten.iter().filter(|d| d.1).count();
    let mut gewaehlt = None;
    for e in EINHEITEN.into_iter().filter(|e| passt(*e, grob)) {
        let alle: Vec<NaiveDate> = daten.iter().map(|d| beginn(d.0.erster(), e)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        if e != Zeiteinheit::Jahrhundert && plaetze(&alle, e) > ZEITRAEUME_MAX {
            continue;
        }
        let belegt = daten.iter().filter(|d| d.1).map(|d| beginn(d.0.erster(), e)).collect::<HashSet<_>>().len();
        if belegt < 2 {
            break;
        }
        gewaehlt = Some(e);
        if bewertbar >= JE_ZEITRAUM_MIN * belegt {
            break;
        }
    }
    gewaehlt
}

/// Die Abschnitte mit lesbarem Datum.
fn datiert(abschnitte: &[Abschnitt]) -> Vec<(Datum, &Abschnitt)> {
    abschnitte.iter().filter_map(|a| a.datum.as_deref().and_then(Datum::aus_iso).map(|d| (d, a))).collect()
}

/// Verlauf über die Zeit nach dem Datum der Abschnitte; `None`, wenn weniger als zwei Zeiträume
/// bewertbare Abschnitte mit Datum haben.
pub fn zeitreihe(abschnitte: &[Abschnitt]) -> Option<Zeitreihe> {
    let mit_datum = datiert(abschnitte);
    let einheit = einheit_waehlen(&mit_datum.iter().map(|(d, a)| (*d, a.klasse != crate::Klasse::NichtBeurteilbar)).collect::<Vec<_>>())?;
    let mut je: BTreeMap<NaiveDate, Vec<crate::Klasse>> = BTreeMap::new();
    for (d, a) in &mit_datum {
        je.entry(beginn(d.erster(), einheit)).or_default().push(a.klasse);
    }
    let mut punkte: Vec<Zeitpunkt> = Vec::new();
    let mut vorher: Option<NaiveDate> = None;
    let punkt = |t: NaiveDate, klassen: Vec<crate::Klasse>, luecke_davor: Option<usize>| Zeitpunkt {
        von: t.format("%Y-%m-%d").to_string(),
        bezeichnung: bezeichnung(t, einheit),
        kennzahlen: kennzahlen(klassen),
        luecke_davor,
    };
    for (t, klassen) in je {
        let mut luecke = None;
        if let Some(v) = vorher {
            let leer = abstand(v, t, einheit).saturating_sub(1);
            if leer >= LUECKE_MIN {
                luecke = Some(leer);
            } else {
                // Einzelne leere Zeiträume bleiben als Lücke im Bild.
                let mut z = naechster(v, einheit);
                while z < t {
                    punkte.push(punkt(z, Vec::new(), None));
                    z = naechster(z, einheit);
                }
            }
        }
        punkte.push(punkt(t, klassen, luecke));
        vorher = Some(t);
    }
    Some(Zeitreihe { einheit, punkte, ohne_datum: abschnitte.len() - mit_datum.len() })
}

/// Erster Tag nach dem Zeitraum, der an `von` beginnt.
pub(crate) fn ende(von: NaiveDate, e: Zeiteinheit) -> NaiveDate {
    naechster(von, e)
}

/// Lage eines Datums in den Punkten eines Verlaufs.
pub fn platz(z: &Zeitreihe, d: &Datum) -> Option<usize> {
    let von = beginn(d.erster(), z.einheit).format("%Y-%m-%d").to_string();
    z.punkte.iter().position(|p| p.von == von)
}

/// Ein zusammenhängender Teil des Zeitraums, ohne lange Strecke ohne Quellen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitabschnitt {
    /// „1863–1865“, „14.–18. Mai 2026“
    pub kurz: String,
    pub kennzahlen: Kennzahlen,
}

/// Die datierten Abschnitte vor und ab einem Stichtag.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stichtagvergleich {
    pub name: String,
    /// „15. Mai 2026“
    pub datum: String,
    pub davor: Kennzahlen,
    pub ab: Kennzahlen,
    /// Abschnitte, deren Datum zu grob ist, um sie einer Seite zuzuordnen.
    pub unklar: usize,
}

/// Aus welcher Zeit die Texte einer Analyse stammen.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Zeitraum {
    /// Frühestes und spätestes Datum in gespeicherter Form.
    pub von: String,
    pub bis: String,
    /// „14.–18. Mai 2026“, „1863–2024“
    pub kurz: String,
    /// Nach „Die Quellen stammen …“: „vom 14. bis 18. Mai 2026“.
    pub im_satz: String,
    /// „5 Tage“, „161 Jahre“; fehlt, wenn alles vom selben Datum stammt.
    pub dauer: Option<String>,
    /// Quellen mit Datum (bei Tabellen: mit mindestens einer datierten Zeile).
    pub quellen_mit: usize,
    pub quellen_ohne: usize,
    /// Davon von Hand datiert.
    pub von_hand: usize,
    /// Abschnitte ohne Datum.
    pub ohne_datum: usize,
    /// Mindestens zwei, wenn die Zeitachse unterbrochen ist; sonst leer.
    pub abschnitte: Vec<Zeitabschnitt>,
    pub stichtag: Option<Stichtagvergleich>,
}

/// Aus welcher Zeit die Quellen stammen, schon bevor sie analysiert sind.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quellenzeit {
    pub kurz: String,
    pub dauer: Option<String>,
    /// Quellen ganz ohne Datum.
    pub quellen_ohne: usize,
}

/// Der Zeitraum nach den Daten der Quellen und Tabellenzeilen; `None`, solange keine datiert ist.
pub fn quellenzeit(p: &Projekt) -> Option<Quellenzeit> {
    let daten = |q: &crate::modell::Quelle| -> Vec<Datum> {
        let zeilen = q.zeilen.iter().filter_map(|z| z.datum.as_deref());
        q.datum.as_deref().into_iter().chain(zeilen).filter_map(Datum::aus_iso).collect()
    };
    let je: Vec<Vec<Datum>> = p.quellen.iter().map(daten).collect();
    let quellen_ohne = je.iter().filter(|d| d.is_empty()).count();
    let spanne = Spanne::aus(je.into_iter().flatten())?;
    Some(Quellenzeit { kurz: spanne.kurz(), dauer: spanne.dauer(), quellen_ohne })
}

/// Der Zeitraum der Quellen; `None`, wenn kein Abschnitt ein Datum hat.
pub fn zeitraum(p: &Projekt, a: &Analyse) -> Option<Zeitraum> {
    let mit_datum = datiert(&a.abschnitte);
    let spanne = Spanne::aus(mit_datum.iter().map(|(d, _)| *d))?;
    let mit: HashSet<&str> = mit_datum.iter().map(|(_, x)| x.quelle_id.as_str()).collect();
    let alle: HashSet<&str> = a.abschnitte.iter().map(|x| x.quelle_id.as_str()).collect();
    let von_hand = p.quellen.iter().filter(|q| q.datum_von_hand && mit.contains(q.id.as_str())).count();

    // Zeitabschnitte: was zwischen zwei Unterbrechungen der Achse liegt.
    let mut abschnitte = Vec::new();
    if let Some(z) = a.zeitraum.as_ref().filter(|z| z.punkte.iter().any(|p| p.luecke_davor.is_some())) {
        let anfaenge: Vec<NaiveDate> =
            z.punkte.iter().enumerate().filter(|(i, p)| *i == 0 || p.luecke_davor.is_some()).filter_map(|(_, p)| NaiveDate::parse_from_str(&p.von, "%Y-%m-%d").ok()).collect();
        let mut je: Vec<(Vec<Datum>, Vec<crate::Klasse>)> = vec![(Vec::new(), Vec::new()); anfaenge.len()];
        for (d, x) in &mit_datum {
            let i = anfaenge.partition_point(|t| *t <= beginn(d.erster(), z.einheit)).saturating_sub(1);
            if let Some(e) = je.get_mut(i) {
                e.0.push(*d);
                e.1.push(x.klasse);
            }
        }
        abschnitte = je.into_iter().filter_map(|(daten, klassen)| Some(Zeitabschnitt { kurz: Spanne::aus(daten)?.kurz(), kennzahlen: kennzahlen(klassen) })).collect();
    }

    let stichtag = p.stichtag.as_ref().and_then(|s| {
        let tag = Datum::aus_iso(&s.datum)?;
        let (mut davor, mut ab, mut unklar) = (Vec::new(), Vec::new(), 0);
        for (d, x) in &mit_datum {
            if d.letzter() < tag.erster() {
                davor.push(x.klasse);
            } else if d.erster() >= tag.erster() {
                ab.push(x.klasse);
            } else {
                unklar += 1;
            }
        }
        Some(Stichtagvergleich { name: s.name.clone(), datum: tag.lang(), davor: kennzahlen(davor), ab: kennzahlen(ab), unklar })
    });

    Some(Zeitraum {
        von: spanne.von.iso(),
        bis: spanne.bis.iso(),
        kurz: spanne.kurz(),
        im_satz: spanne.im_satz(),
        dauer: spanne.dauer(),
        quellen_mit: mit.len(),
        quellen_ohne: alle.len() - mit.len(),
        von_hand,
        ohne_datum: a.abschnitte.len() - mit_datum.len(),
        abschnitte,
        stichtag,
    })
}

/// Vergleich nach der Gruppenspalte von Tabellen; `None` bei weniger als zwei Gruppen.
pub fn gruppen(projekt: &Projekt, abschnitte: &[Abschnitt]) -> Option<Gruppen> {
    let mit_spalte: HashSet<&str> = projekt.quellen.iter().filter(|q| q.tabelle.as_ref().is_some_and(|t| t.gruppenspalte.is_some())).map(|q| q.id.as_str()).collect();
    let mut je: JeGruppe = HashMap::new();
    let mut ohne_gruppe = 0;
    for a in abschnitte.iter().filter(|a| mit_spalte.contains(a.quelle_id.as_str())) {
        match a.gruppe.as_deref() {
            Some(g) => {
                let e = je.entry(g).or_default();
                e.0.insert((a.quelle_id.as_str(), a.zeile.unwrap_or(0)));
                e.1.push(a.klasse);
            }
            None => ohne_gruppe += 1,
        }
    }
    if je.len() < 2 {
        return None;
    }
    let mut liste: Vec<(&str, usize, Vec<crate::Klasse>)> = je.into_iter().map(|(g, (zeilen, k))| (g, zeilen.len(), k)).collect();
    liste.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.len().cmp(&a.2.len())).then(a.0.cmp(b.0)));
    let mut je_gruppe: Vec<GruppenKennzahlen> = Vec::new();
    let mut zusammengefasst = 0;
    let (mut uebrige_beitraege, mut uebrige) = (0, Vec::new());
    for (i, (g, beitraege, klassen)) in liste.into_iter().enumerate() {
        if i < GRUPPEN_MAX {
            je_gruppe.push(GruppenKennzahlen { gruppe: g.to_string(), beitraege, kennzahlen: kennzahlen(klassen) });
        } else {
            zusammengefasst += 1;
            uebrige_beitraege += beitraege;
            uebrige.extend(klassen);
        }
    }
    if zusammengefasst > 0 {
        je_gruppe.push(GruppenKennzahlen { gruppe: format!("Übrige ({zusammengefasst} Gruppen)"), beitraege: uebrige_beitraege, kennzahlen: kennzahlen(uebrige) });
    }
    let spalten: HashSet<&str> = projekt.quellen.iter().filter(|q| mit_spalte.contains(q.id.as_str())).filter_map(|q| q.tabelle.as_ref()?.gruppenspalte.as_deref()).collect();
    let spalte = (spalten.len() == 1).then(|| spalten.into_iter().next().expect("eine").to_string());
    Some(Gruppen { spalte, je_gruppe, zusammengefasst, ohne_gruppe })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Klasse;

    fn ab(datum: Option<&str>, klasse: Klasse) -> Abschnitt {
        Abschnitt {
            quelle_id: "q".into(),
            nr: 1,
            text: "x".into(),
            klasse,
            belege: vec![],
            hinweise: vec![],
            zeile: None,
            datum: datum.map(Into::into),
            gruppe: None,
            zeit: None,
            entscheid: None,
        }
    }

    fn tag(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn zeitraeume_und_bezeichnungen() {
        assert_eq!(beginn(tag("2026-12-03"), Zeiteinheit::Woche), tag("2026-11-30"));
        assert_eq!(bezeichnung(tag("2026-11-30"), Zeiteinheit::Woche), "KW 49/2026");
        assert_eq!(bezeichnung(tag("2027-01-01"), Zeiteinheit::Woche), "KW 53/2026");
        assert_eq!(bezeichnung(tag("2026-03-01"), Zeiteinheit::Monat), "Mär 2026");
        assert_eq!(naechster(tag("2026-01-31"), Zeiteinheit::Monat), tag("2026-02-28"));
        assert_eq!(abstand(tag("2026-01-01"), tag("2027-02-01"), Zeiteinheit::Monat), 13);
        assert_eq!(abstand(tag("2026-11-23"), tag("2026-12-07"), Zeiteinheit::Woche), 2);
        // Jahrzehnte und Jahrhunderte.
        assert_eq!((beginn(tag("1863-11-19"), Zeiteinheit::Jahrzehnt), bezeichnung(tag("1860-01-01"), Zeiteinheit::Jahrzehnt)), (tag("1860-01-01"), "1860er".into()));
        assert_eq!((beginn(tag("1900-06-01"), Zeiteinheit::Jahrhundert), bezeichnung(tag("1801-01-01"), Zeiteinheit::Jahrhundert)), (tag("1801-01-01"), "19. Jh.".into()));
        assert_eq!(beginn(tag("2001-01-01"), Zeiteinheit::Jahrhundert), tag("2001-01-01"));
        assert_eq!(naechster(tag("1801-01-01"), Zeiteinheit::Jahrhundert), tag("1901-01-01"));
        assert_eq!(abstand(tag("1860-01-01"), tag("2020-01-01"), Zeiteinheit::Jahrzehnt), 16);
        assert_eq!(abstand(tag("1801-01-01"), tag("2001-01-01"), Zeiteinheit::Jahrhundert), 2);
        // Plätze: belegte, einzelne leere, je Unterbrechung einer.
        assert_eq!(plaetze(&[tag("2026-05-14"), tag("2026-05-16"), tag("2026-05-25")], Zeiteinheit::Tag), 3 + 1 + 1);
    }

    #[test]
    fn einheit_nach_menge() {
        // Viele Abschnitte an wenigen Tagen: Tage.
        let mut l: Vec<Abschnitt> = (0..30).map(|i| ab(Some(["2026-11-28", "2026-11-29", "2026-12-01"][i % 3]), Klasse::Positiv)).collect();
        l.push(ab(None, Klasse::Negativ));
        let z = zeitreihe(&l).unwrap();
        assert_eq!(z.einheit, Zeiteinheit::Tag);
        assert_eq!(z.punkte.len(), 4, "auch der leere 30.11. ist dabei");
        assert_eq!(z.punkte[2].kennzahlen.abschnitte, 0);
        assert_eq!(z.punkte[0].bezeichnung, "28.11.2026");
        assert_eq!(z.ohne_datum, 1);
        // Wenige Abschnitte über Wochen verteilt: Wochen oder Monate, damit je Zeitraum genug zusammenkommt.
        let l: Vec<Abschnitt> = (0..12).map(|i| ab(Some(&format!("2026-{:02}-{:02}", 9 + i / 4, 1 + (i % 4) * 7)), Klasse::Neutral)).collect();
        let z = zeitreihe(&l).unwrap();
        assert_eq!(z.einheit, Zeiteinheit::Monat);
        assert_eq!(z.punkte.iter().map(|p| p.bezeichnung.as_str()).collect::<Vec<_>>(), vec!["Sep 2026", "Okt 2026", "Nov 2026"]);
        // Nur ein Zeitraum oder gar kein Datum: kein Verlauf.
        assert!(zeitreihe(&[ab(Some("2026-11-28"), Klasse::Positiv), ab(Some("2026-11-28"), Klasse::Negativ)]).is_none());
        assert!(zeitreihe(&[ab(None, Klasse::Positiv)]).is_none());
        // Nicht beurteilbare Abschnitte allein machen keinen Zeitraum.
        assert!(zeitreihe(&[ab(Some("2026-11-28"), Klasse::Positiv), ab(Some("2026-11-29"), Klasse::NichtBeurteilbar)]).is_none());
        // Zwei einzelne Abschnitte aus zwei Jahrhunderten: die gröbste Einheit mit zwei belegten Zeiträumen.
        let z = zeitreihe(&[ab(Some("1990-05-01"), Klasse::Positiv), ab(Some("2026-05-01"), Klasse::Negativ)]).unwrap();
        assert_eq!((z.einheit, z.punkte.len()), (Zeiteinheit::Jahrhundert, 2));
    }

    fn viele(datum: &str, n: usize, klasse: Klasse) -> Vec<Abschnitt> {
        (0..n).map(|_| ab(Some(datum), klasse)).collect()
    }

    #[test]
    fn lange_luecken_unterbrechen_die_achse() {
        // Quellen von 1863, 1865, 1909 und 2024, alle auf den Tag datiert und reichlich Text.
        let mut l = viele("1863-11-19", 12, Klasse::Positiv);
        l.extend(viele("1865-03-04", 12, Klasse::Neutral));
        l.extend(viele("1909-02-12", 12, Klasse::Positiv));
        l.extend(viele("2024-02-12", 12, Klasse::Negativ));
        let z = zeitreihe(&l).unwrap();
        assert_eq!(z.einheit, Zeiteinheit::Tag, "die feinste Einheit genügt, weil lange Lücken nur einen Platz brauchen");
        assert_eq!(z.punkte.iter().map(|p| p.bezeichnung.as_str()).collect::<Vec<_>>(), vec!["19.11.1863", "04.03.1865", "12.02.1909", "12.02.2024"]);
        assert_eq!(z.punkte[0].luecke_davor, None);
        assert!(z.punkte[1..].iter().all(|p| p.luecke_davor.is_some_and(|n| n >= LUECKE_MIN)));
        // Nur auf das Jahr datiert: Jahre, mit einem einzelnen leeren Jahr dazwischen und zwei Unterbrechungen.
        let mut l = viele("1863", 12, Klasse::Positiv);
        l.extend(viele("1865", 12, Klasse::Neutral));
        l.extend(viele("1909", 12, Klasse::Positiv));
        l.extend(viele("2024-02-12", 12, Klasse::Negativ));
        let z = zeitreihe(&l).unwrap();
        assert_eq!(z.einheit, Zeiteinheit::Jahr, "eine Jahresangabe lässt keine feinere Einheit zu");
        assert_eq!(
            z.punkte.iter().map(|p| (p.bezeichnung.as_str(), p.luecke_davor)).collect::<Vec<_>>(),
            vec![("1863", None), ("1864", None), ("1865", None), ("1909", Some(43)), ("2024", Some(114))]
        );
        assert_eq!(z.punkte[1].kennzahlen.abschnitte, 0);
        // Wenig Text je Jahr: gröbere Einheit, damit je Zeitraum genug zusammenkommt.
        let mut l = viele("1863", 3, Klasse::Positiv);
        l.extend(viele("1865", 3, Klasse::Neutral));
        l.extend(viele("1909", 3, Klasse::Positiv));
        l.extend(viele("2024", 11, Klasse::Negativ));
        let z = zeitreihe(&l).unwrap();
        assert_eq!(z.einheit, Zeiteinheit::Jahrhundert);
        assert_eq!(z.punkte.iter().map(|p| p.bezeichnung.as_str()).collect::<Vec<_>>(), vec!["19. Jh.", "20. Jh.", "21. Jh."]);
        // Monatsangaben neben Tagen: Monate.
        let mut l = viele("2026-03", 12, Klasse::Positiv);
        l.extend(viele("2026-05-14", 12, Klasse::Negativ));
        let z = zeitreihe(&l).unwrap();
        assert_eq!((z.einheit, z.punkte.len()), (Zeiteinheit::Monat, 3));
    }

    #[test]
    fn zeitraum_mit_abschnitten_und_stichtag() {
        use crate::modell::{QuellenArt, Stichtag};
        let mut p = Projekt::neu("Zeit").unwrap();
        let ids: Vec<String> = (0..4).map(|i| p.quelle_hinzufuegen(QuellenArt::Eingabe, &format!("Q{i}"), "Text.", None).unwrap().id.clone()).collect();
        let mut a = crate::analysieren(&p, &crate::DemoWortliste);
        let mut l = Vec::new();
        for (i, (datum, n, klasse)) in
            [(Some("1863-11-19"), 12, Klasse::Positiv), (Some("1865"), 12, Klasse::Neutral), (Some("2024-02-12"), 12, Klasse::Negativ), (None, 5, Klasse::Neutral)]
                .into_iter()
                .enumerate()
        {
            for _ in 0..n {
                let mut x = ab(datum, klasse);
                x.quelle_id = ids[i].clone();
                l.push(x);
            }
        }
        a.abschnitte = l;
        p.quellen[1].datum_von_hand = true;
        crate::entscheidung::neu_zaehlen(&p, &mut a);
        let z = zeitraum(&p, &a).unwrap();
        assert_eq!((z.von.as_str(), z.bis.as_str(), z.kurz.as_str()), ("1863", "2024", "1863–2024"));
        assert_eq!(z.im_satz, "aus den Jahren 1863 bis 2024");
        assert_eq!(z.dauer.as_deref(), Some("161 Jahre"));
        assert_eq!((z.quellen_mit, z.quellen_ohne, z.von_hand, z.ohne_datum), (3, 1, 1, 5));
        assert_eq!(z.abschnitte.iter().map(|x| (x.kurz.as_str(), x.kennzahlen.abschnitte)).collect::<Vec<_>>(), vec![("1863–1865", 24), ("12. Februar 2024", 12)]);
        assert_eq!(z.stichtag, None);
        // Stichtag 1865: Das Jahr 1865 selbst und alles Spätere zählt „ab dann“.
        p.stichtag = Some(Stichtag { name: "Kriegsende".into(), datum: "1865".into() });
        let s = zeitraum(&p, &a).unwrap().stichtag.unwrap();
        assert_eq!((s.datum.as_str(), s.davor.abschnitte, s.ab.abschnitte, s.unklar), ("1865", 12, 24, 0));
        // Stichtag mitten im Jahr 1865: Die Jahresangabe „1865“ lässt sich keiner Seite zuordnen.
        p.stichtag = Some(Stichtag { name: "Kriegsende".into(), datum: "1865-04-09".into() });
        let s = zeitraum(&p, &a).unwrap().stichtag.unwrap();
        assert_eq!((s.datum.as_str(), s.davor.abschnitte, s.ab.abschnitte, s.unklar), ("9. April 1865", 12, 12, 12));
        // Ohne ein einziges Datum gibt es keinen Zeitraum.
        for x in &mut a.abschnitte {
            x.datum = None;
        }
        assert_eq!(zeitraum(&p, &a), None);
    }
}
