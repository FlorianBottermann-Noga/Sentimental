//! Liest Quellen ein und macht daraus Text für die Analyse.
//!
//! Jede Eingabe wird zu einem [`Eingelesen`]: Text, erkannter Titel und gegebenenfalls Datum,
//! dazu Hinweise für den Nutzer (etwa entfernter versteckter Text). Versteckter Text wird aus
//! Word-, ODT- und HTML-Dateien entfernt, weil er die Analyse verfälschen kann; in PDF-Dateien
//! wird er erkannt und gemeldet. Webseiten werden nur abgerufen, wenn der Anbieter sich die
//! Textanalyse nicht vorbehalten hat (§ 44b UrhG), siehe [`netz`]. Bilder, gescannte PDF-Seiten,
//! Audio und Video liest ein eigener Prozess, siehe [`erkennung`].

mod datum;
mod docx;
pub mod erkennung;
mod html;
pub mod netz;
mod odt;
mod pdf;
pub mod protokoll;
pub mod robots;
pub mod tabelle;
mod text;
mod tiefe;
mod xml;

use erkennung::{Auftrag, Erkenner};
use std::path::{Path, PathBuf};

pub use html::{ausgeblendet_hinweis, Absatz, Grund, Seite};
pub use tabelle::{Spalte, Spaltenart, Tabelle, Tabellenzeile, Vorschau, Zuordnung};

/// Größte Datei, die eingelesen wird.
pub const DATEI_MAX_BYTES: u64 = 64 * 1024 * 1024;
/// Größte Audio- oder Videodatei (wird nicht in den Speicher geladen, nur kopiert).
pub const MEDIEN_MAX_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Ein Fehler mit einer Meldung für den Nutzer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fehler(pub String);

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Fehler {}

pub(crate) fn fehler(text: impl Into<String>) -> Fehler {
    Fehler(text.into())
}

/// Formate, die die App lesen kann.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Markdown,
    Pdf,
    Docx,
    Odt,
    Html,
    /// CSV und TSV
    Csv,
    Xlsx,
    Xls,
    Ods,
    /// Bilder werden per Texterkennung gelesen.
    Bild(Bild),
    /// Audio und Video werden abgeschrieben.
    Medien(Medien),
}

/// Bildformate für die Texterkennung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bild {
    Png,
    Jpeg,
    Webp,
    Tiff,
    Gif,
    Bmp,
}

/// Audio- und Videoformate für die Abschrift (gelesen wird nur die Tonspur).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medien {
    Mp3,
    Wav,
    M4a,
    Aac,
    Ogg,
    Flac,
    Aiff,
    Mp4,
    Mov,
    Mkv,
    Webm,
}

impl Medien {
    /// Videoformate (nach Endung; die Abschrift liest nur die Tonspur).
    pub fn ist_video(self) -> bool {
        matches!(self, Medien::Mp4 | Medien::Mov | Medien::Mkv | Medien::Webm)
    }
}

