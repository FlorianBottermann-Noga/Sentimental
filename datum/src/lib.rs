//! Datumsangaben mit Genauigkeit: ein Tag, ein Monat oder nur ein Jahr.
//!
//! Eine Quelle ist so genau datiert, wie man es weiß: ein Zeitungsbericht auf den Tag, eine
//! Rede von 1863 vielleicht nur auf das Jahr. Gespeichert wird die Angabe als `JJJJ-MM-TT`,
//! `JJJJ-MM` oder `JJJJ` (ISO 8601, verkürzt). Nichts wird ergänzt: Aus „1863“ wird nie der
//! 1. Januar 1863.

use chrono::NaiveDate;

/// Wie genau eine Datumsangabe ist, von fein nach grob geordnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Genauigkeit {
    Tag,
    Monat,
    Jahr,
}

/// Ein Datum, das einen Tag, einen Monat oder ein Jahr meint (Jahre 1 bis 9999).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Datum {
    jahr: i32,
    monat: Option<u32>,
    tag: Option<u32>,
}

const MONATE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// Monatsnamen, wie Menschen sie schreiben (klein, ohne Punkt); ein Anfang ab drei Buchstaben
/// genügt („sept“, „nov“).
const MONATSNAMEN: [(&str, u32); 15] = [
    ("januar", 1),
    ("jänner", 1),
    ("februar", 2),
    ("märz", 3),
    ("maerz", 3),
    ("mrz", 3),
    ("april", 4),
    ("mai", 5),
    ("juni", 6),
    ("juli", 7),
    ("august", 8),
    ("september", 9),
    ("oktober", 10),
    ("november", 11),
    ("dezember", 12),
];

fn jahr_gueltig(j: i32) -> bool {
    (1..=9999).contains(&j)
}

impl Datum {
    pub fn tag(jahr: i32, monat: u32, tag: u32) -> Option<Datum> {
        (jahr_gueltig(jahr) && NaiveDate::from_ymd_opt(jahr, monat, tag).is_some()).then_some(Datum { jahr, monat: Some(monat), tag: Some(tag) })
    }

    pub fn monat(jahr: i32, monat: u32) -> Option<Datum> {
        (jahr_gueltig(jahr) && (1..=12).contains(&monat)).then_some(Datum { jahr, monat: Some(monat), tag: None })
    }

    pub fn jahr(jahr: i32) -> Option<Datum> {
        jahr_gueltig(jahr).then_some(Datum { jahr, monat: None, tag: None })
    }

    /// Liest die gespeicherte Form: `JJJJ-MM-TT`, `JJJJ-MM` oder `JJJJ`.
    pub fn aus_iso(s: &str) -> Option<Datum> {
        let teile: Vec<&str> = s.split('-').collect();
        let zahl = |t: &str, stellen: usize| (t.len() == stellen && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse::<u32>().ok()).flatten();
        match teile.as_slice() {
            [j] => Datum::jahr(zahl(j, 4)? as i32),
            [j, m] => Datum::monat(zahl(j, 4)? as i32, zahl(m, 2)?),
            [j, m, t] => Datum::tag(zahl(j, 4)? as i32, zahl(m, 2)?, zahl(t, 2)?),
            _ => None,
        }
    }

    /// Die gespeicherte Form.
    pub fn iso(&self) -> String {
        match (self.monat, self.tag) {
            (Some(m), Some(t)) => format!("{:04}-{m:02}-{t:02}", self.jahr),
            (Some(m), None) => format!("{:04}-{m:02}", self.jahr),
            _ => format!("{:04}", self.jahr),
        }
    }

    pub fn genauigkeit(&self) -> Genauigkeit {
        match (self.monat, self.tag) {
            (Some(_), Some(_)) => Genauigkeit::Tag,
            (Some(_), None) => Genauigkeit::Monat,
            _ => Genauigkeit::Jahr,
        }
    }

    pub fn jahreszahl(&self) -> i32 {
        self.jahr
    }

