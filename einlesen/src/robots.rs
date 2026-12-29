//! Maschinenlesbare Nutzungsvorbehalte: `robots.txt` (RFC 9309) und TDMRep (`/.well-known/tdmrep.json`).
//!
//! Beides wird vor dem Abruf einer Seite geprüft. Untersagt `robots.txt` unserer Kennung oder
//! allen Programmen (`*`) den Pfad, oder erklärt TDMRep einen Vorbehalt, gilt das als Vorbehalt
//! nach § 44b Abs. 3 UrhG, und die Seite wird nicht abgerufen.

/// Kennung der App in `robots.txt` (Produktkennung nach RFC 9309).
pub const KENNUNG: &str = "Sentimental";

/// Größte `robots.txt`, die ausgewertet wird (RFC 9309: mindestens 500 KiB).
pub const ROBOTS_MAX_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Regel {
    erlaubt: bool,
    muster: String,
}

#[derive(Clone, Debug, Default)]
struct Gruppe {
    agenten: Vec<String>,
    regeln: Vec<Regel>,
}

/// Ausgewertete `robots.txt`.
#[derive(Clone, Debug, Default)]
pub struct Robots {
    gruppen: Vec<Gruppe>,
    /// Alles verboten, weil die Datei nicht abrufbar war (Serverfehler, keine Verbindung).
    alles_verboten: bool,
}

impl Robots {
    /// Keine `robots.txt` (Statuscode 4xx): alles erlaubt.
    pub fn alles_erlaubt() -> Robots {
        Robots::default()
    }

    /// `robots.txt` nicht erreichbar (5xx, keine Verbindung): alles verboten (RFC 9309, 2.3.1.4).
    pub fn nicht_erreichbar() -> Robots {
        Robots { gruppen: Vec::new(), alles_verboten: true }
    }

    /// War die Datei nicht abrufbar?
    pub fn unerreichbar(&self) -> bool {
        self.alles_verboten
    }

    /// Liest den Inhalt einer `robots.txt`.
    pub fn lesen(inhalt: &str) -> Robots {
        let inhalt = &inhalt[..grenze(inhalt, ROBOTS_MAX_BYTES)];
        let mut gruppen: Vec<Gruppe> = Vec::new();
        let mut agenten_offen = false;
        for zeile in inhalt.lines() {
            let zeile = zeile.split('#').next().unwrap_or("").trim();
            let Some((schluessel, wert)) = zeile.split_once(':') else { continue };
            let wert = wert.trim();
            match schluessel.trim().to_ascii_lowercase().as_str() {
                "user-agent" => {
                    if !agenten_offen {
                        gruppen.push(Gruppe::default());
                        agenten_offen = true;
                    }
                    let token: String = wert.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '*')).collect();
                    if let Some(g) = gruppen.last_mut() {
                        g.agenten.push(token.to_ascii_lowercase());
                    }
                }
                s @ ("allow" | "disallow") => {
                    agenten_offen = false;
                    if let Some(g) = gruppen.last_mut() {
                        if !wert.is_empty() {
                            g.regeln.push(Regel { erlaubt: s == "allow", muster: kodieren(wert) });
                        }
                    }
                }
                _ => {}
            }
        }
        Robots { gruppen, alles_verboten: false }
    }

    /// Darf `pfad` (Pfad mit Abfrage, prozentkodiert, beginnt mit `/`) abgerufen werden?
    pub fn erlaubt(&self, pfad: &str) -> bool {
        if self.alles_verboten {
            return false;
        }
        if pfad == "/robots.txt" {
            return true;
        }
        let eigene = KENNUNG.to_ascii_lowercase();
        let mut regeln: Vec<&Regel> = self.gruppen.iter().filter(|g| g.agenten.contains(&eigene)).flat_map(|g| &g.regeln).collect();
        if regeln.is_empty() && !self.gruppen.iter().any(|g| g.agenten.contains(&eigene)) {
            regeln = self.gruppen.iter().filter(|g| g.agenten.iter().any(|a| a == "*")).flat_map(|g| &g.regeln).collect();
        }
        let pfad = kodieren(pfad);
        // Längste passende Regel gewinnt, bei Gleichstand „Allow“.
        regeln.into_iter().filter(|r| passt(&r.muster, &pfad)).max_by_key(|r| (r.muster.len(), r.erlaubt)).is_none_or(|r| r.erlaubt)
    }
}

/// Byte-Grenze höchstens `max`, auf einer Zeichengrenze.
fn grenze(s: &str, max: usize) -> usize {
    let mut i = s.len().min(max);
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Vereinheitlicht die Schreibweise: Nicht-ASCII prozentkodiert, Hex-Ziffern groß.
fn kodieren(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            aus.push('%');
            aus.push(b[i + 1].to_ascii_uppercase() as char);
            aus.push(b[i + 2].to_ascii_uppercase() as char);
            i += 3;
            continue;
        }
        if c.is_ascii() && !c.is_ascii_control() && c != b' ' {
            aus.push(c as char);
        } else {
            aus.push_str(&format!("%{c:02X}"));
        }
        i += 1;
    }
    aus
}

/// Muster mit `*` (beliebig viele Zeichen) und `$` (Ende) gegen einen Pfad.
pub(crate) fn passt(muster: &str, pfad: &str) -> bool {
    let (muster, ende) = match muster.strip_suffix('$') {
        Some(m) => (m, true),
        None => (muster, false),
    };
    let teile: Vec<&str> = muster.split('*').collect();
    let mut rest = pfad;
    for (i, teil) in teile.iter().enumerate() {
        if i == 0 {
            match rest.strip_prefix(teil) {
                Some(r) => rest = r,
                None => return false,
            }
        } else if i == teile.len() - 1 && ende {
            return rest.ends_with(teil);
        } else {
            match rest.find(teil) {
                Some(p) => rest = &rest[p + teil.len()..],
                None => return false,
            }
        }
    }
    !ende || rest.is_empty()
}

