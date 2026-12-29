//! Setzt Berichte mit Typst als PDF und Diagramme als PNG.
//!
//! Den Typst-Quelltext schreibt der Kern (`sentiment_kern::typst`); hier wird er nur gesetzt.
//! Einzige Schrift ist Open Sans aus `kern/schriften/` (OFL-1.1). Dateien aus dem Netz oder von der Platte werden nicht gelesen: Der Bericht hängt nur von seinem
//! Quelltext ab.

use std::sync::OnceLock;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

/// Die eingebauten Schriften. Nur diese, mit Lizenzen, die jede Nutzung erlauben (`schriften/README.md`).
const SCHRIFTDATEIEN: [&[u8]; 5] = sentiment_kern::schrift::OPEN_SANS;

/// Die beiliegenden Schriften, einmal geladen.
fn schriften() -> &'static (LazyHash<FontBook>, Vec<Font>) {
    static SCHRIFTEN: OnceLock<(LazyHash<FontBook>, Vec<Font>)> = OnceLock::new();
    SCHRIFTEN.get_or_init(|| {
        let fonts: Vec<Font> = SCHRIFTDATEIEN.iter().flat_map(|d| Font::iter(Bytes::new(*d))).collect();
        (LazyHash::new(FontBook::from_fonts(&fonts)), fonts)
    })
}

fn bibliothek() -> &'static LazyHash<Library> {
    static BIBLIOTHEK: OnceLock<LazyHash<Library>> = OnceLock::new();
    BIBLIOTHEK.get_or_init(|| LazyHash::new(Library::default()))
}

/// Eine Typst-Umgebung mit genau einer Quelldatei.
struct Umgebung {
    quelle: Source,
    heute: Datetime,
}

impl World for Umgebung {
    fn library(&self) -> &LazyHash<Library> {
        bibliothek()
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &schriften().0
    }