impl Format {
    /// Kurze Kennung, wie sie im Projekt gespeichert wird.
    pub fn kennung(self) -> &'static str {
        match self {
            Format::Text => "txt",
            Format::Markdown => "md",
            Format::Pdf => "pdf",
            Format::Docx => "docx",
            Format::Odt => "odt",
            Format::Html => "html",
            Format::Csv => "csv",
            Format::Xlsx => "xlsx",
            Format::Xls => "xls",
            Format::Ods => "ods",
            Format::Bild(b) => match b {
                Bild::Png => "png",
                Bild::Jpeg => "jpg",
                Bild::Webp => "webp",
                Bild::Tiff => "tif",
                Bild::Gif => "gif",
                Bild::Bmp => "bmp",
            },
            Format::Medien(m) => match m {
                Medien::Mp3 => "mp3",
                Medien::Wav => "wav",
                Medien::M4a => "m4a",
                Medien::Aac => "aac",
                Medien::Ogg => "ogg",
                Medien::Flac => "flac",
                Medien::Aiff => "aif",
                Medien::Mp4 => "mp4",
                Medien::Mov => "mov",
                Medien::Mkv => "mkv",
                Medien::Webm => "webm",
            },
        }
    }

    /// Bilder und Medien gehen an die Erkennung, siehe [`erkennung`].
    pub fn braucht_erkennung(self) -> bool {
        matches!(self, Format::Bild(_) | Format::Medien(_))
    }

    /// Tabellen werden Zeile für Zeile mit gewählten Spalten gelesen, siehe [`tabelle`].
    pub fn ist_tabelle(self) -> bool {
        matches!(self, Format::Csv | Format::Xlsx | Format::Xls | Format::Ods)
    }

    /// Format zu einer Dateiendung (ohne Punkt, beliebige Schreibweise).
    pub fn aus_endung(endung: &str) -> Option<Format> {
        Some(match endung.to_ascii_lowercase().as_str() {
            "txt" | "text" => Format::Text,
            "md" | "markdown" => Format::Markdown,
            "pdf" => Format::Pdf,
            "docx" => Format::Docx,
            "odt" => Format::Odt,
            "html" | "htm" | "xhtml" => Format::Html,
            "csv" | "tsv" => Format::Csv,
            "xlsx" | "xlsm" => Format::Xlsx,
            "xls" => Format::Xls,
            "ods" => Format::Ods,
            "png" => Format::Bild(Bild::Png),
            "jpg" | "jpeg" | "jfif" => Format::Bild(Bild::Jpeg),
            "webp" => Format::Bild(Bild::Webp),
            "tif" | "tiff" => Format::Bild(Bild::Tiff),
            "gif" => Format::Bild(Bild::Gif),
            "bmp" => Format::Bild(Bild::Bmp),
            "mp3" => Format::Medien(Medien::Mp3),
            "wav" => Format::Medien(Medien::Wav),
            "m4a" => Format::Medien(Medien::M4a),
            "aac" => Format::Medien(Medien::Aac),
            "ogg" | "oga" => Format::Medien(Medien::Ogg),
            "flac" => Format::Medien(Medien::Flac),
            "aif" | "aiff" => Format::Medien(Medien::Aiff),
            "mp4" | "m4v" => Format::Medien(Medien::Mp4),
            "mov" => Format::Medien(Medien::Mov),
            "mkv" => Format::Medien(Medien::Mkv),
            "webm" => Format::Medien(Medien::Webm),
            _ => return None,
        })
    }

    /// Format zu einem Medientyp (`Content-Type`, ohne Parameter).
    pub fn aus_medientyp(typ: &str) -> Option<Format> {
        Some(match typ.trim().to_ascii_lowercase().as_str() {
            "text/plain" => Format::Text,
            "text/markdown" => Format::Markdown,
            "application/pdf" => Format::Pdf,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => Format::Docx,
            "application/vnd.oasis.opendocument.text" => Format::Odt,
            "text/html" | "application/xhtml+xml" => Format::Html,
            "text/csv" | "text/tab-separated-values" | "application/csv" => Format::Csv,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" | "application/vnd.ms-excel.sheet.macroenabled.12" => Format::Xlsx,
            "application/vnd.ms-excel" => Format::Xls,
            "application/vnd.oasis.opendocument.spreadsheet" => Format::Ods,
            "image/png" => Format::Bild(Bild::Png),
            "image/jpeg" | "image/jpg" => Format::Bild(Bild::Jpeg),
            "image/webp" => Format::Bild(Bild::Webp),
            "image/tiff" => Format::Bild(Bild::Tiff),
            "image/gif" => Format::Bild(Bild::Gif),
            "image/bmp" | "image/x-ms-bmp" => Format::Bild(Bild::Bmp),
            "audio/mpeg" | "audio/mp3" => Format::Medien(Medien::Mp3),
            "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => Format::Medien(Medien::Wav),
            "audio/mp4" | "audio/x-m4a" | "audio/m4a" => Format::Medien(Medien::M4a),
            "audio/aac" | "audio/aacp" => Format::Medien(Medien::Aac),
            "audio/ogg" | "application/ogg" => Format::Medien(Medien::Ogg),
            "audio/flac" | "audio/x-flac" => Format::Medien(Medien::Flac),
            "audio/aiff" | "audio/x-aiff" => Format::Medien(Medien::Aiff),
            "video/mp4" => Format::Medien(Medien::Mp4),
            "video/quicktime" => Format::Medien(Medien::Mov),
            "video/x-matroska" | "audio/x-matroska" => Format::Medien(Medien::Mkv),
            "video/webm" | "audio/webm" => Format::Medien(Medien::Webm),
            _ => return None,
        })
    }

    /// Erkennt das Format am Inhalt, wo das sicher geht (PDF, ZIP-basierte Formate, Bilder und
    /// die verbreiteten Audio- und Videoformate).
    fn aus_inhalt(daten: &[u8]) -> Option<Format> {
        if daten.starts_with(b"%PDF-") {
            return Some(Format::Pdf);
        }
        if let Some(f) = bild_oder_medien(daten) {
            return Some(f);
        }
        if daten.starts_with(b"PK\x03\x04") {
            let mut archiv = zip::ZipArchive::new(std::io::Cursor::new(daten)).ok()?;
            if archiv.by_name("word/document.xml").is_ok() {
                return Some(Format::Docx);
            }
            if archiv.by_name("xl/workbook.xml").is_ok() {
                return Some(Format::Xlsx);
            }
            let mut typ = String::new();
            if let Ok(mut m) = archiv.by_name("mimetype") {
                use std::io::Read;
                let _ = m.by_ref().take(100).read_to_string(&mut typ);
            }
            if typ.trim() == "application/vnd.oasis.opendocument.spreadsheet" {
                return Some(Format::Ods);
            }
            if (archiv.by_name("content.xml").is_ok() && !typ.contains("opendocument.")) || typ.trim() == "application/vnd.oasis.opendocument.text" {
                return Some(Format::Odt);
            }
        }
        None
    }
}