    /// Erster Tag, den die Angabe umfasst.
    pub fn erster(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.jahr, self.monat.unwrap_or(1), self.tag.unwrap_or(1)).expect("geprüft")
    }

    /// Letzter Tag, den die Angabe umfasst.
    pub fn letzter(&self) -> NaiveDate {
        match (self.monat, self.tag) {
            (Some(_), Some(_)) => self.erster(),
            (Some(m), None) => {
                let (j, n) = if m == 12 { (self.jahr + 1, 1) } else { (self.jahr, m + 1) };
                NaiveDate::from_ymd_opt(j, n, 1).and_then(|d| d.pred_opt()).unwrap_or_else(|| self.erster())
            }
            _ => NaiveDate::from_ymd_opt(self.jahr, 12, 31).expect("geprüft"),
        }
    }

    /// Dieselbe Angabe, höchstens so genau wie `g`.
    pub fn vergroebert(&self, g: Genauigkeit) -> Datum {
        match g {
            Genauigkeit::Tag => *self,
            Genauigkeit::Monat => Datum { tag: None, ..*self },
            Genauigkeit::Jahr => Datum { monat: None, tag: None, ..*self },
        }
    }

    /// Kurz, für Tabellen und Angaben: „14.05.2026“, „05/2026“, „1863“.
    pub fn kurz(&self) -> String {
        match (self.monat, self.tag) {
            (Some(m), Some(t)) => format!("{t:02}.{m:02}.{}", self.jahr),
            (Some(m), None) => format!("{m:02}/{}", self.jahr),
            _ => self.jahr.to_string(),
        }
    }

    /// Ausgeschrieben, für Sätze: „14. Mai 2026“, „Mai 2026“, „1863“.
    pub fn lang(&self) -> String {
        match (self.monat, self.tag) {
            (Some(m), Some(t)) => format!("{t}. {} {}", MONATE[m as usize - 1], self.jahr),
            (Some(m), None) => format!("{} {}", MONATE[m as usize - 1], self.jahr),
            _ => self.jahr.to_string(),
        }
    }

    /// Liest, was Menschen eintippen: „14.5.2026“, „14. Mai 2026“, „Mai 2026“, „05/2026“,
    /// „5.2026“, „2026-05-14“, „2026-05“, „1863“, auch mit dem Jahr vorn („2026/05/14“,
    /// „2026.05.14“, „2026-5-14“). Jahre müssen drei- oder vierstellig sein („26“ kann 1926 oder
    /// 2026 heißen und wird nicht geraten).
    pub fn lesen(eingabe: &str) -> Option<Datum> {
        let s = eingabe.trim().trim_end_matches('.').trim();
        if s.is_empty() || s.chars().count() > 40 {
            return None;
        }
        if let Some(d) = Datum::aus_iso(s) {
            return Some(d);
        }
        let jahr = |t: &str| ((3..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse::<i32>().ok()).flatten();
        let klein = |t: &str| ((1..=2).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse::<u32>().ok()).flatten();
        let monatsname = |t: &str| {
            let t = t.trim_end_matches('.').to_lowercase();
            (t.chars().count() >= 3).then(|| MONATSNAMEN.iter().find(|(name, _)| name.starts_with(&t)).map(|x| x.1)).flatten()
        };
        // Zahlen mit Punkt, Schrägstrich oder Bindestrich: T.M.JJJJ, M.JJJJ, M/JJJJ, T/M/JJJJ.
        let nur_zahlen: Vec<&str> = s.split(['.', '/', '-']).map(str::trim).filter(|t| !t.is_empty()).collect();
        if nur_zahlen.iter().all(|t| t.bytes().all(|b| b.is_ascii_digit())) {
            return match nur_zahlen.as_slice() {
                [j] => Datum::jahr(jahr(j)?),
                // Nur mit vierstelligem Jahr: „1.250“ ist eine Zahl mit Tausenderpunkt, kein Januar 250.
                [m, j] if j.len() == 4 => Datum::monat(jahr(j)?, klein(m)?),
                [t, m, j] if j.len() == 4 => Datum::tag(jahr(j)?, klein(m)?, klein(t)?),
                // Jahr vorn, wie es Programme und Datenbanken schreiben.
                [j, m, t] if j.len() == 4 => Datum::tag(jahr(j)?, klein(m)?, klein(t)?),
                _ => None,
            };
        }
        // Mit Monatsnamen: „14. Mai 2026“, „Mai 2026“, „Mai 1863“.
        let worte: Vec<&str> = s.split_whitespace().collect();
        match worte.as_slice() {
            [m, j] => Datum::monat(jahr(j)?, monatsname(m)?),
            [t, m, j] => Datum::tag(jahr(j)?, monatsname(m)?, klein(t.trim_end_matches('.'))?),
            _ => None,
        }
    }
}

