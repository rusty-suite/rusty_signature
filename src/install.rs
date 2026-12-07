//! Destinations d'installation (maquettes, fiche 05) : copier la signature en texte riche,
//! enregistrer un fichier pour Thunderbird, exporter un dossier HTML. Chaque destination
//! dit ce qu'elle fait, ses étapes et le mode d'image qu'elle accepte.

use crate::html::{self, ImageMode, Output};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Destination {
    #[default]
    Copy,
    /// Outlook classique (Windows) : fichiers écrits dans son dossier des signatures.
    OutlookClassic,
    NewOutlook,
    Gmail,
    Thunderbird,
    AppleMail,
    HtmlFile,
}

/// Action d'une destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Presse-papiers (HTML + texte brut).
    Copy,
    /// Un fichier `.html` autonome (images intégrées).
    SaveFile,
    /// Un dossier : `signature.html`, `signature.txt`, `images/`.
    ExportFolder,
    /// Dossier des signatures d'Outlook classique : `.htm`, `.rtf`, `.txt`, `_files/`.
    InstallOutlook,
}

impl Destination {
    pub const ALL: [Destination; 7] = [Destination::Copy, Destination::OutlookClassic, Destination::NewOutlook, Destination::Gmail, Destination::Thunderbird, Destination::AppleMail, Destination::HtmlFile];

    /// Destinations proposées sur ce système (Outlook classique n'existe que sous Windows :
    /// masquée ailleurs, pas grisée — charte 13, § 4).
    pub fn available() -> Vec<Destination> {
        Destination::ALL.into_iter().filter(|d| cfg!(windows) || *d != Destination::OutlookClassic).collect()
    }

    pub fn key(self) -> &'static str {
        match self {
            Destination::Copy => "install.copy",
            Destination::OutlookClassic => "install.outlook",
            Destination::NewOutlook => "install.new_outlook",
            Destination::Gmail => "install.gmail",
            Destination::Thunderbird => "install.thunderbird",
            Destination::AppleMail => "install.apple",
            Destination::HtmlFile => "install.html",
        }
    }

    pub fn intro_key(self) -> &'static str {
        match self {
            Destination::Copy => "install.intro_copy",
            Destination::OutlookClassic => "install.intro_outlook",
            Destination::NewOutlook => "install.intro_new_outlook",
            Destination::Gmail => "install.intro_gmail",
            Destination::Thunderbird => "install.intro_thunderbird",
            Destination::AppleMail => "install.intro_apple",
            Destination::HtmlFile => "install.intro_html",
        }
    }

    /// Étapes numérotées (clés de texte).
    pub fn steps(self) -> &'static [&'static str] {
        match self {
            Destination::Copy => &["install.step_copy_1", "install.step_copy_2"],
            Destination::OutlookClassic => &["install.step_outlook_1", "install.step_outlook_2", "install.step_outlook_3"],
            Destination::NewOutlook => &["install.step_copy_1", "install.step_new_outlook_2", "install.step_paste_3"],
            Destination::Gmail => &["install.step_copy_1", "install.step_gmail_2", "install.step_paste_3"],
            Destination::Thunderbird => &["install.step_thunderbird_1", "install.step_thunderbird_2", "install.step_thunderbird_3"],
            Destination::AppleMail => &["install.step_copy_1", "install.step_apple_2", "install.step_apple_3"],
            Destination::HtmlFile => &["install.step_html_1", "install.step_html_2"],
        }
    }

    pub fn action(self) -> Action {
        match self {
            Destination::Thunderbird => Action::SaveFile,
            Destination::HtmlFile => Action::ExportFolder,
            Destination::OutlookClassic => Action::InstallOutlook,
            _ => Action::Copy,
        }
    }

    pub fn action_key(self) -> &'static str {
        match self.action() {
            Action::Copy => "install.action_copy",
            Action::SaveFile => "install.action_save_file",
            Action::ExportFolder => "install.action_export",
            Action::InstallOutlook => "install.action_outlook",
        }
    }

    /// Modes d'image proposés, le premier par défaut. Gmail impose les images liées.
    pub fn image_modes(self) -> &'static [ImageMode] {
        match self {
            Destination::Gmail => &[ImageMode::Linked],
            Destination::Copy | Destination::NewOutlook | Destination::AppleMail => &[ImageMode::Linked, ImageMode::Embedded],
            Destination::Thunderbird => &[ImageMode::Embedded, ImageMode::Linked],
            // Outlook classique : images dans le dossier `<nom>_files` à côté du `.htm`.
            Destination::OutlookClassic => &[ImageMode::Folder, ImageMode::Linked],
            Destination::HtmlFile => &[ImageMode::Folder, ImageMode::Embedded, ImageMode::Linked],
        }
    }

    /// Client e-mail correspondant (vérifications propres à ce client).
    pub fn client(self) -> Option<crate::clients::Client> {
        use crate::clients::Client;
        match self {
            Destination::NewOutlook => Some(Client::NewOutlook),
            Destination::OutlookClassic => Some(Client::OutlookClassic),
            Destination::Gmail => Some(Client::Gmail),
            Destination::Thunderbird => Some(Client::Thunderbird),
            Destination::AppleMail => Some(Client::AppleMail),
            Destination::Copy | Destination::HtmlFile => None,
        }
    }
}

