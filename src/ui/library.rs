//! Section Bibliothèque (maquettes, planche 06) : les blocs prêts à l'emploi (MODÈLE) avec
//! leur aperçu et « Insérer dans la signature ». Les blocs personnels, les variables et la
//! génération d'équipe (planches 06b, 06c) suivront, comme prévu par les maquettes ; la
//! barre d'outils ouvre ou crée un projet.

use super::nav_row;
use crate::app::{App, Section};
use crate::model::{Kind, Layout};
use crate::render::{self, Options};
use rusty_ui::page_editor as pe;
use rusty_ui::panes::{self, Side, Width};
use rusty_ui::{self as ui_kit, tokens as tk, BadgeKind, ButtonKind, Text};

pub fn show(app: &mut App, ctx: &egui::Context) {
    let lang = app.lang.clone();
    panes::workspace(ctx, |ui| {
        panes::side_column(ui, "lib_tree", Side::Left, Width::Fixed(232.0), tk::BG_WINDOW, |ui| {
            pe::panel_title(ui, &lang.t("library.quick_access"));
            ui.add_space(tk::SPACE_1);
            if nav_row(ui, &lang.t("templates.title"), app.library_tab == 1).clicked() {
                app.library_tab = 1;
                app.library_selected = 0;
            }
            if nav_row(ui, &lang.t("library.models"), app.library_tab == 0).clicked() {
                app.library_tab = 0;
                app.library_selected = 0;
            }
            ui.add_space(tk::SPACE_4);
            pe::panel_title(ui, &lang.t("project.current"));
            ui.add(egui::Label::new(Text::MonoSmall.rich(app.project_path.display().to_string()).color(tk::TEXT_MUTED)).wrap());
        });
        if app.library_tab == 1 {
            panes::side_column(ui, "lib_preview", Side::Right, Width::Fixed(300.0), tk::BG_WINDOW, |ui| template_preview(app, ui));
            panes::center_area(ui, tk::BG_PANEL, tk::SPACE_4, |ui| template_table(app, ui));
        } else {
            panes::side_column(ui, "lib_preview", Side::Right, Width::Fixed(300.0), tk::BG_WINDOW, |ui| preview(app, ui));
            panes::center_area(ui, tk::BG_PANEL, tk::SPACE_4, |ui| table(app, ui));
        }
    });
}

fn table(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let badge = lang.t("library.badge_template");
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        egui::Grid::new("lib_grid").num_columns(2).spacing([tk::SPACE_6, tk::SPACE_2]).striped(false).show(ui, |ui| {
            ui.label(Text::Overline.rich(lang.t("library.col_name")).color(tk::TEXT_MUTED));
            ui.label(Text::Overline.rich(lang.t("library.col_kind")).color(tk::TEXT_MUTED));
            ui.end_row();
            let mut open = None;
            for (i, k) in Kind::ALL.iter().enumerate() {
                let r = ui.horizontal(|ui| {
                    ui.label(ui_kit::icons::rich(k.icon(), 14.0).color(tk::TEXT_SECONDARY));
                    let text = if app.library_selected == i { Text::LabelStrong.rich(lang.t(k.key())) } else { Text::Label.rich(lang.t(k.key())) };
                    ui.add(egui::Label::new(text.color(tk::TEXT_PRIMARY)).sense(egui::Sense::click()))
                });
                ui_kit::badge(ui, &badge, BadgeKind::Info);
                ui.end_row();
                let r = r.inner.on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.clicked() {
                    app.library_selected = i;
                }
                if r.double_clicked() {
                    open = Some(i);
                }
            }
            if let Some(i) = open {
                insert_into_signature(app, Kind::ALL[i]);
            }
        });
    });
}