/// Monatsname im Dativ gibt es im Deutschen nicht gesondert: „aus dem Mai 2026“.
fn im_satz_einzeln(d: &Datum) -> String {
    match d.genauigkeit() {
        Genauigkeit::Tag => format!("vom {}", d.lang()),
        Genauigkeit::Monat => format!("aus dem {}", d.lang()),
        Genauigkeit::Jahr => format!("aus dem Jahr {}", d.lang()),
    }
}

/// Eine Spanne von `von` bis `bis`, so genau wie die gröbere der beiden Angaben.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spanne {
    pub von: Datum,
    pub bis: Datum,
}

impl Spanne {
    /// Aus beliebig vielen Angaben: die früheste und die späteste, beide auf die gröbste
    /// Genauigkeit gebracht, die vorkommt (damit „1863“ und „14.05.2026“ ehrlich „1863 bis 2026“
    /// ergeben).
    pub fn aus(daten: impl IntoIterator<Item = Datum>) -> Option<Spanne> {
        let alle: Vec<Datum> = daten.into_iter().collect();
        let grob = alle.iter().map(Datum::genauigkeit).max()?;
        let von = alle.iter().min_by_key(|d| d.erster())?.vergroebert(grob);
        let bis = alle.iter().max_by_key(|d| d.letzter())?.vergroebert(grob);
        Some(Spanne { von, bis })
    }

    pub fn ein_zeitpunkt(&self) -> bool {
        self.von == self.bis
    }

    /// Kurz, für Überschriften und Angaben: „14.–18. Mai 2026“, „März–Mai 2026“, „1863–2024“.
    pub fn kurz(&self) -> String {
        let (a, b) = (&self.von, &self.bis);
        if a == b {
            return a.lang();
        }
        match (a.monat, a.tag, b.monat, b.tag) {
            (Some(ma), Some(ta), Some(mb), Some(tb)) if a.jahr == b.jahr && ma == mb => format!("{ta}.–{tb}. {} {}", MONATE[mb as usize - 1], b.jahr),
            (Some(ma), Some(ta), Some(_), Some(_)) if a.jahr == b.jahr => format!("{ta}. {} – {}", MONATE[ma as usize - 1], b.lang()),
            (Some(ma), None, Some(_), None) if a.jahr == b.jahr => format!("{}–{}", MONATE[ma as usize - 1], b.lang()),
            (None, _, None, _) => format!("{}–{}", a.jahr, b.jahr),
            _ => format!("{} – {}", a.lang(), b.lang()),
        }
    }

    /// Im Satz nach „Die Quellen stammen …“: „vom 14. bis 18. Mai 2026“, „aus der Zeit von März
    /// bis Mai 2026“, „aus den Jahren 1863 bis 2024“, „vom 14. Mai 2026“.
    pub fn im_satz(&self) -> String {
        let (a, b) = (&self.von, &self.bis);
        if a == b {
            return im_satz_einzeln(a);
        }
        match (a.monat, a.tag, b.monat, b.tag) {
            (Some(ma), Some(ta), Some(mb), Some(_)) if a.jahr == b.jahr && ma == mb => format!("vom {ta}. bis {}", b.lang()),
            (Some(ma), Some(ta), Some(_), Some(_)) if a.jahr == b.jahr => format!("vom {ta}. {} bis {}", MONATE[ma as usize - 1], b.lang()),
            (Some(_), Some(_), Some(_), Some(_)) => format!("vom {} bis {}", a.lang(), b.lang()),
            (Some(ma), None, Some(_), None) if a.jahr == b.jahr => format!("aus der Zeit von {} bis {}", MONATE[ma as usize - 1], b.lang()),
            (Some(_), None, Some(_), None) => format!("aus der Zeit von {} bis {}", a.lang(), b.lang()),
            _ => format!("aus den Jahren {} bis {}", a.jahr, b.jahr),
        }
    }

