//! Modèle d'un projet de signatures (maquettes, fiche 08) : thème, signatures, blocs et
//! références d'images. Tout est sérialisable (TOML) ; les images d'origine sont stockées à
//! côté, dans le dossier du projet (voir `project`).
//!
//! Les couleurs et polices de ce module appartiennent à la **signature** de l'utilisateur,
//! pas à l'interface : elles ne passent jamais par `rusty_ui::theme`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Version du format du projet (champ `version` de `projet.toml`).
pub const FORMAT_VERSION: u32 = 1;
/// Largeur par défaut d'une signature (px) ; 600 au plus (fiche 07).
pub const DEFAULT_WIDTH: u16 = 560;
pub const MAX_WIDTH: u16 = 600;

/// Couleur `#RRGGBB` de la signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    pub fn parse(s: &str) -> Option<Self> {
        let h = s.trim().strip_prefix('#')?;
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        Some(Rgb(v(0)?, v(2)?, v(4)?))
    }

    pub fn color32(self) -> egui::Color32 {
        egui::Color32::from_rgb(self.0, self.1, self.2)
    }

    /// Luminance relative (WCAG), pour les contrastes du vérificateur.
    pub fn luminance(self) -> f32 {
        let c = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.039_28 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * c(self.0) + 0.7152 * c(self.1) + 0.0722 * c(self.2)
    }
}

impl From<Rgb> for String {
    fn from(c: Rgb) -> Self {
        c.hex()
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        Rgb::parse(&s).ok_or_else(|| format!("couleur invalide : {s}"))
    }
}

/// Piles de polices sûres partout (fiche 02) : la première est affichée si le destinataire
/// l'a, sinon la suivante… la dernière est toujours une famille générique.
pub const SAFE_FONTS: &[(&str, &[&str])] = &[
    ("Arial", &["Arial", "Helvetica", "sans-serif"]),
    ("Verdana", &["Verdana", "Geneva", "sans-serif"]),
    ("Tahoma", &["Tahoma", "Verdana", "sans-serif"]),
    ("Trebuchet MS", &["Trebuchet MS", "Arial", "sans-serif"]),
    ("Georgia", &["Georgia", "Times New Roman", "serif"]),
    ("Times New Roman", &["Times New Roman", "Times", "serif"]),
    ("Courier New", &["Courier New", "Courier", "monospace"]),
];

/// Thème de la signature : couleurs et police appliquées à tous les blocs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    /// Texte principal (nom, coordonnées).
    pub text: Rgb,
    /// Texte secondaire (fonction, mention légale).
    pub muted: Rgb,
    /// Accent (préfixes, barre, bouton).
    pub accent: Rgb,
    /// Pile de polices (`font-family`), la première est la police voulue.
    pub fonts: Vec<String>,
    /// Taille du texte courant (px).
    pub size: u8,
}

impl Default for Theme {
    fn default() -> Self {
        Theme { text: Rgb(0x1F, 0x2A, 0x44), muted: Rgb(0x6B, 0x72, 0x80), accent: Rgb(0xC2, 0x5A, 0x1C), fonts: SAFE_FONTS[0].1.iter().map(|s| s.to_string()).collect(), size: 13 }
    }
}

impl Theme {
    /// Valeur CSS `font-family` (noms à espaces entre apostrophes).
    pub fn font_family(&self) -> String {
        // Seuls lettres, chiffres, espaces et tirets : un nom de police ne peut pas sortir
        // de la propriété CSS (guillemets, `;`, `:`…).
        let clean = |f: &String| f.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect::<String>().trim().to_string();
        self.fonts
            .iter()
            .map(clean)
            .filter(|f| !f.is_empty())
            .map(|f| if f.contains(' ') { format!("'{f}'") } else { f })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// La pile se termine par une famille générique (sinon aucun repli n'est garanti).
    pub fn has_generic_fallback(&self) -> bool {
        self.fonts.last().is_some_and(|f| matches!(f.as_str(), "sans-serif" | "serif" | "monospace"))
    }
}

/// Disposition d'une signature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// Blocs empilés.
    Stacked,
    /// Photo ou logo du premier bloc à gauche ; les blocs suivants à droite jusqu'au premier
    /// séparateur, puis le reste en pleine largeur (planche 01). Empilé sur mobile.
    #[default]
    Aside,
}

