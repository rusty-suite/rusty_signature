//! Section Aperçu (maquettes, planches 04) : la signature dans un faux message, comme un
//! client e-mail l'afficherait (simulation approximative, et dite comme telle), et la liste
//! des vérifications. Clic sur une vérification : retour à l'éditeur, bloc concerné choisi.

use super::{level_style, nav_row};
use crate::app::{App, Section};
use crate::clients::Client;
use crate::render::{self, Options, DARK_BG};
use rusty_ui::page_editor as pe;
use rusty_ui::panes::{self, Side, Width};
use rusty_ui::{self as ui_kit, tokens as tk, Text};

pub fn show(app: &mut App, ctx: &egui::Context) {
    let lang = app.lang.clone();
    panes::workspace(ctx, |ui| {
        panes::side_column(ui, "pv_clients", Side::Left, Width::Fixed(tk::OUTLINE_WIDTH), tk::BG_WINDOW, |ui| {
            pe::panel_title(ui, &lang.t("preview.client"));
            ui.add_space(tk::SPACE_1);
            for c in Client::ALL {
                if nav_row(ui, &lang.t(c.key()), app.preview_client == c).clicked() {
                    app.preview_client = c;
                }
            }
        });
        panes::side_column(ui, "pv_checks", Side::Right, Width::Fixed(tk::PROPS_WIDTH), tk::BG_WINDOW, |ui| checks(app, ui));
        panes::center_area(ui, tk::BG_PANEL, tk::SPACE_6, |ui| message(app, ui));
    });
}

fn message(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let client = app.preview_client;
    let Some(sig) = app.current().cloned() else { return };
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                let w = 200.0;
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                ui.label(Text::Label.rich(lang.t("preview.light")).color(tk::TEXT_SECONDARY));
                ui_kit::switch(ui, &mut app.preview_dark, &lang.t("preview.toggle_theme"));
                ui.label(Text::Label.rich(lang.t("preview.dark")).color(tk::TEXT_SECONDARY));
            });
        });
        ui.add_space(tk::SPACE_4);
        // Largeur du client, réduite si la zone est plus étroite (fenêtre petite).
        let width = client.message_width().min(ui.available_width() - 2.0 * tk::SPACE_2);
        let left = ((ui.available_width() - width) / 2.0).max(0.0);
        let origin = ui.cursor().min + egui::vec2(left, 0.0);
        let painter = ui.painter().clone();
        let (bg, ink, muted, rule) = if app.preview_dark {
            (DARK_BG, egui::Color32::from_rgb(0xE6, 0xE8, 0xEB), egui::Color32::from_rgb(0x9A, 0xA0, 0xA8), egui::Color32::from_rgb(0x3A, 0x3F, 0x4A))
        } else {
            (tk::PAPER, tk::INK, tk::INK_MUTED, tk::PAPER_RULE)
        };
        let card = painter.add(egui::Shape::Noop);
        let pad = 24.0;
        let font = |px: f32| egui::FontId::proportional(px);
        // En-tête du message : objet, expéditeur, destinataire (exemples entre crochets).
        let mut y = origin.y + 20.0;
        let g = painter.layout_no_wrap(lang.t("preview.subject"), Text::BodyStrong.font(), ink);
        let h = g.size().y;
        painter.galley(egui::pos2(origin.x + pad, y), g, ink);
        y += h + 4.0;
        let from = lang.t("preview.from_to");
        let g = painter.layout(from, font(12.0), muted, width - 2.0 * pad);
        let h = g.size().y;
        painter.galley(egui::pos2(origin.x + pad, y), g, muted);
        y += h + 14.0;
        painter.hline(origin.x..=origin.x + width, y, egui::Stroke::new(1.0, rule));
        y += 22.0;
        let g = painter.layout(lang.t("preview.body"), font(13.0), ink, width - 2.0 * pad);
        let h = g.size().y;
        painter.galley(egui::pos2(origin.x + pad, y), g, ink);
        y += h + 18.0;
        let opts = Options { dark: app.preview_dark, square_corners: client.square_corners(), max_width: Some(width - 2.0 * pad) };
        let painted = render::paint(ui.ctx(), &painter, egui::pos2(origin.x + pad, y), 1.0, &app.project, &sig, &mut app.cache, &mut app.textures, opts);
        y += painted.size.y + pad;
        let rect = egui::Rect::from_min_max(origin, egui::pos2(origin.x + width, y));
        painter.set(card, egui::Shape::rect_filled(rect, 10.0, bg));
        ui.allocate_rect(rect, egui::Sense::hover());
        ui.add_space(tk::SPACE_3);
        ui.vertical_centered(|ui| {
            ui.label(Text::Caption.rich(lang.t(client.note_key())).color(tk::TEXT_SECONDARY));
            ui.label(Text::Caption.rich(lang.t("preview.approximate")).color(tk::TEXT_MUTED));
        });
    });
}

fn checks(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    pe::panel_title(ui, &lang.t("preview.checks"));
    ui.add_space(tk::SPACE_2);
    let list = app.checks(Some(app.preview_client));
    let mut goto = None;
    for c in &list {
        let (icon, color) = level_style(c.level);
        let args: Vec<(&str, &str)> = c.args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let r = ui
            .horizontal_top(|ui| {
                ui.label(ui_kit::icons::rich(icon, 14.0).color(color));
                ui.vertical(|ui| {
                    ui.label(Text::Label.rich(lang.tf(c.title, &args)).color(tk::TEXT_PRIMARY));
                    ui.add(egui::Label::new(Text::Caption.rich(lang.tf(c.detail, &args)).color(tk::TEXT_SECONDARY)).wrap());
                });
            })
            .response
            .interact(egui::Sense::click());
        if c.block.is_some() && r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            goto = c.block;
        }
        ui.add_space(tk::SPACE_2);
    }
    if let Some(id) = goto {
        app.selected = Some(id);
        app.section = Section::Signature;
    }
}