/// Bild- und Medienformate am Inhalt erkennen.
fn bild_oder_medien(d: &[u8]) -> Option<Format> {
    let ab = |n: usize, muster: &[u8]| d.get(n..n + muster.len()) == Some(muster);
    Some(if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        Format::Bild(Bild::Png)
    } else if d.starts_with(&[0xff, 0xd8, 0xff]) {
        Format::Bild(Bild::Jpeg)
    } else if d.starts_with(b"RIFF") && ab(8, b"WEBP") {
        Format::Bild(Bild::Webp)
    } else if d.starts_with(b"II*\0") || d.starts_with(b"MM\0*") {
        Format::Bild(Bild::Tiff)
    } else if d.starts_with(b"GIF87a") || d.starts_with(b"GIF89a") {
        Format::Bild(Bild::Gif)
    } else if d.starts_with(b"BM") && d.len() > 26 && ab(6, &[0, 0, 0, 0]) {
        Format::Bild(Bild::Bmp)
    } else if d.starts_with(b"RIFF") && ab(8, b"WAVE") {
        Format::Medien(Medien::Wav)
    } else if d.starts_with(b"FORM") && (ab(8, b"AIFF") || ab(8, b"AIFC")) {
        Format::Medien(Medien::Aiff)
    } else if d.starts_with(b"fLaC") {
        Format::Medien(Medien::Flac)
    } else if d.starts_with(b"OggS") {
        Format::Medien(Medien::Ogg)
    } else if d.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        // Matroska; WebM nennt seine Art im Kopf.
        let kopf = &d[..d.len().min(64)];
        if kopf.windows(4).any(|w| w == b"webm") {
            Format::Medien(Medien::Webm)
        } else {
            Format::Medien(Medien::Mkv)
        }
    } else if ab(4, b"ftyp") {
        match d.get(8..12) {
            Some(b"M4A ") | Some(b"M4B ") => Format::Medien(Medien::M4a),
            Some(b"qt  ") => Format::Medien(Medien::Mov),
            _ => Format::Medien(Medien::Mp4),
        }
    } else if d.starts_with(b"ID3") {
        Format::Medien(Medien::Mp3)
    } else if d.starts_with(&[0xff, 0xfe]) || d.starts_with(&[0xfe, 0xff]) {
        // Byte-Order-Mark von UTF-16-Text (etwa „Unicode-Text“ aus Excel), kein MPEG-Rahmen.
        return None;
    } else if d.len() > 2 && d[0] == 0xff && d[1] & 0xf6 == 0xf0 {
        Format::Medien(Medien::Aac)
    } else if d.len() > 2 && d[0] == 0xff && d[1] & 0xe0 == 0xe0 {
        Format::Medien(Medien::Mp3)
    } else {
        return None;
    })
}

