//! Bloc « Page web » : une page d'un site montrée dans la signature.
//!
//! Les clients e-mail bloquent `iframe` et scripts : une page vivante ne peut pas être
//! intégrée. Deux rendus sûrs sont proposés :
//! - **image** : capture de la page faite sur ce poste par un navigateur sans fenêtre
//!   (Edge, Chrome ou Chromium), au format du cadre, en 2× ;
//! - **carte** : titre, description et image d'aperçu de la page (balises `og:`), mis en
//!   page dans le cadre.
//!
//! **Mise à jour automatique** : un message envoyé ne change plus, sauf ses images liées,
//! relues à chaque ouverture. Avec l'option « auto », la signature pointe vers l'image
//! publiée par le site (`og:image`, ou une adresse donnée) : quand le site la change, les
//! messages affichent la nouvelle. Le programme relit la page à l'ouverture du projet et
//! avec « Actualiser ».
//!
//! Réseau : seulement l'adresse saisie par l'utilisateur (http/https), taille limitée,
//! agent HTTP générique, rien d'autre n'est envoyé.

use std::io::Read;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

/// Taille maximale lue : page HTML, puis image d'aperçu.
const MAX_HTML: u64 = 2 * 1024 * 1024;
const MAX_IMAGE: u64 = 5 * 1024 * 1024;
/// Délai maximal d'une capture.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(40);

/// Lecture en cours : adresse demandée et résultat (fil d'arrière-plan).
pub type Job = std::sync::mpsc::Receiver<Result<(String, Fetched), Error>>;

impl Fetched {
    fn with_final(mut self, url: String) -> Self {
        if self.final_url.is_empty() {
            self.final_url = url;
        }
        self
    }
}

/// Ce que la lecture d'une page rapporte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fetched {
    pub title: String,
    pub description: String,
    /// Adresse de l'image d'aperçu publiée par le site (`og:image`), absolue.
    pub image_url: String,
    /// Image à garder dans le projet : capture, ou copie de l'image d'aperçu.
    pub image: Option<Vec<u8>>,
    /// Adresse finale de la page (après redirections), si elle est sûre.
    pub final_url: String,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    /// Adresse refusée (autre que http/https).
    BadUrl,
    Network(String),
    /// Aucun navigateur trouvé pour la capture.
    NoBrowser,
    Capture(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::BadUrl => write!(f, "url"),
            Error::Network(e) | Error::Capture(e) => write!(f, "{e}"),
            Error::NoBrowser => write!(f, "browser"),
        }
    }
}

/// Adresse http(s) acceptée, sinon `None` (domaine nu complété en https). Refusées : autres
/// schémas, identifiants dans l'adresse (`utilisateur@hôte`, souvent un leurre), caractères
/// qui pourraient sortir d'un attribut HTML.
pub fn page_url(raw: &str) -> Option<String> {
    let u = crate::html::safe_url(raw).filter(|u| u.starts_with("https://") || u.starts_with("http://"))?;
    let authority = u.split("://").nth(1).unwrap_or_default().split(['/', '?', '#']).next().unwrap_or_default();
    (!authority.is_empty() && !authority.contains('@')).then_some(u)
}

/// Texte lu sur une page, rendu inoffensif : entités décodées une fois, balises retirées,
/// caractères de contrôle et d'inversion de sens d'écriture (U+202A à U+202E, U+2066 à
/// U+2069, utilisés pour maquiller un texte) supprimés, espaces regroupés, longueur bornée.
/// Il est de plus toujours échappé à l'écriture du HTML (`html::esc`).
pub fn clean_text(raw: &str, max: usize) -> String {
    let decoded = decode_entities(raw);
    let mut out = String::with_capacity(decoded.len());
    let mut in_tag = false;
    for c in decoded.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            c if c.is_control() => out.push(' '),
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}'..='\u{200F}' | '\u{FEFF}' => {}
            c => out.push(c),
        }
    }
    clip(&out, max)
}