pub fn image_mode_key(m: ImageMode) -> &'static str {
    match m {
        ImageMode::Embedded => "install.images_embedded",
        ImageMode::Linked => "install.images_linked",
        ImageMode::Folder => "install.images_folder",
    }
}

/// Copie en texte riche : les clients collent le HTML, les autres le texte brut.
pub fn copy(out: &Output) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_html(&out.html, Some(&out.text)).map_err(|e| e.to_string())
}

/// Fichier `.html` autonome (Thunderbird : « Apposer la signature depuis un fichier »).
pub fn save_file(path: &Path, title: &str, out: &Output) -> std::io::Result<()> {
    std::fs::write(path, html::document(title, &out.html))
}

/// Dossier d'export : `signature.html`, `signature.txt` et les images à côté.
pub fn export_folder(dir: &Path, title: &str, out: &Output) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("signature.html"), html::document(title, &out.html))?;
    std::fs::write(dir.join("signature.txt"), &out.text)?;
    for (rel, bytes) in &out.files {
        // Chemins produits par le générateur (`images/image-<id>.<ext>`), jamais saisis.
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)?;
    }
    Ok(())
}

/// Nom de fichier d'une signature pour Outlook : lettres, chiffres, espaces, `-` et `_`
/// (les autres caractères ne passent pas dans un nom de fichier ou dans Outlook).
pub fn outlook_name(name: &str) -> String {
    let clean: String = name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let clean = clean.trim().chars().take(64).collect::<String>();
    if clean.is_empty() { "Rusty Signature".into() } else { clean }
}

/// Dossier des signatures d'Outlook classique (`%APPDATA%\Microsoft\Signatures`).
pub fn outlook_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("Microsoft").join("Signatures"))
}

/// Outlook classique est ouvert (il relit ses signatures au démarrage seulement, et peut
/// réécrire les fichiers en se fermant).
pub fn outlook_running() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Sans fenêtre de console.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new("tasklist").args(["/FI", "IMAGENAME eq OUTLOOK.EXE", "/NH"]).creation_flags(CREATE_NO_WINDOW).output() {
            return String::from_utf8_lossy(&out.stdout).to_ascii_uppercase().contains("OUTLOOK.EXE");
        }
    }
    false
}