/// Ergebnis des Einlesens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eingelesen {
    /// Titel aus der Datei selbst (Dokumenteigenschaften, `<title>`), falls vorhanden.
    pub titel: Option<String>,
    pub text: String,
    /// Veröffentlichungsdatum, falls die Quelle eines nennt, so genau wie dort angegeben:
    /// `JJJJ-MM-TT`, `JJJJ-MM` oder `JJJJ`.
    pub datum: Option<String>,
    /// Hinweise für den Nutzer, etwa zu entferntem verstecktem Text.
    pub hinweise: Vec<String>,
    /// Bei Abschriften: wo im Text (Byte) ein Stück beginnt und bei welcher Sekunde der Aufnahme.
    pub zeitmarken: Vec<(usize, f64)>,
    /// Wie der Text gewonnen wurde, wenn er nicht in der Datei stand: Art und Verfahren.
    pub erkennung: Option<(erkennung::Art, String)>,
    /// Bei Webseiten: alle Absätze des Hauptinhalts, auch die ausgeblendeten (für den Lesemodus).
    pub absaetze: Vec<Absatz>,
}

/// Die Originaldaten einer eingelesenen Datei: im Speicher oder, bei Audio und Video, als Pfad
/// (große Dateien werden nur kopiert).
#[derive(Clone, Debug, PartialEq)]
pub enum Original {
    Daten(Vec<u8>),
    Datei(PathBuf),
}