    /// Wie viel Zeit zwischen der frühesten und der spätesten Angabe liegt, in Worten: „4 Tage“,
    /// „3 Monate“, „161 Jahre“; `None`, wenn beide gleich sind. Geht die Spanne nicht glatt auf,
    /// wird kaufmännisch gerundet und „rund“ vorangestellt: 83 Tage sind „rund 3 Monate“.
    pub fn dauer(&self) -> Option<String> {
        if self.ein_zeitpunkt() {
            return None;
        }
        let (a, b) = (&self.von, &self.bis);
        let jahre = b.jahr - a.jahr;
        let monate = jahre * 12 + b.monat.unwrap_or(1) as i32 - a.monat.unwrap_or(1) as i32;
        Some(match a.genauigkeit().max(b.genauigkeit()) {
            Genauigkeit::Jahr => mehrzahl(jahre as i64, "Jahr", "Jahre"),
            Genauigkeit::Monat if monate < 24 => mehrzahl(monate as i64, "Monat", "Monate"),
            Genauigkeit::Monat if monate % 12 == 0 => mehrzahl(jahre as i64, "Jahr", "Jahre"),
            Genauigkeit::Monat => format!("rund {} Jahre", (monate + 6) / 12),
            Genauigkeit::Tag => {
                let tage = (b.erster() - a.erster()).num_days();
                if tage < 60 {
                    mehrzahl(tage, "Tag", "Tage")
                } else if tage < 730 {
                    format!("rund {} Monate", (tage as f64 / 30.44).round())
                } else {
                    format!("rund {} Jahre", (tage as f64 / 365.25).round())
                }
            }
        })
    }
}