/// Adresse d'image lue sur une page : seulement http(s), sans identifiants ni caractères
/// dangereux, sinon vide.
fn clean_image_url(raw: &str) -> String {
    page_url(raw).filter(|u| u.len() <= 2048).unwrap_or_default()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).user_agent(&crate::app::user_agent()).build()
}

/// Lecture bornée ; renvoie aussi l'adresse finale (redirections suivies, au plus 5).
fn get(url: &str, max: u64) -> Result<(Vec<u8>, String), Error> {
    let resp = agent().get(url).call().map_err(|e| Error::Network(e.to_string()))?;
    let final_url = resp.get_url().to_string();
    let mut buf = Vec::new();
    resp.into_reader().take(max + 1).read_to_end(&mut buf).map_err(|e| Error::Network(e.to_string()))?;
    if buf.len() as u64 > max {
        return Err(Error::Network("trop volumineux".into()));
    }
    Ok((buf, final_url))
}

/// Carte : titre, description et image d'aperçu de la page.
pub fn fetch_card(raw: &str) -> Result<Fetched, Error> {
    let url = page_url(raw).ok_or(Error::BadUrl)?;
    let (bytes, final_url) = get(&url, MAX_HTML)?;
    let html = String::from_utf8_lossy(&bytes).to_string();
    // Adresse résolue (redirections) ; les adresses citées par la page sont relatives à elle.
    let base = page_url(&final_url).unwrap_or(url);
    let mut f = parse_meta(&html, &base);
    f.final_url = base;
    if !f.image_url.is_empty() {
        // Copie locale de l'aperçu (éditeur, aperçu, mode intégré) ; une image illisible est ignorée.
        f.image = get(&f.image_url, MAX_IMAGE).ok().map(|(b, _)| b).filter(|b| crate::images::decode(b).is_some());
    }
    Ok(f)
}

/// Rendu « Complète » : capture du site à la largeur du cadre (la page telle qu'elle
/// s'affiche à cette taille), qui remplit toute la case ; titre et adresse finale lus en
/// plus. L'image d'aperçu du site (`og:image`) n'est pas utilisée : elle ne montre pas la page.
pub fn fetch_full(raw: &str, w: u32, h: u32) -> Result<Fetched, Error> {
    let meta = fetch_card(raw).unwrap_or_default();
    let url = if meta.final_url.is_empty() { page_url(raw).ok_or(Error::BadUrl)? } else { meta.final_url.clone() };
    let shot = capture(&url, w, h)?;
    Ok(Fetched { image: shot.image, image_url: String::new(), ..meta }.with_final(url))
}

/// Titre, description et image d'aperçu lus dans le HTML d'une page (`og:` d'abord).
pub fn parse_meta(html: &str, base: &str) -> Fetched {
    let head = &html[..html.len().min(300_000)];
    let meta = |names: &[&str]| -> String {
        for tag in head.split('<').filter(|t| t.len() > 5 && t[..5].eq_ignore_ascii_case("meta ")) {
            let key = attr(tag, "property").or_else(|| attr(tag, "name")).unwrap_or_default().to_ascii_lowercase();
            if names.contains(&key.as_str()) {
                if let Some(v) = attr(tag, "content") {
                    return v.trim().to_string();
                }
            }
        }
        String::new()
    };
    let mut title = meta(&["og:title", "twitter:title"]);
    if title.is_empty() {
        let lower = head.to_ascii_lowercase();
        if let (Some(a), Some(b)) = (lower.find("<title"), lower.find("</title>")) {
            if let Some(gt) = head[a..b].find('>') {
                title = head[a + gt + 1..b].trim().to_string();
            }
        }
    }
    let description = meta(&["og:description", "twitter:description", "description"]);
    let image = meta(&["og:image", "og:image:url", "twitter:image"]);
    Fetched { title: clean_text(&title, 120), description: clean_text(&description, 240), image_url: clean_image_url(&absolute(&decode_entities(&image), base)), image: None, final_url: String::new() }
}