/// Écrit la signature pour Outlook classique dans `dir` : `<nom>.htm` (images dans
/// `<nom>_files/`), `<nom>.txt` et `<nom>.rtf`. `out` vient de `html::build` en mode
/// `Folder` (chemins `images/…`), réécrits vers le dossier propre à la signature.
pub fn install_outlook(dir: &Path, name: &str, out: &Output) -> std::io::Result<std::path::PathBuf> {
    let name = outlook_name(name);
    let files_dir = format!("{name}_files");
    // Adresse relative du dossier d'images dans le HTML (espaces encodés).
    let href = files_dir.replace(' ', "%20");
    std::fs::create_dir_all(dir.join(&files_dir))?;
    let html = out.html.replace("src=\"images/", &format!("src=\"{href}/")).replace("background=\"images/", &format!("background=\"{href}/")).replace("url(images/", &format!("url({href}/"));
    std::fs::write(dir.join(format!("{name}.htm")), html::document(&name, &html))?;
    std::fs::write(dir.join(format!("{name}.txt")), &out.text)?;
    std::fs::write(dir.join(format!("{name}.rtf")), rtf(&out.text))?;
    for (rel, bytes) in &out.files {
        let file = rel.trim_start_matches("images/");
        // Noms produits par le générateur (`image-<id>.<ext>`), jamais saisis.
        if file.contains(['/', '\\']) || file.starts_with('.') {
            continue;
        }
        std::fs::write(dir.join(&files_dir).join(file), bytes)?;
    }
    Ok(dir.join(format!("{name}.htm")))
}

/// Version RTF (messages au format texte enrichi d'Outlook) : le texte brut, caractères
/// non ASCII en `\uN?`.
pub fn rtf(text: &str) -> String {
    let mut s = String::from("{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Arial;}}\\f0\\fs20 ");
    for c in text.chars() {
        match c {
            '\\' => s.push_str("\\\\"),
            '{' => s.push_str("\\{"),
            '}' => s.push_str("\\}"),
            '\n' => s.push_str("\\par\n"),
            c if c.is_ascii() && !c.is_control() => s.push(c),
            c if c.is_control() => {}
            c => {
                // RTF : entier signé 16 bits par unité UTF-16.
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    s.push_str(&format!("\\u{}?", *u as i16));
                }
            }
        }
    }
    s.push('}');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::ImageCache;

    #[test]
    fn every_destination_has_steps_and_a_default_image_mode() {
        for d in Destination::ALL {
            assert!(!d.steps().is_empty());
            assert!(!d.image_modes().is_empty());
        }
        assert_eq!(Destination::Gmail.image_modes(), &[ImageMode::Linked]);
    }

    #[test]
    fn outlook_files_are_written_next_to_each_other() {
        let dir = std::env::temp_dir().join(format!("rusty_signature_outlook_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = crate::model::test_project();
        let img = image::RgbaImage::from_pixel(10, 10, image::Rgba([1, 2, 3, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        p.images.insert("a.png".into(), bytes.into_inner());
        if let Some(i) = p.signatures[0].blocks[0].kind.image_mut() {
            i.asset = Some("a.png".into());
        }
        let out = html::build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        let htm = install_outlook(&dir, "Signature <principale>/é", &out).unwrap();
        assert_eq!(htm.file_name().unwrap().to_string_lossy(), "Signature principaleé.htm");
        let page = std::fs::read_to_string(&htm).unwrap();
        assert!(page.contains("src=\"Signature%20principaleé_files/image-"), "{page}");
        assert_eq!(std::fs::read_dir(dir.join("Signature principaleé_files")).unwrap().count(), 1);
        let rtf_text = std::fs::read_to_string(dir.join("Signature principaleé.rtf")).unwrap();
        assert!(rtf_text.starts_with("{\\rtf1") && rtf_text.contains("\\par"));
        assert_eq!(rtf("é{x}"), "{\\rtf1\\ansi\\deff0{\\fonttbl{\\f0 Arial;}}\\f0\\fs20 \\u233?\\{x\\}}");
        assert_eq!(outlook_name("../"), "Rusty Signature");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_export_writes_html_text_and_images() {
        let dir = std::env::temp_dir().join(format!("rusty_signature_export_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = crate::model::test_project();
        let out = html::build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        export_folder(&dir, "Signature", &out).unwrap();
        let page = std::fs::read_to_string(dir.join("signature.html")).unwrap();
        assert!(page.starts_with("<!DOCTYPE html>") && page.contains(&out.html));
        assert_eq!(std::fs::read_to_string(dir.join("signature.txt")).unwrap(), out.text);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