/// Liest eine Datei von der Platte. Liefert Format, Inhalt und das Original zum Aufbewahren.
/// Bilder, gescannte PDF-Seiten, Audio und Video gehen an den `erkenner`.
pub fn datei_lesen(pfad: &Path, erkenner: &dyn Erkenner) -> Result<(Format, Eingelesen, Original), Fehler> {
    let name = pfad.file_name().and_then(|n| n.to_str()).unwrap_or("Datei").to_string();
    let groesse = std::fs::metadata(pfad).map_err(|e| fehler(format!("„{name}“ lässt sich nicht öffnen ({e}).")))?.len();
    let endung = pfad.extension().and_then(|e| e.to_str()).unwrap_or("");
    // Audio und Video werden nicht ganz gelesen: Der Anfang reicht, um das Format zu erkennen.
    if let Some(Format::Medien(_)) = Format::aus_endung(endung) {
        let mut kopf = Vec::new();
        {
            use std::io::Read;
            let f = std::fs::File::open(pfad).map_err(|e| fehler(format!("„{name}“ lässt sich nicht lesen ({e}).")))?;
            f.take(64).read_to_end(&mut kopf).map_err(|e| fehler(format!("„{name}“ lässt sich nicht lesen ({e}).")))?;
        }
        if let Some(Format::Medien(m)) = format_bestimmen(&kopf, Format::aus_endung(endung)) {
            if groesse > MEDIEN_MAX_BYTES {
                return Err(fehler(format!("„{name}“ ist zu groß (höchstens {} GB).", MEDIEN_MAX_BYTES / 1024 / 1024 / 1024)));
            }
            let e = medien_lesen(pfad, m, erkenner).map_err(|e| fehler(format!("„{name}“: {}", e.0)))?;
            return Ok((Format::Medien(m), e, Original::Datei(pfad.to_path_buf())));
        }
    }
    if groesse > DATEI_MAX_BYTES {
        return Err(fehler(format!("„{name}“ ist zu groß (höchstens {} MB).", DATEI_MAX_BYTES / 1024 / 1024)));
    }
    let daten = std::fs::read(pfad).map_err(|e| fehler(format!("„{name}“ lässt sich nicht lesen ({e}).")))?;
    let format = format_bestimmen(&daten, Format::aus_endung(endung)).ok_or_else(|| nicht_unterstuetzt(&name, endung))?;
    if format.ist_tabelle() {
        return Err(fehler(format!(
            "„{name}“ ist eine Tabelle. Bitte mit passender Endung (.csv, .xlsx, .ods) speichern und erneut hinzufügen, dann lassen sich die Spalten wählen."
        )));
    }
    let eingelesen = match format {
        Format::Medien(m) => medien_lesen(pfad, m, erkenner),
        Format::Bild(_) => bild_lesen(pfad, erkenner),
        Format::Pdf => pdf::lesen(&daten, Some(pfad), erkenner).and_then(|e| leer_pruefen(format, e)),
        _ => lesen(format, &daten, None, erkenner),
    }
    .map_err(|e| fehler(format!("„{name}“: {}", e.0)))?;
    Ok((format, eingelesen, Original::Daten(daten)))
}

fn bild_lesen(pfad: &Path, erkenner: &dyn Erkenner) -> Result<Eingelesen, Fehler> {
    erkennung::bild_eingelesen(erkenner.erkennen(&Auftrag::Bild { datei: pfad.to_path_buf() })?)
}

fn medien_lesen(pfad: &Path, m: Medien, erkenner: &dyn Erkenner) -> Result<Eingelesen, Fehler> {
    erkennung::abschrift_eingelesen(erkenner.erkennen(&Auftrag::Abschrift { datei: pfad.to_path_buf() })?, m.ist_video())
}

/// Lädt eine Tabelle von der Platte für [`tabelle::vorschau`] und [`tabelle::lesen`].
pub fn tabelle_laden(pfad: &Path) -> Result<(Format, Vec<u8>), Fehler> {
    let name = pfad.file_name().and_then(|n| n.to_str()).unwrap_or("Datei").to_string();
    let groesse = std::fs::metadata(pfad).map_err(|e| fehler(format!("„{name}“ lässt sich nicht öffnen ({e}).")))?.len();
    if groesse > DATEI_MAX_BYTES {
        return Err(fehler(format!("„{name}“ ist zu groß (höchstens {} MB).", DATEI_MAX_BYTES / 1024 / 1024)));
    }
    let daten = std::fs::read(pfad).map_err(|e| fehler(format!("„{name}“ lässt sich nicht lesen ({e}).")))?;
    let endung = pfad.extension().and_then(|e| e.to_str()).unwrap_or("");
    match format_bestimmen(&daten, Format::aus_endung(endung)) {
        Some(f) if f.ist_tabelle() => Ok((f, daten)),
        _ => Err(fehler(format!("„{name}“ ist keine Tabelle, die die App lesen kann (CSV, TSV, XLSX, XLS, ODS)."))),
    }
}