    fn main(&self) -> FileId {
        self.quelle.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.quelle.id() {
            Ok(self.quelle.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, _id: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        schriften().1.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        Some(self.heute)
    }
}

fn uebersetzen(quelltext: &str, heute: (i32, u8, u8), was: &str) -> Result<PagedDocument, String> {
    let umgebung = Umgebung { quelle: Source::detached(quelltext), heute: Datetime::from_ymd(heute.0, heute.1, heute.2).ok_or("Ungültiges Datum.")? };
    typst::compile::<PagedDocument>(&umgebung).output.map_err(|fehler| {
        let meldungen: Vec<String> = fehler.iter().map(|f| f.message.to_string()).collect();
        format!("{was} ließ sich nicht setzen ({}).", meldungen.join("; "))
    })
}

/// Setzt einen Typst-Quelltext als PDF. `heute` ist das Datum für `datetime.today()`.
pub fn setzen(quelltext: &str, heute: (i32, u8, u8)) -> Result<Vec<u8>, String> {
    let dokument = uebersetzen(quelltext, heute, "Der PDF-Bericht")?;
    typst_pdf::pdf(&dokument, &typst_pdf::PdfOptions::default()).map_err(|fehler| {
        let meldungen: Vec<String> = fehler.iter().map(|f| f.message.to_string()).collect();
        format!("Das PDF ließ sich nicht schreiben ({}).", meldungen.join("; "))
    })
}

/// Setzt die erste Seite eines Typst-Quelltexts als PNG mit `breite_px` Pixeln Breite.
pub fn bild(quelltext: &str, heute: (i32, u8, u8), breite_px: u32) -> Result<Vec<u8>, String> {
    let dokument = uebersetzen(quelltext, heute, "Das Bild")?;
    let seite = dokument.pages().first().ok_or("Das Bild ist leer.")?;
    let breite_pt = seite.frame.width().to_pt();
    if breite_pt <= 0.0 {
        return Err("Das Bild ist leer.".into());
    }
    let optionen = typst_render::RenderOptions { pixel_per_pt: (f64::from(breite_px) / breite_pt).into(), ..Default::default() };
    let pixmap = typst_render::render(seite, &optionen);
    pixmap.encode_png().map_err(|e| format!("Das Bild ließ sich nicht schreiben ({e})."))
}

/// Höchste Höhe eines JPEG in Pixeln; längere Kurzfassungen lassen sich kaum noch lesen und
/// werden von vielen Netzwerken abgelehnt.
pub const JPEG_HOEHE_MAX: u32 = 16_000;

/// Setzt die erste Seite eines Typst-Quelltexts als JPEG mit `breite_px` Pixeln Breite (für die
/// Kurzfassung 1080), auf weißem Grund mit Qualität 90. Seiten, die höher als
/// [`JPEG_HOEHE_MAX`] Pixel würden, werden mit einer Meldung abgelehnt.
pub fn jpeg(quelltext: &str, heute: (i32, u8, u8), breite_px: u32) -> Result<Vec<u8>, String> {
    let dokument = uebersetzen(quelltext, heute, "Das Bild")?;
    let seite = dokument.pages().first().ok_or("Das Bild ist leer.")?;
    let (breite_pt, hoehe_pt) = (seite.frame.width().to_pt(), seite.frame.height().to_pt());
    if breite_pt <= 0.0 || hoehe_pt <= 0.0 || breite_px == 0 {
        return Err("Das Bild ist leer.".into());
    }
    let pixel_je_pt = f64::from(breite_px) / breite_pt;
    let hoehe_px = (hoehe_pt * pixel_je_pt).round();
    if hoehe_px > f64::from(JPEG_HOEHE_MAX) {
        return Err(format!("Das Bild wäre {} Pixel hoch, erlaubt sind höchstens {JPEG_HOEHE_MAX}. Bitte das PDF oder den HTML-Bericht nutzen.", hoehe_px as u64));
    }
    let pixmap = typst_render::render(seite, &typst_render::RenderOptions { pixel_per_pt: pixel_je_pt.into(), ..Default::default() });
    // tiny-skia liefert vormultipliziertes RGBA; JPEG kennt keine Transparenz, also auf Weiß legen.
    let mut rgb = Vec::with_capacity(pixmap.data().len() / 4 * 3);
    for p in pixmap.data().as_chunks::<4>().0 {
        let weiss = 255 - u16::from(p[3]);
        rgb.extend(p[..3].iter().map(|&c| (u16::from(c) + weiss).min(255) as u8));
    }
    let mut aus = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut aus, 90)
        .encode(&rgb, pixmap.width(), pixmap.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("Das Bild ließ sich nicht schreiben ({e})."))?;
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn einfacher_bericht() {
        let pdf = setzen("#set text(lang: \"de\")\n= Überschrift\nGrüße mit „Anführungszeichen“ und 38 %.\n#rect(width: 40%, height: 8pt, fill: rgb(\"#1a9e77\"))", (2026, 12, 15))
            .unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(pdf.len() > 1000);
    }

    #[test]
    fn bericht_aus_dem_kern() {
        use sentiment_kern::modell::{NeueZeile, TabellenInfo};
        use sentiment_kern::{DemoWortliste, Projekt, QuellenArt};
        let mut p = Projekt::neu("Café #1 [Test] *fett* $x$ <a> @b // c").unwrap();
        p.quelle_hinzufuegen(
            QuellenArt::Adresse,
            "Seite_mit \\ Rückstrich",
            "Der Kuchen war hervorragend. Der Kaffee war leider kalt.\n= Keine Überschrift\n- keine Liste",
            Some("https://example.org/a?b=\"c\"&d".into()),
        )
        .unwrap();
        let zeilen = (0..30)
            .map(|i| NeueZeile {
                nr: i + 2,
                text: ["Gut.", "Schlecht.", "Na ja."][i % 3].into(),
                datum: Some(format!("2026-11-{:02}", 1 + i)),
                gruppe: Some(["A", "B"][i % 2].into()),
            })
            .collect();
        let info = TabellenInfo { blatt: None, textspalte: "Text".into(), datumsspalte: Some("Datum".into()), gruppenspalte: Some("Gruppe".into()) };
        p.tabelle_hinzufuegen(QuellenArt::Datei, "liste.csv", None, info, zeilen).unwrap();
        let a = sentiment_kern::analysieren(&p, &DemoWortliste);
        assert!(a.zeitraum.is_some() && a.gruppen.is_some());
        let pdf = setzen(&sentiment_kern::typst::bericht(&p, &a, "Test"), (2026, 12, 15)).unwrap();
        assert!(pdf.starts_with(b"%PDF-") && pdf.len() > 10_000);
    }

    #[test]
    fn bilder_aus_dem_kern() {
        use sentiment_kern::{DemoWortliste, Projekt, QuellenArt};
        let mut p = Projekt::neu("Neue Stadtbibliothek").unwrap();
        for (titel, text) in [
            ("Bericht", include_str!("../../docs/beispiele/bibliothek-bericht.txt")),
            ("Leserbrief", include_str!("../../docs/beispiele/bibliothek-leserbrief.txt")),
            ("Stimmen", include_str!("../../docs/beispiele/bibliothek-stimmen.txt")),
        ] {
            p.quelle_hinzufuegen(QuellenArt::Eingabe, titel, text, None).unwrap();
        }
        let a = sentiment_kern::analysieren(&p, &DemoWortliste);
        let bilder = sentiment_kern::typst::bilder(&p, &a, "Test");
        let namen: Vec<&str> = bilder.iter().map(|b| b.datei).collect();
        assert_eq!(namen, ["teaserbild.png", "stimmung.png", "verteilung.png", "wortwolke-hell.png", "wortwolke-dunkel.png", "verlauf.png", "gegenstaende.png"]);
        for b in &bilder {
            let png = bild(&b.quelltext, (2026, 12, 22), b.breite_px).unwrap_or_else(|f| panic!("{}: {f}", b.datei));
            assert!(png.starts_with(b"\x89PNG"), "{}", b.datei);
            let breite = u32::from_be_bytes(png[16..20].try_into().unwrap());
            let hoehe = u32::from_be_bytes(png[20..24].try_into().unwrap());
            assert!(breite.abs_diff(b.breite_px) <= 1, "{}: {breite}", b.datei);
            if b.datei == "teaserbild.png" {
                assert!(hoehe.abs_diff(630) <= 1, "Teaserbild 1200 × 630: {hoehe}");
            }
            if let Ok(ordner) = std::env::var("BILDER_ZEIGEN") {
                std::fs::write(std::path::Path::new(&ordner).join(b.datei), &png).unwrap();
            }
        }
        // Der PDF-Bericht mit Tacho und Wortwolke als Vektorgrafik.
        let pdf = setzen(&sentiment_kern::typst::bericht(&p, &a, "Test"), (2026, 12, 22)).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if let Ok(ordner) = std::env::var("BILDER_ZEIGEN") {
            std::fs::write(std::path::Path::new(&ordner).join("bericht.pdf"), &pdf).unwrap();
        }
    }

    #[test]
    fn kurzfassung_als_jpeg() {
        use sentiment_kern::{DemoWortliste, Projekt, QuellenArt};
        let mut p = Projekt::neu("Neue Stadtbibliothek").unwrap();
        p.frage_setzen("Wie kommt die neue Stadtbibliothek an?").unwrap();
        for (titel, text) in [("Bericht", include_str!("../../docs/beispiele/bibliothek-bericht.txt")), ("Stimmen", include_str!("../../docs/beispiele/bibliothek-stimmen.txt"))] {
            p.quelle_hinzufuegen(QuellenArt::Eingabe, titel, text, None).unwrap();
        }
        let a = sentiment_kern::analysieren(&p, &DemoWortliste);
        let jpg = jpeg(&sentiment_kern::typst::kurzfassung(&p, &a, "Test"), (2026, 12, 22), 1080).unwrap();
        assert!(jpg.starts_with(&[0xFF, 0xD8, 0xFF]), "JPEG beginnt mit SOI");
        let bild = image::load_from_memory_with_format(&jpg, image::ImageFormat::Jpeg).unwrap();
        assert_eq!(bild.width(), 1080);
        assert!(bild.height() > 1500 && bild.height() <= JPEG_HOEHE_MAX, "ein hohes Bild: {}", bild.height());
        // Weißer Grund, auch ohne Transparenz.
        let ecke = bild.to_rgb8().get_pixel(bild.width() - 2, bild.height() - 2).0;
        assert!(ecke.iter().all(|&c| c > 245), "{ecke:?}");
        if let Ok(ordner) = std::env::var("BILDER_ZEIGEN") {
            std::fs::write(std::path::Path::new(&ordner).join("kurzfassung.jpg"), &jpg).unwrap();
        }
        // Zu hohe Bilder werden mit klarer Meldung abgelehnt.
        let f = jpeg("#set page(width: 100pt, height: 9000pt)\nHallo", (2026, 12, 22), 200).unwrap_err();
        assert!(f.contains("18000 Pixel hoch") && f.contains("höchstens 16000"), "{f}");
    }

    #[test]
    fn fehler_werden_gemeldet() {
        let f = setzen("#unbekannt()", (2026, 12, 15)).unwrap_err();
        assert!(f.contains("unbekannt"), "{f}");
    }
}
