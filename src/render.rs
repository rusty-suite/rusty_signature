//! Rendu de la signature à l'écran : feuille de l'éditeur et faux message de l'Aperçu.
//!
//! Même disposition que le HTML produit (`html::split`, mêmes espacements, mêmes tailles
//! d'images) ; le rendu est **approximatif** (police de l'interface, pas le moteur du client)
//! et le dit dans l'Aperçu. Simulations : mode sombre du client (couleurs sombres
//! éclaircies), coins carrés d'Outlook classique, largeur mobile (colonnes empilées).

use crate::html::{self, ImageCache, ASIDE_GAP, BLOCK_GAP};
use crate::images::Crop;
use crate::model::{Block, BlockKind, Prefixes, Project, Rgb, SeparatorStyle, Shape, Signature};
use egui::{Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use rusty_ui::Text;
use std::collections::HashMap;

/// Options de simulation.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Thème sombre du client.
    pub dark: bool,
    /// Pas de `border-radius` (Outlook classique).
    pub square_corners: bool,
    /// Largeur disponible (px) ; plus étroite que la signature : colonnes empilées.
    pub max_width: Option<f32>,
}

/// Fond des clients en mode sombre (maquettes, fiche 04).
pub const DARK_BG: Color32 = Color32::from_rgb(0x1E, 0x1F, 0x22);

/// Textures des images rendues (par image, largeur et recadrage).
#[derive(Default)]
pub struct Textures {
    map: HashMap<(String, u32, Crop), egui::TextureHandle>,
}

impl Textures {
    fn get(&mut self, ctx: &egui::Context, project: &Project, cache: &mut ImageCache, asset: &str, width: u32, crop: Crop) -> Option<egui::TextureId> {
        let key = (asset.to_string(), width, crop);
        if let Some(t) = self.map.get(&key) {
            return Some(t.id());
        }
        let r = cache.get(project, asset, width, crop)?;
        let size = [r.pixels.width() as usize, r.pixels.height() as usize];
        let img = egui::ColorImage::from_rgba_unmultiplied(size, r.pixels.as_raw());
        let tex = ctx.load_texture(format!("sig-{asset}-{width}"), img, egui::TextureOptions::LINEAR);
        let id = tex.id();
        self.map.insert(key, tex);
        Some(id)
    }

    pub fn forget(&mut self, asset: &str) {
        self.map.retain(|(a, _, _), _| a != asset);
    }
}

/// Ce que le rendu renvoie : zone de chaque bloc (sélection au clic) et hauteur totale.
pub struct Painted {
    pub blocks: Vec<(u64, Rect)>,
    pub size: Vec2,
}

/// Style d'un texte de la signature (taille en px de la signature, avant l'échelle).
#[derive(Clone, Copy)]
struct Style {
    px: f32,
    color: Color32,
    bold: bool,
    underline: bool,
}

impl Style {
    fn new(px: f32, color: Color32) -> Self {
        Style { px, color, bold: false, underline: false }
    }

    fn bold(self) -> Self {
        Style { bold: true, ..self }
    }
}

struct Ctx<'a> {
    ctx: &'a egui::Context,
    painter: &'a Painter,
    project: &'a Project,
    sig: &'a Signature,
    cache: &'a mut ImageCache,
    textures: &'a mut Textures,
    scale: f32,
    opts: Options,
}

impl Ctx<'_> {
    /// Couleur de la signature, adaptée au mode sombre simulé : les couleurs sombres sont
    /// éclaircies (inversion de la luminosité), comme le font la plupart des clients.
    fn color(&self, c: Rgb) -> Color32 {
        if !self.opts.dark {
            return c.color32();
        }
        let (h, s, l) = hsl(c);
        if l >= 0.5 {
            return c.color32();
        }
        from_hsl(h, s, 1.0 - l * 0.8)
    }

    fn font(&self, px: f32, bold: bool) -> FontId {
        let family = if bold { Text::BodyStrong.font().family } else { FontFamily::Proportional };
        FontId::new(px * self.scale, family)
    }

    /// Texte à `pos` (coin haut gauche), coupé à `wrap` ; renvoie sa zone.
    fn text(&self, pos: Pos2, s: &str, st: Style, wrap: f32) -> Rect {
        let Style { px, color, bold, underline } = st;
        let galley = self.painter.layout(s.to_string(), self.font(px, bold), color, wrap.max(10.0));
        let rect = Rect::from_min_size(pos, galley.size());
        if underline {
            for row in &galley.rows {
                let y = pos.y + row.rect.max.y - 1.0 * self.scale;
                self.painter.line_segment([Pos2::new(pos.x + row.rect.min.x, y), Pos2::new(pos.x + row.rect.max.x, y)], Stroke::new(self.scale.max(1.0), color));
            }
        }
        self.painter.galley(pos, galley, color);
        rect
    }
}