/// Format aus Inhalt und Hinweis (Endung oder Medientyp). Der Inhalt hat Vorrang, damit eine
/// umbenannte Datei nicht falsch gelesen wird. Bei Audio und Video gilt die Endung, wenn der Inhalt
/// auch Audio oder Video ist (die Behälter sind sich ähnlich; gelesen wird ohnehin die Tonspur).
pub(crate) fn format_bestimmen(daten: &[u8], hinweis: Option<Format>) -> Option<Format> {
    match (Format::aus_inhalt(daten), hinweis) {
        (Some(Format::Medien(_)), Some(h @ Format::Medien(_))) => Some(h),
        (Some(f), _) => Some(f),
        (None, Some(Format::Pdf | Format::Docx | Format::Odt | Format::Xlsx | Format::Ods | Format::Bild(_))) => None,
        (None, h) => h,
    }
}

/// Liest Daten eines bekannten Formats. `zeichensatz` gilt für Text und HTML (aus dem Netz).
/// Bilder und Medien werden dafür vorübergehend als Datei abgelegt.
pub(crate) fn lesen(format: Format, daten: &[u8], zeichensatz: Option<&str>, erkenner: &dyn Erkenner) -> Result<Eingelesen, Fehler> {
    let e = match format {
        Format::Text | Format::Markdown => text::lesen(daten, zeichensatz),
        Format::Pdf => pdf::lesen(daten, None, erkenner)?,
        Format::Bild(_) => erkennung::mit_datei(daten, format.kennung(), erkenner.ablage(), |p| bild_lesen(p, erkenner))??,
        Format::Medien(m) => erkennung::mit_datei(daten, format.kennung(), erkenner.ablage(), |p| medien_lesen(p, m, erkenner))??,
        Format::Docx => docx::lesen(daten)?,
        Format::Odt => odt::lesen(daten)?,
        Format::Html => html_lesen(daten, zeichensatz, None)?.0,
        Format::Csv | Format::Xlsx | Format::Xls | Format::Ods => return Err(fehler("Tabellen werden mit gewählten Spalten gelesen.")),
    };
    leer_pruefen(format, e)
}

/// Liest HTML und liefert zusätzlich einen in der Seite erklärten Nutzungsvorbehalt.
/// `ausgeblendet`: die Auswahl aus dem Lesemodus, siehe [`html_mit_auswahl`].
pub(crate) fn html_lesen(daten: &[u8], zeichensatz: Option<&str>, ausgeblendet: Option<&[usize]>) -> Result<(Eingelesen, Option<String>), Fehler> {
    let (s, mut hinweise) = text::dekodieren(daten, zeichensatz.or(html::zeichensatz_im_kopf(daten).as_deref()));
    let seite = html::lesen(&s, ausgeblendet)?;
    hinweise.extend(seite.hinweise);
    hinweise.extend(ausgeblendet_hinweis(&seite.absaetze));
    Ok((Eingelesen { titel: seite.titel, text: seite.text, datum: seite.datum, hinweise, absaetze: seite.absaetze, ..Eingelesen::default() }, seite.vorbehalt))
}

/// Liest eine geholte Webseite mit der Auswahl aus dem Lesemodus: `ausgeblendet` sind die
/// Nummern (ab 0) der Absätze aus [`Eingelesen::absaetze`], die wegfallen.
pub fn html_mit_auswahl(daten: &[u8], zeichensatz: Option<&str>, ausgeblendet: &[usize]) -> Result<Eingelesen, Fehler> {
    let (e, _) = html_lesen(daten, zeichensatz, Some(ausgeblendet))?;
    if e.text.trim().is_empty() {
        return Err(fehler("Alle Absätze sind ausgeblendet. Blende mindestens einen ein."));
    }
    Ok(e)
}

/// Fehler, wenn nach dem Einlesen kein Text übrig ist.
pub(crate) fn leer_pruefen(format: Format, e: Eingelesen) -> Result<Eingelesen, Fehler> {
    if e.text.trim().is_empty() {
        return Err(fehler(match format {
            Format::Pdf => "Die PDF enthält keinen lesbaren Text; auch die Texterkennung hat keinen gefunden.",
            Format::Html => "Auf der Seite wurde kein lesbarer Text gefunden. Manche Seiten laden ihren Inhalt erst im Browser; dann den Text bitte kopieren und einfügen.",
            _ => "Die Datei enthält keinen Text.",
        }));
    }
    Ok(e)
}