/// Valeur d'un attribut dans une balise (guillemets doubles ou simples).
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name) {
        let at = from + i;
        let rest = tag[at + name.len()..].trim_start();
        let before_ok = at == 0 || !lower.as_bytes()[at - 1].is_ascii_alphanumeric() && lower.as_bytes()[at - 1] != b'-';
        if before_ok && rest.starts_with('=') {
            let v = rest[1..].trim_start();
            let q = v.chars().next()?;
            if q == '"' || q == '\'' {
                return v[1..].find(q).map(|end| &v[1..1 + end]);
            }
            return v.split(|c: char| c.is_whitespace() || c == '>').next();
        }
        from = at + name.len();
    }
    None
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ")
}

fn clip(s: &str, max: usize) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// Adresse absolue d'une image citée par la page (seulement http/https).
fn absolute(src: &str, base: &str) -> String {
    let src = src.trim();
    if src.starts_with("https://") || src.starts_with("http://") {
        return src.to_string();
    }
    let Some(scheme_end) = base.find("://") else { return String::new() };
    let host_end = base[scheme_end + 3..].find('/').map(|i| scheme_end + 3 + i).unwrap_or(base.len());
    if let Some(rest) = src.strip_prefix("//") {
        return format!("{}//{rest}", &base[..scheme_end + 1]);
    }
    if src.starts_with('/') {
        return format!("{}{src}", &base[..host_end]);
    }
    if src.is_empty() || src.contains(':') {
        return String::new();
    }
    let dir = base[..base.rfind('/').filter(|i| *i >= host_end).unwrap_or(host_end)].to_string();
    format!("{dir}/{src}")
}

/// Navigateurs connus pour la capture, dans l'ordre d'essai.
fn browsers() -> Vec<PathBuf> {
    let mut v = Vec::new();
    #[cfg(windows)]
    for base in [std::env::var("ProgramFiles(x86)").ok(), std::env::var("ProgramFiles").ok(), std::env::var("LOCALAPPDATA").ok()].into_iter().flatten() {
        v.push(PathBuf::from(&base).join("Microsoft/Edge/Application/msedge.exe"));
        v.push(PathBuf::from(&base).join("Google/Chrome/Application/chrome.exe"));
    }
    #[cfg(not(windows))]
    for dir in std::env::var("PATH").unwrap_or_default().split(':') {
        for name in ["chromium", "chromium-browser", "google-chrome", "microsoft-edge"] {
            v.push(PathBuf::from(dir).join(name));
        }
    }
    v.into_iter().filter(|p| p.is_file()).collect()
}

