//! Interface : une page par section (Bibliothèque, Signature, Aperçu, Installer), la barre
//! d'outils de chaque section et les petits éléments communs.

pub mod editor;
pub mod install;
pub mod library;
pub mod preview;
pub mod settings;

use crate::app::{App, Section};
use crate::checks::Level;
use crate::html::{self, ImageMode};
use rusty_ui::icons::phosphor as ph;
use rusty_ui::{self as ui_kit, tokens as tk, ButtonKind, Text, Tone};

/// Action demandée dans la barre d'outils (appliquée après son dessin).
pub enum ToolbarAction {
    None,
    Save,
    ExportHtml,
    ExportText,
    OpenBrowser,
    OpenProject,
    NewProject,
}

/// Boutons de la barre d'outils de la section (de droite à gauche : la barre est alignée à
/// droite). Une seule action orange par vue.
pub fn toolbar(app: &mut App, ui: &mut egui::Ui) -> ToolbarAction {
    let lang = app.lang.clone();
    let mut action = ToolbarAction::None;
    match app.section {
        Section::Signature => {
            let export = ui_kit::button_menu(ui, ph::EXPORT, &lang.t("common.export_menu"), ButtonKind::Secondary);
            let id = ui.make_persistent_id("export_menu");
            if export.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            egui::popup::popup_below_widget(ui, id, &export, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(200.0);
                if ui.button(lang.t("export.html")).clicked() {
                    action = ToolbarAction::ExportHtml;
                }
                if ui.button(lang.t("export.text")).clicked() {
                    action = ToolbarAction::ExportText;
                }
            });
            // Orange seulement s'il y a des modifications (maquettes).
            let kind = if app.dirty { ButtonKind::Primary } else { ButtonKind::Secondary };
            if ui_kit::button(ui, &lang.t("common.save"), kind).clicked() {
                action = ToolbarAction::Save;
            }
        }
        Section::Preview => {
            if ui_kit::button_icon(ui, ph::BROWSER, &lang.t("preview.open_browser"), ButtonKind::Primary).clicked() {
                action = ToolbarAction::OpenBrowser;
            }
        }
        Section::Library => {
            if ui_kit::button_icon(ui, ph::FILE_PLUS, &lang.t("project.new"), ButtonKind::Secondary).clicked() {
                action = ToolbarAction::NewProject;
            }
            if ui_kit::button_icon(ui, ph::FOLDER_OPEN, &lang.t("project.open"), ButtonKind::Secondary).clicked() {
                action = ToolbarAction::OpenProject;
            }
        }
        Section::Install => {}
    }
    action
}

pub fn run_toolbar(app: &mut App, _ctx: &egui::Context, action: ToolbarAction) {
    match action {
        ToolbarAction::None => {}
        ToolbarAction::Save => app.save(),
        ToolbarAction::ExportHtml => {
            if let Some(dir) = rfd::FileDialog::new().set_title(app.lang.t("export.html")).pick_folder() {
                let Some(sig) = app.current().cloned() else { return };
                let out = html::build(&app.project, &sig, ImageMode::Folder, &mut app.cache);
                done(app, crate::install::export_folder(&dir, &sig.name, &out).map_err(|e| e.to_string()), "export.done", dir.display().to_string());
            }
        }
        ToolbarAction::ExportText => {
            let Some(sig) = app.current().cloned() else { return };
            if let Some(path) = rfd::FileDialog::new().set_file_name("signature.txt").add_filter("Texte", &["txt"]).save_file() {
                done(app, std::fs::write(&path, html::plain_text(&sig)).map_err(|e| e.to_string()), "export.done", path.display().to_string());
            }
        }
        ToolbarAction::OpenBrowser => open_in_browser(app),
        ToolbarAction::OpenProject => {
            if let Some(dir) = rfd::FileDialog::new().set_title(app.lang.t("project.open")).pick_folder() {
                if app.dirty {
                    app.save();
                }
                app.open_project(&dir);
            }
        }
        ToolbarAction::NewProject => {
            if let Some(path) = rfd::FileDialog::new().set_title(app.lang.t("project.new")).set_file_name(format!("signatures.{}", crate::project::EXTENSION)).save_file() {
                if app.dirty {
                    app.save();
                }
                app.new_project(path);
            }
        }
    }
}