fn mehrzahl(n: i64, ein: &str, viele: &str) -> String {
    if n == 1 {
        format!("1 {ein}")
    } else {
        format!("{n} {viele}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Datum {
        Datum::aus_iso(s).unwrap_or_else(|| panic!("{s}"))
    }

    #[test]
    fn gespeicherte_form() {
        for s in ["2026-05-14", "2026-05", "2026", "1863", "0800-12-25"] {
            assert_eq!(d(s).iso(), s);
        }
        for s in ["", "26", "2026-5-14", "2026-13", "2026-02-30", "0000", "20260514", "2026-05-14-1", "-044", "2026-", "abcd"] {
            assert_eq!(Datum::aus_iso(s), None, "{s}");
        }
        assert_eq!(d("2026-05-14").genauigkeit(), Genauigkeit::Tag);
        assert_eq!(d("2026-05").genauigkeit(), Genauigkeit::Monat);
        assert_eq!(d("1863").genauigkeit(), Genauigkeit::Jahr);
        assert!(Genauigkeit::Tag < Genauigkeit::Monat && Genauigkeit::Monat < Genauigkeit::Jahr);
    }

    #[test]
    fn erster_und_letzter_tag() {
        let tag = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!((d("2026-05-14").erster(), d("2026-05-14").letzter()), (tag("2026-05-14"), tag("2026-05-14")));
        assert_eq!((d("2024-02").erster(), d("2024-02").letzter()), (tag("2024-02-01"), tag("2024-02-29")));
        assert_eq!((d("2026-12").erster(), d("2026-12").letzter()), (tag("2026-12-01"), tag("2026-12-31")));
        assert_eq!((d("1863").erster(), d("1863").letzter()), (tag("1863-01-01"), tag("1863-12-31")));
        assert_eq!(d("9999").letzter(), tag("9999-12-31"));
    }

    #[test]
    fn deutsch() {
        assert_eq!((d("2026-05-04").kurz(), d("2026-05-04").lang()), ("04.05.2026".into(), "4. Mai 2026".into()));
        assert_eq!((d("2026-03").kurz(), d("2026-03").lang()), ("03/2026".into(), "März 2026".into()));
        assert_eq!((d("1863").kurz(), d("0800").lang()), ("1863".into(), "800".into()));
    }

    #[test]
    fn liest_eingaben() {
        let faelle = [
            ("14.5.2026", "2026-05-14"),
            ("14.05.2026", "2026-05-14"),
            (" 4. Mai 2026 ", "2026-05-04"),
            ("4 mai 2026", "2026-05-04"),
            ("19. Nov. 1863", "1863-11-19"),
            ("14/05/2026", "2026-05-14"),
            ("14. 5. 2026", "2026-05-14"),
            ("MÄRZ 2026", "2026-03"),
            ("mrz 2026", "2026-03"),
            ("2026-05-14", "2026-05-14"),
            ("Mai 2026", "2026-05"),
            ("märz 1865", "1865-03"),
            ("Maerz 1865", "1865-03"),
            ("Sept. 2001", "2001-09"),
            ("Jänner 1920", "1920-01"),
            ("05/2026", "2026-05"),
            ("5.2026", "2026-05"),
            ("2026-05", "2026-05"),
            ("2026", "2026"),
            ("1863.", "1863"),
            ("800", "0800"),
            ("2026/05/14", "2026-05-14"),
            ("2026.05.14", "2026-05-14"),
            ("2026-5-4", "2026-05-04"),
            ("1863/11/19", "1863-11-19"),
        ];
        for (ein, aus) in faelle {
            assert_eq!(Datum::lesen(ein).map(|x| x.iso()).as_deref(), Some(aus), "{ein}");
        }
        for ein in [
            "",
            "gestern",
            "14.5.26",
            "26",
            "31.02.2026",
            "13/2026",
            "Marmelade 2026",
            "1.250",
            "12.500",
            "5.863",
            "Mai",
            "2026 Mai 14 x",
            "14. Mai",
            "0",
            "12345",
            "1.1.1.2026",
            "Mai 26",
            "2026/13/01",
            "2026.02.30",
            "2026/05",
            "2026.05",
            "26/05/14",
            "2026/5/2026",
        ] {
            assert_eq!(Datum::lesen(ein), None, "{ein}");
        }
    }

    #[test]
    fn spannen() {
        let sp = |a: &str, b: &str| Spanne::aus([d(a), d(b)]).unwrap();
        let f = |a: &str, b: &str| (sp(a, b).kurz(), sp(a, b).im_satz(), sp(a, b).dauer());
        assert_eq!(f("2026-05-14", "2026-05-18"), ("14.–18. Mai 2026".into(), "vom 14. bis 18. Mai 2026".into(), Some("4 Tage".into())));
        assert_eq!(f("2026-04-28", "2026-05-03"), ("28. April – 3. Mai 2026".into(), "vom 28. April bis 3. Mai 2026".into(), Some("5 Tage".into())));
        assert_eq!(f("2025-12-28", "2026-01-03").1, "vom 28. Dezember 2025 bis 3. Januar 2026");
        assert_eq!(f("2026-03", "2026-05"), ("März–Mai 2026".into(), "aus der Zeit von März bis Mai 2026".into(), Some("2 Monate".into())));
        assert_eq!(f("2025-11", "2026-02").1, "aus der Zeit von November 2025 bis Februar 2026");
        assert_eq!(f("1863", "2024"), ("1863–2024".into(), "aus den Jahren 1863 bis 2024".into(), Some("161 Jahre".into())));
        // Gemischte Genauigkeit: so grob wie die gröbste Angabe.
        assert_eq!(f("1863", "2026-05-14"), ("1863–2026".into(), "aus den Jahren 1863 bis 2026".into(), Some("163 Jahre".into())));
        assert_eq!(f("2026-05-14", "2026-05"), ("Mai 2026".into(), "aus dem Mai 2026".into(), None));
        // Ein Zeitpunkt.
        assert_eq!(f("2026-05-14", "2026-05-14"), ("14. Mai 2026".into(), "vom 14. Mai 2026".into(), None));
        assert_eq!(f("1863", "1863").1, "aus dem Jahr 1863");
        // Lange Spannen in Tagen werden zu Monaten und Jahren.
        assert_eq!(f("2026-01-10", "2026-06-20").2, Some("rund 5 Monate".into()));
        assert_eq!(f("2026-09-07", "2026-11-29").2, Some("rund 3 Monate".into()));
        assert_eq!(f("2020-01-10", "2026-06-20").2, Some("rund 6 Jahre".into()));
        assert_eq!(f("2020-12", "2023-01").2, Some("rund 2 Jahre".into()));
        assert_eq!(f("2020-05", "2023-05").2, Some("3 Jahre".into()));
        // Die Reihenfolge der Angaben spielt keine Rolle.
        assert_eq!(Spanne::aus([d("2024"), d("1863"), d("1909")]).unwrap().kurz(), "1863–2024");
        assert_eq!(Spanne::aus([]), None);
    }
}
