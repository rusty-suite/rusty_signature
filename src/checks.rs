//! Vérificateur de compatibilité (maquettes, fiche 07) : ce qui posera problème dans les
//! clients e-mail. Lancé à chaque modification ; résultats dans l'Aperçu et compteur sous
//! la feuille. Chaque message est une clé de texte et ses paramètres (charte 05).

use crate::clients::Client;
use crate::html::{self, ImageCache, ImageMode, Output};
use crate::model::{BlockKind, Project, Signature, MAX_WIDTH};

/// Taille du HTML à partir de laquelle on avertit, puis au-delà de laquelle Gmail tronque.
pub const SIZE_WARN: usize = 8_000;
pub const SIZE_MAX: usize = 10_000;
/// Poids d'une image et de toutes les images (octets).
pub const IMAGE_WARN: usize = 50 * 1024;
pub const IMAGES_WARN: usize = 150 * 1024;
/// Plus petite taille de texte lisible (px).
pub const MIN_TEXT: u8 = 10;
/// Contraste minimal d'un logo sur le fond sombre des clients (#1E1F22).
pub const DARK_BG: crate::model::Rgb = crate::model::Rgb(0x1E, 0x1F, 0x22);
pub const MIN_CONTRAST: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Warning,
    Error,
}

/// Une ligne du vérificateur : titre et détail (clés de texte + paramètres), bloc concerné.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub level: Level,
    pub title: &'static str,
    pub detail: &'static str,
    pub args: Vec<(&'static str, String)>,
    pub block: Option<u64>,
}

impl Check {
    fn new(level: Level, title: &'static str, detail: &'static str, block: Option<u64>) -> Self {
        Check { level, title, detail, args: Vec::new(), block }
    }

    fn arg(mut self, k: &'static str, v: impl ToString) -> Self {
        self.args.push((k, v.to_string()));
        self
    }
}

/// Taille du HTML sans les images intégrées (`data:`), comptées à part.
pub fn html_size(html: &str) -> usize {
    let mut size = 0;
    let mut rest = html;
    while let Some(i) = rest.find("src=\"data:") {
        size += i + 5;
        rest = &rest[i + 5..];
        let end = rest.find('"').unwrap_or(rest.len());
        rest = &rest[end..];
    }
    size + rest.len()
}

/// Vérifie la signature pour un client (ou pour tous, `None`).
pub fn run(project: &Project, sig: &Signature, client: Option<Client>, cache: &mut ImageCache) -> Vec<Check> {
    let out = html::build(project, sig, ImageMode::Linked, cache);
    let embedded = html::build(project, sig, ImageMode::Embedded, cache);
    let mut v = Vec::new();
    v.extend(layout_checks(sig, &out));
    v.extend(image_checks(project, sig, &out, &embedded, client, cache));
    v.extend(link_checks(sig));
    v.extend(text_checks(project, sig));
    // Image de fond : Outlook classique ne l'affiche pas (couleur de repli) ; sans adresse
    // en ligne, Gmail ne l'affiche pas non plus.
    if let crate::model::Background::Image { image, .. } = &sig.background {
        let online = image.url.trim().starts_with("https://") || image.url.trim().starts_with("http://");
        let level = if client.is_some_and(Client::blocks_embedded_images) && !online { Level::Error } else { Level::Warning };
        v.push(Check::new(level, "checks.bg_image", if online { "checks.bg_image_detail" } else { "checks.bg_image_no_url" }, None));
    }
    // Disposition libre : blocs posés l'un sur l'autre (impossible dans un tableau : décalés).
    if sig.layout == crate::model::Layout::Free {
        let f = crate::layout::free(sig, &project.theme, |b, w| html::image_height(project, cache, b, w));
        for id in f.overlaps {
            v.push(Check::new(Level::Warning, "checks.overlap", "checks.overlap_detail", Some(id)));
        }
    }
    // Les problèmes d'abord, les plus graves en tête ; ordre stable sinon.
    v.sort_by(|a, b| b.level.cmp(&a.level));
    v
}

/// Nombre d'avertissements et d'erreurs.
pub fn problems(checks: &[Check]) -> usize {
    checks.iter().filter(|c| c.level != Level::Ok).count()
}

