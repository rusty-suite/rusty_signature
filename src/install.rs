//! Destinations d'installation (maquettes, fiche 05) : copier la signature en texte riche,
//! enregistrer un fichier pour Thunderbird, exporter un dossier HTML. Chaque destination
//! dit ce qu'elle fait, ses étapes et le mode d'image qu'elle accepte.

use crate::html::{self, ImageMode, Output};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Destination {
    #[default]
    Copy,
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
}

impl Destination {
    pub const ALL: [Destination; 6] = [Destination::Copy, Destination::NewOutlook, Destination::Gmail, Destination::Thunderbird, Destination::AppleMail, Destination::HtmlFile];

    pub fn key(self) -> &'static str {
        match self {
            Destination::Copy => "install.copy",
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
            _ => Action::Copy,
        }
    }

    pub fn action_key(self) -> &'static str {
        match self.action() {
            Action::Copy => "install.action_copy",
            Action::SaveFile => "install.action_save_file",
            Action::ExportFolder => "install.action_export",
        }
    }

    /// Modes d'image proposés, le premier par défaut. Gmail impose les images liées.
    pub fn image_modes(self) -> &'static [ImageMode] {
        match self {
            Destination::Gmail => &[ImageMode::Linked],
            Destination::Copy | Destination::NewOutlook | Destination::AppleMail => &[ImageMode::Linked, ImageMode::Embedded],
            Destination::Thunderbird => &[ImageMode::Embedded, ImageMode::Linked],
            Destination::HtmlFile => &[ImageMode::Folder, ImageMode::Embedded, ImageMode::Linked],
        }
    }

    /// Client e-mail correspondant (vérifications propres à ce client).
    pub fn client(self) -> Option<crate::clients::Client> {
        use crate::clients::Client;
        match self {
            Destination::NewOutlook => Some(Client::NewOutlook),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html::ImageCache;
    use crate::model::Project;

    #[test]
    fn every_destination_has_steps_and_a_default_image_mode() {
        for d in Destination::ALL {
            assert!(!d.steps().is_empty());
            assert!(!d.image_modes().is_empty());
        }
        assert_eq!(Destination::Gmail.image_modes(), &[ImageMode::Linked]);
    }

    #[test]
    fn folder_export_writes_html_text_and_images() {
        let dir = std::env::temp_dir().join(format!("rusty_signature_export_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = Project::default();
        let out = html::build(&p, &p.signatures[0], ImageMode::Folder, &mut ImageCache::default());
        export_folder(&dir, "Signature", &out).unwrap();
        let page = std::fs::read_to_string(dir.join("signature.html")).unwrap();
        assert!(page.starts_with("<!DOCTYPE html>") && page.contains(&out.html));
        assert_eq!(std::fs::read_to_string(dir.join("signature.txt")).unwrap(), out.text);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
