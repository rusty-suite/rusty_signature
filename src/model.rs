//! Modèle d'un projet de signatures (maquettes, fiche 08) : thème, signatures, blocs et
//! références d'images. Tout est sérialisable (TOML) ; les images d'origine sont stockées à
//! côté, dans le dossier du projet (voir `project`).
//!
//! Les couleurs et polices de ce module appartiennent à la **signature** de l'utilisateur,
//! pas à l'interface : elles ne passent jamais par `rusty_ui::theme`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Traduction d'une clé de texte (`Lang::t`) : les contenus d'exemple et les noms par
/// défaut viennent du pack de langue, jamais du code.
pub type Tr<'a> = &'a dyn Fn(&str) -> String;

/// Lien de la mention « Créée avec Rusty Suite ».
pub const SUITE_URL: &str = "https://rusty-suite.com";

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

    pub const WHITE: Rgb = Rgb(0xFF, 0xFF, 0xFF);

    /// Couleur vue à travers une opacité de `opacity` % sur le fond `bg` (les clients
    /// e-mail ignorent `opacity` : la transparence est calculée d'avance).
    pub fn blend(self, bg: Rgb, opacity: u8) -> Rgb {
        let a = opacity.min(100) as u32;
        let mix = |c: u8, b: u8| ((c as u32 * a + b as u32 * (100 - a) + 50) / 100) as u8;
        Rgb(mix(self.0, bg.0), mix(self.1, bg.1), mix(self.2, bg.2))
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
    /// Chaque bloc à sa position (`Block::pos`), posée à la souris sur une grille ; le HTML
    /// la traduit en lignes et cellules de tableau (voir `layout`).
    Free,
}

/// Façon dont un bloc change de taille aux poignées.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resize {
    /// Largeur seule (la hauteur suit les proportions de l'image).
    Width,
    /// Carré (photo, code QR, pastilles).
    Square,
    /// Largeur et hauteur libres (forme).
    Both,
}

/// Pas de la grille de placement (px).
pub const GRID: u16 = 8;

/// Position d'un bloc dans la disposition libre (px depuis le coin haut gauche).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pos {
    pub x: u16,
    pub y: u16,
}

impl Pos {
    /// Position posée à la souris, calée sur la grille et gardée dans la largeur.
    pub fn snapped(x: f32, y: f32, width: u16) -> Pos {
        let snap = |v: f32| ((v.max(0.0) / GRID as f32).round() as u32 * GRID as u32).min(u16::MAX as u32) as u16;
        Pos { x: snap(x).min(width.saturating_sub(GRID)), y: snap(y) }
    }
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
    /// Marge intérieure autour de la signature (px ; 0 : aucune).
    #[serde(default)]
    pub padding: u16,
    /// Espace entre deux blocs (px).
    #[serde(default = "default_gap")]
    pub gap: u16,
    /// Fond : transparent (celui du message), couleur ou image.
    #[serde(default)]
    pub background: Background,
}

/// Espace par défaut entre deux blocs (px).
pub const DEFAULT_GAP: u16 = 10;
pub const MAX_PADDING: u16 = 48;
pub const MAX_GAP: u16 = 40;

fn default_gap() -> u16 {
    DEFAULT_GAP
}

fn yes() -> bool {
    true
}

/// Fond de la signature.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Background {
    /// Transparent : le fond du message (clair ou sombre) apparaît.
    #[default]
    None,
    Color(Rgb),
    /// Image qui couvre la signature ; `fallback` : couleur des clients qui n'affichent pas
    /// les images de fond (Outlook classique).
    Image { image: ImageRef, fallback: Rgb },
}

/// Un bloc de la signature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: u64,
    /// Bloc verrouillé dans un modèle d'équipe (phase ultérieure, gardé dans le format).
    #[serde(default)]
    pub locked: bool,
    /// Position dans la disposition libre (absente : placé à la suite).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<Pos>,
    /// Apparence propre au bloc (clic droit ou panneau) : couleur et opacité.
    #[serde(default, skip_serializing_if = "BlockStyle::is_default")]
    pub style: BlockStyle,
    pub kind: BlockKind,
}

