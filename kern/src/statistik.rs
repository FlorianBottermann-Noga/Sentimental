//! Kennzahlen mit Unsicherheit.
//!
//! Anteile beziehen sich auf die bewertbaren Abschnitte (ohne „nicht beurteilbar“). Jeder Anteil
//! bekommt ein 95-%-Konfidenzintervall nach Wilson: Es bleibt auch bei kleinen Zahlen und bei
//! Anteilen nahe 0 oder 1 sinnvoll (anders als das einfache Normalverteilungsintervall).
//! Abschnitte gelten dabei als unabhängige Beobachtungen; Sätze aus demselben Text hängen in
//! Wirklichkeit zusammen, die Intervalle sind deshalb eher zu schmal. Das steht im Bericht.
//!
//! Ob Lob oder Kritik überwiegt, entscheidet ein einziges Maß, das auch der Tacho zeigt: das
//! 95-%-Intervall des Saldos (Anteil positiv minus Anteil negativ). Liegt es ganz über oder ganz
//! unter null, überwiegt eine Seite ([`Tendenz`]). Bei weniger als [`WERTEND_MIN`] wertenden
//! Abschnitten nennt die App nie eine Richtung.

use crate::modell::{Anteil, Kennzahlen, Klasse, Tendenz};

/// z-Wert für 95 %.
pub const Z95: f64 = 1.959_963_984_540_054;
/// Unterhalb dieser Zahl bewertbarer Abschnitte gilt eine Stichprobe als klein.
pub const KLEINE_STICHPROBE: usize = 30;
/// So viele wertende Abschnitte (positiv oder negativ) braucht es mindestens, bevor die
/// [`Tendenz`] eine Richtung nennt. Darunter ist jede Aussage über einen Überhang zu unsicher,
/// auch weil Sätze aus demselben Text zusammenhängen.
pub const WERTEND_MIN: usize = 10;

/// 95-%-Intervall nach Wilson für `k` Treffer bei `n` Versuchen. Ohne Versuche: (0, 1).
pub fn wilson(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (k, n) = (k as f64, n as f64);
    let p = k / n;
    let z2 = Z95 * Z95;
    let nenner = 1.0 + z2 / n;
    let mitte = (p + z2 / (2.0 * n)) / nenner;
    let halb = Z95 * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / nenner;
    ((mitte - halb).max(0.0), (mitte + halb).min(1.0))
}

/// 95-%-Intervall des Stimmungssaldos (Anteil positiv minus Anteil negativ) nach der
/// MOVER-Methode (Newcombe 1998; Zou und Donner 2008): aus den Wilson-Intervallen der beiden
/// Anteile, mit ihrer negativen Korrelation, weil beide aus denselben Abschnitten stammen. Bleibt
/// wie Wilson auch bei kleinen Zahlen sinnvoll. Ohne Abschnitte: (−1, 1).
///
/// Sind alle Abschnitte positiv oder alle negativ, ist die Korrelation nicht bestimmt (0 durch
/// 0). Dann gilt −1, der Grenzwert, wenn es nur positiv und negativ gibt: Das ergibt das
/// breiteste Intervall und schließt ohne Sprung an „fast alle“ an.
pub fn saldo_intervall(positiv: usize, negativ: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (-1.0, 1.0);
    }
    let (p1, p2) = (positiv as f64 / n as f64, negativ as f64 / n as f64);
    let ((l1, u1), (l2, u2)) = (wilson(positiv, n), wilson(negativ, n));
    let nenner = (1.0 - p1) * (1.0 - p2);
    let r = if nenner > 0.0 { -(p1 * p2 / nenner).sqrt() } else { -1.0 };
    let d = p1 - p2;
    let unten = d - ((p1 - l1).powi(2) + (u2 - p2).powi(2) - 2.0 * r * (p1 - l1) * (u2 - p2)).max(0.0).sqrt();
    let oben = d + ((u1 - p1).powi(2) + (p2 - l2).powi(2) - 2.0 * r * (u1 - p1) * (p2 - l2)).max(0.0).sqrt();
    (unten.max(-1.0), oben.min(1.0))
}

/// Kennzahlen über eine Folge von Klassen.
pub fn kennzahlen(klassen: impl IntoIterator<Item = Klasse>) -> Kennzahlen {
    let alle: Vec<Klasse> = klassen.into_iter().collect();
    let nicht = alle.iter().filter(|k| **k == Klasse::NichtBeurteilbar).count();
    let bewertbar = alle.len() - nicht;
    let anzahl = |k: Klasse| alle.iter().filter(|x| **x == k).count();
    let anteile: Vec<Anteil> = Klasse::BEWERTBAR
        .iter()
        .map(|&k| {
            let a = anzahl(k);
            let (unten, oben) = wilson(a, bewertbar);
            Anteil { klasse: k, anzahl: a, anteil: if bewertbar == 0 { 0.0 } else { a as f64 / bewertbar as f64 }, unten, oben }
        })
        .collect();
    let saldo = (bewertbar > 0).then(|| (anzahl(Klasse::Positiv) as f64 - anzahl(Klasse::Negativ) as f64) / bewertbar as f64);
    let tendenz = tendenz(anzahl(Klasse::Positiv), anzahl(Klasse::Negativ), bewertbar);
    Kennzahlen { abschnitte: alle.len(), bewertbar, nicht_beurteilbar: nicht, anteile, saldo, kleine_stichprobe: bewertbar < KLEINE_STICHPROBE, tendenz }
}

