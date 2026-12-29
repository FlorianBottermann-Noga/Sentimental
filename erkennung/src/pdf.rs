//! Gescannte PDF-Seiten: mit hayro rastern (300 dpi), dann lesen. Mehrere Seiten werden
//! gleichzeitig erkannt, je Rechenkern ein Tesseract (höchstens vier).

use crate::texterkennung::{self, Leser};
use crate::{fortschritt, Ergebnis};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{RenderCache, RenderSettings};
use image::{GrayImage, Luma};
use sentiment_einlesen::erkennung::{Erkannt, Teil};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};

/// Auflösung für die Erkennung.
const DPI: f32 = 300.0;
/// Größere Seiten werden mit geringerer Auflösung gerastert (Plakate, Pläne).
const PIXEL_MAX: f32 = 40_000_000.0;
/// Mehr Seiten werden nicht erkannt.
pub const SEITEN_MAX: usize = 2000;

pub fn erkennen(datei: &Path, seiten: &[u32]) -> Ergebnis<Erkannt> {
    if seiten.len() > SEITEN_MAX {
        return Err(format!("Die PDF hat zu viele gescannte Seiten (höchstens {SEITEN_MAX})."));
    }
    let daten = std::fs::read(datei).map_err(|e| format!("Die PDF lässt sich nicht lesen ({e})."))?;
    let pdf = Pdf::new(daten).map_err(|_| "Die PDF lässt sich zum Erkennen nicht öffnen.".to_string())?;
    let alle = pdf.pages();
    let n = seiten.len();
    let threads = num_cpus::get().clamp(1, 4).min(n.max(1));
    let fertig = AtomicUsize::new(0);
    fortschritt(0.0, format!("Seite 1 von {n}"));
    let mut teile: Vec<Option<Teil>> = vec![None; n];
    std::thread::scope(|s| -> Ergebnis<()> {
        let (auftraege, eingang) = mpsc::sync_channel::<(usize, u32, GrayImage, u32)>(threads);
        let eingang = Arc::new(Mutex::new(eingang));
        let (ergebnisse, ausgang) = mpsc::channel::<(usize, Ergebnis<Teil>)>();
        for _ in 0..threads {
            let eingang = eingang.clone();
            let ergebnisse = ergebnisse.clone();
            let fertig = &fertig;
            s.spawn(move || {
                let leser = Leser::neu();
                loop {
                    let auftrag = eingang.lock().expect("Auftragsliste").recv();
                    let Ok((i, nr, bild, dpi)) = auftrag else { break };
                    let r = match &leser {
                        Ok(l) => l.lesen(&bild, Some(dpi)).map(|t| Teil { seite: Some(nr), ..t }),
                        Err(f) => Err(f.clone()),
                    };
                    let k = fertig.fetch_add(1, Ordering::SeqCst) + 1;
                    fortschritt(k as f32 / n as f32, format!("Seite {} von {n} erkannt", k));
                    if ergebnisse.send((i, r)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(ergebnisse);
        let cache = RenderCache::new();
        let einstellungen = InterpreterSettings::default();
        for (i, &nr) in seiten.iter().enumerate() {
            let seite = alle.get((nr as usize).wrapping_sub(1)).ok_or_else(|| format!("Die PDF hat keine Seite {nr}."))?;
            let (b, h) = seite.render_dimensions();
            let mut skala = DPI / 72.0;
            if b * h * skala * skala > PIXEL_MAX {
                skala = (PIXEL_MAX / (b * h)).sqrt();
            }
            let bild = hayro::render(
                seite,
                &cache,
                &einstellungen,
                &RenderSettings { x_scale: skala, y_scale: skala, bg_color: hayro::vello_cpu::color::palette::css::WHITE, ..RenderSettings::default() },
            );
            let grau = grau(bild.width().into(), bild.height().into(), bild.data_as_u8_slice());
            if auftraege.send((i, nr, grau, (skala * 72.0).round() as u32)).is_err() {
                break;
            }
        }
        drop(auftraege);
        for (i, r) in ausgang {
            teile[i] = Some(r?);
        }
        Ok(())
    })?;
    let teile: Vec<Teil> = teile.into_iter().collect::<Option<_>>().ok_or("Nicht jede Seite wurde erkannt.")?;
    Ok(Erkannt { verfahren: texterkennung::verfahren(), teile, ..Erkannt::default() })
}

/// Graustufen aus vormultipliziertem RGBA auf weißem Grund (der Hintergrund ist deckend).
fn grau(b: u32, h: u32, rgba: &[u8]) -> GrayImage {
    let mut aus = GrayImage::new(b, h);
    for (p, px) in aus.pixels_mut().zip(rgba.as_chunks::<4>().0) {
        *p = Luma([(0.299 * f32::from(px[0]) + 0.587 * f32::from(px[1]) + 0.114 * f32::from(px[2])).round() as u8]);
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eine PDF, die nur aus einem eingescannten Bild besteht (frei erfundener Text).
    #[test]
    fn gescannte_seite_wird_gelesen() {
        let pfad = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/daten/scan.pdf");
        let e = erkennen(&pfad, &[1]).unwrap();
        assert_eq!(e.teile.len(), 1);
        assert_eq!(e.teile[0].seite, Some(1));
        assert!(e.teile[0].text.contains("Frühstück"), "{}", e.teile[0].text);
        assert!(erkennen(&pfad, &[2]).unwrap_err().contains("keine Seite 2"));
    }
}
