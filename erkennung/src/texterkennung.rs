//! Texterkennung mit Tesseract und dem eingebauten deutschen Modell.

use crate::Ergebnis;
use image::GrayImage;
use sentiment_einlesen::erkennung::Teil;
use tesseract_rs::{TessPageSegMode, TesseractAPI};

/// Deutsches Modell aus `tessdata_best` (Apache-2.0); Herkunft und Prüfsumme in
/// `daten/HERKUNFT.md`.
static MODELL: &[u8] = include_bytes!("../daten/deu.traineddata");

/// Wörter mit geringerer Sicherheit (0 bis 100, von Tesseract selbst geschätzt) gelten als unsicher.
pub const SICHER_AB: i32 = 60;

/// Programm und Modell, wie sie in Hinweisen und Berichten stehen.
pub fn verfahren() -> String {
    format!("Tesseract {}, Modell „deu“ aus tessdata_best", TesseractAPI::version())
}

/// Ein Tesseract mit geladenem Modell; je Thread einer.
pub struct Leser {
    api: TesseractAPI,
}

fn fehler(e: impl std::fmt::Display) -> String {
    format!("Die Texterkennung ist gescheitert ({e}).")
}

impl Leser {
    pub fn neu() -> Ergebnis<Leser> {
        let api = TesseractAPI::new();
        // 1 = nur das neuronale Netz (LSTM); tessdata_best enthält nur dieses.
        api.init_5(MODELL, MODELL.len() as i32, "deu", 1, &[]).map_err(|e| format!("Die Texterkennung lässt sich nicht starten ({e})."))?;
        api.set_page_seg_mode(TessPageSegMode::PSM_AUTO).map_err(fehler)?;
        Ok(Leser { api })
    }

    /// Erkennt den Text eines Graustufenbilds. `dpi` nur, wenn die Auflösung bekannt ist (PDF);
    /// sonst schätzt Tesseract sie an der Schriftgröße.
    pub fn lesen(&self, bild: &GrayImage, dpi: Option<u32>) -> Ergebnis<Teil> {
        let (b, h) = bild.dimensions();
        self.api.set_image(bild.as_raw(), b as i32, h as i32, 1, b as i32).map_err(fehler)?;
        if let Some(d) = dpi {
            self.api.set_source_resolution(d as i32).map_err(fehler)?;
        }
        self.api.recognize().map_err(fehler)?;
        let text = self.api.get_utf8_text().map_err(fehler)?;
        let sicherheiten = self.api.all_word_confidences().map_err(fehler)?;
        let unsicher = sicherheiten.iter().filter(|s| **s < SICHER_AB).count();
        let _ = self.api.clear();
        Ok(Teil { text, woerter: sicherheiten.len() as u32, unsicher: unsicher as u32, ..Teil::default() })
    }
}
