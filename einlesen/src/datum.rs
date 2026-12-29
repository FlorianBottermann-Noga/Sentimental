//! Datumsangaben aus Webseiten und Tabellen. Gelesen werden sie mit [`Datum::lesen`]; hier steht
//! nur, was in Quellen dazukommt: Uhrzeiten hinter dem Datum.

pub(crate) use sentiment_datum::Datum;

/// Schneidet eine Uhrzeit (mit Zeitzone) hinter dem Datum ab: `2026-05-14T08:00:00+02:00`,
/// „14.05.2026 09:30“ oder „14. Mai 2026, 9:30 Uhr“. Ohne Uhrzeit bleibt der Text, wie er ist.
pub(crate) fn ohne_uhrzeit(s: &str) -> &str {
    let s = s.trim();
    let b = s.as_bytes();
    // ISO 8601: nach JJJJ-MM-TT folgt höchstens noch Uhrzeit oder Zeitzone.
    let iso = b.len() > 10 && b[..10].iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() }) && !b[10].is_ascii_digit();
    if iso {
        return &s[..10];
    }
    // Sonst alles ab der ersten Stelle „9:30“.
    let Some(doppelpunkt) = s.find(':').filter(|&i| b.get(i + 1).is_some_and(u8::is_ascii_digit)) else { return s };
    let stunde = b[..doppelpunkt].iter().rev().take_while(|c| c.is_ascii_digit()).count();
    if stunde == 0 || stunde > 2 {
        return s;
    }
    let vorn = s[..doppelpunkt - stunde].trim_end();
    vorn.strip_suffix(" um").unwrap_or(vorn).trim_end_matches([' ', ',', '-', '–', '|', 'T'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uhrzeiten_fallen_weg() {
        for (ein, aus) in [
            ("2026-05-14T08:00:00+02:00", "2026-05-14"),
            ("2026-05-14 08:00", "2026-05-14"),
            ("2026-05-14Z", "2026-05-14"),
            ("2026-05-14+02:00", "2026-05-14"),
            ("2026/05/14 10:00", "2026/05/14"),
            ("14.05.2026 09:30", "14.05.2026"),
            ("14. Mai 2026, 9:30 Uhr", "14. Mai 2026"),
            ("14. Mai 2026 um 9:30 Uhr", "14. Mai 2026"),
            ("2026-05", "2026-05"),
            (" 2026 ", "2026"),
            ("Stand: gestern", "Stand: gestern"),
            ("2026-05-141", "2026-05-141"),
            ("ä:1", "ä:1"),
            ("", ""),
        ] {
            assert_eq!(ohne_uhrzeit(ein), aus, "{ein}");
        }
    }
}