/// Dessine la signature `sig` à partir de `origin` (coin haut gauche), à l'échelle `scale`.
#[allow(clippy::too_many_arguments)]
pub fn paint(ctx: &egui::Context, painter: &Painter, origin: Pos2, scale: f32, project: &Project, sig: &Signature, cache: &mut ImageCache, textures: &mut Textures, opts: Options) -> Painted {
    let width = (sig.width.min(crate::model::MAX_WIDTH) as f32).min(opts.max_width.unwrap_or(f32::MAX));
    let mut c = Ctx { ctx, painter, project, sig, cache, textures, scale, opts };
    let mut blocks = Vec::new();
    let gap = BLOCK_GAP as f32 * scale;
    let mut y = origin.y;
    let (aside, right, bottom) = html::split(sig);
    let stacked = opts.max_width.is_some_and(|m| m < sig.width as f32);
    match aside {
        Some(a) if !stacked => {
            let aw = html::image_geometry(&a.kind, width as u32).map(|(w, _)| w as f32).unwrap_or(0.0);
            let left = block(&mut c, a, Pos2::new(origin.x, y), aw);
            blocks.push((a.id, left));
            let rx = origin.x + (aw + 2.0 * ASIDE_GAP as f32 + 2.0) * scale;
            let rw = width - aw - 2.0 * ASIDE_GAP as f32 - 2.0;
            let mut ry = y;
            for b in right {
                let r = block(&mut c, b, Pos2::new(rx, ry), rw);
                if r.height() > 0.0 {
                    ry = r.bottom() + gap;
                }
                blocks.push((b.id, r));
            }
            let bottom_y = (left.bottom() + gap).max(ry);
            if sig.accent_bar && !right.is_empty() {
                let x = origin.x + (aw + ASIDE_GAP as f32 + 1.0) * scale;
                painter.line_segment([Pos2::new(x, y), Pos2::new(x, bottom_y - gap)], Stroke::new(2.0 * scale, c.color(project.theme.accent)));
            }
            y = bottom_y;
            for b in bottom {
                let r = block(&mut c, b, Pos2::new(origin.x, y), width);
                if r.height() > 0.0 {
                    y = r.bottom() + gap;
                }
                blocks.push((b.id, r));
            }
        }
        _ => {
            for b in sig.blocks.iter() {
                let r = block(&mut c, b, Pos2::new(origin.x, y), width);
                if r.height() > 0.0 {
                    y = r.bottom() + gap;
                }
                blocks.push((b.id, r));
            }
        }
    }
    let height = (y - origin.y - gap).max(0.0);
    Painted { blocks, size: Vec2::new(width * scale, height) }
}

