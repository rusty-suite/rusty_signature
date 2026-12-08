//! HTML de messagerie (maquettes, fiche 07) : le programme produit un HTML « sûr » pour
//! tous les clients, sans que l'utilisateur ait à s'en soucier.
//!
//! - mise en page en **tableaux** (`role="presentation"`), jamais de flex ni de grid ;
//! - **styles en ligne** uniquement, pas de `<style>`, de script, de SVG ni de formulaire ;
//! - largeurs en attribut **et** en style (Outlook classique) ;
//! - images en 2×, `width` / `height` à la taille affichée, `alt` toujours renseigné ;
//! - liens limités à `https:`, `http:`, `mailto:` et `tel:` ; tout texte saisi est échappé ;
//! - sortie compacte et **déterministe** (mêmes entrées, même octets).
//!
//! Une version **texte brut** est produite à partir des mêmes blocs.

use crate::images::{self, Crop, Rendered};
use crate::model::{Block, BlockKind, ImageRef, Layout, Prefixes, Project, SeparatorStyle, Shape, Signature};
#[allow(unused_imports)]
use crate::model::Background;
use std::collections::HashMap;
use std::fmt::Write as _;

/// Espace entre la colonne de l'image et le texte (disposition Aside).
pub const ASIDE_GAP: u32 = 16;
/// Couleur des filets de séparation et du fond des initiales (neutres, lisibles en clair
/// comme en sombre).
pub const RULE: crate::model::Rgb = crate::model::Rgb(0xD9, 0xDD, 0xE3);
pub const INITIALS_BG: crate::model::Rgb = crate::model::Rgb(0xE5, 0xE9, 0xF0);

/// Hauteur maximale d'une forme (px).
pub const MAX_SHAPE_HEIGHT: u32 = 400;

/// Comment les images sont référencées dans le HTML.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageMode {
    /// Adresse `https://` de la copie hébergée (Gmail, webmails, nouveau Outlook).
    #[default]
    Linked,
    /// Image dans le HTML (`data:`), pour un fichier autonome (Thunderbird, navigateur).
    Embedded,
    /// Fichiers à côté du HTML (`images/…`), pour l'export en dossier.
    Folder,
}

/// Rendus d'images déjà calculés (le redimensionnement est coûteux : l'éditeur reconstruit
/// le HTML à chaque modification pour le vérificateur). Clé : image, largeur, recadrage,
/// opacité ; les codes QR ont pour clé leur contenu et leur couleur.
#[derive(Default)]
pub struct ImageCache {
    map: HashMap<(String, u32, Crop, u8), Option<Rendered>>,
}

impl ImageCache {
    pub fn get(&mut self, project: &Project, asset: &str, width: u32, crop: Crop, opacity: u8) -> Option<&Rendered> {
        let key = (asset.to_string(), width, crop, opacity);
        if !self.map.contains_key(&key) {
            let r = project.images.get(asset).and_then(|b| images::render(b, width, crop, opacity));
            self.map.insert(key.clone(), r);
        }
        self.map.get(&key).and_then(|r| r.as_ref())
    }

    /// Code QR (produit à la demande, gardé tant que contenu et couleur ne changent pas).
    pub fn qr(&mut self, content: &str, size: u32, dark: crate::model::Rgb) -> Option<&Rendered> {
        let key = (format!("qr:{}:{content}", dark.hex()), size, Crop::Fit, 100);
        if !self.map.contains_key(&key) {
            self.map.insert(key.clone(), images::qr(content, size, dark));
        }
        self.map.get(&key).and_then(|r| r.as_ref())
    }

    /// Images retirées du projet : leurs rendus ne servent plus.
    pub fn forget(&mut self, asset: &str) {
        self.map.retain(|(a, _, _, _), _| a != asset);
    }
}

/// Résultat de la génération.
#[derive(Clone, Debug, Default)]
pub struct Output {
    /// Fragment HTML de la signature (à coller ou à intégrer).
    pub html: String,
    pub text: String,
    /// Fichiers d'images à écrire à côté (mode `Folder`) : (chemin relatif, octets).
    pub files: Vec<(String, Vec<u8>)>,
    /// Poids de chaque image produite (octets), pour le vérificateur.
    pub image_sizes: Vec<(u64, usize)>,
    /// Blocs dont l'image n'a pas d'adresse en ligne alors que le mode `Linked` la demande
    /// (l'image est alors intégrée, ce que Gmail bloque).
    pub missing_urls: Vec<u64>,
}

/// Échappement du texte et des attributs HTML.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            // Caractères de contrôle : jamais dans une signature.
            c if c.is_control() && c != '\n' => {}
            c => out.push(c),
        }
    }
    out
}

/// Adresse de lien acceptée, ou `None`. Les domaines nus (`www.example.com`) reçoivent
/// `https://` ; tout autre schéma (`javascript:`, `data:`, `file:`…) est refusé.
pub fn safe_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'<>`\\{}|^".contains(c)) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return (s.len() > lower.find("://").unwrap_or(0) + 3).then(|| s.to_string());
    }
    if let Some(rest) = lower.strip_prefix("mailto:") {
        return is_email(rest).then(|| s.to_string());
    }
    if lower.starts_with("tel:") {
        return tel_href(&s[4..]);
    }
    if lower.contains(':') {
        return None;
    }
    // Domaine nu : au moins un point, pas de chemin vide.
    let host = s.split('/').next().unwrap_or("");
    (host.contains('.') && !host.starts_with('.') && !host.ends_with('.')).then(|| format!("https://{s}"))
}