/// Ergebnis der TDMRep-Prüfung für einen Pfad.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tdm {
    /// Keine Angabe für diesen Pfad.
    KeineAngabe,
    /// Ausdrücklich kein Vorbehalt (`tdm-reservation: 0`).
    Frei,
    /// Vorbehalt erklärt; optional mit Adresse einer Lizenzrichtlinie.
    Vorbehalten { richtlinie: Option<String> },
}

/// Wertet eine `tdmrep.json` für einen Pfad aus. Die spezifischste (längste) passende Angabe gilt.
pub fn tdmrep(inhalt: &str, pfad: &str) -> Tdm {
    let Ok(serde_json::Value::Array(eintraege)) = serde_json::from_str::<serde_json::Value>(inhalt) else {
        return Tdm::KeineAngabe;
    };
    let pfad = kodieren(pfad);
    eintraege
        .iter()
        .filter_map(|e| {
            let ort = kodieren(e.get("location")?.as_str()?);
            let vorbehalt = match e.get("tdm-reservation")? {
                serde_json::Value::Number(n) => n.as_i64()?,
                serde_json::Value::String(s) => s.trim().parse().ok()?,
                _ => return None,
            };
            let ort_ok = passt(&ort, &pfad) || (!ort.starts_with('/') && passt(&format!("/{ort}"), &pfad));
            ort_ok.then(|| (ort.len(), vorbehalt, e.get("tdm-policy").and_then(|p| p.as_str()).map(str::to_string)))
        })
        .max_by_key(|(laenge, _, _)| *laenge)
        .map_or(Tdm::KeineAngabe, |(_, v, richtlinie)| if v == 1 { Tdm::Vorbehalten { richtlinie } } else { Tdm::Frei })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muster() {
        assert!(passt("/", "/irgendwas"));
        assert!(passt("/fish", "/fish.html"));
        assert!(!passt("/fish", "/Fish.asp"));
        assert!(passt("/*.php", "/index.php?x=1"));
        assert!(passt("/*.php$", "/a/b.php"));
        assert!(!passt("/*.php$", "/a/b.php5"));
        assert!(passt("/fish*", "/fish"));
        assert!(passt("/$", "/"));
        assert!(!passt("/$", "/a"));
        assert!(passt("/a*b*c", "/a-x-b-y-c-z"));
        assert!(!passt("/a*b*c", "/a-x-c-y-b"));
    }

    #[test]
    fn eigene_gruppe_vor_stern() {
        let r = Robots::lesen("User-agent: *\nDisallow: /\n\nUser-agent: Sentimental\nAllow: /artikel/\nDisallow: /artikel/intern\n");
        assert!(r.erlaubt("/artikel/neu"));
        assert!(!r.erlaubt("/artikel/intern/a"));
        // Gibt es eine eigene Gruppe, gilt die Stern-Gruppe nicht (RFC 9309, 2.2.1).
        assert!(r.erlaubt("/sonst"));
    }

    #[test]
    fn stern_gruppe_und_laengste_regel() {
        let r = Robots::lesen("# Kommentar\nuser-agent: GPTBot\nuser-agent: *\ndisallow: /privat # nein\nallow: /privat/offen\ndisallow:\n\nuser-agent: andere\ndisallow: /\n");
        assert!(r.erlaubt("/"));
        assert!(!r.erlaubt("/privat/x"));
        assert!(r.erlaubt("/privat/offen/y"));
        assert!(r.erlaubt("/robots.txt"));
        // Gleich lang: Allow gewinnt.
        let g = Robots::lesen("User-agent: *\nDisallow: /a\nAllow: /a\n");
        assert!(g.erlaubt("/a"));
    }

    #[test]
    fn eigene_gruppe_ohne_regeln_erlaubt_alles() {
        let r = Robots::lesen("User-agent: *\nDisallow: /\n\nUser-agent: Sentimental\nDisallow:\n");
        assert!(r.erlaubt("/artikel"));
    }

    #[test]
    fn umlaute_und_kodierung() {
        let r = Robots::lesen("User-agent: *\nDisallow: /bücher\n");
        assert!(!r.erlaubt("/b%c3%bccher/1"));
        assert!(r.erlaubt("/buecher"));
    }

    #[test]
    fn sonderfaelle() {
        assert!(Robots::alles_erlaubt().erlaubt("/a"));
        assert!(!Robots::nicht_erreichbar().erlaubt("/a"));
        assert!(Robots::lesen("").erlaubt("/a"));
        assert!(Robots::lesen("Disallow: /\n").erlaubt("/a"));
    }

    #[test]
    fn tdm() {
        let j = r#"[{"location":"/presse/*","tdm-reservation":1,"tdm-policy":"https://example.org/policy.json"},
                    {"location":"/presse/frei/*","tdm-reservation":0},
                    {"location":"*","tdm-reservation":"0"}]"#;
        assert_eq!(tdmrep(j, "/presse/artikel"), Tdm::Vorbehalten { richtlinie: Some("https://example.org/policy.json".into()) });
        assert_eq!(tdmrep(j, "/presse/frei/a"), Tdm::Frei);
        assert_eq!(tdmrep(j, "/blog/a"), Tdm::Frei);
        assert_eq!(tdmrep("[]", "/a"), Tdm::KeineAngabe);
        assert_eq!(tdmrep("kein json", "/a"), Tdm::KeineAngabe);
    }
}
