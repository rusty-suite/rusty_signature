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
    /// Rectangle de la hauteur donnée : l'image le **remplit** (agrandie ou réduite, centrée,
    /// le surplus coupé), puis masque de la forme (rond = ellipse si le cadre n'est pas carré).
    Cover(u32, Shape),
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

/// Rendu de l'image `bytes` à la largeur affichée `width`, à l'opacité `opacity` (%).
pub fn render(bytes: &[u8], width: u32, crop: Crop, opacity: u8) -> Option<Rendered> {
    let img = decode(bytes)?;
    let (dw, dh) = match crop {
        Crop::Fit => fit_size(img.dimensions(), width),
        Crop::Square(_) => (width.max(1), width.max(1)),
        Crop::Cover(h, _) => (width.max(1), h.max(1)),
    };
    let (pw, ph) = (dw * DENSITY, dh * DENSITY);
    let mut pixels = match crop {
        Crop::Fit => img.resize_exact(pw, ph, FilterType::Lanczos3).to_rgba8(),
        Crop::Square(_) | Crop::Cover(..) => cover(&img, pw, ph),
    };
    if let Crop::Square(shape) | Crop::Cover(_, shape) = crop {
        apply_mask(&mut pixels, shape);
    }
    // Opacité : transparence réelle du PNG (les clients e-mail ignorent `opacity`).
    if opacity < 100 {
        let a = opacity.max(crate::model::BlockStyle::MIN_OPACITY) as u32;
        for p in pixels.pixels_mut() {
            p.0[3] = (p.0[3] as u32 * a / 100) as u8;
        }
    }
    let png = pixels.pixels().any(|p| p.0[3] < 255);
    let bytes = encode(&pixels, png)?;
    Some(Rendered { width: dw, height: dh, pixels, png, bytes })
}

/// L'image remplit exactement `w` × `h` : mise à l'échelle sur le plus grand rapport, puis
/// coupe centrée de ce qui dépasse (comme `object-fit: cover`).
fn cover(img: &DynamicImage, w: u32, h: u32) -> RgbaImage {
    let (iw, ih) = img.dimensions();
    let scale = (w as f32 / iw.max(1) as f32).max(h as f32 / ih.max(1) as f32);
    let (sw, sh) = (((iw as f32 * scale).ceil() as u32).max(w), ((ih as f32 * scale).ceil() as u32).max(h));
    let scaled = img.resize_exact(sw, sh, FilterType::Lanczos3);
    scaled.crop_imm((sw - w) / 2, (sh - h) / 2, w, h).to_rgba8()
}

/// Masque antialiasé : rond (ellipse si le cadre n'est pas carré), ou coins arrondis
/// (rayon 20 % du petit côté).
fn apply_mask(img: &mut RgbaImage, shape: Shape) {
    let (w, h) = img.dimensions();
    if shape == Shape::Round && w != h {
        apply_ellipse(img);
        return;
    }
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

/// Ellipse inscrite dans l'image, bord adouci sur environ un pixel.
fn apply_ellipse(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let (rx, ry) = (w as f32 / 2.0, h as f32 / 2.0);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (nx, ny) = ((x as f32 + 0.5 - rx) / rx, (y as f32 + 0.5 - ry) / ry);
        // Distance approchée au bord, en pixels (rayon local).
        let r = (nx * nx + ny * ny).sqrt();
        let local = if r > 0.0 { ((nx * rx).powi(2) + (ny * ry).powi(2)).sqrt() / r } else { rx.min(ry) };
        let d = (r - 1.0) * local;
        p.0[3] = (p.0[3] as f32 * (0.5 - d).clamp(0.0, 1.0)).round() as u8;
    }
}

