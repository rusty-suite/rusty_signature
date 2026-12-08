//! Disposition libre : chaque bloc est posé à la souris (`Block::pos`, calé sur la grille).
//!
//! Les clients e-mail ignorent le positionnement absolu (`position:absolute` est retiré par
//! Gmail et Outlook) : la disposition libre est donc traduite en **lignes de tableau**. Les
//! blocs qui se chevauchent verticalement forment une ligne ; dans une ligne, les blocs
//! alignés (même x, à quelques pixels près) forment une colonne où ils s'empilent ; chaque
//! colonne est une cellule précédée d'une cellule d'espacement (son x). Un bloc qui en
//! chevauche un autre ne peut pas être reproduit dans un tableau : il est décalé (à droite
//! ou dessous) et le vérificateur le signale.
//!
//! Le même calcul sert à l'éditeur (largeur de chaque bloc) et au HTML (lignes, cellules).

use crate::html;
use crate::model::{Block, BlockKind, Pos, Signature, Theme};

/// Largeur minimale d'une cellule de texte (px).
pub const MIN_CELL: u32 = 24;

/// Un bloc placé : position effective (après décalage éventuel), largeur de sa cellule et
/// hauteur estimée.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub id: u64,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Une colonne d'une ligne : blocs empilés dans la même cellule.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub x: u32,
    pub w: u32,
    pub items: Vec<Placed>,
}

/// Une ligne du tableau : blocs qui se chevauchent verticalement, en colonnes.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub top: u32,
    pub bottom: u32,
    pub columns: Vec<Column>,
}