/// Une signature (un onglet de l'éditeur).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signature {
    pub id: u64,
    pub name: String,
    pub width: u16,
    #[serde(default)]
    pub layout: Layout,
    /// Barre verticale de la couleur d'accent entre l'image et le texte (disposition Aside).
    #[serde(default = "yes")]
    pub accent_bar: bool,
    #[serde(default)]
    pub blocks: Vec<Block>,
}

fn yes() -> bool {
    true
}

/// Un bloc de la signature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    /// Bloc verrouillé dans un modèle d'équipe (phase ultérieure, gardé dans le format).
    #[serde(default)]
    pub locked: bool,
    pub kind: BlockKind,
}

/// Préfixe des lignes de coordonnées.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prefixes {
    /// T, M, @, W, A.
    #[default]
    Letter,
    /// Aucun préfixe.
    None,
}

/// Forme de la photo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shape {
    #[default]
    Round,
    Rounded,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeparatorStyle {
    #[default]
    Line,
    Space,
}

/// Réseau social : libellé court affiché dans la pastille (pas d'image à héberger : la
/// pastille est une cellule de tableau colorée, lisible dans tous les clients).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Network {
    LinkedIn,
    GitHub,
    X,
    Facebook,
    Instagram,
    YouTube,
    Mastodon,
    Website,
}

impl Network {
    pub const ALL: [Network; 8] = [Network::LinkedIn, Network::GitHub, Network::X, Network::Facebook, Network::Instagram, Network::YouTube, Network::Mastodon, Network::Website];

    pub fn badge(self) -> &'static str {
        match self {
            Network::LinkedIn => "in",
            Network::GitHub => "GH",
            Network::X => "X",
            Network::Facebook => "f",
            Network::Instagram => "IG",
            Network::YouTube => "YT",
            Network::Mastodon => "M",
            Network::Website => "www",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Network::LinkedIn => "LinkedIn",
            Network::GitHub => "GitHub",
            Network::X => "X",
            Network::Facebook => "Facebook",
            Network::Instagram => "Instagram",
            Network::YouTube => "YouTube",
            Network::Mastodon => "Mastodon",
            Network::Website => "Web",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocialLink {
    pub network: Network,
    pub url: String,
}

/// Image d'un bloc : fichier d'origine stocké dans le projet (`asset`) et/ou adresse
/// `https://` d'une copie hébergée (`url`, utilisée par les clients qui bloquent les images
/// intégrées, comme Gmail).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ImageRef {
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub alt: String,
}

impl ImageRef {
    pub fn is_empty(&self) -> bool {
        self.asset.is_none() && self.url.trim().is_empty()
    }
}

/// Contenu d'un bloc (fiche 01, « Champs par bloc »).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BlockKind {
    Identity { first: String, last: String, job: String, department: String, company: String },
    Contact { phone: String, mobile: String, email: String, website: String, address: String, prefixes: Prefixes, links: bool },
    Logo { image: ImageRef, link: String, width: u16 },
    Photo { image: ImageRef, shape: Shape, size: u16 },
    Social { links: Vec<SocialLink>, size: u16 },
    Separator { style: SeparatorStyle, thickness: u8 },
    Banner { image: ImageRef, link: String, width: u16 },
    Button { text: String, link: String },
    Legal { text: String, size: u8 },
}

/// Genre d'un bloc, sans contenu : palette d'insertion, libellés, icônes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Identity,
    Contact,
    Logo,
    Photo,
    Social,
    Separator,
    Banner,
    Button,
    Legal,
}

impl Kind {
    /// Ordre de la palette d'insertion (fiche 01).
    pub const ALL: [Kind; 9] = [Kind::Identity, Kind::Contact, Kind::Logo, Kind::Photo, Kind::Social, Kind::Separator, Kind::Banner, Kind::Button, Kind::Legal];