/// Eine Seite überwiegt nur, wenn das 95-%-Intervall des Saldos ganz über oder ganz unter null
/// liegt und es mindestens [`WERTEND_MIN`] wertende Abschnitte gibt.
pub fn tendenz(positiv: usize, negativ: usize, bewertbar: usize) -> Tendenz {
    if bewertbar == 0 {
        return Tendenz::Offen;
    }
    if positiv + negativ < WERTEND_MIN {
        return Tendenz::Ausgeglichen;
    }
    let (unten, oben) = saldo_intervall(positiv, negativ, bewertbar);
    if unten > 0.0 {
        Tendenz::Positiv
    } else if oben < 0.0 {
        Tendenz::Negativ
    } else {
        Tendenz::Ausgeglichen
    }
}

/// Eine Intervallgrenze auf zwei Stellen, nach außen gerundet (untere nach unten, obere nach
/// oben), damit ein Intervall nie schmaler aussieht, als es ist.
pub fn aussen(unten: f64, oben: f64) -> (f64, f64) {
    ((unten * 100.0 + 1e-9).floor() / 100.0, (oben * 100.0 - 1e-9).ceil() / 100.0)
}

/// Ein Anteil als Prozent, deutsch gerundet („45 %“, mit geschütztem Leerzeichen).
pub fn prozent(x: f64) -> String {
    format!("{}\u{a0}%", (x * 100.0).round() as i64)
}

/// Untere Grenze eines Intervalls in Prozent, nach unten gerundet (ohne Zeichen). Grenzen werden
/// nach außen gerundet, damit ein Intervall nie schmaler aussieht, als es ist.
pub fn prozent_unten(x: f64) -> i64 {
    (x * 100.0 + 1e-9).floor() as i64
}

/// Obere Grenze eines Intervalls in Prozent, nach oben gerundet (ohne Zeichen).
pub fn prozent_oben(x: f64) -> i64 {
    (x * 100.0 - 1e-9).ceil() as i64
}

/// „38 % bis 52 %“: ein Intervall, nach außen gerundet.
pub fn intervall_prozent(unten: f64, oben: f64) -> String {
    format!("{}\u{a0}% bis {}\u{a0}%", prozent_unten(unten), prozent_oben(oben))
}

/// Eine Zahl mit zwei Nachkommastellen, deutschem Komma, Vorzeichen und echtem Minus („−0,12“).
pub fn mit_vorzeichen(x: f64) -> String {
    let s = format!("{x:+.2}").replace('.', ",");
    if s == "-0,00" || s == "+0,00" {
        "0,00".into()
    } else {
        s.replace('-', "\u{2212}")
    }
}

