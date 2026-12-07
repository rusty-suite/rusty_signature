//! Section Installer (maquettes, planches 05) : liste des destinations à gauche, puis pour
//! la destination choisie : explication, étapes numérotées, réglages, action principale.
//! Une erreur bloquante du vérificateur pour cette destination s'affiche au-dessus des
//! étapes, avec un lien vers l'Aperçu.

use super::nav_row;
use crate::app::{App, Section};
use crate::checks::Level;
use crate::html;
use crate::install::{self, Action, Destination};
use rusty_ui::page_editor as pe;
use rusty_ui::panes::{self, Side, Width};
use rusty_ui::{self as ui_kit, tokens as tk, ButtonKind, Text, Tone};

pub fn show(app: &mut App, ctx: &egui::Context) {
    let lang = app.lang.clone();
    panes::workspace(ctx, |ui| {
        panes::side_column(ui, "inst_dest", Side::Left, Width::Fixed(208.0), tk::BG_PANEL, |ui| {
            pe::panel_title(ui, &lang.t("install.destination"));
            ui.add_space(tk::SPACE_1);
            for d in Destination::available() {
                if nav_row(ui, &lang.t(d.key()), app.destination == d).clicked() {
                    app.destination = d;
                }
            }
        });
        panes::center_area(ui, tk::BG_WINDOW, 0.0, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let w = ui.available_width().min(tk::CONTENT_MAX);
                let left = ((ui.available_width() - w) / 2.0).max(tk::SPACE_6);
                ui.horizontal(|ui| {
                    ui.add_space(left);
                    ui.vertical(|ui| {
                        ui.set_width(w.min(ui.available_width() - tk::SPACE_6));
                        content(app, ui);
                    });
                });
            });
        });
    });
}

fn content(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let d = app.destination;
    ui.add_space(tk::SPACE_8);
    ui.label(Text::Title.rich(lang.t(d.key())).color(tk::TEXT_PRIMARY));
    ui.add(egui::Label::new(Text::Body.rich(lang.t(d.intro_key())).color(tk::TEXT_SECONDARY)).wrap());
    ui.add_space(tk::SPACE_4);

    // Erreur bloquante pour ce client (ex. images intégrées vers Gmail).
    let blocking = app.checks(d.client()).into_iter().filter(|c| c.level == Level::Error).count();
    if blocking > 0 {
        ui_kit::banner(ui, Tone::Warning, &lang.tf("install.blocking", &[("count", &blocking.to_string())]), None);
        let link = ui.add(egui::Label::new(Text::Label.rich(lang.t("install.see_preview")).color(tk::ACCENT_TEAL_TEXT)).sense(egui::Sense::click()));
        if link.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            app.preview_client = d.client().unwrap_or_default();
            app.section = Section::Preview;
        }
        ui.add_space(tk::SPACE_3);
    }

    ui_kit::card(ui, |ui| {
        for (n, key) in d.steps().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(Text::MonoSmall.rich(format!(" {} ", n + 1)).color(tk::TEXT_SECONDARY).background_color(tk::BG_RAISED));
                ui.add_space(tk::SPACE_2);
                ui.add(egui::Label::new(Text::Body.rich(lang.t(key)).color(tk::TEXT_PRIMARY)).wrap());
            });
            if n + 1 < d.steps().len() {
                ui_kit::row_separator(ui);
            }
        }
    });
    ui.add_space(tk::SPACE_3);

    // Réglages : mode des images (imposé pour Gmail) et signature à installer.
    let modes = d.image_modes();
    let key = format!("{d:?}");
    let mut mi = app.image_mode.get(&key).copied().unwrap_or(0).min(modes.len() - 1);
    let names: Vec<String> = app.project.signatures.iter().map(|s| s.name.clone()).collect();
    let mut si = app.active.min(names.len().saturating_sub(1));
    ui_kit::card(ui, |ui| {
        ui_kit::setting_row(ui, &lang.t("install.images"), if modes.len() == 1 { Some(lang.t("install.images_forced")) } else { None }.as_deref(), |ui| {
            let labels: Vec<String> = modes.iter().map(|m| lang.t(install::image_mode_key(*m))).collect();
            ui.add_enabled_ui(modes.len() > 1, |ui| {
                ui_kit::select(ui, "img_mode", &mut mi, &labels);
            });
        });
        ui_kit::row_separator(ui);
        ui_kit::setting_row(ui, &lang.t("install.signature"), None, |ui| {
            ui_kit::select(ui, "inst_sig", &mut si, &names);
        });
    });
    app.image_mode.insert(key, mi);
    if si != app.active {
        app.active = si;
        app.selected = None;
    }
    ui.add_space(tk::SPACE_4);
    let mut run = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui_kit::button(ui, &lang.t(d.action_key()), ButtonKind::Primary).clicked() {
            run = true;
        }
    });
    if run {
        perform(app, d, modes[mi]);
    }
}

/// Action principale de la destination.
fn perform(app: &mut App, d: Destination, mode: html::ImageMode) {
    let Some(sig) = app.current().cloned() else { return };
    let out = html::build(&app.project, &sig, mode, &mut app.cache);
    match d.action() {
        Action::Copy => {
            let r = install::copy(&out);
            super::done(app, r, "install.copied", app.lang.t("install.copied_detail"));
        }
        Action::SaveFile => {
            let Some(path) = rfd::FileDialog::new().set_file_name("signature.html").add_filter("HTML", &["html", "htm"]).save_file() else { return };
            let r = install::save_file(&path, &sig.name, &out).map_err(|e| e.to_string());
            super::done(app, r, "install.saved", path.display().to_string());
        }
        Action::InstallOutlook => {
            // Outlook ouvert : il ne relirait pas la signature et pourrait l'écraser.
            if install::outlook_running() {
                app.toasts.push(Tone::Warning, app.lang.t("install.close_outlook"), app.lang.t("install.close_outlook_text"));
                return;
            }
            let Some(dir) = install::outlook_dir() else {
                app.toasts.push(Tone::Error, app.lang.t("common.failed"), app.lang.t("install.outlook_no_dir"));
                return;
            };
            let r = install::install_outlook(&dir, &sig.name, &out).map(|_| ()).map_err(|e| e.to_string());
            super::done(app, r, "install.outlook_done", app.lang.tf("install.outlook_done_detail", &[("name", &install::outlook_name(&sig.name))]));
        }
        Action::ExportFolder => {
            let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
            let r = install::export_folder(&dir, &sig.name, &out).map_err(|e| e.to_string());
            super::done(app, r, "export.done", dir.display().to_string());
        }
    }
}
