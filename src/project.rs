//! Fichier projet `.rssig` (maquettes, fiche 08) : un **dossier lisible** et versionnable.
//!
//! ```text
//! nom.rssig/
//! ├── projet.toml          # version, thème, ordre des signatures
//! ├── signatures/<id>.toml # blocs et réglages d'une signature
//! └── images/originaux/    # fichiers d'origine, jamais modifiés
//! ```
//!
//! Les rendus (images 2×, HTML) sont recalculés, jamais stockés. Les noms de fichiers lus
//! dans le projet sont vérifiés : un projet modifié à la main ne peut pas faire lire ou
//! écrire en dehors de son dossier.

use crate::model::{Project, Signature, Theme, FORMAT_VERSION};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "rssig";
const MAIN: &str = "projet.toml";
const SIGNATURES: &str = "signatures";
const ORIGINALS: &str = "images/originaux";

/// `projet.toml`.
#[derive(Serialize, Deserialize)]
struct Header {
    version: u32,
    #[serde(default)]
    theme: Theme,
    #[serde(default)]
    next_id: u64,
    /// Ordre des onglets (identifiants des signatures).
    #[serde(default)]
    signatures: Vec<u64>,
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Format(String),
    /// Projet écrit par une version plus récente du programme.
    TooNew(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Format(e) => write!(f, "{e}"),
            Error::TooNew(v) => write!(f, "format {v}"),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Nom d'image accepté : lettres minuscules, chiffres, `-`, `_` et un point d'extension.
pub fn valid_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c))
        && name.matches('.').count() == 1
}

/// Écrit `bytes` sans jamais laisser un fichier à moitié écrit (fichier temporaire puis
/// renommage).
fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp~");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

pub fn save(project: &Project, dir: &Path) -> Result<(), Error> {
    let header = Header { version: FORMAT_VERSION, theme: project.theme.clone(), next_id: project.next_id, signatures: project.signatures.iter().map(|s| s.id).collect() };
    let text = toml::to_string_pretty(&header).map_err(|e| Error::Format(e.to_string()))?;
    write_atomic(&dir.join(MAIN), text.as_bytes())?;
    let sig_dir = dir.join(SIGNATURES);
    for s in &project.signatures {
        let text = toml::to_string_pretty(s).map_err(|e| Error::Format(e.to_string()))?;
        write_atomic(&sig_dir.join(format!("{}.toml", s.id)), text.as_bytes())?;
    }
    let img_dir = dir.join(ORIGINALS);
    for (name, bytes) in &project.images {
        if !valid_asset_name(name) {
            continue;
        }
        let path = img_dir.join(name);
        // Les originaux ne changent jamais : inutile de les réécrire.
        if !path.exists() {
            write_atomic(&path, bytes)?;
        }
    }
    // Signatures supprimées et images plus utilisées : seuls les fichiers que le programme
    // a lui-même écrits (noms valides) sont retirés.
    let keep_sigs: Vec<String> = project.signatures.iter().map(|s| format!("{}.toml", s.id)).collect();
    remove_others(&sig_dir, |n| n.ends_with(".toml") && !keep_sigs.iter().any(|k| k == n))?;
    remove_others(&img_dir, |n| valid_asset_name(n) && !project.images.contains_key(n))?;
    Ok(())
}

fn remove_others(dir: &Path, remove: impl Fn(&str) -> bool) -> std::io::Result<()> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Ok(()) };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if e.path().is_file() && remove(&name) {
            std::fs::remove_file(e.path())?;
        }
    }
    Ok(())
}

pub fn load(dir: &Path) -> Result<Project, Error> {
    let text = std::fs::read_to_string(dir.join(MAIN))?;
    let header: Header = toml::from_str(&text).map_err(|e| Error::Format(e.to_string()))?;
    if header.version > FORMAT_VERSION {
        return Err(Error::TooNew(header.version));
    }
    let mut p = Project { version: FORMAT_VERSION, theme: header.theme, signatures: Vec::new(), next_id: header.next_id, images: Default::default() };
    for id in header.signatures {
        let path = dir.join(SIGNATURES).join(format!("{id}.toml"));
        let text = std::fs::read_to_string(&path)?;
        let s: Signature = toml::from_str(&text).map_err(|e| Error::Format(format!("{} : {e}", path.display())))?;
        p.signatures.push(s);
    }
    // Images citées par les blocs, et seulement celles-ci.
    let wanted: Vec<String> = p.signatures.iter().flat_map(|s| s.blocks.iter()).filter_map(|b| b.kind.image().and_then(|i| i.asset.clone())).collect();
    for name in wanted {
        if !valid_asset_name(&name) || p.images.contains_key(&name) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(dir.join(ORIGINALS).join(&name)) {
            p.images.insert(name, bytes);
        }
    }
    if p.signatures.is_empty() {
        // Projet sans signature (fichier modifié à la main) : une signature vide.
        p.push_signature("Signature", crate::model::Layout::Stacked, Vec::new());
    }
    p.repair_ids();
    Ok(p)
}