impl Row {
    pub fn items(&self) -> impl Iterator<Item = &Placed> {
        self.columns.iter().flat_map(|c| c.items.iter())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Free {
    pub rows: Vec<Row>,
    /// Blocs décalés (à droite ou dessous) parce qu'ils chevauchaient un voisin.
    pub overlaps: Vec<u64>,
}

/// Écart en x sous lequel deux blocs sont dans la même colonne (px).
pub const ALIGN: u32 = 16;

/// Largeur propre d'un bloc qui ne s'étend pas (images, pastilles, bouton, forme), ou
/// `None` pour un bloc de texte qui prend la place disponible.
pub fn natural_width(kind: &BlockKind, column: u32, theme: &Theme) -> Option<u32> {
    match kind {
        BlockKind::Logo { .. } | BlockKind::Banner { .. } | BlockKind::Photo { .. } | BlockKind::Shape { .. } => html::image_geometry(kind, column).map(|(w, _)| w),
        BlockKind::Social { links, size } => Some((links.len() as u32 * ((*size as u32).clamp(14, 40) + 14)).max(MIN_CELL)),
        BlockKind::Button { text, .. } => Some(text.chars().count() as u32 * theme.size as u32 * 6 / 10 + 32),
        BlockKind::Qr { size, .. } => Some((*size as u32).clamp(48, column.max(48))),
        BlockKind::Web { width, .. } => Some((*width as u32).clamp(120, column.max(120))),
        _ => None,
    }
}

/// Hauteur estimée d'un bloc de texte à la largeur `w` (lignes × interligne de 1,4).
pub fn text_height(kind: &BlockKind, w: u32, theme: &Theme) -> u32 {
    let size = theme.size as u32;
    let line = |px: u32| px * 14 / 10;
    // Nombre de lignes d'un texte coupé à la largeur (largeur moyenne d'un caractère : 0,55 em).
    let lines = |text: &str, px: u32| ((text.chars().count() as u32 * px * 55 / 100) / w.max(1) + 1).max(1);
    match kind {
        BlockKind::Identity { first, last, job, department, company } => {
            let name = u32::from(!(first.trim().is_empty() && last.trim().is_empty())) * line(size + 5);
            let sub = u32::from(![job, department, company].iter().all(|s| s.trim().is_empty())) * line(size);
            name + sub
        }
        BlockKind::Contact { phone, mobile, email, website, address, .. } => [phone, mobile, email, website, address].iter().filter(|v| !v.trim().is_empty()).count() as u32 * line(size),
        BlockKind::Social { size, .. } => (*size as u32).clamp(14, 40),
        BlockKind::Separator { thickness, style } => match style {
            crate::model::SeparatorStyle::Line => (*thickness as u32).clamp(1, 4),
            crate::model::SeparatorStyle::Space => 12,
        },
        BlockKind::Button { .. } => line(size) + 16,
        BlockKind::Legal { text, size } => lines(text, *size as u32) * line(*size as u32),
        BlockKind::Text { text, size, .. } => text.lines().map(|l| lines(l, *size as u32)).sum::<u32>().max(1) * line(*size as u32),
        BlockKind::Qr { size, .. } => (*size as u32).clamp(48, 600),
        BlockKind::Html { code } => crate::code::visible_text(code).lines().map(|l| lines(l, size)).sum::<u32>().max(1) * line(size),
        BlockKind::Web { height, mode, caption, .. } => (*height as u32).clamp(48, 400) + if *mode == crate::model::WebMode::Full && *caption { 22 } else { 0 },
        // Images : taille connue du bloc (la hauteur réelle d'un logo est fournie par
        // l'appelant de `free` quand l'image est chargée).
        BlockKind::Photo { size, .. } => (*size as u32).clamp(16, 400),
        BlockKind::Shape { height, .. } => (*height as u32).clamp(4, 400),
        BlockKind::Logo { width, .. } => (*width as u32).min(w) / 3,
        BlockKind::Banner { width, .. } => (*width as u32).min(w) / 4,
    }
}

/// Positions de départ : celles des blocs, puis les blocs sans position empilés dessous.
pub fn positions(sig: &Signature, theme: &Theme) -> Vec<(u64, Pos)> {
    let mut out = Vec::new();
    let mut bottom = 0u32;
    for b in sig.blocks.iter() {
        if let Some(p) = b.pos {
            let w = (sig.width as u32).saturating_sub(p.x as u32);
            bottom = bottom.max(p.y as u32 + text_height(&b.kind, w, theme));
        }
    }
    for b in &sig.blocks {
        match b.pos {
            Some(p) => out.push((b.id, p)),
            None => {
                let y = if bottom == 0 { 0 } else { bottom + sig.gap as u32 };
                out.push((b.id, Pos { x: 0, y: y.min(u16::MAX as u32) as u16 }));
                bottom = y + text_height(&b.kind, sig.width as u32, theme);
            }
        }
    }
    out
}

/// Calcule les lignes de la disposition libre. `height(bloc, largeur)` donne la hauteur
/// d'un bloc d'image (rendu réel) ; les blocs de texte sont estimés.
pub fn free(sig: &Signature, theme: &Theme, mut image_height: impl FnMut(&Block, u32) -> Option<u32>) -> Free {
    let width = sig.width.min(crate::model::MAX_WIDTH) as u32;
    let by_id = |id: u64| sig.blocks.iter().find(|b| b.id == id);
    let mut items: Vec<(&Block, Pos)> = positions(sig, theme).into_iter().filter_map(|(id, p)| by_id(id).map(|b| (b, p))).collect();
    items.sort_by_key(|(b, p)| (p.y, p.x, b.id));

    // Hauteur provisoire (largeur maximale) pour regrouper en lignes.
    let mut est = |b: &Block, x: u32, w: u32| -> u32 {
        let natural = natural_width(&b.kind, width.saturating_sub(x).max(MIN_CELL), theme);
        image_height(b, natural.unwrap_or(w)).unwrap_or_else(|| text_height(&b.kind, natural.unwrap_or(w), theme))
    };
    let mut groups: Vec<Vec<(&Block, Pos)>> = Vec::new();
    let mut group_bottom = 0u32;
    for (b, p) in items {
        let h = est(b, p.x as u32, width.saturating_sub(p.x as u32));
        match groups.last_mut() {
            Some(g) if (p.y as u32) < group_bottom => {
                g.push((b, p));
                group_bottom = group_bottom.max(p.y as u32 + h);
            }
            _ => {
                groups.push(vec![(b, p)]);
                group_bottom = p.y as u32 + h;
            }
        }
    }

    let mut out = Free::default();
    for mut g in groups {
        g.sort_by_key(|(b, p)| (p.x, p.y, b.id));
        let top = g.iter().map(|(_, p)| p.y as u32).min().unwrap_or(0);
        // Colonnes : un bloc rejoint la colonne en cours s'il est aligné avec elle.
        let mut cols: Vec<(u32, Vec<(&Block, Pos)>)> = Vec::new();
        for (b, p) in g {
            match cols.last_mut() {
                Some((x, items)) if (p.x as u32) < *x + ALIGN => items.push((b, p)),
                _ => cols.push((p.x as u32, vec![(b, p)])),
            }
        }
        let mut row = Row { top, bottom: top, columns: Vec::new() };
        let mut cursor = 0u32;
        for i in 0..cols.len() {
            let (cx, ref items) = cols[i];
            let mut x = cx;
            if x < cursor {
                out.overlaps.extend(items.iter().map(|(b, _)| b.id));
                x = cursor;
            }
            let room = width.saturating_sub(x).max(MIN_CELL);
            let next = cols.get(i + 1).map(|(nx, _)| *nx).filter(|nx| *nx > x);
            let naturals: Vec<Option<u32>> = items.iter().map(|(b, _)| natural_width(&b.kind, room, theme)).collect();
            // Texte : jusqu'à la colonne suivante, sinon jusqu'au bord ; sinon la plus large image.
            let w = if naturals.iter().any(Option::is_none) {
                next.map(|nx| nx - x).unwrap_or(room).clamp(MIN_CELL.min(room), room)
            } else {
                naturals.iter().flatten().copied().max().unwrap_or(MIN_CELL).min(room)
            };
            let mut col = Column { x, w, items: Vec::new() };
            let mut bottom = top;
            let mut sorted = items.clone();
            sorted.sort_by_key(|(b, p)| (p.y, b.id));
            for (b, p) in sorted.iter() {
                let natural = natural_width(&b.kind, room, theme);
                let y = p.y as u32;
                let iw = natural.map(|n| n.min(w)).unwrap_or(w);
                let h = image_height(b, iw).unwrap_or_else(|| text_height(&b.kind, iw, theme));
                // Dans une cellule, les blocs s'empilent : un léger recouvrement (hauteurs
                // estimées) disparaît tout seul ; seul un bloc posé sur la moitié haute du
                // précédent est signalé.
                if let Some(prev) = col.items.last() {
                    if y < prev.y + prev.h / 2 {
                        out.overlaps.push(b.id);
                    }
                }
                col.items.push(Placed { id: b.id, x, y, w: iw, h });
                bottom = bottom.max(y + h);
            }
            row.bottom = row.bottom.max(bottom);
            cursor = x + w;
            row.columns.push(col);
        }
        out.rows.push(row);
    }
    out
}

/// Position d'un nouveau bloc en disposition libre : sous le bloc le plus bas.
pub fn below_all(sig: &Signature, theme: &Theme) -> Pos {
    let f = free(sig, theme, |_, _| None);
    let bottom = f.rows.iter().map(|r| r.bottom).max().map(|b| b + sig.gap as u32).unwrap_or(0);
    Pos::snapped(0.0, bottom as f32, sig.width)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Kind, Layout, Project};

    fn free_sig() -> (Project, Signature) {
        let mut p = crate::model::test_project();
        let mut sig = p.signatures[0].clone();
        sig.layout = Layout::Free;
        // Photo à gauche, identité et coordonnées à droite, mention dessous.
        let at = [(0, 0), (104, 0), (104, 32), (104, 80), (0, 120), (0, 136)];
        for (b, (x, y)) in sig.blocks.iter_mut().zip(at) {
            b.pos = Some(Pos { x, y });
        }
        let _ = p.new_id();
        (p, sig)
    }

    #[test]
    fn blocks_side_by_side_share_a_row() {
        let (p, sig) = free_sig();
        let f = free(&sig, &p.theme, |_, _| None);
        let first = &f.rows[0];
        // Photo seule à gauche, identité / coordonnées / réseaux empilés à droite.
        assert_eq!(first.columns.len(), 2);
        assert_eq!(first.columns[1].x, 104);
        assert_eq!(first.columns[1].items.len(), 3);
        assert_eq!(first.columns[1].w, 560 - 104, "le texte va jusqu'au bord");
        assert!(f.overlaps.is_empty(), "{:?}", f.overlaps);
        // Trois lignes posées, puis la mention « Créée avec Rusty Suite » (sans position) dessous.
        assert_eq!(f.rows.len(), 4);
    }

    #[test]
    fn overlapping_blocks_are_pushed_right_and_reported() {
        let mut p = crate::model::test_project();
        let a = p.new_block(Kind::Shape, &crate::model::test_tr());
        let b = p.new_block(Kind::Shape, &crate::model::test_tr());
        let mut sig = p.signatures[0].clone();
        sig.layout = Layout::Free;
        let (ida, idb) = (a.id, b.id);
        sig.blocks = vec![Block { pos: Some(Pos { x: 0, y: 0 }), ..a }, Block { pos: Some(Pos { x: 40, y: 8 }), ..b }];
        let f = free(&sig, &p.theme, |_, _| None);
        assert_eq!(f.rows.len(), 1);
        assert_eq!(f.rows[0].columns[1].x, 120, "poussée après la première forme (120 px)");
        assert_eq!(f.overlaps, vec![idb]);
        assert_ne!(ida, idb);
    }

    #[test]
    fn blocks_without_position_go_below() {
        let (p, mut sig) = free_sig();
        sig.blocks[5].pos = None;
        let pos = positions(&sig, &p.theme);
        let last = pos.iter().find(|(id, _)| *id == sig.blocks[5].id).unwrap().1;
        assert!(last.y > 120 && last.x == 0, "{last:?}");
        assert!(below_all(&sig, &p.theme).y > last.y);
    }
}