/// Code QR de `content`, d'environ `size` px affichés (2× en pixels), modules de la
/// couleur `dark` sur fond blanc, marge de deux modules. `None` si le contenu est trop long.
pub fn qr(content: &str, size: u32, dark: crate::model::Rgb) -> Option<Rendered> {
    let code = qrcode::QrCode::new(content.as_bytes()).ok()?;
    let n = code.width() as u32;
    let total = n + 4;
    // Modules nets : un nombre entier de pixels par module.
    let px = ((size.max(16) * DENSITY) / total).max(1);
    let side = px * total;
    let mut img = RgbaImage::from_pixel(side, side, image::Rgba([255, 255, 255, 255]));
    for (i, c) in code.to_colors().iter().enumerate() {
        if *c == qrcode::Color::Dark {
            let (mx, my) = ((i as u32 % n + 2) * px, (i as u32 / n + 2) * px);
            for y in my..my + px {
                for x in mx..mx + px {
                    img.put_pixel(x, y, image::Rgba([dark.0, dark.1, dark.2, 255]));
                }
            }
        }
    }
    let bytes = encode(&img, true)?;
    Some(Rendered { width: side / DENSITY, height: side / DENSITY, pixels: img, png: true, bytes })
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
        let r = render(&png_bytes(400, 100, 255), 200, Crop::Fit, 100).unwrap();
        assert_eq!((r.width, r.height), (200, 50));
        assert_eq!(r.pixels.dimensions(), (400, 100));
        // Opaque : JPEG, plus léger.
        assert!(!r.png && r.mime() == "image/jpeg");
    }

    #[test]
    fn round_photo_is_precut_with_transparent_corners() {
        let r = render(&png_bytes(300, 200, 255), 40, Crop::Square(Shape::Round), 100).unwrap();
        assert_eq!((r.width, r.height), (40, 40));
        assert!(r.png, "la découpe ronde demande la transparence");
        assert_eq!(r.pixels.get_pixel(0, 0).0[3], 0);
        assert_eq!(r.pixels.get_pixel(40, 40).0[3], 255);
        assert!(r.data_uri().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn cover_fills_the_frame_and_cuts_to_the_shape() {
        // Image large dans un cadre haut : elle remplit le cadre, coins ronds transparents.
        let r = render(&png_bytes(400, 100, 255), 60, Crop::Cover(90, Shape::Round), 100).unwrap();
        assert_eq!((r.width, r.height), (60, 90));
        assert_eq!(r.pixels.dimensions(), (120, 180));
        assert_eq!(r.pixels.get_pixel(0, 0).0[3], 0, "hors de l'ellipse");
        assert_eq!(r.pixels.get_pixel(60, 90).0[3], 255, "centre plein");
        assert_eq!(r.pixels.get_pixel(60, 2).0[3], 255, "haut de l'ellipse, dans le cadre");
        let sq = render(&png_bytes(30, 300, 255), 50, Crop::Cover(20, Shape::Square), 100).unwrap();
        assert_eq!((sq.pixels.dimensions(), sq.png), ((100, 40), false));
    }

    #[test]
    fn opacity_makes_a_semi_transparent_png_and_qr_codes_are_crisp() {
        let r = render(&png_bytes(10, 10, 255), 10, Crop::Fit, 50).unwrap();
        assert!(r.png);
        assert_eq!(r.pixels.get_pixel(5, 5).0[3], 127);
        let q = qr("https://www.example.com", 80, crate::model::Rgb(0, 0, 0)).unwrap();
        assert!(q.png && q.width <= 80 && q.width >= 60, "{}", q.width);
        // Coin haut gauche : marge blanche, puis repère sombre.
        assert_eq!(q.pixels.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert!(qr(&"x".repeat(5000), 80, crate::model::Rgb(0, 0, 0)).is_none());
    }

    #[test]
    fn transparency_keeps_png_and_garbage_is_refused() {
        assert!(render(&png_bytes(10, 10, 128), 10, Crop::Fit, 100).unwrap().png);
        assert!(render(b"pas une image", 10, Crop::Fit, 100).is_none());
        assert_eq!(fit_size((0, 0), 0), (1, 1));
    }
}
