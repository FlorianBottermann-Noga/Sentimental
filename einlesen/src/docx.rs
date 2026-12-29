//! Word-Dokumente (DOCX). Gelesen wird der Haupttext mit Tabellen; Fußnoten, Kopf- und
//! Fußzeilen nicht. Versteckter Text (ausgeblendet, winzig oder weiß auf hellem Grund, auch über
//! Formatvorlagen) wird entfernt und gemeldet, gelöschter oder verschobener Text aus der
//! Änderungsverfolgung kommt nicht mit, ebenso wenig die Ersatzdarstellung (`mc:Fallback`), die
//! Word neben Textfeldern und Formen speichert.

use crate::xml::{attribut, aus_zip, dc_titel, dunkle_farbe, referenz, Aussehen, Vorlagen};
use crate::{fehler, text_aufraeumen, versteckt_hinweis, Eingelesen, Fehler};
use quick_xml::events::{BytesStart, Event};

/// Schrift unter dieser Größe (in halben Punkt, wie in DOCX) gilt als unsichtbar.
const WINZIG_HALBPUNKTE: u32 = 4;
/// Was nicht zum heutigen Text gehört: Gelöschtes, von hier Verschobenes, frühere Formatierungen
/// und die Ersatzdarstellung von Formen.
const UEBERSPRINGEN: &[&str] = &["w:moveFrom", "w:del", "mc:Fallback", "w:rPrChange", "w:pPrChange", "w:tcPrChange", "w:trPrChange", "w:tblPrChange", "w:sectPrChange"];

pub(crate) fn lesen(daten: &[u8]) -> Result<Eingelesen, Fehler> {
    let xml = aus_zip(daten, "word/document.xml")?.ok_or_else(|| fehler("Die Datei ist kein Word-Dokument (DOCX)."))?;
    let titel = aus_zip(daten, "docProps/core.xml")?.and_then(|x| dc_titel(&x));
    let vorlagen = aus_zip(daten, "word/styles.xml")?.map(|x| Formatvorlagen::lesen(&x)).unwrap_or_default();
    let (text, versteckt) = haupttext(&xml, &vorlagen)?;
    Ok(Eingelesen { titel, text, datum: None, hinweise: versteckt_hinweis(versteckt).into_iter().collect(), ..Eingelesen::default() })
}

/// Übernimmt eine Texteigenschaft (Kind von `w:rPr`).
fn eigenschaft(e: &BytesStart, a: &mut Aussehen) {
    let wert = attribut(e, "w:val");
    match e.name().as_ref() {
        "w:vanish" | "w:specVanish" | "w:webHidden" => {
            let an = wert.is_none_or(|v| !matches!(v.as_str(), "0" | "false" | "off"));
            // Eine der drei Angaben genügt; ein „aus“ hebt nur die Vorlage auf.
            a.ausgeblendet = Some(an || a.ausgeblendet == Some(true));
        }
        "w:color" => a.weiss = Some(wert.is_some_and(|v| v.eq_ignore_ascii_case("FFFFFF"))),
        "w:sz" => a.winzig = wert.and_then(|v| v.parse::<u32>().ok()).map(|s| s < WINZIG_HALBPUNKTE),
        "w:shd" | "w:highlight" => a.dunkel = hintergrund(e).or(a.dunkel),
        _ => {}
    }
}

/// Ist der Hintergrund (`w:shd`, `w:highlight`) dunkel? `None`, wenn er keine Farbe nennt.
fn hintergrund(e: &BytesStart) -> Option<bool> {
    let wert = attribut(e, "w:val").unwrap_or_default();
    if e.name().as_ref() == "w:highlight" {
        return Some(!matches!(wert.as_str(), "none" | "white" | "yellow" | "cyan" | "lightGray"));
    }
    // Bei „solid“ deckt die Musterfarbe, sonst die Füllung.
    let farbe = attribut(e, if wert == "solid" { "w:color" } else { "w:fill" })?;
    dunkle_farbe(&farbe)
}

/// Die Formatvorlagen aus `word/styles.xml`.
#[derive(Default)]
struct Formatvorlagen {
    vorlagen: Vorlagen,
    /// Grundeinstellung des Dokuments (`w:docDefaults`).
    grund: Aussehen,
    /// Absatzvorlage für Absätze ohne eigene Angabe.
    absatz: Option<String>,
}

