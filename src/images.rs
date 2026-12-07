//! Images de la signature (maquettes, fiches 03 et 07) : l'original n'est jamais modifié ;
//! le rendu est recalculé à la demande, en **2×** la taille affichée pour les écrans haute
//! définition. La photo ronde ou arrondie est **pré-découpée** (Outlook classique ignore
//! `border-radius`). PNG si l'image a de la transparence, JPEG sinon (plus léger).

use crate::model::Shape;
use base64::Engine;
use image::{imageops::FilterType, DynamicImage, GenericImageView, RgbaImage};

/// Densité des images produites (2× la taille affichée).
pub const DENSITY: u32 = 2;
/// Qualité JPEG des photos (bon compromis poids / netteté pour une signature).
const JPEG_QUALITY: u8 = 85;
/// Taille maximale acceptée à l'import (évite de garder des photos de 20 Mo dans le projet).
pub const MAX_IMPORT_BYTES: usize = 15 * 1024 * 1024;

/// Recadrage appliqué au rendu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Crop {
    /// Image entière, proportions gardées.
    Fit,
    /// Carré centré, puis masque de la forme.
    Square(Shape),
}

/// Image prête pour la signature.
#[derive(Clone, Debug)]
pub struct Rendered {
    /// Taille affichée (attributs `width` / `height`).
    pub width: u32,
    pub height: u32,
    /// Pixels à 2×, pour l'aperçu à l'écran.
    pub pixels: RgbaImage,
    pub png: bool,
    pub bytes: Vec<u8>,
}

impl Rendered {
    pub fn mime(&self) -> &'static str {
        if self.png { "image/png" } else { "image/jpeg" }
    }

    pub fn ext(&self) -> &'static str {
        if self.png { "png" } else { "jpg" }
    }

    pub fn data_uri(&self) -> String {
        format!("data:{};base64,{}", self.mime(), base64::engine::general_purpose::STANDARD.encode(&self.bytes))
    }
}

pub fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    image::load_from_memory(bytes).ok()
}

/// Taille affichée pour une largeur voulue, proportions gardées (au moins 1 px).
pub fn fit_size(orig: (u32, u32), width: u32) -> (u32, u32) {
    let (w, h) = (orig.0.max(1), orig.1.max(1));
    let width = width.max(1);
    (width, ((h as u64 * width as u64) / w as u64).max(1) as u32)
}

/// Rendu de l'image `bytes` à la largeur affichée `width`.
pub fn render(bytes: &[u8], width: u32, crop: Crop) -> Option<Rendered> {
    let img = decode(bytes)?;
    let (dw, dh) = match crop {
        Crop::Fit => fit_size(img.dimensions(), width),
        Crop::Square(_) => (width.max(1), width.max(1)),
    };
    let (pw, ph) = (dw * DENSITY, dh * DENSITY);
    let mut pixels = match crop {
        Crop::Fit => img.resize_exact(pw, ph, FilterType::Lanczos3).to_rgba8(),
        Crop::Square(_) => {
            let (w, h) = img.dimensions();
            let side = w.min(h);
            img.crop_imm((w - side) / 2, (h - side) / 2, side, side).resize_exact(pw, ph, FilterType::Lanczos3).to_rgba8()
        }
    };
    if let Crop::Square(shape) = crop {
        apply_mask(&mut pixels, shape);
    }
    let png = pixels.pixels().any(|p| p.0[3] < 255);
    let bytes = encode(&pixels, png)?;
    Some(Rendered { width: dw, height: dh, pixels, png, bytes })
}

/// Masque antialiasé : rond, ou carré à coins arrondis (rayon 20 %).
fn apply_mask(img: &mut RgbaImage, shape: Shape) {
    let (w, h) = img.dimensions();
    let radius = match shape {
        Shape::Square => return,
        Shape::Round => w.min(h) as f32 / 2.0,
        Shape::Rounded => w.min(h) as f32 * 0.2,
    };
    for (x, y, p) in img.enumerate_pixels_mut() {
        // Distance au coin arrondi le plus proche (0 à l'intérieur de la zone pleine).
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (radius - cx).max(cx - (w as f32 - radius)).max(0.0);
        let dy = (radius - cy).max(cy - (h as f32 - radius)).max(0.0);
        let d = (dx * dx + dy * dy).sqrt() - radius;
        // Bord adouci sur un pixel.
        let coverage = (0.5 - d).clamp(0.0, 1.0);
        p.0[3] = (p.0[3] as f32 * coverage).round() as u8;
    }
}

fn encode(img: &RgbaImage, png: bool) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    if png {
        DynamicImage::ImageRgba8(img.clone()).write_to(&mut out, image::ImageFormat::Png).ok()?;
    } else {
        let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY).encode_image(&rgb).ok()?;
    }
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_bytes(w: u32, h: u32, alpha: u8) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, alpha]));
        encode(&img, true).unwrap()
    }

    #[test]
    fn renders_at_double_density_keeping_ratio() {
        let r = render(&png_bytes(400, 100, 255), 200, Crop::Fit).unwrap();
        assert_eq!((r.width, r.height), (200, 50));
        assert_eq!(r.pixels.dimensions(), (400, 100));
        // Opaque : JPEG, plus léger.
        assert!(!r.png && r.mime() == "image/jpeg");
    }

    #[test]
    fn round_photo_is_precut_with_transparent_corners() {
        let r = render(&png_bytes(300, 200, 255), 40, Crop::Square(Shape::Round)).unwrap();
        assert_eq!((r.width, r.height), (40, 40));
        assert!(r.png, "la découpe ronde demande la transparence");
        assert_eq!(r.pixels.get_pixel(0, 0).0[3], 0);
        assert_eq!(r.pixels.get_pixel(40, 40).0[3], 255);
        assert!(r.data_uri().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn transparency_keeps_png_and_garbage_is_refused() {
        assert!(render(&png_bytes(10, 10, 128), 10, Crop::Fit).unwrap().png);
        assert!(render(b"pas une image", 10, Crop::Fit).is_none());
        assert_eq!(fit_size((0, 0), 0), (1, 1));
    }
}