/// Capture de la page à `w` × `h` px (CSS), en 2×. Dossier de profil temporaire : aucun
/// cookie ni historique du navigateur de l'utilisateur n'est utilisé.
pub fn capture(raw: &str, w: u32, h: u32) -> Result<Fetched, Error> {
    let url = page_url(raw).ok_or(Error::BadUrl)?;
    let browser = browsers().into_iter().next().ok_or(Error::NoBrowser)?;
    // Dossier propre à chaque capture : deux captures lancées l'une après l'autre (adresse
    // saisie puis rendu changé) ne se partagent jamais leurs fichiers.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rusty_signature_capture_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| Error::Capture(e.to_string()))?;
    let shot = dir.join("page.png");
    let mut child = Command::new(&browser)
        .arg("--headless=new")
        .arg("--disable-gpu")
        .arg("--hide-scrollbars")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-extensions")
        .arg("--disable-sync")
        .arg("--disable-background-networking")
        .arg("--mute-audio")
        .arg("--force-device-scale-factor=2")
        .arg(format!("--window-size={},{}", w.clamp(100, 1600), h.clamp(60, 1600)))
        .arg(format!("--user-data-dir={}", dir.join("profil").display()))
        .arg(format!("--screenshot={}", shot.display()))
        .arg(&url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| Error::Capture(e.to_string()))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > CAPTURE_TIMEOUT => {
                let _ = child.kill();
                let _ = std::fs::remove_dir_all(&dir);
                return Err(Error::Capture("délai dépassé".into()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(Error::Capture(e.to_string())),
        }
    }
    // Navigateur terminé sans image (page refusée, navigateur déjà ouvert d'une autre façon…).
    let bytes = std::fs::read(&shot).map_err(|_| Error::Capture("le navigateur n'a pas produit de capture".into()));
    let _ = std::fs::remove_dir_all(&dir);
    let bytes = bytes?;
    crate::images::decode(&bytes).ok_or_else(|| Error::Capture("image".into()))?;
    // Titre et description en plus, si la page répond (sinon la capture suffit).
    let meta = fetch_card(&url).unwrap_or_default();
    Ok(Fetched { image: Some(bytes), ..meta })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_tags_are_read_and_urls_made_absolute() {
        let html = r#"<html><head><title>Accueil &amp; services</title>
            <meta property="og:description" content="Outils   portables">
            <meta content='/img/apercu.png' property='og:image'></head></html>"#;
        let f = parse_meta(html, "https://example.com/fr/page");
        assert_eq!(f.title, "Accueil & services");
        assert_eq!(f.description, "Outils portables");
        assert_eq!(f.image_url, "https://example.com/img/apercu.png");
        assert_eq!(absolute("a.png", "https://example.com/fr/page"), "https://example.com/fr/a.png");
        assert_eq!(absolute("//cdn.example.com/x.png", "https://example.com/"), "https://cdn.example.com/x.png");
        assert_eq!(absolute("javascript:alert(1)", "https://example.com/"), "");
    }

    #[test]
    fn hostile_pages_cannot_inject_code() {
        let html = r#"<head><title>"><script>alert(1)</script>Bonjour</title>
            <meta property="og:description" content="&lt;img src=x onerror=alert(1)&gt;Texte&#8238;cod">
            <meta property="og:image" content="javascript:alert(1)"></head>"#;
        let f = parse_meta(html, "https://example.com/");
        assert!(!f.title.contains('<') && !f.title.contains("script>"), "{}", f.title);
        assert!(f.title.ends_with("Bonjour"));
        assert!(!f.description.contains('<') && !f.description.contains("onerror"), "{}", f.description);
        assert!(f.image_url.is_empty(), "schéma refusé");
        assert_eq!(clean_text("a\u{202E}b\u{0007}c", 10), "ab c");
        // Échappé de toute façon à l'écriture.
        assert_eq!(crate::html::esc("\"><b>"), "&quot;&gt;&lt;b&gt;");
        let f = parse_meta(r#"<meta property="og:image" content="https://user:pw@evil.example/x.png">"#, "https://example.com/");
        assert!(f.image_url.is_empty(), "identifiants dans l'adresse refusés");
        let f = parse_meta(r#"<meta property="og:image" content="https://cdn.example.com/a&quot;onerror=x.png">"#, "https://example.com/");
        assert!(f.image_url.is_empty(), "guillemet dans l'adresse refusé : {}", f.image_url);
    }

    #[test]
    fn only_web_addresses_are_fetched() {
        assert!(page_url("https://user@example.com").is_none());
        assert_eq!(page_url("example.com").as_deref(), Some("https://example.com"));
        assert!(page_url("file:///c:/x").is_none());
        assert!(page_url("mailto:a@b.ch").is_none());
        assert_eq!(fetch_card("javascript:alert(1)"), Err(Error::BadUrl));
        assert!(clip(&"a".repeat(300), 10).chars().count() == 10);
    }

    /// Navigateur réel : deux captures en même temps aboutissent toutes les deux.
    #[test]
    #[ignore]
    fn two_captures_at_once_do_not_collide() {
        let a = std::thread::spawn(|| capture("https://example.com", 400, 200));
        let b = std::thread::spawn(|| capture("https://example.com", 300, 120));
        assert!(a.join().unwrap().is_ok());
        assert!(b.join().unwrap().is_ok());
    }

    /// Réseau réel : lecture de la carte d'une page publique.
    #[test]
    #[ignore]
    fn reads_a_real_page() {
        let f = fetch_card("https://www.rust-lang.org").unwrap();
        assert!(!f.title.is_empty());
    }
}