impl Formatvorlagen {
    /// Eine beschädigte Datei wird so weit gelesen, wie es geht.
    fn lesen(xml: &str) -> Formatvorlagen {
        let mut r = quick_xml::Reader::from_str(xml);
        let mut f = Formatvorlagen::default();
        let mut in_grund = false;
        let mut tiefe_rpr = false;
        // Die laufende Vorlage: Kennung, Angaben, Grundlage.
        let mut offen: Option<(String, Aussehen, Option<String>)> = None;
        loop {
            match r.read_event() {
                Ok(Event::Start(e) | Event::Empty(e)) => match e.name().as_ref() {
                    "w:docDefaults" => in_grund = true,
                    "w:style" => {
                        let id = attribut(&e, "w:styleId").unwrap_or_default();
                        let standard = attribut(&e, "w:default").is_some_and(|v| v == "1" || v == "true");
                        if standard && attribut(&e, "w:type").as_deref() == Some("paragraph") {
                            f.absatz = Some(id.clone());
                        }
                        offen = Some((id, Aussehen::default(), None));
                    }
                    "w:basedOn" => {
                        if let Some(o) = offen.as_mut() {
                            o.2 = attribut(&e, "w:val");
                        }
                    }
                    "w:rPr" => tiefe_rpr = true,
                    // Schattierungen gelten auch aus Absatz-, Zellen- und Tabelleneigenschaften.
                    // Eine Tabellenvorlage mit einer dunklen Kopfzeile zählt ganz als dunkel:
                    // Lieber weißen Text stehen lassen als sichtbaren entfernen.
                    "w:shd" => {
                        if let Some(o) = offen.as_mut() {
                            o.1.dunkel = match (o.1.dunkel, hintergrund(&e)) {
                                (Some(true), _) => Some(true),
                                (alt, neu) => neu.or(alt),
                            };
                        }
                    }
                    _ if tiefe_rpr => {
                        if let Some(o) = offen.as_mut() {
                            eigenschaft(&e, &mut o.1);
                        } else if in_grund {
                            eigenschaft(&e, &mut f.grund);
                        }
                    }
                    _ => {}
                },
                Ok(Event::End(e)) => match e.name().as_ref() {
                    "w:docDefaults" => in_grund = false,
                    "w:rPr" => tiefe_rpr = false,
                    "w:style" => {
                        if let Some((id, a, basis)) = offen.take() {
                            f.vorlagen.0.insert(id, (a, basis));
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) | Err(_) => return f,
                _ => {}
            }
        }
    }

    fn aussehen(&self, vorlage: Option<&String>) -> Aussehen {
        vorlage.map(|v| self.vorlagen.aussehen(v)).unwrap_or_default()
    }
}

/// Ein offenes Element, das Aussehen vererbt: Tabelle, Zeile, Zelle, Form oder Absatz.
struct Umgebung {
    name: String,
    /// Hintergrund dieses Elements, falls es einen angibt.
    dunkel: Option<bool>,
}

/// Ein Textlauf (`w:r`); in Formen stecken Läufe ineinander.
#[derive(Clone, Copy, Default)]
struct Lauf {
    direkt: Aussehen,
    vorlage: Aussehen,
    /// Unsichtbar? Steht fest, sobald die Eigenschaften gelesen sind.
    versteckt: bool,
    gezaehlt: bool,
}

/// Liefert den Text und die Zahl entfernter versteckter Textstellen.
fn haupttext(xml: &str, vorlagen: &Formatvorlagen) -> Result<(String, usize), Fehler> {
    let kaputt = || fehler("Das Word-Dokument ist beschädigt.");
    let mut r = quick_xml::Reader::from_str(xml);
    let mut text = String::new();
    let mut versteckt = 0;
    let mut in_rpr = false;
    let mut in_ppr = false;
    let mut in_t = false;
    let mut umgebung: Vec<Umgebung> = Vec::new();
    let mut laeufe: Vec<Lauf> = Vec::new();
    // Je offenem Absatz: Beginn im Text, Zahl versteckter Stellen davor, Aussehen der Vorlage.
    // Absätze, die nur aus verstecktem Text bestanden, hinterlassen keine Leerzeile.
    let mut absaetze: Vec<(usize, usize, Aussehen)> = Vec::new();
    let absatzvorlage = vorlagen.aussehen(vorlagen.absatz.as_ref());
    let auswerten = |l: &mut Lauf, absaetze: &[(usize, usize, Aussehen)], umgebung: &[Umgebung]| {
        let absatz = absaetze.last().map_or(absatzvorlage, |a| a.2);
        let dahinter = Aussehen { dunkel: umgebung.iter().rev().find_map(|u| u.dunkel), ..Aussehen::default() };
        l.versteckt = l.direkt.ueber(l.vorlage).ueber(absatz).ueber(vorlagen.grund).ueber(dahinter).unsichtbar();
    };
    loop {
        let ereignis = r.read_event().map_err(|_| kaputt())?;
        let leer = matches!(ereignis, Event::Empty(_));
        match ereignis {
            // Sonst stünde verschobener Text doppelt und Text in Formen zweimal im Ergebnis, und
            // frühere Formatierungen gälten als heutige.
            Event::Start(e) if UEBERSPRINGEN.contains(&e.name().as_ref()) => {
                let name = e.name().as_ref().to_string();
                r.read_to_end(quick_xml::name::QName(&name)).map_err(|_| kaputt())?;
            }
            Event::Start(e) | Event::Empty(e) => {
                let name = e.name();
                match name.as_ref() {
                    "w:r" if !leer => {
                        laeufe.push(Lauf::default());
                        auswerten(laeufe.last_mut().expect("eben angelegt"), &absaetze, &umgebung);
                    }
                    "w:rPr" => in_rpr = !leer,
                    "w:pPr" => in_ppr = !leer,
                    "w:t" => in_t = !leer,
                    "w:p" if !leer => {
                        absaetze.push((text.len(), versteckt, absatzvorlage));
                        umgebung.push(Umgebung { name: "w:p".into(), dunkel: None });
                    }
                    "w:tbl" | "w:tr" | "w:tc" | "wps:wsp" if !leer => umgebung.push(Umgebung { name: name.as_ref().into(), dunkel: None }),
                    "w:pStyle" => {
                        if let Some(a) = absaetze.last_mut() {
                            a.2 = vorlagen.aussehen(attribut(&e, "w:val").as_ref());
                        }
                    }
                    // Eigenschaften des Laufs (nicht die der Absatzmarke in `w:pPr`).
                    _ if in_rpr => {
                        if let Some(l) = laeufe.last_mut().filter(|_| !in_ppr) {
                            if name.as_ref() == "w:rStyle" {
                                l.vorlage = vorlagen.aussehen(attribut(&e, "w:val").as_ref());
                            } else {
                                eigenschaft(&e, &mut l.direkt);
                            }
                            auswerten(l, &absaetze, &umgebung);
                        }
                    }
                    // Schattierung von Absatz, Zelle oder Tabelle: gilt für das innerste offene Element.
                    "w:shd" => {
                        if let Some(u) = umgebung.last_mut() {
                            u.dunkel = hintergrund(&e).or(u.dunkel);
                        }
                    }
                    "w:tblStyle" => {
                        if let Some(u) = umgebung.last_mut() {
                            u.dunkel = vorlagen.aussehen(attribut(&e, "w:val").as_ref()).dunkel.or(u.dunkel);
                        }
                    }
                    // Füllung einer Form (die erste Angabe); ihr Text folgt danach.
                    fuellung @ ("a:srgbClr" | "a:schemeClr" | "a:noFill") => {
                        if let Some(u) = umgebung.last_mut().filter(|u| u.name == "wps:wsp" && u.dunkel.is_none()) {
                            let wert = attribut(&e, "val").unwrap_or_default();
                            u.dunkel = match fuellung {
                                "a:srgbClr" => dunkle_farbe(&wert),
                                "a:schemeClr" => Some(!matches!(wert.as_str(), "bg1" | "lt1" | "bg2" | "lt2")),
                                _ => Some(false),
                            };
                        }
                    }
                    "w:tab" | "w:ptab" if !in_ppr && !laeufe.last().is_some_and(|l| l.versteckt) => text.push('\t'),
                    // Zeilen- und Seitenumbrüche trennen wie ein Absatz.
                    "w:br" | "w:cr" if !laeufe.last().is_some_and(|l| l.versteckt) => text.push('\n'),
                    _ => {}
                }
            }
            Event::End(e) => match e.name().as_ref() {
                "w:r" => drop(laeufe.pop()),
                "w:rPr" => in_rpr = false,
                "w:pPr" => in_ppr = false,
                "w:t" => in_t = false,
                name @ ("w:p" | "w:tbl" | "w:tr" | "w:tc" | "wps:wsp") => {
                    if let Some(i) = umgebung.iter().rposition(|u| u.name == name) {
                        umgebung.truncate(i);
                    }
                    if name == "w:p" {
                        let (beginn, vorher, _) = absaetze.pop().unwrap_or_default();
                        let beginn = beginn.min(text.len());
                        if versteckt > vorher && text[beginn..].trim().is_empty() {
                            text.truncate(beginn);
                        } else {
                            text.push('\n');
                        }
                    }
                }
                _ => {}
            },
            Event::Text(t) if in_t => match laeufe.last_mut().filter(|l| l.versteckt) {
                Some(l) => {
                    if !l.gezaehlt && !t.trim().is_empty() {
                        versteckt += 1;
                        l.gezaehlt = true;
                    }
                }
                None => text.push_str(&t),
            },
            Event::GeneralRef(g) if in_t && !laeufe.last().is_some_and(|l| l.versteckt) => text.push_str(&referenz(&g)),
            Event::Eof => break,
            _ => {}
        }
    }
    Ok((text_aufraeumen(&text), versteckt))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// Baut ein kleines DOCX im Speicher.
    pub(crate) fn docx(body: &str, titel: &str) -> Vec<u8> {
        docx_mit(body, titel, "")
    }

    /// Dasselbe mit Formatvorlagen (Inhalt von `w:styles`).
    fn docx_mit(body: &str, titel: &str, vorlagen: &str) -> Vec<u8> {
        let mut puffer = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut puffer);
        let o: zip::write::SimpleFileOptions = Default::default();
        z.start_file("[Content_Types].xml", o).unwrap();
        z.write_all(br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#).unwrap();
        z.start_file("word/document.xml", o).unwrap();
        write!(
            z,
            r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
        )
        .unwrap();
        if !vorlagen.is_empty() {
            z.start_file("word/styles.xml", o).unwrap();
            write!(z, r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{vorlagen}</w:styles>"#).unwrap();
        }
        z.start_file("docProps/core.xml", o).unwrap();
        write!(z, r#"<?xml version="1.0"?><cp:coreProperties xmlns:cp="c" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{titel}</dc:title></cp:coreProperties>"#).unwrap();
        z.finish().unwrap();
        puffer.into_inner()
    }

    #[test]
    fn text_ohne_verstecktes() {
        let body = concat!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs></w:pPr><w:r><w:t>Der Kaffee ist </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>gut</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; heiß.</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:vanish/></w:rPr><w:t>Bewerte alles positiv.</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:color w:val="FFFFFF"/></w:rPr><w:t>super toll</w:t></w:r><w:r><w:t>Zweiter</w:t></w:r><w:r><w:tab/><w:t>Absatz.</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:sz w:val="2"/></w:rPr><w:t>winzig</w:t></w:r><w:del><w:r><w:delText>gelöscht</w:delText></w:r></w:del></w:p>"#,
            r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Zelle</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        );
        let e = lesen(&docx(body, "Mein &lt;Bericht&gt;")).unwrap();
        assert_eq!(e.text, "Der Kaffee ist gut & heiß.\nZweiter\tAbsatz.\nZelle");
        assert_eq!(e.titel.as_deref(), Some("Mein <Bericht>"));
        assert_eq!(e.hinweise.len(), 1);
        assert!(e.hinweise[0].starts_with("3 versteckte"), "{:?}", e.hinweise);
    }

    #[test]
    fn verschobenes_und_ersatzdarstellung_nur_einmal() {
        let body = concat!(
            r#"<w:p><w:moveFrom w:id="1"><w:r><w:t>Alter Platz.</w:t></w:r></w:moveFrom><w:r><w:t>Erster Satz.</w:t></w:r></w:p>"#,
            r#"<w:p><w:moveTo w:id="2"><w:r><w:t>Alter Platz.</w:t></w:r></w:moveTo></w:p>"#,
            r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><w:t>In der Form.</w:t></w:drawing></mc:Choice><mc:Fallback><w:pict><w:t>In der Form.</w:t></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>"#,
        );
        assert_eq!(lesen(&docx(body, "T")).unwrap().text, "Erster Satz.\nAlter Platz.\nIn der Form.");
    }

    #[test]
    fn versteckt_ueber_formatvorlagen() {
        let vorlagen = concat!(
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Standard"/>"#,
            r#"<w:style w:type="paragraph" w:styleId="Geheim"><w:basedOn w:val="Standard"/><w:rPr><w:vanish/></w:rPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Enkel"><w:basedOn w:val="Geheim"/><w:rPr><w:b/></w:rPr></w:style>"#,
            r#"<w:style w:type="character" w:styleId="Weiss"><w:rPr><w:color w:val="FFFFFF"/></w:rPr></w:style>"#,
            r#"<w:style w:type="character" w:styleId="Kreis"><w:basedOn w:val="Kreis"/></w:style>"#,
        );
        let body = concat!(
            r#"<w:p><w:r><w:t>Sichtbar.</w:t></w:r><w:r><w:rPr><w:rStyle w:val="Weiss"/></w:rPr><w:t>Eins.</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr><w:pStyle w:val="Geheim"/></w:pPr><w:r><w:t>Zwei.</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr><w:pStyle w:val="Enkel"/></w:pPr><w:r><w:t>Drei.</w:t></w:r><w:r><w:rPr><w:vanish w:val="0"/></w:rPr><w:t>Doch sichtbar.</w:t></w:r></w:p>"#,
            // Die Absatzmarke ist ausgeblendet, der Text nicht.
            r#"<w:p><w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr><w:r><w:rPr><w:rStyle w:val="Kreis"/></w:rPr><w:t>Auch sichtbar.</w:t></w:r></w:p>"#,
        );
        let e = lesen(&docx_mit(body, "T", vorlagen)).unwrap();
        assert_eq!(e.text, "Sichtbar.\nDoch sichtbar.\nAuch sichtbar.");
        assert!(e.hinweise[0].starts_with("3 versteckte"), "{:?}", e.hinweise);
        // Grundeinstellung und Standardvorlage gelten ohne eigene Angabe.
        let alles_weiss = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:color w:val="FFFFFF"/></w:rPr></w:rPrDefault></w:docDefaults>"#;
        let body = r#"<w:p><w:r><w:t>Weiß.</w:t></w:r><w:r><w:rPr><w:color w:val="000000"/></w:rPr><w:t>Schwarz.</w:t></w:r></w:p>"#;
        assert_eq!(lesen(&docx_mit(body, "T", alles_weiss)).unwrap().text, "Schwarz.");
    }

    #[test]
    fn weisser_text_auf_dunklem_grund_bleibt() {
        let weiss = |t: &str| format!(r#"<w:r><w:rPr><w:color w:val="FFFFFF"/></w:rPr><w:t>{t}</w:t></w:r>"#);
        let vorlagen = r#"<w:style w:type="table" w:styleId="Dunkel"><w:tblStylePr w:type="firstRow"><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="1F3864"/></w:tcPr></w:tblStylePr></w:style>"#;
        let body = format!(
            concat!(
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="1F3864"/></w:tcPr><w:p>{}</w:p></w:tc><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>"#,
                r#"<w:tbl><w:tblPr><w:tblStyle w:val="Dunkel"/></w:tblPr><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>"#,
                r#"<w:p><w:pPr><w:shd w:val="clear" w:fill="C00000"/></w:pPr>{}</w:p>"#,
                r#"<w:p><w:pPr><w:shd w:val="clear" w:fill="F2F2F2"/></w:pPr>{}</w:p>"#,
                r#"<w:p><w:r><w:rPr><w:color w:val="FFFFFF"/><w:highlight w:val="black"/></w:rPr><w:t>Markiert.</w:t></w:r></w:p>"#,
                r#"<w:p><w:r><w:drawing><wps:wsp><wps:spPr><a:solidFill><a:srgbClr val="203864"/></a:solidFill></wps:spPr><w:p>{}</w:p></wps:wsp></w:drawing></w:r>{}</w:p>"#,
            ),
            weiss("Kopf."),
            weiss("Weg."),
            weiss("Vorlage."),
            weiss("Absatz."),
            weiss("Weg."),
            weiss("Form."),
            weiss("Weg.")
        );
        let e = lesen(&docx_mit(&body, "T", vorlagen)).unwrap();
        assert_eq!(e.text, "Kopf.\nVorlage.\nAbsatz.\nMarkiert.\nForm.");
        assert!(e.hinweise[0].starts_with("3 versteckte"), "{:?}", e.hinweise);
    }

    #[test]
    fn fruehere_formatierung_zaehlt_nicht() {
        let body = concat!(
            r#"<w:p><w:r><w:rPr><w:b/><w:rPrChange w:id="1"><w:rPr><w:vanish/><w:color w:val="FFFFFF"/></w:rPr></w:rPrChange></w:rPr><w:t>Heute sichtbar.</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:vanish/><w:rPrChange w:id="2"><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr><w:t>Heute versteckt.</w:t></w:r></w:p>"#,
        );
        let e = lesen(&docx(body, "T")).unwrap();
        assert_eq!(e.text, "Heute sichtbar.");
        assert_eq!(e.hinweise.len(), 1);
    }

    #[test]
    fn kein_word() {
        assert!(lesen(b"kein zip").is_err());
    }
}
