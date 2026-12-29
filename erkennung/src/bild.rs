//! Bilder: dekodieren, für die Texterkennung aufbereiten, lesen.

use crate::texterkennung::{self, Leser};
use crate::{fortschritt, Ergebnis};
use image::{DynamicImage, GrayImage, ImageDecoder, Luma};
use sentiment_einlesen::erkennung::Erkannt;
use std::path::Path;

/// Kürzere Bilder (meist Bildschirmfotos) werden vergrößert: Tesseract liest am besten, wenn
/// Kleinbuchstaben etwa 20 bis 30 Pixel hoch sind.
const VERGROESSERN_UNTER: u32 = 2000;
/// Längere Bilder werden verkleinert; mehr Pixel helfen der Erkennung dann nicht mehr.
const VERKLEINERN_UEBER: u32 = 6000;

pub fn erkennen(datei: &Path) -> Ergebnis<Erkannt> {
    fortschritt(0.0, "Bild wird gelesen");
    let bild = laden(datei)?;
    let grau = aufbereiten(&bild);
    drop(bild);
    fortschritt(0.2, "Text wird erkannt");
    let teil = Leser::neu()?.lesen(&grau, None)?;
    fortschritt(1.0, "Fertig");
    Ok(Erkannt { verfahren: texterkennung::verfahren(), teile: vec![teil], ..Erkannt::default() })
}

/// Lädt ein Bild und dreht es so, wie die Kamera es angibt (EXIF).
pub fn laden(datei: &Path) -> Ergebnis<DynamicImage> {
    let kaputt = |e: image::ImageError| format!("Das Bild lässt sich nicht lesen ({e}).");
    let mut leser = image::ImageReader::open(datei)
        .map_err(|e| format!("Das Bild lässt sich nicht öffnen ({e})."))?
        .with_guessed_format()
        .map_err(|e| format!("Das Bild lässt sich nicht lesen ({e})."))?;
    let mut grenzen = image::Limits::default();
    grenzen.max_image_width = Some(30_000);
    grenzen.max_image_height = Some(30_000);
    grenzen.max_alloc = Some(1024 * 1024 * 1024);
    leser.limits(grenzen);
    let mut dekoder = leser.into_decoder().map_err(kaputt)?;
    let ausrichtung = dekoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut bild = DynamicImage::from_decoder(dekoder).map_err(kaputt)?;
    bild.apply_orientation(ausrichtung);
    Ok(bild)
}

/// Graustufen auf weißem Grund, dunkle Bilder (Dunkelmodus) invertiert, Größe angepasst.
pub fn aufbereiten(bild: &DynamicImage) -> GrayImage {
    let rgba = bild.to_rgba8();
    let mut grau = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        // Durchsichtiges auf Weiß setzen, dann Helligkeit nach ITU-R BT.601.
        let mischen = |c: u8| (f32::from(c) * f32::from(a) + 255.0 * f32::from(255 - a)) / 255.0;
        Luma([(0.299 * mischen(r) + 0.587 * mischen(g) + 0.114 * mischen(b)).round() as u8])
    });
    drop(rgba);
    let summe: u64 = grau.as_raw().iter().map(|&p| u64::from(p)).sum();
    let mittel = summe / u64::from(grau.width() * grau.height()).max(1);
    if mittel < 110 {
        image::imageops::invert(&mut grau);
    }
    let lang = grau.width().max(grau.height());
    let faktor = if lang < VERGROESSERN_UNTER {
        2.0
    } else if lang > VERKLEINERN_UEBER {
        f64::from(VERKLEINERN_UEBER) / f64::from(lang)
    } else {
        1.0
    };
    if faktor != 1.0 {
        let b = ((f64::from(grau.width()) * faktor).round() as u32).max(1);
        let h = ((f64::from(grau.height()) * faktor).round() as u32).max(1);
        grau = image::imageops::resize(&grau, b, h, image::imageops::FilterType::CatmullRom);
    }
    grau
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dunkle_bilder_werden_hell_und_klein_wird_gross() {
        let dunkel = DynamicImage::ImageLuma8(GrayImage::from_pixel(100, 50, Luma([20])));
        let g = aufbereiten(&dunkel);
        assert_eq!(g.dimensions(), (200, 100));
        assert!(g.get_pixel(0, 0).0[0] > 200);
        // Durchsichtig wird weiß.
        let durchsichtig = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(10, 10, image::Rgba([0, 0, 0, 0])));
        assert_eq!(aufbereiten(&durchsichtig).get_pixel(0, 0).0[0], 255);
        let riesig = DynamicImage::ImageLuma8(GrayImage::from_pixel(12_000, 30, Luma([255])));
        assert_eq!(aufbereiten(&riesig).dimensions(), (6000, 15));
    }

    /// Ein Bildschirmfoto im Dunkelmodus mit kleiner Schrift (frei erfundener Text).
    #[test]
    fn bildschirmfoto_wird_gelesen() {
        let e = erkennen(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/daten/dunkel.png")).unwrap();
        assert_eq!(e.teile.len(), 1);
        let t = &e.teile[0];
        for satz in ["Das Hotel am See ist wunderbar ruhig.", "Die Zimmer sind groß, hell und sauber.", "Leider war das Frühstück kalt", "Kaffee schmeckte bitter. Alex Beispiel"]
        {
            assert!(t.text.contains(satz), "{satz} fehlt in: {}", t.text);
        }
        assert_eq!((t.woerter, t.unsicher), (26, 0));
        assert!(e.verfahren.starts_with("Tesseract 5.5.5"), "{}", e.verfahren);
    }
}