    /// Clé du nom complet (plan, titre du panneau).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Identity => "blocks.identity",
            Kind::Contact => "blocks.contact",
            Kind::Logo => "blocks.logo",
            Kind::Photo => "blocks.photo",
            Kind::Social => "blocks.social",
            Kind::Separator => "blocks.separator",
            Kind::Banner => "blocks.banner",
            Kind::Button => "blocks.button",
            Kind::Legal => "blocks.legal",
        }
    }

    /// Clé du nom court (palette en grille).
    pub fn short_key(self) -> &'static str {
        match self {
            Kind::Social => "blocks.social_short",
            Kind::Legal => "blocks.legal_short",
            other => other.key(),
        }
    }

    pub fn icon(self) -> &'static str {
        use rusty_ui::icons::phosphor as ph;
        match self {
            Kind::Identity => ph::USER,
            Kind::Contact => ph::ADDRESS_BOOK,
            Kind::Logo => ph::IMAGE,
            Kind::Photo => ph::USER_CIRCLE,
            Kind::Social => ph::SHARE_NETWORK,
            Kind::Separator => ph::MINUS,
            Kind::Banner => ph::IMAGE_SQUARE,
            Kind::Button => ph::CURSOR_CLICK,
            Kind::Legal => ph::SHIELD,
        }
    }

    /// Contenu d'exemple d'un nouveau bloc (textes entre crochets à remplacer).
    pub fn sample(self) -> BlockKind {
        match self {
            Kind::Identity => BlockKind::Identity { first: "[Prénom]".into(), last: "[Nom]".into(), job: "[Fonction]".into(), department: String::new(), company: "[Société]".into() },
            Kind::Contact => BlockKind::Contact {
                phone: "+41 00 000 00 00".into(),
                mobile: String::new(),
                email: "prenom.nom@example.com".into(),
                website: "www.example.com".into(),
                address: String::new(),
                prefixes: Prefixes::Letter,
                links: true,
            },
            Kind::Logo => BlockKind::Logo { image: ImageRef::default(), link: String::new(), width: 160 },
            Kind::Photo => BlockKind::Photo { image: ImageRef::default(), shape: Shape::Round, size: 84 },
            Kind::Social => BlockKind::Social {
                links: vec![SocialLink { network: Network::LinkedIn, url: "https://www.linkedin.com/".into() }, SocialLink { network: Network::GitHub, url: "https://github.com/".into() }],
                size: 20,
            },
            Kind::Separator => BlockKind::Separator { style: SeparatorStyle::Line, thickness: 1 },
            Kind::Banner => BlockKind::Banner { image: ImageRef::default(), link: String::new(), width: 560 },
            Kind::Button => BlockKind::Button { text: "[Prendre rendez-vous]".into(), link: "https://www.example.com".into() },
            Kind::Legal => BlockKind::Legal {
                text: "Ce message et ses pièces jointes sont confidentiels et réservés à leurs destinataires. Si vous l'avez reçu par erreur, merci d'en informer l'expéditeur et de le supprimer.".into(),
                size: 10,
            },
        }
    }
}

impl BlockKind {
    pub fn kind(&self) -> Kind {
        match self {
            BlockKind::Identity { .. } => Kind::Identity,
            BlockKind::Contact { .. } => Kind::Contact,
            BlockKind::Logo { .. } => Kind::Logo,
            BlockKind::Photo { .. } => Kind::Photo,
            BlockKind::Social { .. } => Kind::Social,
            BlockKind::Separator { .. } => Kind::Separator,
            BlockKind::Banner { .. } => Kind::Banner,
            BlockKind::Button { .. } => Kind::Button,
            BlockKind::Legal { .. } => Kind::Legal,
        }
    }

    /// Image du bloc, s'il en a une.
    pub fn image(&self) -> Option<&ImageRef> {
        match self {
            BlockKind::Logo { image, .. } | BlockKind::Photo { image, .. } | BlockKind::Banner { image, .. } => Some(image),
            _ => None,
        }
    }