/// Apparence d'un bloc : couleur principale (remplace celle du thème) et opacité.
///
/// Couleur principale selon le bloc : texte (identité, coordonnées, texte, mention), fond
/// des pastilles (réseaux), du bouton, de la pastille d'initiales, filet du séparateur,
/// modules du code QR. Une forme garde sa propre couleur de remplissage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockStyle {
    #[serde(default)]
    pub color: Option<Rgb>,
    /// Opacité en % (100 : opaque). Couleurs mélangées au fond blanc ; images en PNG
    /// semi-transparent.
    #[serde(default = "full_opacity")]
    pub opacity: u8,
}

fn full_opacity() -> u8 {
    100
}

impl Default for BlockStyle {
    fn default() -> Self {
        BlockStyle { color: None, opacity: 100 }
    }
}

impl BlockStyle {
    pub const MIN_OPACITY: u8 = 10;

    pub fn is_default(&self) -> bool {
        *self == BlockStyle::default()
    }

    /// Couleur principale du bloc (choisie, sinon `theme`), avec l'opacité.
    pub fn primary(&self, theme: Rgb) -> Rgb {
        self.fade(self.color.unwrap_or(theme))
    }

    /// Couleur secondaire du bloc (celle du thème), avec l'opacité.
    pub fn fade(&self, c: Rgb) -> Rgb {
        c.blend(Rgb::WHITE, self.opacity.clamp(Self::MIN_OPACITY, 100))
    }
}

/// Alignement d'un bloc de texte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    pub fn css(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
        }
    }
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
    /// Forme libre (rectangle, arrondi, rond / ellipse) : couleur de remplissage, ou image
    /// déposée dedans, recadrée pour remplir la forme puis découpée à sa forme.
    Shape { shape: Shape, width: u16, height: u16, fill: Rgb, image: ImageRef, link: String },
    /// Texte libre (slogan, horaires, citation…), lien facultatif.
    Text { text: String, size: u8, bold: bool, align: Align, link: String },
    /// Code QR (site, e-mail, téléphone…), produit sur ce poste ; `url` : copie hébergée
    /// facultative pour les clients qui bloquent les images intégrées.
    Qr { content: String, size: u16, url: String },
    /// Page d'un site : capture (image) ou carte (titre, description, aperçu), dans un cadre
    /// `width` × `height`. `live` : l'image vient du site à chaque ouverture du message
    /// (adresse `image.url`), elle suit donc les changements du site.
    Web {
        url: String,
        mode: WebMode,
        width: u16,
        height: u16,
        live: bool,
        image: ImageRef,
        title: String,
        description: String,
        /// Rendu « Complète » : ligne de légende (titre · site) sous l'image.
        #[serde(default = "yes")]
        caption: bool,
    },
    /// Code HTML collé ou écrit à la main ; nettoyé par liste blanche (`code::sanitize`) à
    /// l'entrée et à la génération du message.
    Html { code: String },
}

/// Rendu d'un bloc Page web.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebMode {
    /// Capture de la page.
    #[default]
    Image,
    /// Carte : aperçu, titre, description.
    Card,
    /// Complète : l'image de la page remplit tout le cadre (légende facultative dessous).
    Full,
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
    Shape,
    Text,
    Qr,
    Web,
    Html,
}