pub fn is_email(s: &str) -> bool {
    let mut parts = s.split('@');
    let (Some(user), Some(host), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !s.chars().any(|c| c.is_whitespace() || "<>\"'(),;:".contains(c))
}

/// Numéro normalisé pour un lien `tel:` (forme E.164 : `+` et chiffres), ou `None` si le
/// numéro n'est pas exploitable.
pub fn tel_href(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.chars().any(|c| !(c.is_ascii_digit() || " +-./()".contains(c))) {
        return None;
    }
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    let international = s.starts_with('+');
    let number = match (international, digits.strip_prefix("00")) {
        (true, _) => format!("+{digits}"),
        (false, Some(rest)) => format!("+{rest}"),
        (false, None) => digits.clone(),
    };
    (digits.len() >= 6 && digits.len() <= 15).then(|| format!("tel:{number}"))
}

/// Initiales de la signature (bloc Identité), pour une photo absente.
pub fn initials(sig: &Signature) -> String {
    sig.blocks
        .iter()
        .find_map(|b| match &b.kind {
            BlockKind::Identity { first, last, .. } => {
                let pick = |s: &str| s.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                Some(format!("{}{}", pick(first), pick(last)))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// Partage des blocs pour la disposition : (colonne de gauche, colonne de droite, bas).
/// Hors disposition Aside (ou sans image en tête) : tout est dans « bas ».
pub fn split(sig: &Signature) -> (Option<&Block>, &[Block], &[Block]) {
    match sig.blocks.first() {
        Some(first) if sig.layout == Layout::Aside && first.kind.is_aside() => {
            let rest = &sig.blocks[1..];
            let end = rest.iter().position(|b| matches!(b.kind, BlockKind::Separator { .. })).unwrap_or(rest.len());
            (Some(first), &rest[..end], &rest[end..])
        }
        _ => (None, &[], &sig.blocks[..]),
    }
}

/// Largeur affichée de l'image d'un bloc et son recadrage.
pub fn image_geometry(kind: &BlockKind, column: u32) -> Option<(u32, Crop)> {
    match kind {
        BlockKind::Logo { width, .. } => Some(((*width as u32).clamp(16, column), Crop::Fit)),
        BlockKind::Banner { width, .. } => Some(((*width as u32).clamp(16, column), Crop::Fit)),
        BlockKind::Photo { size, shape, .. } => Some(((*size as u32).clamp(16, column), Crop::Square(*shape))),
        BlockKind::Shape { width, height, shape, .. } => Some(((*width as u32).clamp(4, column.max(4)), Crop::Cover((*height as u32).clamp(4, MAX_SHAPE_HEIGHT), *shape))),
        // Page web : capture au format du cadre ; carte : vignette carrée de la hauteur du cadre.
        BlockKind::Web { mode: crate::model::WebMode::Image, width, height, .. } => Some(((*width as u32).clamp(120, column.max(120)), Crop::Cover((*height as u32).clamp(48, MAX_SHAPE_HEIGHT), Shape::Rounded))),
        // Complète : la capture remplit toute la case, coins compris.
        BlockKind::Web { mode: crate::model::WebMode::Full, width, height, .. } => Some(((*width as u32).clamp(120, column.max(120)), Crop::Cover((*height as u32).clamp(48, MAX_SHAPE_HEIGHT), Shape::Square))),
        BlockKind::Web { height, .. } => Some(((*height as u32).clamp(48, MAX_SHAPE_HEIGHT), Crop::Cover((*height as u32).clamp(48, MAX_SHAPE_HEIGHT), Shape::Square))),
        _ => None,
    }
}

struct Ctx<'a> {
    project: &'a Project,
    sig: &'a Signature,
    mode: ImageMode,
    cache: &'a mut ImageCache,
    out: Output,
}

/// Construit le HTML et le texte brut de la signature `sig`.
pub fn build(project: &Project, sig: &Signature, mode: ImageMode, cache: &mut ImageCache) -> Output {
    let theme = &project.theme;
    let width = sig.width.min(crate::model::MAX_WIDTH) as u32;
    let gap = sig.gap.min(crate::model::MAX_GAP) as u32;
    let mut c = Ctx { project, sig, mode, cache, out: Output::default() };
    let mut h = String::new();
    let _ = write!(
        h,
        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"{width}\" style=\"width:{width}px;border-collapse:collapse;font-family:{};font-size:{}px;line-height:1.4;color:{};mso-line-height-rule:exactly\">",
        esc(&theme.font_family()),
        theme.size,
        theme.text.hex()
    );
    let (aside, right, bottom) = split(sig);
    if sig.layout == Layout::Free {
        let f = crate::layout::free(sig, theme, |b, w| image_height(project, c.cache, b, w));
        free_rows(&mut c, &mut h, &f);
    } else if let Some(a) = aside {
        let aw = image_geometry(&a.kind, width).map(|(w, _)| w).unwrap_or(0);
        let left = block(&mut c, a, aw);
        let rw = width.saturating_sub(aw + ASIDE_GAP * 2 + 2);
        let mut inner = String::new();
        for b in right {
            let frag = block(&mut c, b, rw);
            push_row(&mut inner, &frag, 1, gap);
        }
        let bar = if sig.accent_bar { format!("border-left:2px solid {};", theme.accent.hex()) } else { String::new() };
        let _ = write!(
            h,
            "<tr><td valign=\"top\" width=\"{aw}\" style=\"width:{aw}px;padding:0 {ASIDE_GAP}px {gap}px 0;vertical-align:top\">{left}</td><td valign=\"top\" style=\"{bar}padding:0 0 {gap}px {ASIDE_GAP}px;vertical-align:top\"><table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" style=\"border-collapse:collapse\">{inner}</table></td></tr>"
        );
        for b in bottom {
            let frag = block(&mut c, b, width);
            push_row(&mut h, &frag, 2, gap);
        }
    } else {
        for b in bottom {
            let frag = block(&mut c, b, width);
            push_row(&mut h, &frag, 1, gap);
        }
    }
    h.push_str("</table>");
    c.out.html = wrap_background(&mut c, sig, h, width);
    c.out.text = plain_text(sig);
    c.out
}

/// Hauteur réelle d'un bloc d'image à la largeur `w` (rendu en cache), sinon `None`.
pub fn image_height(project: &Project, cache: &mut ImageCache, b: &Block, w: u32) -> Option<u32> {
    let (iw, crop) = image_geometry(&b.kind, w.max(1))?;
    match crop {
        Crop::Square(_) => Some(iw),
        Crop::Cover(h, _) if !matches!(b.kind, BlockKind::Web { .. }) => Some(h),
        Crop::Cover(..) => match &b.kind {
            BlockKind::Web { height, .. } => Some((*height as u32).clamp(48, MAX_SHAPE_HEIGHT)),
            _ => None,
        },
        Crop::Fit => {
            let asset = b.kind.image()?.asset.as_deref()?;
            cache.get(project, asset, iw, crop, 100).map(|r| r.height)
        }
    }
}

/// Disposition libre : une ligne de tableau par groupe de blocs, une cellule par colonne
/// (précédée d'une cellule d'espacement), les blocs d'une colonne empilés avec leur écart.
fn free_rows(c: &mut Ctx, h: &mut String, f: &crate::layout::Free) {
    let mut prev_bottom = 0u32;
    for row in &f.rows {
        let mut cells = String::new();
        let mut cursor = 0u32;
        for col in &row.columns {
            if col.x > cursor {
                let sx = col.x - cursor;
                let _ = write!(cells, "<td width=\"{sx}\" style=\"width:{sx}px;font-size:0;line-height:0\">&nbsp;</td>");
            }
            let mut inner = String::new();
            let mut col_bottom = row.top;
            for item in &col.items {
                let Some(b) = c.sig.blocks.iter().find(|b| b.id == item.id) else { continue };
                let frag = block(c, b, item.w);
                if frag.is_empty() {
                    continue;
                }
                let pad = item.y.saturating_sub(col_bottom);
                let _ = write!(inner, "<tr><td style=\"padding-top:{pad}px\">{frag}</td></tr>");
                col_bottom = col_bottom.max(item.y + item.h);
            }
            let w = col.w;
            let _ = write!(cells, "<td valign=\"top\" width=\"{w}\" style=\"width:{w}px;vertical-align:top\"><table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\" style=\"border-collapse:collapse\">{inner}</table></td>");
            cursor = col.x + col.w;
        }
        let gap = row.top.saturating_sub(prev_bottom);
        let _ = write!(h, "<tr><td style=\"padding-top:{gap}px\"><table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" style=\"border-collapse:collapse\"><tr>{cells}</tr></table></td></tr>");
        prev_bottom = row.bottom;
    }
}

/// Ligne de tableau d'un bloc (rien pour un bloc vide).
fn push_row(h: &mut String, frag: &str, colspan: u32, gap: u32) {
    if frag.is_empty() {
        return;
    }
    let span = if colspan > 1 { format!(" colspan=\"{colspan}\"") } else { String::new() };
    let _ = write!(h, "<tr><td{span} style=\"padding:0 0 {gap}px 0\">{frag}</td></tr>");
}

/// Marge et fond autour de la signature : une cellule avec `padding`, `bgcolor` et, pour
/// une image de fond, l'attribut `background` et `background-image` (couleur de repli pour
/// Outlook classique, qui n'affiche pas les images de fond). Sans marge ni fond : tel quel.
fn wrap_background(c: &mut Ctx, sig: &Signature, inner: String, width: u32) -> String {
    use crate::model::Background;
    let pad = sig.padding.min(crate::model::MAX_PADDING) as u32;
    let (attrs, css) = match &sig.background {
        Background::None => (String::new(), String::new()),
        Background::Color(col) => (format!(" bgcolor=\"{}\"", col.hex()), format!("background-color:{};", col.hex())),
        Background::Image { image, fallback } => {
            let src = background_src(c, image, width + 2 * pad);
            match src {
                // Adresse sûre seulement (ni guillemet ni parenthèse : elle ne peut pas sortir
                // de `url(...)` ni de l'attribut).
                Some(u) if !u.contains(['"', '\'', '(', ')', '<', '>', '\\']) => (
                    format!(" bgcolor=\"{}\" background=\"{}\"", fallback.hex(), esc(&u)),
                    format!("background-color:{};background-image:url({});background-size:cover;background-position:center;", fallback.hex(), esc(&u)),
                ),
                _ => (format!(" bgcolor=\"{}\"", fallback.hex()), format!("background-color:{};", fallback.hex())),
            }
        }
    };
    if pad == 0 && attrs.is_empty() {
        return inner;
    }
    let total = width + 2 * pad;
    format!("<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"{total}\" style=\"width:{total}px;border-collapse:collapse\"><tr><td{attrs} style=\"{css}padding:{pad}px\">{inner}</td></tr></table>")
}

/// Source de l'image de fond selon le mode (adresse en ligne, intégrée ou fichier).
fn background_src(c: &mut Ctx, image: &ImageRef, width: u32) -> Option<String> {
    let url = image.url.trim();
    let linked = (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_string());
    let rendered = image.asset.as_deref().and_then(|a| c.cache.get(c.project, a, width, Crop::Fit, 100).cloned());
    match (c.mode, linked, rendered) {
        (ImageMode::Linked, Some(u), _) => Some(u),
        (ImageMode::Folder, _, Some(r)) => {
            let name = format!("images/fond.{}", r.ext());
            c.out.files.push((name.clone(), r.bytes.clone()));
            Some(name)
        }
        (_, _, Some(r)) => Some(r.data_uri()),
        (_, Some(u), None) => Some(u),
        _ => None,
    }
}

/// Lien autour d'un contenu, si l'adresse est acceptée.
fn link(href: &str, style: &str, inner: &str) -> String {
    match safe_url(href) {
        Some(u) => format!("<a href=\"{}\" style=\"{style}\">{inner}</a>", esc(&u)),
        None => inner.to_string(),
    }
}

fn block(c: &mut Ctx, b: &Block, column: u32) -> String {
    let theme = &c.project.theme;
    // Couleur principale du bloc (choisie au clic droit) et opacité, calculées d'avance.
    let st = b.style;
    let (text, muted, accent) = (st.primary(theme.text).hex(), st.fade(theme.muted).hex(), st.fade(theme.accent).hex());
    match &b.kind {
        BlockKind::Identity { first, last, job, department, company } => {
            let name = [first.trim(), last.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
            let sub = [job.trim(), department.trim(), company.trim()].iter().filter(|s| !s.is_empty()).map(|s| esc(s)).collect::<Vec<_>>().join(" &middot; ");
            let mut s = String::new();
            if !name.is_empty() {
                let _ = write!(s, "<div style=\"font-size:{}px;font-weight:bold;color:{text}\">{}</div>", theme.size as u32 + 5, esc(&name));
            }
            if !sub.is_empty() {
                let _ = write!(s, "<div style=\"color:{muted}\">{sub}</div>");
            }
            s
        }
        BlockKind::Contact { phone, mobile, email, website, address, prefixes, links } => {
            let mut s = String::new();
            let lines: [(&str, &String, Option<String>); 5] = [
                ("T", phone, tel_href(phone)),
                ("M", mobile, tel_href(mobile)),
                ("@", email, is_email(email.trim()).then(|| format!("mailto:{}", email.trim()))),
                ("W", website, safe_url(website)),
                ("A", address, None),
            ];
            for (letter, value, href) in lines {
                if value.trim().is_empty() {
                    continue;
                }
                let prefix = match prefixes {
                    Prefixes::Letter => format!("<span style=\"color:{accent};font-weight:bold\">{}</span>&nbsp;&nbsp;", esc(letter)),
                    Prefixes::None => String::new(),
                };
                let value = esc(value.trim());
                let shown = match (links, href) {
                    (true, Some(h)) => format!("<a href=\"{}\" style=\"color:{text};text-decoration:underline\">{value}</a>", esc(&h)),
                    _ => value,
                };
                let _ = write!(s, "<div>{prefix}{shown}</div>");
            }
            s
        }
        BlockKind::Logo { image, link: href, .. } | BlockKind::Banner { image, link: href, .. } => {
            let Some((w, crop)) = image_geometry(&b.kind, column) else { return String::new() };
            let Some(img) = img_tag(c, b.id, image, w, crop, b.style.opacity) else { return String::new() };
            link(href, "text-decoration:none", &img)
        }
        BlockKind::Photo { image, shape, .. } => {
            let Some((w, crop)) = image_geometry(&b.kind, column) else { return String::new() };
            if let Some(img) = img_tag(c, b.id, image, w, crop, b.style.opacity) {
                return img;
            }
            // Pas de photo : initiales dans une pastille (ronde sauf dans Outlook classique).
            let r = match shape {
                Shape::Round => "50%".to_string(),
                Shape::Rounded => format!("{}px", w / 5),
                Shape::Square => "0".to_string(),
            };
            format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr><td width=\"{w}\" height=\"{w}\" align=\"center\" valign=\"middle\" bgcolor=\"{}\" style=\"width:{w}px;height:{w}px;border-radius:{r};font-size:{}px;font-weight:bold;color:{}\">{}</td></tr></table>",
                st.primary(INITIALS_BG).hex(),
                w * 3 / 10,
                st.fade(theme.text).hex(),
                esc(&initials(c.sig))
            )
        }
        BlockKind::Social { links, size } => {
            let size = (*size as u32).clamp(14, 40);
            let mut cells = String::new();
            for l in links {
                let Some(u) = safe_url(&l.url) else { continue };
                let _ = write!(
                    cells,
                    "<td height=\"{size}\" align=\"center\" bgcolor=\"{text}\" style=\"height:{size}px;min-width:{size}px;padding:0 4px;border-radius:3px\"><a href=\"{}\" title=\"{}\" style=\"color:#FFFFFF;font-size:{}px;font-weight:bold;text-decoration:none\">{}</a></td><td width=\"6\" style=\"width:6px\"></td>",
                    esc(&u),
                    esc(l.network.name()),
                    (size / 2).max(9),
                    esc(l.network.badge())
                );
            }
            if cells.is_empty() {
                return String::new();
            }
            format!("<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr>{cells}</tr></table>")
        }
        BlockKind::Separator { style, thickness } => match style {
            SeparatorStyle::Line => format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"100%\"><tr><td height=\"{t}\" style=\"height:{t}px;border-top:{t}px solid {rule};font-size:0;line-height:0\">&nbsp;</td></tr></table>",
                t = (*thickness).clamp(1, 4),
                rule = st.primary(RULE).hex()
            ),
            SeparatorStyle::Space => "<div style=\"height:12px;line-height:12px;font-size:0\">&nbsp;</div>".to_string(),
        },
        BlockKind::Button { text: label, link: href } => {
            let Some(u) = safe_url(href) else { return String::new() };
            format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr><td bgcolor=\"{bg}\" style=\"border-radius:4px;padding:8px 16px\"><a href=\"{}\" style=\"color:#FFFFFF;font-weight:bold;text-decoration:none\">{}</a></td></tr></table>",
                esc(&u),
                esc(label.trim()),
                bg = st.primary(theme.accent).hex()
            )
        }
        BlockKind::Shape { shape, fill, image, link: href, .. } => {
            let Some((w, crop)) = image_geometry(&b.kind, column) else { return String::new() };
            if let Some(img) = img_tag(c, b.id, image, w, crop, b.style.opacity) {
                return link(href, "text-decoration:none", &img);
            }
            // Sans image : cellule colorée (coins carrés dans Outlook classique).
            let Crop::Cover(h, _) = crop else { return String::new() };
            let r = match shape {
                Shape::Round => "50%".to_string(),
                Shape::Rounded => format!("{}px", w.min(h) / 5),
                Shape::Square => "0".to_string(),
            };
            let cell = format!(
                "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"><tr><td width=\"{w}\" height=\"{h}\" bgcolor=\"{fill}\" style=\"width:{w}px;height:{h}px;border-radius:{r};font-size:0;line-height:0\">&nbsp;</td></tr></table>",
                fill = st.fade(*fill).hex()
            );
            link(href, "text-decoration:none", &cell)
        }
        BlockKind::Text { text: body, size, bold, align, link: href } => {
            if body.trim().is_empty() {
                return String::new();
            }
            let weight = if *bold { "bold" } else { "normal" };
            let inner = esc(body.trim()).replace('\n', "<br>");
            let inner = link(href, &format!("color:{text};text-decoration:underline"), &inner);
            format!("<div style=\"font-size:{}px;font-weight:{weight};text-align:{};color:{text}\">{inner}</div>", (*size).clamp(8, 32), align.css())
        }
        BlockKind::Qr { content, size, url } => {
            let content = content.trim();
            let w = (*size as u32).clamp(48, column.max(48));
            let Some(r) = c.cache.qr(content, w, st.primary(theme.text)).cloned() else { return String::new() };
            let hosted = url.trim();
            let src = if c.mode == ImageMode::Linked && (hosted.starts_with("https://") || hosted.starts_with("http://")) {
                hosted.to_string()
            } else if c.mode == ImageMode::Folder {
                let name = format!("images/qr-{}.png", b.id);
                c.out.files.push((name.clone(), r.bytes.clone()));
                c.out.image_sizes.push((b.id, r.bytes.len()));
                name
            } else {
                if c.mode == ImageMode::Linked {
                    c.out.missing_urls.push(b.id);
                }
                c.out.image_sizes.push((b.id, r.bytes.len()));
                r.data_uri()
            };
            let img = format!("<img src=\"{}\" width=\"{}\" height=\"{}\" alt=\"{}\" style=\"display:block;border:0;width:{}px;height:{}px;\">", esc(&src), r.width, r.height, esc(content), r.width, r.height);
            link(content, "text-decoration:none", &img)
        }
        BlockKind::Web { url, mode, width, height, live, image, title, description, caption } => {
            let Some(page) = crate::web::page_url(url) else { return String::new() };
            let Some((iw, crop)) = image_geometry(&b.kind, column) else { return String::new() };
            // Mise à jour automatique : l'image publiée par le site, relue à chaque ouverture.
            let img = match (live, image.url.trim()) {
                (true, u) if u.starts_with("https://") || u.starts_with("http://") => {
                    let h = if let Crop::Cover(h, _) = crop { h } else { iw };
                    Some(format!("<img src=\"{}\" width=\"{iw}\" height=\"{h}\" alt=\"{}\" style=\"display:block;border:0;width:{iw}px;height:{h}px;object-fit:cover\">", esc(u), esc(if title.trim().is_empty() { &page } else { title.trim() })))
                }
                _ => img_tag(c, b.id, image, iw, crop, b.style.opacity),
            };
            let host = page.split('/').nth(2).unwrap_or_default().to_string();
            match mode {
                crate::model::WebMode::Image => img.map(|i| link(&page, "text-decoration:none", &i)).unwrap_or_default(),
                crate::model::WebMode::Full => {
                    let Some(i) = img else { return String::new() };
                    let mut s = link(&page, "text-decoration:none", &i);
                    if *caption {
                        let t = if title.trim().is_empty() { host.clone() } else { format!("{} · {}", title.trim(), host) };
                        let _ = write!(s, "<div style=\"padding-top:4px;font-size:12px;color:{muted}\">{}</div>", link(&page, &format!("color:{muted};text-decoration:none"), &esc(&t)));
                    }
                    s
                }
                crate::model::WebMode::Card => {
                    let w = (*width as u32).clamp(160, column.max(160));
                    let h = (*height as u32).clamp(48, MAX_SHAPE_HEIGHT);
                    let thumb = img.map(|i| format!("<td width=\"{iw}\" valign=\"top\" style=\"width:{iw}px\">{}</td>", link(&page, "text-decoration:none", &i))).unwrap_or_default();
                    let title = if title.trim().is_empty() { host.clone() } else { title.trim().to_string() };
                    format!(
                        "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\" width=\"{w}\" style=\"width:{w}px;border:1px solid {rule};border-radius:6px;border-collapse:separate\"><tr>{thumb}<td valign=\"top\" height=\"{h}\" style=\"padding:8px 12px;vertical-align:top\"><div style=\"font-weight:bold;color:{text}\">{}</div><div style=\"font-size:12px;color:{muted}\">{}</div><div style=\"font-size:11px;color:{accent}\">{}</div></td></tr></table>",
                        link(&page, &format!("color:{text};text-decoration:none"), &esc(&title)),
                        esc(description.trim()),
                        esc(&host),
                        rule = st.primary(RULE).hex()
                    )
                }
            }
        }
        // Code HTML : nettoyé (liste blanche) puis compacté, à chaque génération.
        BlockKind::Html { code } => crate::code::compact(&crate::code::sanitize(code)),
        BlockKind::Legal { text: legal, size } => {
            if legal.trim().is_empty() {
                return String::new();
            }
            format!("<div style=\"font-size:{}px;line-height:1.4;color:{}\">{}</div>", (*size).clamp(8, 16), st.primary(theme.muted).hex(), esc(legal.trim()).replace('\n', "<br>"))
        }
    }
}

/// Balise `<img>` de l'image d'un bloc, selon le mode ; `None` si le bloc n'a pas d'image.
fn img_tag(c: &mut Ctx, block_id: u64, image: &ImageRef, width: u32, crop: Crop, opacity: u8) -> Option<String> {
    let url = image.url.trim();
    let linked = (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_string());
    let rendered = image.asset.as_deref().and_then(|a| c.cache.get(c.project, a, width, crop, opacity).cloned());
    let height = match (&rendered, crop) {
        (Some(r), _) => r.height,
        (None, Crop::Square(_)) => width,
        (None, Crop::Cover(h, _)) => h,
        // Image seulement liée : hauteur inconnue, le client garde les proportions.
        (None, Crop::Fit) => 0,
    };
    let src = match (c.mode, &linked, &rendered) {
        (ImageMode::Linked, Some(u), _) => u.clone(),
        (ImageMode::Linked, None, Some(r)) => {
            c.out.missing_urls.push(block_id);
            c.out.image_sizes.push((block_id, r.bytes.len()));
            r.data_uri()
        }
        (ImageMode::Embedded, _, Some(r)) => {
            c.out.image_sizes.push((block_id, r.bytes.len()));
            r.data_uri()
        }
        (ImageMode::Folder, _, Some(r)) => {
            let name = format!("images/image-{block_id}.{}", r.ext());
            c.out.image_sizes.push((block_id, r.bytes.len()));
            c.out.files.push((name.clone(), r.bytes.clone()));
            name
        }
        (_, Some(u), None) => u.clone(),
        (_, None, None) => return None,
    };
    let alt = if image.alt.trim().is_empty() { String::new() } else { esc(image.alt.trim()) };
    let h_attr = if height > 0 { format!(" height=\"{height}\"") } else { String::new() };
    let h_css = if height > 0 { format!("height:{height}px;") } else { String::new() };
    Some(format!("<img src=\"{}\" width=\"{width}\"{h_attr} alt=\"{alt}\" style=\"display:block;border:0;width:{width}px;{h_css}\">", esc(&src)))
}

/// Version texte brut, à partir des mêmes blocs.
pub fn plain_text(sig: &Signature) -> String {
    let mut lines: Vec<String> = Vec::new();
    for b in &sig.blocks {
        match &b.kind {
            BlockKind::Identity { first, last, job, department, company } => {
                let name = format!("{} {}", first.trim(), last.trim()).trim().to_string();
                if !name.is_empty() {
                    lines.push(name);
                }
                let sub = [job.trim(), department.trim(), company.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
                if !sub.is_empty() {
                    lines.push(sub);
                }
            }
            BlockKind::Contact { phone, mobile, email, website, address, prefixes, .. } => {
                for (letter, v) in [("T", phone), ("M", mobile), ("@", email), ("W", website), ("A", address)] {
                    if !v.trim().is_empty() {
                        lines.push(match prefixes {
                            Prefixes::Letter => format!("{letter} {}", v.trim()),
                            Prefixes::None => v.trim().to_string(),
                        });
                    }
                }
            }
            BlockKind::Social { links, .. } => {
                for l in links.iter().filter(|l| !l.url.trim().is_empty()) {
                    lines.push(format!("{} : {}", l.network.name(), l.url.trim()));
                }
            }
            BlockKind::Button { text, link } if !link.trim().is_empty() => lines.push(format!("{} : {}", text.trim(), link.trim())),
            BlockKind::Logo { link, .. } | BlockKind::Banner { link, .. } | BlockKind::Shape { link, .. } if !link.trim().is_empty() => lines.push(link.trim().to_string()),
            BlockKind::Separator { .. } => lines.push(String::new()),
            BlockKind::Legal { text, .. } if !text.trim().is_empty() => lines.push(text.trim().to_string()),
            BlockKind::Text { text, link, .. } if !text.trim().is_empty() => lines.push(if link.trim().is_empty() { text.trim().to_string() } else { format!("{} : {}", text.trim(), link.trim()) }),
            BlockKind::Qr { content, .. } if !content.trim().is_empty() => lines.push(content.trim().to_string()),
            BlockKind::Html { code } => {
                let t = crate::code::visible_text(&crate::code::sanitize(code));
                if !t.is_empty() {
                    lines.push(t);
                }
            }
            BlockKind::Web { url, title, .. } if !url.trim().is_empty() => lines.push(if title.trim().is_empty() { url.trim().to_string() } else { format!("{} : {}", title.trim(), url.trim()) }),
            _ => {}
        }
    }
    // Pas de lignes vides en double ni en bord.
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        if l.is_empty() && out.last().is_none_or(|p| p.is_empty()) {
            continue;
        }
        out.push(l);
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.join("\n")
}

/// Page HTML autonome (export, navigateur, Thunderbird) autour du fragment.
pub fn document(title: &str, fragment: &str) -> String {
    format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title></head><body style=\"margin:16px\">{fragment}</body></html>", esc(title))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Kind, Network, SocialLink};

    fn project() -> Project {
        crate::model::test_project()
    }

    #[test]
    fn text_is_escaped_and_layout_uses_tables_only() {
        let mut p = project();
        if let BlockKind::Identity { first, .. } = &mut p.signatures[0].blocks[1].kind {
            *first = "<script>alert('x')</script>".into();
        }
        let out = build(&p, &p.signatures[0], ImageMode::Embedded, &mut ImageCache::default());
        assert!(out.html.contains("&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"));
        for banned in ["<script", "<style", "<svg", "display:flex", "display:grid", "<form"] {
            assert!(!out.html.contains(banned), "{banned}");
        }
        assert!(out.html.starts_with("<table role=\"presentation\""));
        assert!(out.html.contains("width=\"560\" style=\"width:560px"));
    }

    #[test]
    fn links_are_limited_to_safe_schemes() {
        assert_eq!(safe_url("www.example.com").as_deref(), Some("https://www.example.com"));
        assert_eq!(safe_url("https://example.com/a?b=1").as_deref(), Some("https://example.com/a?b=1"));
        assert_eq!(safe_url("mailto:a@b.ch").as_deref(), Some("mailto:a@b.ch"));
        for bad in ["javascript:alert(1)", "data:text/html,x", "file:///c:/x", "https://", "exa mple.com", "localhost", "vbscript:x"] {
            assert_eq!(safe_url(bad), None, "{bad}");
        }
    }

    #[test]
    fn phone_numbers_are_normalized_to_e164() {
        assert_eq!(tel_href("+41 (0)21 123 45 67").as_deref(), Some("tel:+410211234567"));
        assert_eq!(tel_href("0041 21 123 45 67").as_deref(), Some("tel:+41211234567"));
        assert_eq!(tel_href("021 123 45 67").as_deref(), Some("tel:0211234567"));
        assert_eq!(tel_href("12"), None);
        assert_eq!(tel_href("+41 21 abc"), None);
    }

    #[test]
    fn aside_layout_puts_the_photo_left_until_the_first_separator() {
        let p = project();
        let sig = &p.signatures[0];
        let (aside, right, bottom) = split(sig);
        assert_eq!(aside.map(|b| b.kind.kind()), Some(Kind::Photo));
        assert_eq!(right.iter().map(|b| b.kind.kind()).collect::<Vec<_>>(), vec![Kind::Identity, Kind::Contact, Kind::Social]);
        assert_eq!(bottom.first().map(|b| b.kind.kind()), Some(Kind::Separator));
        let out = build(&p, sig, ImageMode::Linked, &mut ImageCache::default());
        // Photo absente : initiales, barre d'accent, mention légale sur deux colonnes.
        assert!(out.html.contains(">PN</td>"));
        assert!(out.html.contains("border-left:2px solid #C25A1C"));
        assert!(out.html.contains("colspan=\"2\""));
    }

    #[test]
    fn output_is_deterministic_and_plain_text_follows_the_blocks() {
        let p = project();
        let a = build(&p, &p.signatures[0], ImageMode::Linked, &mut ImageCache::default());
        let b = build(&p, &p.signatures[0], ImageMode::Linked, &mut ImageCache::default());
        assert_eq!(a.html, b.html);
        assert!(a.text.starts_with("[Prénom] [Nom]\n[Fonction] · [Société]\nT +41"));
        assert!(!a.text.contains("\n\n\n"));
    }

    #[test]
    fn linked_mode_reports_images_without_url_and_folder_mode_writes_files() {
        let mut p = project();
        let img = image::RgbaImage::from_pixel(20, 10, image::Rgba([0, 0, 0, 0]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        p.images.insert("logo".into(), bytes.into_inner());
        let mut logo = p.new_block(Kind::Logo, &crate::model::test_tr());
        if let BlockKind::Logo { image, .. } = &mut logo.kind {
            image.asset = Some("logo".into());
        }
        let id = logo.id;
        p.signatures[0].blocks.push(logo);
        let linked = build(&p, &p.signatures[0], ImageMode::Linked, &mut ImageCache::default());
        assert_eq!(linked.missing_urls, vec![id]);
        let folder = build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        assert_eq!(folder.files.len(), 1);
        assert!(folder.html.contains(&format!("src=\"images/image-{id}.png\"")));
        assert!(folder.html.contains("height=\"80\""));
    }

    #[test]
    fn shapes_are_colored_cells_or_images_cut_to_the_frame() {
        let mut p = project();
        let mut shape = p.new_block(Kind::Shape, &crate::model::test_tr());
        let id = shape.id;
        p.signatures[0].blocks.push(shape.clone());
        let out = build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        assert!(out.html.contains("width=\"120\" height=\"60\" bgcolor=\"#C25A1C\""));
        let img = image::RgbaImage::from_pixel(300, 300, image::Rgba([10, 10, 10, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        p.images.insert("sq".into(), bytes.into_inner());
        if let BlockKind::Shape { image, .. } = &mut shape.kind {
            image.asset = Some("sq".into());
        }
        *p.signatures[0].blocks.last_mut().unwrap() = shape;
        let out = build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        assert!(out.html.contains(&format!("src=\"images/image-{id}.png\" width=\"120\" height=\"60\"")), "{}", out.html);
    }

    #[test]
    fn free_layout_becomes_rows_of_cells_with_spacers() {
        let mut p = project();
        let sig = &mut p.signatures[0];
        sig.layout = Layout::Free;
        let at = [(0, 0), (104, 0), (104, 40), (104, 96), (0, 128), (0, 144)];
        for (b, (x, y)) in sig.blocks.iter_mut().zip(at) {
            b.pos = Some(crate::model::Pos { x, y });
        }
        let out = build(&p, &p.signatures[0], ImageMode::Linked, &mut ImageCache::default());
        // Photo (84) puis cellule d'espacement de 20 px, puis la colonne de texte (456 px).
        assert!(out.html.contains("<td width=\"20\" style=\"width:20px;font-size:0;line-height:0\">&nbsp;</td>"), "{}", out.html);
        assert!(out.html.contains("width=\"456\" style=\"width:456px;vertical-align:top\""));
        assert!(!out.html.contains("position:"), "jamais de positionnement absolu");
        assert!(out.html.contains(">PN</td>"));
    }

    #[test]
    fn block_color_and_opacity_are_baked_into_the_html() {
        let mut p = project();
        let mut t = p.new_block(Kind::Text, &crate::model::test_tr());
        t.style = crate::model::BlockStyle { color: Some(crate::model::Rgb(0, 0, 0)), opacity: 50 };
        p.signatures[0].blocks.push(t);
        let mut q = p.new_block(Kind::Qr, &crate::model::test_tr());
        if let BlockKind::Qr { content, .. } = &mut q.kind {
            *content = "tel:+41211234567".into();
        }
        let qid = q.id;
        p.signatures[0].blocks.push(q);
        let out = build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        assert!(out.html.contains("color:#808080\">[Votre slogan"), "noir à 50 % sur blanc");
        assert!(!out.html.contains("opacity"), "jamais de propriété opacity");
        assert!(out.files.iter().any(|(n, _)| *n == format!("images/qr-{qid}.png")));
        assert!(out.html.contains("href=\"tel:+41211234567\""));
        assert!(out.text.contains("tel:+41211234567"));
    }

    #[test]
    fn html_blocks_are_sanitized_at_output() {
        let mut p = project();
        let mut b = p.new_block(Kind::Html, &crate::model::test_tr());
        b.kind = BlockKind::Html { code: "<p onclick=\"x()\">Salut <b>toi</b></p>\n<script>alert(1)</script>".into() };
        p.signatures[0].blocks.push(b);
        let out = build(&p, &p.signatures[0], ImageMode::Linked, &mut ImageCache::default());
        assert!(out.html.contains("<p>Salut <b>toi</b></p>"), "{}", out.html);
        assert!(!out.html.contains("onclick") && !out.html.contains("script"));
        assert!(out.text.contains("Salut toi"));
    }

    #[test]
    fn social_links_skip_unsafe_addresses() {
        let mut p = project();
        if let BlockKind::Social { links, .. } = &mut p.signatures[0].blocks[3].kind {
            links.push(SocialLink { network: Network::X, url: "javascript:alert(1)".into() });
        }
        let out = build(&p, &p.signatures[0], ImageMode::Linked, &mut ImageCache::default());
        assert!(!out.html.contains("javascript"));
        assert_eq!(out.html.matches("title=\"").count(), 2);
    }
}
