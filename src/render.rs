//! Rendu de la signature à l'écran : feuille de l'éditeur et faux message de l'Aperçu.
//!
//! Même disposition que le HTML produit (`html::split`, mêmes espacements, mêmes tailles
//! d'images) ; le rendu est **approximatif** (police de l'interface, pas le moteur du client)
//! et le dit dans l'Aperçu. Simulations : mode sombre du client (couleurs sombres
//! éclaircies), coins carrés d'Outlook classique, largeur mobile (colonnes empilées).

use crate::html::{self, ImageCache, ASIDE_GAP};
use crate::images::Crop;
use crate::model::{Block, BlockKind, Layout, Prefixes, Project, Rgb, SeparatorStyle, Shape, Signature};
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

/// Textures des images rendues (par image, largeur, recadrage et opacité ; codes QR par
/// contenu et couleur).
#[derive(Default)]
pub struct Textures {
    map: HashMap<(String, u32, Crop, u8), egui::TextureHandle>,
}

impl Textures {
    fn load(&mut self, ctx: &egui::Context, key: (String, u32, Crop, u8), r: &crate::images::Rendered) -> egui::TextureId {
        let size = [r.pixels.width() as usize, r.pixels.height() as usize];
        let img = egui::ColorImage::from_rgba_unmultiplied(size, r.pixels.as_raw());
        let tex = ctx.load_texture(format!("sig-{}-{}", key.0, key.1), img, egui::TextureOptions::LINEAR);
        let id = tex.id();
        self.map.insert(key, tex);
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn get(&mut self, ctx: &egui::Context, project: &Project, cache: &mut ImageCache, asset: &str, width: u32, crop: Crop, opacity: u8) -> Option<(egui::TextureId, Vec2)> {
        let key = (asset.to_string(), width, crop, opacity);
        let r = cache.get(project, asset, width, crop, opacity)?;
        let size = Vec2::new(r.width as f32, r.height as f32);
        match self.map.get(&key) {
            Some(t) => Some((t.id(), size)),
            None => Some((self.load(ctx, key, r), size)),
        }
    }

    fn get_qr(&mut self, ctx: &egui::Context, cache: &mut ImageCache, content: &str, size: u32, dark: Rgb) -> Option<(egui::TextureId, Vec2)> {
        let key = (format!("qr:{}:{content}", dark.hex()), size, Crop::Fit, 100);
        let r = cache.qr(content, size, dark)?;
        let dims = Vec2::new(r.width as f32, r.height as f32);
        match self.map.get(&key) {
            Some(t) => Some((t.id(), dims)),
            None => Some((self.load(ctx, key, r), dims)),
        }
    }

    pub fn forget(&mut self, asset: &str) {
        self.map.retain(|(a, _, _, _), _| a != asset);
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
    // Marge et fond : le fond est posé sous le contenu, une fois sa taille connue.
    let pad = sig.padding.min(crate::model::MAX_PADDING) as f32;
    let bg_slot = painter.add(egui::Shape::Noop);
    let inner_max = opts.max_width.map(|m| (m - 2.0 * pad).max(40.0));
    let mut p = paint_content(ctx, painter, origin + Vec2::splat(pad * scale), scale, project, sig, cache, textures, Options { max_width: inner_max, ..opts });
    p.size += Vec2::splat(2.0 * pad * scale);
    let rect = Rect::from_min_size(origin, p.size);
    match &sig.background {
        crate::model::Background::None => {}
        crate::model::Background::Color(c) => {
            let col = if opts.dark { dark_adjust(*c) } else { c.color32() };
            painter.set(bg_slot, egui::Shape::rect_filled(rect, 0.0, col));
        }
        crate::model::Background::Image { image, fallback } => {
            let tex = image.asset.as_deref().and_then(|a| textures.get(ctx, project, cache, a, (rect.width() / scale).round().max(1.0) as u32, Crop::Fit, 100));
            match tex {
                // Image qui couvre le fond (coupée au cadre, comme `background-size:cover`).
                Some((id, size)) => {
                    let k = (rect.width() / (size.x * scale)).max(rect.height() / (size.y * scale));
                    let (u, v) = ((rect.width() / (size.x * scale * k)).min(1.0), (rect.height() / (size.y * scale * k)).min(1.0));
                    let uv = Rect::from_center_size(Pos2::new(0.5, 0.5), Vec2::new(u, v));
                    painter.set(bg_slot, egui::Shape::image(id, rect, uv, Color32::WHITE));
                }
                None => painter.set(bg_slot, egui::Shape::rect_filled(rect, 0.0, fallback.color32())),
            }
        }
    }
    p
}

/// Couleur de fond vue dans un client en mode sombre (même règle que le texte).
fn dark_adjust(c: Rgb) -> Color32 {
    let (h, s, l) = hsl(c);
    if l < 0.5 { c.color32() } else { from_hsl(h, s, 1.0 - l * 0.85) }
}

#[allow(clippy::too_many_arguments)]
fn paint_content(ctx: &egui::Context, painter: &Painter, origin: Pos2, scale: f32, project: &Project, sig: &Signature, cache: &mut ImageCache, textures: &mut Textures, opts: Options) -> Painted {
    let width = (sig.width.min(crate::model::MAX_WIDTH) as f32).min(opts.max_width.unwrap_or(f32::MAX));
    let mut c = Ctx { ctx, painter, project, sig, cache, textures, scale, opts };
    let mut blocks = Vec::new();
    let gap = sig.gap.min(crate::model::MAX_GAP) as f32 * scale;
    let mut y = origin.y;
    let (aside, right, bottom) = html::split(sig);
    let stacked = opts.max_width.is_some_and(|m| m < sig.width as f32);
    // Disposition libre : chaque bloc à sa place calculée (mêmes lignes et colonnes que le HTML).
    if sig.layout == Layout::Free && !stacked {
        let f = crate::layout::free(sig, &project.theme, |b, w| html::image_height(project, c.cache, b, w));
        let mut bottom = origin.y;
        for item in f.rows.iter().flat_map(|r| r.items()) {
            let Some(b) = sig.blocks.iter().find(|b| b.id == item.id) else { continue };
            let r = block(&mut c, b, origin + Vec2::new(item.x as f32, item.y as f32) * scale, item.w as f32);
            bottom = bottom.max(r.bottom());
            blocks.push((b.id, r));
        }
        return Painted { blocks, size: Vec2::new(width * scale, bottom - origin.y) };
    }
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
            // Empilé (mobile compris) : en disposition libre, dans l'ordre de lecture.
            let mut order: Vec<&Block> = sig.blocks.iter().collect();
            if sig.layout == Layout::Free {
                let pos = crate::layout::positions(sig, &project.theme);
                order.sort_by_key(|b| pos.iter().find(|(id, _)| *id == b.id).map(|(_, p)| (p.y, p.x)).unwrap_or_default());
            }
            for b in order {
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
    // Couleur principale du bloc (clic droit) et opacité, comme dans le HTML.
    let st = b.style;
    let (text, muted, accent) = (c.color(st.primary(theme.text)), c.color(st.fade(theme.muted)), c.color(st.fade(theme.accent)));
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
        BlockKind::Logo { image, .. } | BlockKind::Banner { image, .. } | BlockKind::Photo { image, .. } | BlockKind::Shape { image, .. } => {
            let Some((iw, crop)) = html::image_geometry(&b.kind, w as u32) else { return empty };
            let tex = image.asset.as_deref().and_then(|a| c.textures.get(c.ctx, c.project, c.cache, a, iw, crop, st.opacity));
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
                    let bg = if c.opts.dark && st.color.is_none() { Color32::from_rgb(0x3A, 0x3F, 0x4A) } else { c.color(st.primary(html::INITIALS_BG)) };
                    c.painter.rect_filled(rect, rounding, bg);
                    c.painter.text(rect.center(), Align2::CENTER_CENTER, html::initials(c.sig), c.font(iw as f32 * 0.3, true), text);
                    rect
                }
                // Forme sans image : remplissage (ellipse si ronde et non carrée).
                BlockKind::Shape { shape, fill, .. } => {
                    let Crop::Cover(h, _) = crop else { return empty };
                    let rect = Rect::from_min_size(pos, Vec2::new(iw as f32, h as f32) * s);
                    let color = c.color(st.fade(*fill));
                    match (c.opts.square_corners, shape) {
                        (false, Shape::Round) => {
                            c.painter.add(egui::Shape::ellipse_filled(rect.center(), rect.size() / 2.0, color));
                        }
                        (false, Shape::Rounded) => {
                            c.painter.rect_filled(rect, rect.width().min(rect.height()) / 5.0, color);
                        }
                        _ => {
                            c.painter.rect_filled(rect, 0.0, color);
                        }
                    }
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
                c.painter.rect_filled(rect, 0.0, if c.opts.dark && st.color.is_none() { Color32::from_rgb(0x3A, 0x3F, 0x4A) } else { c.color(st.primary(html::RULE)) });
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
            c.painter.rect_filled(rect, if c.opts.square_corners { 0.0 } else { 4.0 * s }, c.color(st.primary(theme.accent)));
            c.painter.galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
            rect
        }
        BlockKind::Legal { text: legal, size } => {
            if legal.trim().is_empty() {
                return empty;
            }
            c.text(pos, legal.trim(), Style::new((*size).clamp(8, 16) as f32, c.color(st.primary(theme.muted))), wrap)
        }
        BlockKind::Text { text: body, size, bold, align, link } => {
            if body.trim().is_empty() {
                return empty;
            }
            let style = Style { underline: html::safe_url(link).is_some(), bold: *bold, ..Style::new((*size).clamp(8, 32) as f32, text) };
            let galley = c.painter.layout(body.trim().to_string(), c.font(style.px, style.bold), text, wrap.max(10.0));
            // Alignement dans la largeur du bloc.
            let dx = match align {
                crate::model::Align::Left => 0.0,
                crate::model::Align::Center => (wrap - galley.size().x) / 2.0,
                crate::model::Align::Right => wrap - galley.size().x,
            }
            .max(0.0);
            drop(galley);
            let r = c.text(pos + Vec2::new(dx, 0.0), body.trim(), style, wrap);
            Rect::from_min_max(pos, Pos2::new(pos.x + wrap, r.bottom()))
        }
        BlockKind::Web { url, mode, width, height, image, title, description, caption, .. } => {
            let Some((iw, crop)) = html::image_geometry(&b.kind, w as u32) else { return empty };
            let h = (*height as f32).clamp(48.0, html::MAX_SHAPE_HEIGHT as f32);
            let tex = image.asset.as_deref().and_then(|a| c.textures.get(c.ctx, c.project, c.cache, a, iw, crop, st.opacity));
            let paint_img = |c: &mut Ctx, at: Pos2, size: Vec2| match tex {
                Some((id, _)) => {
                    c.painter.image(id, Rect::from_min_size(at, size * s), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    let r = Rect::from_min_size(at, size * s);
                    c.painter.rect(r, 4.0 * s, Color32::from_rgb(0xF1, 0xF5, 0xF9), Stroke::new(1.0, muted), StrokeKind::Inside);
                    c.painter.text(r.center(), Align2::CENTER_CENTER, rusty_ui::icons::phosphor::GLOBE_SIMPLE, rusty_ui::icons::font(18.0 * s), muted);
                }
            };
            match mode {
                crate::model::WebMode::Image => {
                    paint_img(c, pos, Vec2::new(iw as f32, h));
                    Rect::from_min_size(pos, Vec2::new(iw as f32, h) * s)
                }
                crate::model::WebMode::Full => {
                    paint_img(c, pos, Vec2::new(iw as f32, h));
                    let mut r = Rect::from_min_size(pos, Vec2::new(iw as f32, h) * s);
                    if *caption {
                        let page = crate::web::page_url(url).unwrap_or_default();
                        let host = page.split('/').nth(2).unwrap_or_default().to_string();
                        let t = if title.trim().is_empty() { host.clone() } else { format!("{} · {}", title.trim(), host) };
                        r = r.union(c.text(Pos2::new(pos.x, r.bottom() + 4.0 * s), &t, Style::new(12.0, muted), iw as f32 * s));
                    }
                    r
                }
                crate::model::WebMode::Card => {
                    let cw = (*width as f32).clamp(160.0, w.max(160.0));
                    let frame = Rect::from_min_size(pos, Vec2::new(cw, h) * s);
                    c.painter.rect_stroke(frame, 6.0 * s, Stroke::new(1.0, c.color(st.primary(html::RULE))), StrokeKind::Inside);
                    paint_img(c, pos, Vec2::new(iw as f32, h));
                    let tx = pos + Vec2::new((iw as f32 + 12.0) * s, 8.0 * s);
                    let tw = (cw - iw as f32 - 24.0) * s;
                    let page = crate::web::page_url(url).unwrap_or_default();
                    let host = page.split('/').nth(2).unwrap_or_default().to_string();
                    let t = if title.trim().is_empty() { host.clone() } else { title.trim().to_string() };
                    let r1 = c.text(tx, &t, Style::new(base, text).bold(), tw);
                    let r2 = c.text(Pos2::new(tx.x, r1.bottom() + 2.0 * s), description.trim(), Style::new(12.0, muted), tw);
                    let _ = c.text(Pos2::new(tx.x, r2.bottom().max(r1.bottom()) + 2.0 * s), &host, Style::new(11.0, accent), tw);
                    frame
                }
            }
        }
        // Code HTML : aperçu approximatif (texte visible dans un cadre discret) ; le rendu
        // réel est dans l'Aperçu « Ouvrir dans le navigateur ».
        BlockKind::Html { code } => {
            let visible = crate::code::visible_text(&crate::code::sanitize(code));
            let label = if visible.is_empty() { "</>".to_string() } else { visible };
            let r = c.text(pos + Vec2::new(6.0, 4.0) * s, &label, Style::new(base, text), wrap - 12.0 * s);
            let frame = Rect::from_min_max(pos, Pos2::new(pos.x + wrap, r.bottom() + 4.0 * s));
            c.painter.rect_stroke(frame, 3.0 * s, Stroke::new(1.0, muted.gamma_multiply(0.6)), StrokeKind::Inside);
            c.painter.text(Pos2::new(frame.right() - 4.0 * s, frame.top() + 2.0 * s), Align2::RIGHT_TOP, rusty_ui::icons::phosphor::CODE, rusty_ui::icons::font(11.0 * s), muted);
            frame
        }
        BlockKind::Qr { content, size, .. } => {
            let w = (*size as u32).clamp(48, (w as u32).max(48));
            match c.textures.get_qr(c.ctx, c.cache, content.trim(), w, st.primary(theme.text)) {
                Some((id, dims)) => {
                    let rect = Rect::from_min_size(pos, dims * s);
                    c.painter.image(id, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    rect
                }
                None => empty,
            }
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