fn preview(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let kind = Kind::ALL[app.library_selected.min(Kind::ALL.len() - 1)];
    ui.label(Text::Heading.rich(lang.t(kind.key())).color(tk::TEXT_PRIMARY));
    ui_kit::badge(ui, &lang.t("library.badge_template"), BadgeKind::Info);
    ui.add_space(tk::SPACE_3);
    // Miniature : le bloc seul sur une petite feuille, au thème du projet.
    // Projet d'exemple au thème du projet (sans ses images : rien à recopier à chaque image).
    let mut sample = crate::model::Project { theme: app.project.theme.clone(), ..Default::default() };
    let block = crate::model::Block { id: 1, locked: false, pos: None, style: Default::default(), kind: kind.sample(&|k| lang.t(k)) };
    sample.push_signature("", Layout::Stacked, vec![block]);
    sample.signatures[0].width = 260;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    let painter = ui.painter().clone();
    let (shadow, paper) = (painter.add(egui::Shape::Noop), painter.add(egui::Shape::Noop));
    let painted = render::paint(ui.ctx(), &painter, rect.min + egui::vec2(12.0, 12.0), 1.0, &sample, &sample.signatures[0], &mut app.cache, &mut app.textures, Options::default());
    let sheet = egui::Rect::from_min_size(rect.min, egui::vec2(w, painted.size.y + 24.0));
    painter.set(shadow, egui::Shape::rect_filled(sheet.translate(egui::vec2(2.0, 3.0)), 2.0, ui_kit::theme::black(0.35)));
    painter.set(paper, egui::Shape::rect_filled(sheet, 2.0, tk::PAPER));
    ui.allocate_space(egui::vec2(w, sheet.height()));
    ui.add_space(tk::SPACE_4);
    ui.add(egui::Label::new(Text::Caption.rich(lang.t("library.insert_help")).color(tk::TEXT_SECONDARY)).wrap());
    ui.add_space(tk::SPACE_2);
    if ui_kit::button(ui, &lang.t("library.insert_in_signature"), ButtonKind::Primary).clicked() {
        insert_into_signature(app, kind);
    }
}

fn insert_into_signature(app: &mut App, kind: Kind) {
    crate::ui::editor::insert(app, kind);
    app.section = Section::Signature;
}

// ── Modèles de signature ────────────────────────────────────────────────────

fn template_table(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let mut create = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (i, tpl) in crate::templates::ALL.iter().enumerate() {
            let active = app.library_selected == i;
            let r = ui
                .vertical(|ui| {
                    let name = if active { Text::LabelStrong.rich(lang.t(tpl.name)) } else { Text::Label.rich(lang.t(tpl.name)) };
                    ui.label(name.color(tk::TEXT_PRIMARY));
                    ui.add(egui::Label::new(Text::Caption.rich(lang.t(tpl.about)).color(tk::TEXT_SECONDARY)).wrap());
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                app.library_selected = i;
            }
            if r.double_clicked() {
                create = Some(i);
            }
            ui.add_space(tk::SPACE_3);
        }
    });
    if let Some(i) = create {
        create_from_template(app, i);
    }
}

/// Aperçu du modèle choisi : la signature qu'il fabrique, au thème du projet.
fn template_preview(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let i = app.library_selected.min(crate::templates::ALL.len() - 1);
    let tpl = &crate::templates::ALL[i];
    ui.label(Text::Heading.rich(lang.t(tpl.name)).color(tk::TEXT_PRIMARY));
    ui.add(egui::Label::new(Text::Caption.rich(lang.t(tpl.about)).color(tk::TEXT_SECONDARY)).wrap());
    ui.add_space(tk::SPACE_3);
    let mut sample = crate::model::Project { theme: app.project.theme.clone(), ..Default::default() };
    let s = crate::templates::add(&mut sample, i, &|k| lang.t(k));
    let w = ui.available_width();
    // Réduit pour tenir dans la colonne.
    let scale = (w - 16.0) / (sample.signatures[s].width as f32 + 2.0 * sample.signatures[s].padding as f32);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    let painter = ui.painter().clone();
    let paper = painter.add(egui::Shape::Noop);
    let painted = render::paint(ui.ctx(), &painter, rect.min + egui::vec2(8.0, 8.0), scale, &sample, &sample.signatures[s], &mut app.cache, &mut app.textures, Options::default());
    let sheet = egui::Rect::from_min_size(rect.min, egui::vec2(w, painted.size.y + 16.0));
    painter.set(paper, egui::Shape::rect_filled(sheet, 2.0, tk::PAPER));
    ui.allocate_space(egui::vec2(w, sheet.height()));
    ui.add_space(tk::SPACE_4);
    if ui_kit::button(ui, &lang.t("templates.create"), ButtonKind::Primary).clicked() {
        create_from_template(app, i);
    }
}

fn create_from_template(app: &mut App, i: usize) {
    let lang = app.lang.clone();
    app.active = crate::templates::add(&mut app.project, i, &|k| lang.t(k));
    app.selected = None;
    app.section = Section::Signature;
}