    pub fn image_mut(&mut self) -> Option<&mut ImageRef> {
        match self {
            BlockKind::Logo { image, .. } | BlockKind::Photo { image, .. } | BlockKind::Banner { image, .. } => Some(image),
            _ => None,
        }
    }

    /// Le bloc peut se placer à gauche dans la disposition Aside.
    pub fn is_aside(&self) -> bool {
        matches!(self, BlockKind::Photo { .. } | BlockKind::Logo { .. })
    }
}

/// Un projet : plusieurs signatures qui partagent un thème et des images.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub signatures: Vec<Signature>,
    /// Prochain identifiant libre (blocs, signatures).
    #[serde(default)]
    pub next_id: u64,
    /// Images d'origine (identifiant → octets), lues et écrites par `project` ; jamais dans
    /// le TOML.
    #[serde(skip)]
    pub images: BTreeMap<String, Vec<u8>>,
}

impl Default for Project {
    fn default() -> Self {
        let mut p = Project { version: FORMAT_VERSION, theme: Theme::default(), signatures: Vec::new(), next_id: 1, images: BTreeMap::new() };
        p.add_signature("Signature principale", &[Kind::Photo, Kind::Identity, Kind::Contact, Kind::Social, Kind::Separator, Kind::Legal]);
        p
    }
}

impl Project {
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    /// Nouveau bloc d'exemple.
    pub fn new_block(&mut self, kind: Kind) -> Block {
        Block { id: self.new_id(), locked: false, kind: kind.sample() }
    }

    /// Ajoute une signature avec les blocs d'exemple donnés ; renvoie son indice.
    pub fn add_signature(&mut self, name: &str, kinds: &[Kind]) -> usize {
        let blocks = kinds.iter().map(|k| self.new_block(*k)).collect();
        let id = self.new_id();
        self.signatures.push(Signature { id, name: name.into(), width: DEFAULT_WIDTH, layout: Layout::Aside, accent_bar: true, blocks });
        self.signatures.len() - 1
    }

    /// Les identifiants restent uniques après une lecture (fichier modifié à la main).
    pub fn repair_ids(&mut self) {
        let max = self.signatures.iter().flat_map(|s| std::iter::once(s.id).chain(s.blocks.iter().map(|b| b.id))).max().unwrap_or(0);
        self.next_id = self.next_id.max(max + 1);
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..self.signatures.len() {
            for j in 0..self.signatures[i].blocks.len() {
                let id = self.signatures[i].blocks[j].id;
                if id == 0 || !seen.insert(id) {
                    let fresh = self.new_id();
                    seen.insert(fresh);
                    self.signatures[i].blocks[j].id = fresh;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_round_trip_and_reject_garbage() {
        assert_eq!(Rgb::parse("#1f2a44"), Some(Rgb(0x1F, 0x2A, 0x44)));
        assert_eq!(Rgb(0x1F, 0x2A, 0x44).hex(), "#1F2A44");
        for bad in ["", "#12345", "1F2A44", "#GGGGGG", "#1F2A44;x"] {
            assert_eq!(Rgb::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn font_family_quotes_names_and_strips_css() {
        let t = Theme { fonts: vec!["Trebuchet MS".into(), "Arial;color:red".into(), "sans-serif".into()], ..Default::default() };
        assert_eq!(t.font_family(), "'Trebuchet MS', Arialcolorred, sans-serif");
        assert!(t.has_generic_fallback());
    }

    #[test]
    fn default_project_has_unique_ids() {
        let mut p = Project::default();
        let ids: Vec<u64> = p.signatures[0].blocks.iter().map(|b| b.id).collect();
        let mut sorted = ids.clone();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len());
        p.signatures[0].blocks[1].id = p.signatures[0].blocks[0].id;
        p.repair_ids();
        assert_ne!(p.signatures[0].blocks[0].id, p.signatures[0].blocks[1].id);
    }
}
