//! Modèles de signature : points de départ prêts à remplir (bouton « + » des onglets,
//! Bibliothèque). Chaque modèle fabrique ses blocs avec les textes du pack de langue et se
//! termine par la mention « Créée avec Rusty Suite », que l'on peut retirer comme tout bloc.
//!
//! Pour ajouter un modèle : une entrée dans [`ALL`] (clé du nom, clé de la description,
//! fonction qui fabrique la signature) et ses deux textes dans les 7 langues.

use crate::model::{Background, Block, BlockKind, Kind, Layout, Pos, Project, Rgb, Shape, Tr, DEFAULT_GAP};

/// Signature fabriquée par un modèle.
pub struct Built {
    pub layout: Layout,
    pub blocks: Vec<Block>,
    pub padding: u16,
    pub gap: u16,
    pub background: Background,
}

impl Built {
    fn new(layout: Layout, blocks: Vec<Block>) -> Self {
        Built { layout, blocks, padding: 0, gap: DEFAULT_GAP, background: Background::None }
    }
}

pub struct Template {
    /// Clé du nom (« Classique »…).
    pub name: &'static str,
    /// Clé d'une phrase de description.
    pub about: &'static str,
    pub build: fn(&mut Project, Tr) -> Built,
}

/// Modèle de la signature d'exemple d'un nouveau projet.
pub const DEFAULT: usize = 0;

pub const ALL: &[Template] = &[
    Template { name: "templates.classic", about: "templates.classic_about", build: classic },
    Template { name: "templates.minimal", about: "templates.minimal_about", build: minimal },
    Template { name: "templates.business", about: "templates.business_about", build: business },
    Template { name: "templates.card", about: "templates.card_about", build: card },
    Template { name: "templates.modern", about: "templates.modern_about", build: modern },
    Template { name: "templates.promo", about: "templates.promo_about", build: promo },
];

/// Ajoute au projet une signature faite du modèle `index` ; renvoie son indice.
pub fn add(p: &mut Project, index: usize, t: Tr) -> usize {
    let tpl = &ALL[index.min(ALL.len() - 1)];
    let built = (tpl.build)(p, t);
    // La signature d'exemple d'un nouveau projet porte un nom générique.
    let name = if p.signatures.is_empty() && index == DEFAULT { t("sample.signature_name") } else { t(tpl.name) };
    let i = p.push_signature(&name, built.layout, built.blocks);
    let s = &mut p.signatures[i];
    s.padding = built.padding;
    s.gap = built.gap;
    s.background = built.background;
    i
}

fn blocks(p: &mut Project, t: Tr, kinds: &[Kind]) -> Vec<Block> {
    let mut v: Vec<Block> = kinds.iter().map(|k| p.new_block(*k, t)).collect();
    v.push(p.credit_block(t));
    v
}

/// Blocs posés aux positions données (disposition libre).
fn placed(p: &mut Project, t: Tr, items: &[(Kind, u16, u16)]) -> Vec<Block> {
    items
        .iter()
        .map(|(k, x, y)| {
            let mut b = p.new_block(*k, t);
            b.pos = Some(Pos { x: *x, y: *y });
            b
        })
        .collect()
}

/// Photo à gauche, identité, coordonnées et réseaux à droite, mention légale dessous.
fn classic(p: &mut Project, t: Tr) -> Built {
    Built::new(Layout::Aside, blocks(p, t, &[Kind::Photo, Kind::Identity, Kind::Contact, Kind::Social, Kind::Separator, Kind::Legal]))
}

/// Texte seul, serré : nom, coordonnées.
fn minimal(p: &mut Project, t: Tr) -> Built {
    Built { gap: 6, ..Built::new(Layout::Stacked, blocks(p, t, &[Kind::Identity, Kind::Contact])) }
}

/// Logo à gauche, coordonnées, bannière et mention légale.
fn business(p: &mut Project, t: Tr) -> Built {
    Built::new(Layout::Aside, blocks(p, t, &[Kind::Logo, Kind::Identity, Kind::Contact, Kind::Separator, Kind::Banner, Kind::Legal]))
}

/// Carte de visite : texte à gauche, code QR à droite, sur un fond clair avec marge.
fn card(p: &mut Project, t: Tr) -> Built {
    let mut v = placed(p, t, &[(Kind::Identity, 0, 0), (Kind::Contact, 0, 48), (Kind::Qr, 432, 0)]);
    let mut credit = p.credit_block(t);
    credit.pos = Some(Pos { x: 0, y: 120 });
    v.push(credit);
    Built { padding: 16, background: Background::Color(Rgb(0xF6, 0xF7, 0xF9)), ..Built::new(Layout::Free, v) }
}

/// Barre d'accent verticale (forme) et texte décalé, disposition libre.
fn modern(p: &mut Project, t: Tr) -> Built {
    let accent = p.theme.accent;
    let mut v = placed(p, t, &[(Kind::Shape, 0, 0), (Kind::Identity, 16, 0), (Kind::Contact, 16, 48), (Kind::Social, 16, 112)]);
    if let BlockKind::Shape { shape, width, height, fill, .. } = &mut v[0].kind {
        *shape = Shape::Square;
        *width = 4;
        *height = 136;
        *fill = accent;
    }
    let mut credit = p.credit_block(t);
    credit.pos = Some(Pos { x: 16, y: 144 });
    v.push(credit);
    Built::new(Layout::Free, v)
}

/// Appel à l'action : bouton et bannière sous les coordonnées.
fn promo(p: &mut Project, t: Tr) -> Built {
    Built::new(Layout::Stacked, blocks(p, t, &[Kind::Identity, Kind::Contact, Kind::Button, Kind::Banner]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::{build, ImageCache, ImageMode};

    #[test]
    fn every_template_builds_a_clean_signature_with_the_credit_line() {
        let t = crate::model::test_tr();
        for i in 0..ALL.len() {
            let mut p = Project::default();
            let s = add(&mut p, i, &t);
            let sig = &p.signatures[s];
            assert!(!sig.blocks.is_empty());
            let out = build(&p, sig, ImageMode::Linked, &mut ImageCache::default());
            assert!(out.html.contains("href=\"https://rusty-suite.com\""), "modèle {i}");
            assert!(!out.html.contains("sample."), "clé non traduite dans le modèle {i}");
            let problems: Vec<_> = crate::checks::run(&p, sig, None, &mut ImageCache::default()).into_iter().filter(|c| c.level == crate::checks::Level::Error).collect();
            assert!(problems.is_empty(), "modèle {i} : {problems:?}");
        }
    }
}