impl Kind {
    /// Ordre de la palette d'insertion (fiche 01).
    pub const ALL: [Kind; 14] = [Kind::Identity, Kind::Contact, Kind::Text, Kind::Logo, Kind::Photo, Kind::Social, Kind::Separator, Kind::Banner, Kind::Button, Kind::Legal, Kind::Shape, Kind::Qr, Kind::Web, Kind::Html];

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
            Kind::Shape => "blocks.shape",
            Kind::Text => "blocks.text",
            Kind::Qr => "blocks.qr",
            Kind::Web => "blocks.web",
            Kind::Html => "blocks.html",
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
            Kind::Shape => ph::SHAPES,
            Kind::Text => ph::TEXT_T,
            Kind::Qr => ph::QR_CODE,
            Kind::Web => ph::GLOBE_SIMPLE,
            Kind::Html => ph::CODE,
        }
    }

    /// Contenu d'exemple d'un nouveau bloc (textes du pack de langue, entre crochets à remplacer).
    pub fn sample(self, t: Tr) -> BlockKind {
        match self {
            Kind::Identity => BlockKind::Identity { first: t("sample.first_name"), last: t("sample.last_name"), job: t("sample.job"), department: String::new(), company: t("sample.company") },
            Kind::Contact => BlockKind::Contact {
                phone: "+41 00 000 00 00".into(),
                mobile: String::new(),
                email: t("sample.email"),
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
            Kind::Button => BlockKind::Button { text: t("sample.button"), link: "https://www.example.com".into() },
            Kind::Legal => BlockKind::Legal { text: t("sample.legal"), size: 10 },
            Kind::Text => BlockKind::Text { text: t("sample.text"), size: 13, bold: false, align: Align::Left, link: String::new() },
            Kind::Html => BlockKind::Html { code: format!("<p>{}</p>", crate::html::esc(&t("sample.html"))) },
            Kind::Web => BlockKind::Web { url: "https://www.example.com".into(), mode: WebMode::Card, width: 360, height: 96, live: false, image: ImageRef::default(), title: String::new(), description: String::new(), caption: false },
            Kind::Qr => BlockKind::Qr { content: "https://www.example.com".into(), size: 80, url: String::new() },
            Kind::Shape => BlockKind::Shape { shape: Shape::Rounded, width: 120, height: 60, fill: Rgb(0xC2, 0x5A, 0x1C), image: ImageRef::default(), link: String::new() },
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
            BlockKind::Shape { .. } => Kind::Shape,
            BlockKind::Text { .. } => Kind::Text,
            BlockKind::Qr { .. } => Kind::Qr,
            BlockKind::Web { .. } => Kind::Web,
            BlockKind::Html { .. } => Kind::Html,
        }
    }

    /// Image du bloc, s'il en a une.
    pub fn image(&self) -> Option<&ImageRef> {
        match self {
            BlockKind::Logo { image, .. } | BlockKind::Photo { image, .. } | BlockKind::Banner { image, .. } | BlockKind::Shape { image, .. } | BlockKind::Web { image, .. } => Some(image),
            _ => None,
        }
    }

    pub fn image_mut(&mut self) -> Option<&mut ImageRef> {
        match self {
            BlockKind::Logo { image, .. } | BlockKind::Photo { image, .. } | BlockKind::Banner { image, .. } | BlockKind::Shape { image, .. } | BlockKind::Web { image, .. } => Some(image),
            _ => None,
        }
    }

    /// Taille réglable aux poignées : (largeur, hauteur) en px et façon de la changer.
    pub fn size(&self) -> Option<(u16, u16, Resize)> {
        match self {
            BlockKind::Logo { width, .. } | BlockKind::Banner { width, .. } => Some((*width, 0, Resize::Width)),
            BlockKind::Photo { size, .. } | BlockKind::Qr { size, .. } => Some((*size, *size, Resize::Square)),
            BlockKind::Social { size, .. } => Some((*size, *size, Resize::Square)),
            BlockKind::Shape { width, height, .. } | BlockKind::Web { width, height, .. } => Some((*width, *height, Resize::Both)),
            _ => None,
        }
    }

    /// Applique une taille venue des poignées (bornée à ce que le bloc accepte).
    pub fn set_size(&mut self, w: u16, h: u16) {
        match self {
            BlockKind::Logo { width, .. } | BlockKind::Banner { width, .. } => *width = w.clamp(16, MAX_WIDTH),
            BlockKind::Photo { size, .. } => *size = w.max(h).clamp(32, 160),
            BlockKind::Qr { size, .. } => *size = w.max(h).clamp(48, 240),
            BlockKind::Social { size, .. } => *size = w.max(h).clamp(14, 40),
            BlockKind::Shape { width, height, .. } => {
                *width = w.clamp(4, MAX_WIDTH);
                *height = h.clamp(4, 400);
            }
            BlockKind::Web { width, height, .. } => {
                *width = w.clamp(120, MAX_WIDTH);
                *height = h.clamp(48, 400);
            }
            _ => {}
        }
    }

    /// Le bloc peut se placer à gauche dans la disposition Aside.
    pub fn is_aside(&self) -> bool {
        matches!(self, BlockKind::Photo { .. } | BlockKind::Logo { .. } | BlockKind::Shape { .. })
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

/// Projet vide (aucune signature) ; `Project::new` crée le projet d'exemple.
impl Default for Project {
    fn default() -> Self {
        Project { version: FORMAT_VERSION, theme: Theme::default(), signatures: Vec::new(), next_id: 1, images: BTreeMap::new() }
    }
}

impl Project {
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    /// Projet d'exemple : une signature faite du premier modèle.
    pub fn new(t: Tr) -> Self {
        let mut p = Project::default();
        crate::templates::add(&mut p, crate::templates::DEFAULT, t);
        p
    }

    /// Nouveau bloc d'exemple.
    pub fn new_block(&mut self, kind: Kind, t: Tr) -> Block {
        Block { id: self.new_id(), locked: false, pos: None, style: BlockStyle::default(), kind: kind.sample(t) }
    }

    /// Mention « Créée avec Rusty Suite » (bloc de texte discret, lien vers le site).
    pub fn credit_block(&mut self, t: Tr) -> Block {
        let muted = self.theme.muted;
        let mut b = self.new_block(Kind::Text, t);
        b.kind = BlockKind::Text { text: t("sample.credit"), size: 10, bold: false, align: Align::Left, link: SUITE_URL.into() };
        b.style.color = Some(muted);
        b
    }

    /// Ajoute une signature avec les blocs d'exemple donnés ; renvoie son indice (tests).
    #[cfg(test)]
    pub fn add_signature(&mut self, name: &str, kinds: &[Kind], t: Tr) -> usize {
        let blocks = kinds.iter().map(|k| self.new_block(*k, t)).collect();
        self.push_signature(name, Layout::Aside, blocks)
    }

    /// Ajoute une signature faite des blocs donnés ; renvoie son indice.
    pub fn push_signature(&mut self, name: &str, layout: Layout, blocks: Vec<Block>) -> usize {
        let id = self.new_id();
        self.signatures.push(Signature { id, name: name.into(), width: DEFAULT_WIDTH, layout, accent_bar: true, blocks, padding: 0, gap: DEFAULT_GAP, background: Background::None });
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

/// Traducteur des tests : textes du pack français intégré.
#[cfg(test)]
pub fn test_tr() -> impl Fn(&str) -> String {
    let lang = crate::lang::load(&std::env::temp_dir().join("rusty_signature_test_tr"), "FR_fr");
    move |k: &str| lang.t(k)
}

/// Projet d'exemple des tests.
#[cfg(test)]
pub fn test_project() -> Project {
    Project::new(&test_tr())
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
    fn opacity_blends_with_white() {
        let c = Rgb(0, 0, 0);
        assert_eq!(c.blend(Rgb::WHITE, 100), c);
        assert_eq!(c.blend(Rgb::WHITE, 0), Rgb::WHITE);
        assert_eq!(c.blend(Rgb::WHITE, 50), Rgb(128, 128, 128));
        let st = BlockStyle { color: Some(Rgb(200, 0, 0)), opacity: 100 };
        assert_eq!(st.primary(Rgb(1, 2, 3)), Rgb(200, 0, 0));
        assert_eq!(BlockStyle::default().primary(Rgb(1, 2, 3)), Rgb(1, 2, 3));
    }

    #[test]
    fn positions_snap_to_the_grid_inside_the_width() {
        assert_eq!(Pos::snapped(13.0, 20.0, 560), Pos { x: 16, y: 24 });
        assert_eq!(Pos::snapped(-40.0, -1.0, 560), Pos { x: 0, y: 0 });
        assert_eq!(Pos::snapped(900.0, 5.0, 560), Pos { x: 552, y: 8 });
    }

    #[test]
    fn default_project_has_unique_ids() {
        let mut p = test_project();
        let ids: Vec<u64> = p.signatures[0].blocks.iter().map(|b| b.id).collect();
        let mut sorted = ids.clone();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len());
        p.signatures[0].blocks[1].id = p.signatures[0].blocks[0].id;
        p.repair_ids();
        assert_ne!(p.signatures[0].blocks[0].id, p.signatures[0].blocks[1].id);
    }
}