/// Notification de fin d'action (réussite ou cause de l'échec).
pub fn done(app: &mut App, result: Result<(), String>, ok_key: &str, detail: String) {
    match result {
        Ok(()) => {
            app.logo.finish(true, app.now);
            app.toasts.push(Tone::Success, app.lang.t(ok_key), detail);
        }
        Err(e) => {
            app.logo.finish(false, app.now);
            app.toasts.push(Tone::Error, app.lang.t("common.failed"), e);
        }
    }
}

/// Seul rendu « réel » : le HTML (images intégrées) écrit dans un fichier temporaire du
/// dossier de données, ouvert dans le navigateur.
pub fn open_in_browser(app: &mut App) {
    let Some(sig) = app.current().cloned() else { return };
    let out = html::build(&app.project, &sig, ImageMode::Embedded, &mut app.cache);
    let path = app.work_dir.join("apercu.html");
    let r = std::fs::write(&path, html::document(&sig.name, &out.html)).map_err(|e| e.to_string()).and_then(|_| open::that_detached(&path).map_err(|e| e.to_string()));
    if let Err(e) = r {
        app.toasts.push(Tone::Error, app.lang.t("common.failed"), e);
    }
}

/// Icône et couleur d'un niveau de vérification (jamais la couleur seule : l'icône change).
pub fn level_style(level: Level) -> (&'static str, egui::Color32) {
    match level {
        Level::Ok => (ph::CHECK, tk::SUCCESS),
        Level::Warning => (ph::WARNING, tk::WARNING),
        Level::Error => (ph::X_CIRCLE, tk::DANGER),
    }
}

/// Champ de saisie avec son libellé au-dessus (panneau des propriétés). Renvoie `true` si
/// la valeur a changé.
pub fn field(ui: &mut egui::Ui, label: &str, value: &mut String, mono: bool) -> bool {
    ui.label(Text::Label.rich(label).color(tk::TEXT_SECONDARY));
    let font = if mono { Text::Mono.font() } else { Text::Body.font() };
    let color = if mono || value.contains('{') { tk::ACCENT_TEAL_TEXT } else { tk::TEXT_PRIMARY };
    ui.add(egui::TextEdit::singleline(value).font(font).text_color(color).desired_width(ui.available_width() - 8.0)).changed()
}

/// Zone de texte sur plusieurs lignes, avec libellé.
pub fn area(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    ui.label(Text::Label.rich(label).color(tk::TEXT_SECONDARY));
    ui.add(egui::TextEdit::multiline(value).font(Text::Body.font()).desired_rows(4).desired_width(ui.available_width() - 8.0)).changed()
}

/// Liste de choix d'un panneau (`select`) sur une ligne réglage.
pub fn choice<T: Copy + PartialEq>(ui: &mut egui::Ui, id: &str, label: &str, value: &mut T, options: &[(T, String)]) {
    let labels: Vec<String> = options.iter().map(|(_, l)| l.clone()).collect();
    let mut i = options.iter().position(|(v, _)| v == value).unwrap_or(0);
    ui_kit::setting_row(ui, label, None, |ui| {
        if ui_kit::select(ui, id, &mut i, &labels) {
            *value = options[i].0;
        }
    });
}

/// Ligne d'une liste de navigation (clients, destinations) : trait orange de 3 sur l'élément
/// actif, fond `bg-raised` (maquettes 04 et 05).
pub fn nav_row(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hot = r.hovered() || r.has_focus();
        if active || hot {
            ui.painter().rect_filled(rect, ui_kit::theme::radius(tk::RADIUS_MD), tk::BG_RAISED);
        }
        if active {
            ui.painter().rect_filled(egui::Rect::from_min_size(rect.left_top(), egui::vec2(3.0, rect.height())), ui_kit::theme::radius(1.5), tk::ACCENT_RUST);
        }
        let color = if active || hot { tk::TEXT_PRIMARY } else { tk::TEXT_SECONDARY };
        ui.painter().text(egui::pos2(rect.left() + tk::SPACE_3, rect.center().y), egui::Align2::LEFT_CENTER, label, Text::Label.font(), color);
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}