/// Dessine un bloc dans une colonne de largeur `w` (px de la signature) ; renvoie sa zone.
fn block(c: &mut Ctx, b: &Block, pos: Pos2, w: f32) -> Rect {
    let s = c.scale;
    let theme = c.project.theme.clone();
    let (text, muted, accent) = (c.color(theme.text), c.color(theme.muted), c.color(theme.accent));
    let base = theme.size as f32;
    let wrap = w * s;
    let empty = Rect::from_min_size(pos, Vec2::new(w * s, 0.0));
    match &b.kind {
        BlockKind::Identity { first, last, job, department, company } => {
            let name = format!("{} {}", first.trim(), last.trim()).trim().to_string();
            let mut r = empty;
            if !name.is_empty() {
                r = r.union(c.text(pos, &name, Style::new(base + 5.0, text).bold(), wrap));
            }
            let sub = [job.trim(), department.trim(), company.trim()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ");
            if !sub.is_empty() {
                let y = if name.is_empty() { pos.y } else { r.bottom() + 2.0 * s };
                r = r.union(c.text(Pos2::new(pos.x, y), &sub, Style::new(base, muted), wrap));
            }
            r
        }
        BlockKind::Contact { phone, mobile, email, website, address, prefixes, links } => {
            let mut r = empty;
            let mut y = pos.y;
            for (letter, value, linkable) in [("T", phone, true), ("M", mobile, true), ("@", email, true), ("W", website, true), ("A", address, false)] {
                if value.trim().is_empty() {
                    continue;
                }
                let mut x = pos.x;
                if *prefixes == Prefixes::Letter {
                    let pr = c.text(Pos2::new(x, y), letter, Style::new(base, accent).bold(), wrap);
                    x = pr.right() + 6.0 * s;
                }
                let line = c.text(Pos2::new(x, y), value.trim(), Style { underline: *links && linkable, ..Style::new(base, text) }, wrap - (x - pos.x));
                r = r.union(line);
                y = line.bottom() + 1.0 * s;
            }
            r
        }
        BlockKind::Logo { image, .. } | BlockKind::Banner { image, .. } | BlockKind::Photo { image, .. } => {
            let Some((iw, crop)) = html::image_geometry(&b.kind, w as u32) else { return empty };
            let tex = image.asset.as_deref().and_then(|a| {
                let size = c.cache.get(c.project, a, iw, crop).map(|r| Vec2::new(r.width as f32, r.height as f32));
                c.textures.get(c.ctx, c.project, c.cache, a, iw, crop).zip(size)
            });
            if let Some((id, size)) = tex {
                let rect = Rect::from_min_size(pos, size * s);
                c.painter.image(id, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                return rect;
            }
            match &b.kind {
                // Pas de photo : initiales (pastille ronde, carrée dans Outlook classique).
                BlockKind::Photo { shape, .. } => {
                    let rect = Rect::from_min_size(pos, Vec2::splat(iw as f32 * s));
                    let rounding = match (c.opts.square_corners, shape) {
                        (true, _) | (_, Shape::Square) => 0.0,
                        (_, Shape::Round) => rect.width() / 2.0,
                        (_, Shape::Rounded) => rect.width() / 5.0,
                    };
                    let bg = if c.opts.dark { Color32::from_rgb(0x3A, 0x3F, 0x4A) } else { Color32::from_rgb(0xE5, 0xE9, 0xF0) };
                    c.painter.rect_filled(rect, rounding, bg);
                    c.painter.text(rect.center(), Align2::CENTER_CENTER, html::initials(c.sig), c.font(iw as f32 * 0.3, true), text);
                    rect
                }
                // Image seulement en ligne (non téléchargée) ou absente : cadre indicatif.
                _ => {
                    let h = if matches!(b.kind, BlockKind::Banner { .. }) { iw as f32 / 4.0 } else { iw as f32 / 3.0 };
                    let rect = Rect::from_min_size(pos, Vec2::new(iw as f32, h) * s);
                    c.painter.rect(rect, 2.0, if c.opts.dark { Color32::from_rgb(0x2A, 0x2D, 0x33) } else { Color32::from_rgb(0xF1, 0xF5, 0xF9) }, Stroke::new(1.0, muted), StrokeKind::Inside);
                    let label = if image.alt.trim().is_empty() { rusty_ui::icons::phosphor::IMAGE.to_string() } else { image.alt.trim().to_string() };
                    let font = if image.alt.trim().is_empty() { rusty_ui::icons::font(16.0 * s) } else { c.font(base, false) };
                    c.painter.text(rect.center(), Align2::CENTER_CENTER, label, font, muted);
                    rect
                }
            }
        }
        BlockKind::Social { links, size } => {
            let size = (*size as f32).clamp(14.0, 40.0);
            let mut x = pos.x;
            let mut r = empty;
            for l in links.iter().filter(|l| html::safe_url(&l.url).is_some()) {
                let font = c.font((size / 2.0).max(9.0), true);
                let g = c.painter.layout_no_wrap(l.network.badge().to_string(), font.clone(), Color32::WHITE);
                let cell = Rect::from_min_size(Pos2::new(x, pos.y), Vec2::new((g.size().x + 8.0 * s).max(size * s), size * s));
                c.painter.rect_filled(cell, if c.opts.square_corners { 0.0 } else { 3.0 * s }, text);
                c.painter.text(cell.center(), Align2::CENTER_CENTER, l.network.badge(), font, if c.opts.dark { DARK_BG } else { Color32::WHITE });
                r = r.union(cell);
                x = cell.right() + 6.0 * s;
            }
            r
        }
        BlockKind::Separator { style, thickness } => match style {
            SeparatorStyle::Line => {
                let t = (*thickness).clamp(1, 4) as f32 * s;
                let rect = Rect::from_min_size(pos, Vec2::new(w * s, t));
                c.painter.rect_filled(rect, 0.0, if c.opts.dark { Color32::from_rgb(0x3A, 0x3F, 0x4A) } else { Color32::from_rgb(0xD9, 0xDD, 0xE3) });
                rect
            }
            SeparatorStyle::Space => Rect::from_min_size(pos, Vec2::new(w * s, 12.0 * s)),
        },
        BlockKind::Button { text: label, link } => {
            if html::safe_url(link).is_none() {
                return empty;
            }
            let font = c.font(base, true);
            let g = c.painter.layout_no_wrap(label.trim().to_string(), font, Color32::WHITE);
            let rect = Rect::from_min_size(pos, g.size() + Vec2::new(32.0, 16.0) * s);
            c.painter.rect_filled(rect, if c.opts.square_corners { 0.0 } else { 4.0 * s }, accent);
            c.painter.galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
            rect
        }
        BlockKind::Legal { text: legal, size } => {
            if legal.trim().is_empty() {
                return empty;
            }
            c.text(pos, legal.trim(), Style::new((*size).clamp(8, 16) as f32, muted), wrap)
        }
    }
}

fn hsl(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color32 {
    if s == 0.0 {
        let v = (l * 255.0).round() as u8;
        return Color32::from_rgb(v, v, v);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trips() {
        for c in [Rgb(0x1F, 0x2A, 0x44), Rgb(0xC2, 0x5A, 0x1C), Rgb(10, 200, 90), Rgb(128, 128, 128)] {
            let (h, s, l) = hsl(c);
            let back = from_hsl(h, s, l);
            assert!((back.r() as i32 - c.0 as i32).abs() <= 1 && (back.g() as i32 - c.1 as i32).abs() <= 1 && (back.b() as i32 - c.2 as i32).abs() <= 1, "{c:?} -> {back:?}");
        }
    }
}