pub(crate) fn nicht_unterstuetzt(name: &str, endung: &str) -> Fehler {
    let e = endung.to_ascii_lowercase();
    if Format::aus_endung(&e).is_some() {
        return fehler(format!("„{name}“ lässt sich nicht als {} lesen. Die Datei ist beschädigt oder hat die falsche Endung.", e.to_ascii_uppercase()));
    }
    let spaeter = match e.as_str() {
        "heic" | "heif" | "avif" => " Bitte als JPG oder PNG speichern (iPhone: Einstellungen › Kamera › Formate › Maximale Kompatibilität).",
        "opus" | "wma" | "amr" => " Bitte als MP3, M4A oder WAV speichern; dieses Audioformat folgt in einer späteren Fassung.",
        "avi" | "wmv" | "flv" => " Bitte als MP4 speichern; dieses Videoformat folgt in einer späteren Fassung.",
        "doc" => " Bitte als DOCX speichern (Word: Speichern unter).",
        "rtf" | "epub" | "pptx" | "eml" => " Dieses Format folgt in einer späteren Fassung.",
        _ => "",
    };
    fehler(format!("„{name}“: Dieses Format kann die App noch nicht lesen.{spaeter}"))
}

/// Unsichtbare Format- und Steuerzeichen, mit denen sich Anweisungen an ein Sprachmodell im Text
/// verstecken lassen (Unicode-Kategorie Cf: Tag-Zeichen U+E0000–E007F, Zeichen ohne Breite,
/// Richtungssteuerung, Byte-Order-Mark im Text, weiches Trennzeichen) und Zeichen für private
/// Nutzung. Der Verbinder U+200D bleibt, weil Emojis aus mehreren Teilen ihn brauchen.
pub(crate) fn unsichtbares_zeichen(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x061C | 0x180E | 0x200B | 0x200C | 0x200E | 0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F
        | 0xFEFF | 0xFFF9..=0xFFFB | 0xE0001 | 0xE0020..=0xE007F | 0xE000..=0xF8FF | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD)
}

/// Entfernt Steuerzeichen außer Zeilenumbruch und Tabulator, vereinheitlicht Zeilenenden und
/// begrenzt Leerzeilen auf eine.
pub(crate) fn text_aufraeumen(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut aus = String::with_capacity(text.len());
    let mut leer = 0;
    for zeile in text.split('\n') {
        let zeile: String = zeile.chars().filter(|c| (!c.is_control() || *c == '\t') && !unsichtbares_zeichen(*c)).collect();
        let zeile = zeile.trim_end();
        if zeile.trim().is_empty() {
            leer += 1;
            if leer == 1 && !aus.is_empty() {
                aus.push('\n');
            }
            continue;
        }
        leer = 0;
        aus.push_str(zeile);
        aus.push('\n');
    }
    aus.trim_end().to_string()
}

/// Zahl mit Punkt als Tausendertrenner: `12.345`.
pub(crate) fn zahl(n: usize) -> String {
    let s = n.to_string();
    let mut aus = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            aus.push('.');
        }
        aus.push(c);
    }
    aus
}

/// „1 versteckte Textstelle“ oder „3 versteckte Textstellen“.
pub(crate) fn versteckte_stellen(n: usize) -> String {
    if n == 1 {
        "1 versteckte Textstelle".into()
    } else {
        format!("{n} versteckte Textstellen")
    }
}

/// Hinweis zu entferntem verstecktem Text aus Word- und ODT-Dateien; `None`, wenn es keinen gab.
pub(crate) fn versteckt_hinweis(n: usize) -> Option<String> {
    (n > 0).then(|| format!("{} (ausgeblendet, weiß oder winzig) {} nicht übernommen.", versteckte_stellen(n), if n == 1 { "wurde" } else { "wurden" }))
}