/// Der Saldo mit 95-%-Intervall, Grenzen nach außen gerundet: „+0,25 (−0,05 bis +0,52)“.
pub fn saldo_mit_intervall(positiv: usize, negativ: usize, n: usize) -> String {
    if n == 0 {
        return "nicht bestimmbar".into();
    }
    let (u, o) = saldo_intervall(positiv, negativ, n);
    let d = (positiv as f64 - negativ as f64) / n as f64;
    let (u, o) = aussen(u, o);
    format!("{} ({} bis {})", mit_vorzeichen(d), mit_vorzeichen(u), mit_vorzeichen(o))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nah(a: f64, b: f64) -> bool {
        (a - b).abs() < 5e-4
    }

    #[test]
    fn wilson_wie_im_lehrbuch() {
        // Vergleichswerte: Newcombe (1998), Methode 3, und gängige Rechner.
        let (u, o) = wilson(5, 10);
        assert!(nah(u, 0.2366) && nah(o, 0.7634), "{u} {o}");
        let (u, o) = wilson(0, 10);
        assert!(nah(u, 0.0) && nah(o, 0.2775), "{u} {o}");
        let (u, o) = wilson(81, 263);
        assert!(nah(u, 0.2553) && nah(o, 0.3662), "{u} {o}");
        assert_eq!(wilson(0, 0), (0.0, 1.0));
        let (u, o) = wilson(10, 10);
        assert!(nah(u, 0.7225) && nah(o, 1.0), "{u} {o}");
    }

    #[test]
    fn kennzahlen_ohne_nicht_beurteilbare() {
        use Klasse::*;
        let k = kennzahlen([Positiv, Positiv, Negativ, Neutral, NichtBeurteilbar]);
        assert_eq!((k.abschnitte, k.bewertbar, k.nicht_beurteilbar), (5, 4, 1));
        assert_eq!(k.anteile[0].klasse, Positiv);
        assert_eq!(k.anteile[0].anzahl, 2);
        assert!(nah(k.anteile[0].anteil, 0.5));
        assert!(nah(k.saldo.unwrap(), 0.25));
        assert!(k.kleine_stichprobe);
        assert_eq!(k.tendenz, Tendenz::Ausgeglichen);
        let leer = kennzahlen([]);
        assert_eq!(leer.saldo, None);
        assert_eq!(leer.anteile.iter().map(|a| a.anteil).sum::<f64>(), 0.0);
        assert_eq!(prozent(0.456), "46\u{a0}%");
    }

    #[test]
    fn tendenz_nur_bei_deutlichem_abstand() {
        let viele = |p: usize, n: usize, neu: usize| {
            kennzahlen(std::iter::repeat_n(Klasse::Positiv, p).chain(std::iter::repeat_n(Klasse::Negativ, n)).chain(std::iter::repeat_n(Klasse::Neutral, neu)))
        };
        assert_eq!(viele(40, 10, 10).tendenz, Tendenz::Positiv);
        assert_eq!(viele(10, 40, 10).tendenz, Tendenz::Negativ);
        assert_eq!(viele(6, 4, 0).tendenz, Tendenz::Ausgeglichen);
        assert_eq!(kennzahlen([Klasse::NichtBeurteilbar]).tendenz, Tendenz::Offen);
        // Ein Maß für Text und Tacho: Liegt das Intervall des Saldos ganz über null, überwiegt Lob.
        let k = viele(40, 22, 38);
        let (u, _) = saldo_intervall(40, 22, 100);
        assert!(u > 0.0, "{u}");
        assert_eq!(k.tendenz, Tendenz::Positiv);
        assert_eq!(viele(36, 26, 38).tendenz, Tendenz::Ausgeglichen);
        // Zu wenige wertende Abschnitte: nie eine Richtung, auch wenn alle loben.
        assert_eq!(viele(9, 0, 0).tendenz, Tendenz::Ausgeglichen);
        assert_eq!(viele(9, 0, 50).tendenz, Tendenz::Ausgeglichen);
        assert_eq!(viele(10, 0, 0).tendenz, Tendenz::Positiv);
        assert_eq!(viele(0, 12, 3).tendenz, Tendenz::Negativ);
        assert_eq!(viele(8, 2, 0).tendenz, Tendenz::Ausgeglichen);
    }

    #[test]
    fn saldo_ohne_sprung_am_rand() {
        // Alle positiv: breiter als „fast alle“, nicht schmaler (früher sprang die Grenze nach oben).
        let (fast, _) = saldo_intervall(9, 1, 10);
        let (alle, _) = saldo_intervall(10, 0, 10);
        assert!(nah(fast, 0.1917) && nah(alle, 0.4449), "{fast} {alle}");
        let (u, o) = saldo_intervall(3, 0, 3);
        assert!(u < 0.0 && nah(o, 1.0), "drei von drei sagen noch nichts: {u}");
        let (u, o) = saldo_intervall(0, 10, 10);
        assert!(nah(u, -1.0) && nah(o, -0.4449), "{u} {o}");
        assert_eq!(aussen(0.2999, 0.3001), (0.29, 0.31));
    }

    #[test]
    fn saldo_mit_unsicherheit() {
        let (u, o) = saldo_intervall(1, 0, 1);
        assert!(nah(u, -0.5869) && nah(o, 1.0), "{u} {o}");
        let (u, o) = saldo_intervall(0, 0, 10);
        assert!(nah(u, -0.2775) && nah(o, 0.2775), "{u} {o}");
        let (u, o) = saldo_intervall(30, 10, 100);
        assert!(u > 0.0 && u < 0.2 && o > 0.2 && o < 0.35, "{u} {o}");
        assert_eq!(saldo_intervall(0, 0, 0), (-1.0, 1.0));
        assert_eq!(saldo_mit_intervall(1, 0, 1), "+1,00 (\u{2212}0,59 bis +1,00)");
        assert_eq!(saldo_mit_intervall(0, 0, 0), "nicht bestimmbar");
        assert_eq!(mit_vorzeichen(-0.0001), "0,00");
        assert_eq!(mit_vorzeichen(-0.25), "\u{2212}0,25");
    }

    #[test]
    fn grenzen_nach_aussen() {
        assert_eq!((prozent_unten(0.2999), prozent_oben(0.3001)), (29, 31));
        assert_eq!((prozent_unten(0.29), prozent_oben(0.29)), (29, 29));
        assert_eq!((prozent_unten(0.0), prozent_oben(1.0)), (0, 100));
    }
}