fn layout_checks(sig: &Signature, out: &Output) -> Vec<Check> {
    let mut v = Vec::new();
    v.push(if sig.width > MAX_WIDTH {
        Check::new(Level::Warning, "checks.width_over", "checks.width_over_detail", None).arg("px", sig.width)
    } else {
        Check::new(Level::Ok, "checks.width_ok", "checks.width_ok_detail", None).arg("px", sig.width)
    });
    let size = html_size(&out.html);
    let k = format!("{:.1}", size as f32 / 1000.0);
    v.push(match size {
        s if s > SIZE_MAX => Check::new(Level::Error, "checks.size_over", "checks.size_over_detail", None).arg("count", k),
        s if s > SIZE_WARN => Check::new(Level::Warning, "checks.size_near", "checks.size_ok_detail", None).arg("count", k),
        _ => Check::new(Level::Ok, "checks.size_ok", "checks.size_ok_detail", None).arg("count", k),
    });
    v
}

fn image_checks(project: &Project, sig: &Signature, linked: &Output, embedded: &Output, client: Option<Client>, cache: &mut ImageCache) -> Vec<Check> {
    let mut v = Vec::new();
    let gmail = client.is_some_and(Client::blocks_embedded_images);
    for id in &linked.missing_urls {
        let level = if gmail { Level::Error } else { Level::Warning };
        v.push(Check::new(level, "checks.image_no_url", "checks.image_no_url_detail", Some(*id)));
    }
    let mut total = 0;
    for (id, size) in &embedded.image_sizes {
        total += size;
        if *size > IMAGE_WARN {
            v.push(Check::new(Level::Warning, "checks.image_heavy", "checks.image_heavy_detail", Some(*id)).arg("kb", size / 1024));
        }
    }
    if total > IMAGES_WARN {
        v.push(Check::new(Level::Warning, "checks.images_heavy", "checks.images_heavy_detail", None).arg("kb", total / 1024));
    }
    let width = sig.width as u32;
    for b in &sig.blocks {
        let Some(image) = b.kind.image() else { continue };
        if image.is_empty() {
            continue;
        }
        if image.alt.trim().is_empty() {
            v.push(Check::new(Level::Warning, "checks.image_no_alt", "checks.image_no_alt_detail", Some(b.id)));
        }
        // Logo transparent trop sombre pour le mode sombre des clients.
        if let (BlockKind::Logo { .. }, Some(asset), Some((w, crop))) = (&b.kind, image.asset.as_deref(), html::image_geometry(&b.kind, width)) {
            if let Some(r) = cache.get(project, asset, w, crop, 100) {
                if r.png && dark_contrast(&r.pixels) < MIN_CONTRAST {
                    v.push(Check::new(Level::Warning, "checks.logo_dark", "checks.logo_dark_detail", Some(b.id)));
                }
            }
        }
    }
    v
}