/// Ajoute une image au projet ; renvoie son nom. Refuse ce qui n'est pas une image lisible.
pub fn import_image(project: &mut Project, path: &Path) -> Result<String, Error> {
    let bytes = std::fs::read(path)?;
    if bytes.len() > crate::images::MAX_IMPORT_BYTES {
        return Err(Error::Format("taille".into()));
    }
    add_image(project, bytes)
}

pub fn add_image(project: &mut Project, bytes: Vec<u8>) -> Result<String, Error> {
    let format = image::guess_format(&bytes).map_err(|e| Error::Format(e.to_string()))?;
    crate::images::decode(&bytes).ok_or_else(|| Error::Format("image".into()))?;
    let ext = format.extensions_str().first().copied().unwrap_or("img");
    // Même fichier déjà importé : on le réutilise.
    if let Some((name, _)) = project.images.iter().find(|(_, b)| **b == bytes) {
        return Ok(name.clone());
    }
    let name = format!("img-{}.{ext}", project.new_id());
    project.images.insert(name.clone(), bytes);
    Ok(name)
}

/// Retire du projet les images qu'aucun bloc n'utilise plus.
pub fn prune_images(project: &mut Project) -> Vec<String> {
    let used: std::collections::BTreeSet<String> = project.signatures.iter().flat_map(|s| s.blocks.iter()).filter_map(|b| b.kind.image().and_then(|i| i.asset.clone())).collect();
    let gone: Vec<String> = project.images.keys().filter(|k| !used.contains(*k)).cloned().collect();
    for k in &gone {
        project.images.remove(k);
    }
    gone
}

/// Dossier du projet par défaut, dans le dossier de données portable.
pub fn default_path(work_dir: &Path) -> PathBuf {
    work_dir.join(format!("signatures.{EXTENSION}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BlockKind, Kind};

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rusty_signature_test_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn png() -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::new(4, 4)).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn project_round_trips_with_images() {
        let dir = temp("roundtrip");
        let mut p = crate::model::test_project();
        let name = add_image(&mut p, png()).unwrap();
        assert_eq!(add_image(&mut p, png()).unwrap(), name, "même image réutilisée");
        let mut logo = p.new_block(Kind::Logo, &crate::model::test_tr());
        if let BlockKind::Logo { image, .. } = &mut logo.kind {
            image.asset = Some(name.clone());
        }
        p.signatures[0].blocks.push(logo);
        p.add_signature("Réponse courte", &[Kind::Identity], &crate::model::test_tr());
        save(&p, &dir).unwrap();
        let back = load(&dir).unwrap();
        assert_eq!(back.signatures, p.signatures);
        assert_eq!(back.theme, p.theme);
        assert_eq!(back.images.get(&name), p.images.get(&name));

        // Signature supprimée et image plus utilisée : fichiers retirés au prochain enregistrement.
        let mut p2 = back;
        p2.signatures.truncate(1);
        p2.signatures[0].blocks.retain(|b| b.kind.kind() != Kind::Logo);
        assert_eq!(prune_images(&mut p2), vec![name.clone()]);
        save(&p2, &dir).unwrap();
        assert!(!dir.join(ORIGINALS).join(&name).exists());
        assert_eq!(std::fs::read_dir(dir.join(SIGNATURES)).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hostile_asset_names_are_ignored() {
        for bad in ["../x.png", "a/b.png", "..png", "x", "a.b.png", "A.PNG", "c:x.png", ""] {
            assert!(!valid_asset_name(bad), "{bad}");
        }
        assert!(valid_asset_name("img-12.png"));
        let dir = temp("hostile");
        let mut p = crate::model::test_project();
        let mut logo = p.new_block(Kind::Logo, &crate::model::test_tr());
        if let BlockKind::Logo { image, .. } = &mut logo.kind {
            image.asset = Some("../../secret.png".into());
        }
        p.signatures[0].blocks.push(logo);
        save(&p, &dir).unwrap();
        assert!(load(&dir).unwrap().images.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn newer_format_and_non_images_are_refused() {
        let dir = temp("newer");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MAIN), "version = 99\n").unwrap();
        assert!(matches!(load(&dir), Err(Error::TooNew(99))));
        let mut p = crate::model::test_project();
        assert!(add_image(&mut p, b"<svg></svg>".to_vec()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
