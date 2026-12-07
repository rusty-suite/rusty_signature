//! Fenêtre des paramètres (rouage de l'en-tête) : réglages généraux et « À propos »
//! (avec la signature du programme et l'export du journal).

use crate::app::{App, AUTHORS, LICENSE, REPOSITORY};
use rusty_ui::{self as ui_kit, tokens as tk, Text};

/// Largeur maximale du contenu de la fenêtre (pt).
const SETTINGS_WIDTH: f32 = 460.0;

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.show_settings {
        return;
    }
    let title = app.lang.t("common.settings");
    let info = app.app_info();
    let mut open = true;
    let mut check_updates = app.settings.common.check_updates;
    let lang = app.lang.clone();
    let (checking, mut check_now) = (app.checking_update(), false);
    let signature = app.signature_badge.clone();
    let project = app.project_path.display().to_string();
    let mut export_log = false;
    ui_kit::dialog(
        ctx,
        "settings",
        ui_kit::icons::GEAR,
        &title,
        &mut open,
        |ui| {
            ui.spacing_mut().item_spacing.y = tk::SPACE_3;
            // Largeur bornée : un texte long (chemin) passe à la ligne au lieu d'élargir la fenêtre.
            ui.set_max_width(SETTINGS_WIDTH);
            ui_kit::setting_row(ui, &lang.t("settings.check_updates"), Some(&lang.t("settings.check_updates_help")), |ui| {
                let text = lang.t(if check_updates { "settings.on" } else { "settings.off" });
                ui_kit::slider2(ui, &mut check_updates, &text);
            });
            // Chemin du projet : sur sa propre ligne, coupé n'importe où (un chemin n'a pas
            // d'espace), complet au survol.
            ui.vertical(|ui| {
                ui.label(Text::Label.rich(lang.t("project.current")).color(tk::TEXT_PRIMARY));
                let mut job = egui::text::LayoutJob::simple(project.clone(), Text::MonoSmall.font(), tk::ACCENT_TEAL_TEXT, ui.available_width());
                job.wrap.break_anywhere = true;
                ui.add(egui::Label::new(job)).on_hover_text(&project);
            });
            ui.add_enabled_ui(!checking, |ui| {
                if ui_kit::button_icon(ui, ui_kit::icons::UPDATE, &lang.t("kit.update_check_now"), ui_kit::ButtonKind::Secondary).clicked() {
                    check_now = true;
                }
            });
            ui.separator();
            ui.label(Text::Heading.rich(lang.t("menu.about")).color(tk::TEXT_PRIMARY));
            ui.label(Text::BodyStrong.rich(&info.name).color(tk::TEXT_PRIMARY));
            ui.label(Text::Body.rich(&info.description).color(tk::TEXT_SECONDARY));
            egui::Grid::new("about_grid").num_columns(2).spacing([tk::SPACE_4, tk::SPACE_1]).show(ui, |ui| {
                for (k, v) in [("settings.version", info.version.as_str()), ("settings.license", LICENSE), ("settings.repository", REPOSITORY), ("settings.authors", AUTHORS)] {
                    ui.label(Text::Label.rich(lang.t(k)).color(tk::TEXT_SECONDARY));
                    ui.label(Text::Body.rich(v).color(tk::TEXT_PRIMARY));
                    ui.end_row();
                }
            });
            ui.add_space(tk::SPACE_2);
            if ui_kit::signature_section(ui, &|k| lang.t(k), &signature) {
                export_log = true;
            }
        },
        |_| {},
    );
    if check_updates != app.settings.common.check_updates {
        app.settings.common.check_updates = check_updates;
        app.save_settings();
    }
    if check_now {
        app.start_update_check(true);
    }
    if export_log {
        app.export_log();
    }
    app.show_settings = open;
}