/// Kurzer Titel: Steuerzeichen raus, Leerraum zusammengefasst, höchstens 200 Zeichen.
pub(crate) fn titel_saeubern(t: &str) -> Option<String> {
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    (!t.is_empty()).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkennung::OhneErkennung;

    #[test]
    fn format_nach_inhalt_vor_endung() {
        assert_eq!(format_bestimmen(b"%PDF-1.4 ...", Some(Format::Text)), Some(Format::Pdf));
        assert_eq!(format_bestimmen(b"Hallo", Some(Format::Markdown)), Some(Format::Markdown));
        assert_eq!(format_bestimmen(b"Hallo", Some(Format::Pdf)), None);
        assert_eq!(format_bestimmen(b"Hallo", None), None);
        assert_eq!(Format::aus_endung("HTM"), Some(Format::Html));
        assert_eq!(Format::aus_medientyp("application/pdf"), Some(Format::Pdf));
    }

    #[test]
    fn unbekannte_formate_mit_ausblick() {
        assert!(nicht_unterstuetzt("a.heic", "heic").0.contains("JPG"));
        assert_eq!((zahl(7), zahl(1234), zahl(50000), zahl(1234567)), ("7".into(), "1.234".into(), "50.000".into(), "1.234.567".into()));
        assert!(nicht_unterstuetzt("a.opus", "opus").0.contains("MP3"));
        assert!(nicht_unterstuetzt("a.png", "png").0.contains("beschädigt"));
        assert!(nicht_unterstuetzt("a.xyz", "xyz").0.ends_with("noch nicht lesen."));
    }

    #[test]
    fn aufraeumen() {
        assert_eq!(text_aufraeumen("a\r\n\r\n\r\nb\u{7}c  \n"), "a\n\nbc");
        assert_eq!(titel_saeubern("  Ein \n Titel "), Some("Ein Titel".into()));
        assert_eq!(titel_saeubern(" \n"), None);
    }

    #[test]
    fn datei_von_der_platte() {
        let ordner = std::env::temp_dir().join(format!("einlesen-test-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let pfad = ordner.join("notiz.md");
        std::fs::write(&pfad, "\u{feff}# Notiz\n\nDas ist gut.").unwrap();
        let (f, e, roh) = datei_lesen(&pfad, &OhneErkennung).unwrap();
        assert_eq!(f, Format::Markdown);
        assert_eq!(e.text, "# Notiz\n\nDas ist gut.");
        assert!(matches!(roh, Original::Daten(d) if d.len() == std::fs::metadata(&pfad).unwrap().len() as usize));
        let falsch = ordner.join("tabelle.xlsx");
        std::fs::write(&falsch, "x").unwrap();
        assert!(datei_lesen(&falsch, &OhneErkennung).unwrap_err().0.contains("beschädigt"));
        assert!(tabelle_laden(&falsch).is_err());
        let csv = ordner.join("liste.csv");
        std::fs::write(&csv, "Text\nGut.\n").unwrap();
        assert_eq!(tabelle_laden(&csv).unwrap().0, Format::Csv);
        assert!(datei_lesen(&csv, &OhneErkennung).unwrap_err().0.contains("ist eine Tabelle"));
        assert!(tabelle_laden(&pfad).is_err());
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn utf16_text_ist_keine_aufnahme() {
        let mut d = vec![0xff, 0xfe];
        for e in "Antwort\tDatum\nSehr gut\t2026-12-01\n".encode_utf16() {
            d.extend(e.to_le_bytes());
        }
        assert_eq!(bild_oder_medien(&d), None);
        assert_eq!(bild_oder_medien(&[0xff, 0xfb, 0x90, 0x64]), Some(Format::Medien(Medien::Mp3)));
    }
}