/// Contraste de la couleur moyenne des pixels visibles sur le fond sombre.
fn dark_contrast(img: &image::RgbaImage) -> f32 {
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for p in img.pixels().filter(|p| p.0[3] > 128) {
        r += p.0[0] as u64;
        g += p.0[1] as u64;
        b += p.0[2] as u64;
        n += 1;
    }
    if n == 0 {
        return f32::MAX;
    }
    let avg = crate::model::Rgb((r / n) as u8, (g / n) as u8, (b / n) as u8);
    let (l1, l2) = (avg.luminance(), DARK_BG.luminance());
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

fn link_checks(sig: &Signature) -> Vec<Check> {
    let mut v = Vec::new();
    let mut count = 0;
    let mut bad = |v: &mut Vec<Check>, id: u64, value: &str| {
        if value.trim().is_empty() {
            return;
        }
        count += 1;
        if html::safe_url(value).is_none() {
            v.push(Check::new(Level::Error, "checks.link_invalid", "checks.link_invalid_detail", Some(id)).arg("link", value.trim()));
        }
    };
    for b in &sig.blocks {
        match &b.kind {
            BlockKind::Contact { phone, mobile, email, website, links, .. } => {
                bad(&mut v, b.id, website);
                if !email.trim().is_empty() && !html::is_email(email.trim()) {
                    v.push(Check::new(Level::Warning, "checks.email_invalid", "checks.email_invalid_detail", Some(b.id)).arg("email", email.trim()));
                }
                for n in [phone, mobile] {
                    if *links && !n.trim().is_empty() && html::tel_href(n).is_none() {
                        v.push(Check::new(Level::Warning, "checks.tel_invalid", "checks.tel_invalid_detail", Some(b.id)).arg("number", n.trim()));
                    }
                }
            }
            BlockKind::Logo { link, .. } | BlockKind::Banner { link, .. } | BlockKind::Shape { link, .. } => bad(&mut v, b.id, link),
            BlockKind::Button { link, .. } => {
                if link.trim().is_empty() {
                    v.push(Check::new(Level::Warning, "checks.button_no_link", "checks.button_no_link_detail", Some(b.id)));
                }
                bad(&mut v, b.id, link);
            }
            BlockKind::Social { links, .. } => {
                for l in links {
                    bad(&mut v, b.id, &l.url);
                }
            }
            _ => {}
        }
    }
    if v.iter().all(|c| c.title != "checks.link_invalid") && count > 0 {
        v.push(Check::new(Level::Ok, "checks.links_ok", "checks.links_ok_detail", None).arg("count", count));
    }
    v
}

fn text_checks(project: &Project, sig: &Signature) -> Vec<Check> {
    let mut v = Vec::new();
    if !project.theme.has_generic_fallback() {
        v.push(Check::new(Level::Error, "checks.font_no_fallback", "checks.font_no_fallback_detail", None));
    }
    if project.theme.size < MIN_TEXT {
        v.push(Check::new(Level::Warning, "checks.text_small", "checks.text_small_detail", None).arg("px", project.theme.size));
    }
    for b in &sig.blocks {
        if let BlockKind::Legal { size, .. } = b.kind {
            if size < MIN_TEXT {
                v.push(Check::new(Level::Warning, "checks.text_small", "checks.text_small_detail", Some(b.id)).arg("px", size));
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    #[test]
    fn default_signature_has_no_problem() {
        let p = crate::model::test_project();
        let checks = run(&p, &p.signatures[0], None, &mut ImageCache::default());
        assert_eq!(problems(&checks), 0, "{checks:#?}");
        assert!(checks.iter().any(|c| c.title == "checks.links_ok"));
    }

    #[test]
    fn broken_links_fonts_and_width_are_reported() {
        let mut p = crate::model::test_project();
        p.theme.fonts = vec!["Inter".into()];
        let sig = &mut p.signatures[0];
        sig.width = 700;
        if let BlockKind::Contact { website, phone, .. } = &mut sig.blocks[2].kind {
            *website = "javascript:alert(1)".into();
            *phone = "appelez-moi".into();
        }
        let checks = run(&p, &p.signatures[0], None, &mut ImageCache::default());
        let titles: Vec<&str> = checks.iter().map(|c| c.title).collect();
        for t in ["checks.width_over", "checks.link_invalid", "checks.tel_invalid", "checks.font_no_fallback"] {
            assert!(titles.contains(&t), "{t} manquant : {titles:?}");
        }
        assert_eq!(checks[0].level, Level::Error, "les erreurs d'abord");
    }

    #[test]
    fn gmail_refuses_embedded_images() {
        let mut p = crate::model::test_project();
        let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([250, 250, 250, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        p.images.insert("a".into(), bytes.into_inner());
        let mut logo = p.new_block(Kind::Logo, &crate::model::test_tr());
        if let BlockKind::Logo { image, .. } = &mut logo.kind {
            image.asset = Some("a".into());
            image.alt = "Logo".into();
        }
        p.signatures[0].blocks.push(logo);
        let gmail = run(&p, &p.signatures[0], Some(Client::Gmail), &mut ImageCache::default());
        assert!(gmail.iter().any(|c| c.title == "checks.image_no_url" && c.level == Level::Error));
        let other = run(&p, &p.signatures[0], Some(Client::Thunderbird), &mut ImageCache::default());
        assert!(other.iter().any(|c| c.title == "checks.image_no_url" && c.level == Level::Warning));
    }

    #[test]
    fn embedded_images_do_not_count_in_the_html_size() {
        assert_eq!(html_size("<img src=\"data:image/png;base64,AAAA\">"), "<img src=\"\">".len());
        assert_eq!(html_size("<p>abc</p>"), 10);
    }
}
