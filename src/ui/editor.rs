//! Section Signature, mode Blocs (maquettes, planche 01) : onglets des signatures, rangée
//! d'outils, plan à gauche, feuille au centre, propriétés du bloc choisi à droite.
//!
//! L'interface modifie directement le projet ; `App::record` compare avec l'état d'avant et
//! crée l'étape d'annulation. Les modes Texte et Image (planches 02 et 03) viendront dans
//! les versions suivantes, comme prévu par les maquettes.

use super::{choice, field};
use crate::app::{App, Section};
use crate::checks;
use crate::model::{self, Align, Block, BlockKind, Kind, Layout, Pos, Network, Prefixes, Rgb, SeparatorStyle, Shape, SocialLink, MAX_WIDTH, SAFE_FONTS};
use crate::render::{self, Options};
use rusty_ui::icons::phosphor as ph;
use rusty_ui::canvas;
use rusty_ui::page_editor::{self as pe, DocTab, OutlineEntry, TabTexts, Zoom, ZoomTexts};
use rusty_ui::panes::{self, Side, Width};
use rusty_ui::{self as ui_kit, tokens as tk, ButtonKind, Text, Tone};

/// Marge de la feuille autour de la signature (px).
const SHEET_PAD: f32 = 30.0;

pub fn show(app: &mut App, ctx: &egui::Context) {
    keyboard(app, ctx);
    panes::workspace(ctx, |ui| {
        panes::top_strip(ui, "sig_tabs", tk::TABS_ROW, tk::BG_WINDOW, |ui| tabs(app, ui));
        panes::top_strip(ui, "sig_tools", tk::TOOLS_ROW, tk::BG_WINDOW, |ui| tools(app, ui));
        panes::side_column(ui, "sig_outline", Side::Left, Width::Resizable { default: tk::OUTLINE_WIDTH, min: 160.0, max: 280.0 }, tk::BG_WINDOW, |ui| outline(app, ui));
        panes::side_column(ui, "sig_props", Side::Right, Width::Fixed(tk::PROPS_WIDTH), tk::BG_WINDOW, |ui| properties(app, ui));
        if app.code_view {
            panes::center_area(ui, tk::BG_PANEL, tk::SPACE_6, |ui| code_panel(app, ui));
        } else {
            panes::center_area(ui, tk::BG_PANEL, 0.0, |ui| sheet(app, ui));
        }
    });
    // Fichier image déposé : sur l'objet visé (voir `handle_drop`).
    let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
    if let Some(path) = dropped.first() {
        handle_drop(app, path);
    }
}

// ── Clavier ─────────────────────────────────────────────────────────────────

/// Préfixe du presse-papiers d'un bloc copié (Ctrl+C) : collé ici ou dans une autre fenêtre.
const CLIPBOARD_PREFIX: &str = "rusty-signature-bloc\n";

fn keyboard(app: &mut App, ctx: &egui::Context) {
    // Dans un champ de texte, les touches (flèches, copier, coller…) sont celles du champ.
    if ctx.wants_keyboard_input() {
        return;
    }
    use egui::{Key, Modifiers as M};
    let free = app.current().is_some_and(|s| s.layout == Layout::Free);
    let (alt_up, alt_down, dup, del, esc) = ctx.input_mut(|i| {
        (
            i.consume_key(M::ALT, Key::ArrowUp),
            i.consume_key(M::ALT, Key::ArrowDown),
            i.consume_key(M::COMMAND, Key::D),
            i.consume_key(M::NONE, Key::Delete) || i.consume_key(M::NONE, Key::Backspace),
            i.consume_key(M::NONE, Key::Escape),
        )
    });
    // Flèches : en disposition libre, déplacent le bloc choisi (8 px, 1 px avec Maj) ;
    // sinon, choisissent le bloc précédent / suivant.
    let (mut dx, mut dy, mut up, mut down) = (0i32, 0i32, false, false);
    ctx.input_mut(|i| {
        for (key, x, y) in [(Key::ArrowLeft, -1, 0), (Key::ArrowRight, 1, 0), (Key::ArrowUp, 0, -1), (Key::ArrowDown, 0, 1)] {
            let fine = i.consume_key(M::SHIFT, key);
            let step = if fine { 1 } else if i.consume_key(M::NONE, key) { model::GRID as i32 } else { 0 };
            if step > 0 {
                dx += x * step;
                dy += y * step;
                up |= y < 0;
                down |= y > 0;
            }
        }
    });
    // Copier, couper, coller un bloc (egui transforme Ctrl+C / X / V en événements).
    let (copy, cut, paste) = ctx.input(|i| {
        let mut out = (false, false, None);
        for e in &i.events {
            match e {
                egui::Event::Copy => out.0 = true,
                egui::Event::Cut => out.1 = true,
                egui::Event::Paste(t) => out.2 = Some(t.clone()),
                _ => {}
            }
        }
        out
    });
    if esc {
        app.selected = None;
    }
    if copy || cut {
        if let Some(i) = selected_index(app) {
            if let Ok(text) = toml::to_string(&app.project.signatures[app.active].blocks[i]) {
                ctx.copy_text(format!("{CLIPBOARD_PREFIX}{text}"));
            }
            if cut {
                delete_selected(app);
            }
        }
    }
    if let Some(text) = paste {
        paste_block(app, &text);
    }
    if free && app.selected.is_some() && (dx != 0 || dy != 0) {
        let width = app.current().map(|s| s.width).unwrap_or(model::DEFAULT_WIDTH);
        if let Some(b) = app.selected.and_then(|id| block_mut(app, id)) {
            let p = b.pos.unwrap_or_default();
            let x = (p.x as i32 + dx).clamp(0, width.saturating_sub(model::GRID) as i32);
            let y = (p.y as i32 + dy).max(0);
            b.pos = Some(Pos { x: x as u16, y: y.min(u16::MAX as i32) as u16 });
        }
        up = false;
        down = false;
    }
    let Some(sig) = app.current() else { return };
    let ids: Vec<u64> = sig.blocks.iter().map(|b| b.id).collect();
    let pos = app.selected.and_then(|id| ids.iter().position(|x| *x == id));
    if up || down {
        let next = match (pos, up) {
            (None, _) => 0,
            (Some(p), true) => p.saturating_sub(1),
            (Some(p), false) => (p + 1).min(ids.len().saturating_sub(1)),
        };
        app.selected = ids.get(next).copied();
    }
    if alt_up {
        move_selected(app, -1);
    }
    if alt_down {
        move_selected(app, 1);
    }
    if dup {
        duplicate_selected(app);
    }
    if del {
        delete_selected(app);
    }
}

/// Colle un bloc copié (texte du presse-papiers) après le bloc choisi ; nouveaux
/// identifiants, décalé de deux cases en disposition libre. Un texte quelconque est ignoré.
fn paste_block(app: &mut App, text: &str) {
    let Some(body) = text.strip_prefix(CLIPBOARD_PREFIX) else { return };
    let Ok(mut block) = toml::from_str::<Block>(body) else { return };
    block.id = app.project.new_id();
    // Une image d'un autre projet n'est pas disponible ici : seule son adresse en ligne reste.
    if let Some(img) = block.kind.image_mut() {
        if img.asset.as_ref().is_some_and(|a| !app.project.images.contains_key(a)) {
            img.asset = None;
        }
    }
    if let Some(p) = block.pos.as_mut() {
        p.x = p.x.saturating_add(2 * model::GRID);
        p.y = p.y.saturating_add(2 * model::GRID);
    }
    insert_block(app, block);
}

fn selected_index(app: &App) -> Option<usize> {
    let id = app.selected?;
    app.current()?.blocks.iter().position(|b| b.id == id)
}

fn move_selected(app: &mut App, delta: i32) {
    let Some(i) = selected_index(app) else { return };
    let Some(sig) = app.current_mut() else { return };
    let j = i as i32 + delta;
    if j >= 0 && (j as usize) < sig.blocks.len() {
        sig.blocks.swap(i, j as usize);
    }
}

fn duplicate_selected(app: &mut App) {
    let Some(i) = selected_index(app) else { return };
    let id = app.project.new_id();
    let Some(sig) = app.current_mut() else { return };
    let mut copy = sig.blocks[i].clone();
    copy.id = id;
    sig.blocks.insert(i + 1, copy);
    app.selected = Some(id);
}

fn delete_selected(app: &mut App) {
    let Some(i) = selected_index(app) else { return };
    let Some(sig) = app.current_mut() else { return };
    sig.blocks.remove(i);
    let next = sig.blocks.get(i).or_else(|| sig.blocks.last()).map(|b| b.id);
    app.selected = next;
}

/// Insère un bloc après le bloc choisi (à la fin sans choix) et le choisit.
pub fn insert(app: &mut App, kind: Kind) {
    let lang = app.lang.clone();
    let mut block = app.project.new_block(kind, &|k| lang.t(k));
    let id = block.id;
    // Disposition libre : sous le bloc le plus bas.
    if let Some(sig) = app.current().filter(|s| s.layout == Layout::Free) {
        block.pos = Some(crate::layout::below_all(sig, &app.project.theme));
    }
    insert_block(app, block);
    // Page web : lecture tout de suite.
    if kind == Kind::Web {
        app.start_web_fetch(id);
    }
}

pub fn insert_block(app: &mut App, block: Block) {
    let at = selected_index(app).map(|i| i + 1);
    let id = block.id;
    let Some(sig) = app.current_mut() else { return };
    let at = at.unwrap_or(sig.blocks.len()).min(sig.blocks.len());
    sig.blocks.insert(at, block);
    app.selected = Some(id);
}

// ── Onglets et outils ───────────────────────────────────────────────────────

fn tabs(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let list: Vec<DocTab> = app
        .project
        .signatures
        .iter()
        .map(|s| DocTab { icon: ph::PEN_NIB, icon_color: tk::TEXT_SECONDARY, title: s.name.clone(), dirty: app.dirty, hover: s.name.clone() })
        .collect();
    let (close_t, add_t) = (lang.t("common.delete_signature"), lang.t("common.new_signature"));
    let mut duplicate = None;
    let ev = pe::doc_tabs(ui, &list, app.active, &TabTexts { close: &close_t, add: &add_t }, |ui, i| {
        if ui.button(lang.t("editor.duplicate")).clicked() {
            duplicate = Some(i);
            ui.close_menu();
        }
    });
    if let Some(i) = ev.select {
        app.active = i;
        app.selected = None;
    }
    // « + » : menu des modèles de signature.
    if let Some(add) = ev.add {
        let id = ui.make_persistent_id("sig_templates");
        if add.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        let mut chosen = None;
        egui::popup::popup_below_widget(ui, id, &add, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            ui.set_min_width(260.0);
            pe::panel_title(ui, &lang.t("templates.title"));
            for (i, tpl) in crate::templates::ALL.iter().enumerate() {
                let r = ui.add(egui::Button::new(Text::Label.rich(lang.t(tpl.name))).frame(false)).on_hover_text(lang.t(tpl.about));
                if r.clicked() {
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen {
            app.active = crate::templates::add(&mut app.project, i, &|k| lang.t(k));
            app.selected = None;
        }
    }
    if let Some(i) = duplicate {
        let mut copy = app.project.signatures[i].clone();
        copy.id = app.project.new_id();
        copy.name = lang.tf("common.copy_of", &[("name", &copy.name)]);
        for b in &mut copy.blocks {
            b.id = app.project.new_id();
        }
        app.project.signatures.insert(i + 1, copy);
        app.active = i + 1;
    }
    // Fermer un onglet retire la signature du projet (annulable) ; la dernière reste.
    if let Some(i) = ev.close {
        if app.project.signatures.len() > 1 {
            let name = app.project.signatures.remove(i).name;
            app.active = app.active.min(app.project.signatures.len() - 1);
            app.selected = None;
            app.toasts.push(Tone::Info, lang.tf("editor.signature_removed", &[("name", &name)]), lang.t("editor.undo_hint"));
        }
    }
}

fn tools(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    ui.add_enabled_ui(app.can_undo(), |ui| {
        if ui_kit::icon_button(ui, ph::ARROW_COUNTER_CLOCKWISE, &lang.t("common.undo")).clicked() {
            app.undo();
        }
    });
    ui.add_enabled_ui(app.can_redo(), |ui| {
        if ui_kit::icon_button(ui, ph::ARROW_CLOCKWISE, &lang.t("common.redo")).clicked() {
            app.redo();
        }
    });
    panes::group_separator(ui);
    // Vue du code HTML (voir, copier, coller du code).
    if pe::toggle_icon(ui, app.code_view, ph::CODE, &lang.t("code.toggle")).clicked() {
        app.code_view = !app.code_view;
    }
    panes::group_separator(ui);
    let texts = ZoomTexts { zoom_in: &lang.t("common.zoom_in"), zoom_out: &lang.t("common.zoom_out"), fit_width: &lang.t("common.zoom_reset") };
    // Ici « ajuster » remet la taille réelle (100 %) : la signature est plus étroite que la zone.
    pe::zoom_controls(ui, &mut app.zoom, 1.0, 1.0, &texts);
    if app.zoom == Zoom::FitWidth {
        app.zoom = Zoom::Scale(1.0);
    }
}

// ── Plan ────────────────────────────────────────────────────────────────────

fn outline(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    pe::panel_title(ui, &lang.t("editor.outline"));
    ui.add_space(tk::SPACE_1);
    let Some(sig) = app.current() else { return };
    let rows: Vec<(u64, String)> = sig.blocks.iter().map(|b| (b.id, lang.t(b.kind.kind().key()))).collect();
    let mut clicked = None;
    for (id, label) in &rows {
        let r = pe::outline_entry(ui, &OutlineEntry { label, counter: "", segments: &[], active: app.selected == Some(*id), handle: false });
        if r.clicked() {
            clicked = Some(*id);
        }
    }
    if let Some(id) = clicked {
        app.selected = Some(id);
    }
    if rows.is_empty() {
        ui.label(Text::Caption.rich(lang.t("editor.empty")).color(tk::TEXT_MUTED));
    }
    ui.add_space(tk::SPACE_4);
    pe::keys_hint(ui, &lang.t("editor.keys_outline"));
}

// ── Feuille ─────────────────────────────────────────────────────────────────

fn sheet(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let scale = app.zoom.scale(1.0);
    let Some(sig) = app.current().cloned() else { return };
    let checks = app.checks(None);
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(tk::SPACE_6);
        // Largeur de la feuille : signature, sa marge et le bord de la feuille.
        let sheet_w = (sig.width as f32 + 2.0 * sig.padding.min(model::MAX_PADDING) as f32 + 2.0 * SHEET_PAD) * scale;
        let left = ((ui.available_width() - sheet_w) / 2.0).max(tk::SPACE_4);
        let top = ui.cursor().min;
        let origin = egui::pos2(top.x + left, top.y);
        let painter = ui.painter().clone();
        // Fond de la feuille et du bloc choisi dessinés sous la signature (taille connue après).
        let (shadow, paper, highlight) = (painter.add(egui::Shape::Noop), painter.add(egui::Shape::Noop), painter.add(egui::Shape::Noop));
        let pad = SHEET_PAD * scale;
        let content = origin + egui::vec2(pad, pad);
        let painted = render::paint(ui.ctx(), &painter, content, scale, &app.project, &sig, &mut app.cache, &mut app.textures, Options::default());
        // En disposition libre, la feuille laisse de la place sous le dernier bloc pour en poser d'autres.
        let extra = if sig.layout == Layout::Free { 80.0 * scale } else { 0.0 };
        let rect = egui::Rect::from_min_size(origin, egui::vec2(sheet_w, painted.size.y + 2.0 * pad + extra));
        painter.set(shadow, egui::Shape::rect_filled(rect.translate(egui::vec2(2.0, 3.0)), 2.0, ui_kit::theme::black(0.35)));
        painter.set(paper, egui::Shape::rect_filled(rect, 2.0, tk::PAPER));
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        // Places dessinées : reprises si la disposition passe à « Libre » depuis le panneau.
        app.last_painted = (painted.blocks.clone(), content, scale);
        // Point de la signature (px) sous une position écran.
        let to_sig = |p: egui::Pos2| (p - content) / scale;
        let under = |p: egui::Pos2| painted.blocks.iter().filter(|(_, r)| r.expand(4.0).contains(p)).min_by(|a, b| a.1.area().total_cmp(&b.1.area())).map(|(id, _)| *id);
        let selected_rect = app.selected.and_then(|id| painted.blocks.iter().find(|(b, _)| *b == id)).map(|(_, r)| *r);
        if let Some(r) = selected_rect {
            let r = r.expand(4.0 * scale);
            painter.set(highlight, egui::Shape::rect_filled(r, 3.0, tk::PAPER_EDIT));
            pe::paper_selection(&painter, r, 0.0);
        }

        // ── Déplacer : glisser un bloc (la signature passe en disposition libre) ──
        if response.drag_started() && app.gesture.is_none() {
            if let Some((p, id)) = response.interact_pointer_pos().and_then(|p| under(p).map(|id| (p, id))) {
                ensure_free(app, &painted.blocks, content, scale);
                let pos = block_pos(app, id).unwrap_or_default();
                app.selected = Some(id);
                app.gesture = Some(Gesture::Move { id, grab: to_sig(p) - egui::vec2(pos.x as f32, pos.y as f32) });
            }
        }
        if let (Some(Gesture::Move { id, grab }), Some(p)) = (app.gesture, response.interact_pointer_pos()) {
            if response.dragged() {
                let at = to_sig(p) - grab;
                let width = sig.width;
                if let Some(b) = block_mut(app, id) {
                    b.pos = Some(Pos::snapped(at.x, at.y, width));
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
        }

        // ── Redimensionner : poignées aux coins du bloc choisi ──
        if let (Some(id), Some(r)) = (app.selected, selected_rect) {
            let resizable = block_mut(app, id).and_then(|b| b.kind.size()).is_some();
            if resizable {
                if let Some(rz) = canvas::resize_handles(ui, egui::Id::new(("sig_resize", id)), r.expand(4.0 * scale)) {
                    resize(app, id, rz, scale, &painted.blocks, content);
                }
            }
        }
        if !response.dragged() && !ui.ctx().input(|i| i.pointer.any_down()) {
            app.gesture = None;
        }

        // ── Grille et mesure pendant un geste ──
        if let Some(g) = app.gesture {
            let step = model::GRID as f32 * scale;
            canvas::snap_grid(&painter, rect.shrink(2.0), content, step, 5);
            let tip = match g {
                Gesture::Move { id, .. } => block_pos(app, id).map(|p| format!("x {} · y {}", p.x, p.y)),
                Gesture::Resize { id, .. } => block_mut(app, id).and_then(|b| b.kind.size()).map(|(w, h, _)| if h == 0 { format!("{w} px") } else { format!("{w} × {h}") }),
            };
            if let (Some(t), Some(p)) = (tip, ui.ctx().pointer_latest_pos()) {
                canvas::measure_tip(&painter, p, &t);
            }
        }

        // ── Choisir (clic), menu d'apparence (clic droit) ──
        if response.clicked() {
            app.selected = response.interact_pointer_pos().and_then(under);
        }
        if response.secondary_clicked() {
            if let Some(id) = response.interact_pointer_pos().and_then(under) {
                app.selected = Some(id);
            }
        }
        response.context_menu(|ui| context_menu(app, ui));

        // ── Fichier glissé au-dessus : objet visé mis en évidence ──
        let ctx = ui.ctx().clone();
        let dropping = canvas::files_hovered(&ctx) || ctx.input(|i| !i.raw.dropped_files.is_empty());
        if dropping {
            let p = canvas::file_drag_pointer(&ctx).filter(|p| rect.contains(*p));
            let target = p.and_then(under);
            if let Some(r) = target.and_then(|id| painted.blocks.iter().find(|(b, _)| *b == id)).map(|(_, r)| *r) {
                canvas::drop_target(&painter, r);
            } else if p.is_some() {
                canvas::drop_target(&painter, rect.shrink(6.0));
            }
            app.drop_hint = DropHint { target, at: p.map(|p| { let v = to_sig(p); Pos::snapped(v.x, v.y, sig.width) }), inside: p.is_some() };
            ctx.request_repaint();
        }

        app.zoom = app.zoom.from_input(ui, rect, 1.0);
        // Sous la feuille : largeur, taille du HTML, avertissements (lien vers l'Aperçu).
        ui.add_space(tk::SPACE_3);
        let size = checks.iter().find(|c| matches!(c.title, "checks.size_ok" | "checks.size_near" | "checks.size_over")).and_then(|c| c.args.first()).map(|(_, v)| v.clone()).unwrap_or_default();
        let problems = checks::problems(&checks);
        ui.horizontal(|ui| {
            ui.add_space(left);
            ui.label(Text::Caption.rich(lang.tf("editor.width", &[("px", &sig.width.to_string())])).color(tk::TEXT_SECONDARY));
            ui.add_space(tk::SPACE_3);
            ui.label(Text::Caption.rich(lang.tf("editor.chars", &[("count", &size), ("max", "10")])).color(tk::TEXT_SECONDARY));
            if problems > 0 {
                ui.add_space(tk::SPACE_3);
                let link = ui.add(egui::Label::new(Text::Caption.rich(lang.tf("editor.warnings", &[("count", &problems.to_string())])).color(tk::ACCENT_TEAL_TEXT)).sense(egui::Sense::click()));
                if link.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    app.section = Section::Preview;
                }
            }
        });
        ui.add_space(tk::SPACE_2);
        ui.horizontal(|ui| {
            ui.add_space(left);
            ui.set_max_width(left + sheet_w);
            ui.add(egui::Label::new(Text::Caption.rich(lang.t("editor.sheet_hint")).color(tk::TEXT_MUTED)).wrap());
        });
        ui.add_space(tk::SPACE_6);
    });
}

/// Vue du code : le HTML de la signature (lisible ou compact, à copier) et une zone pour
/// coller du code, le mettre en forme et l'ajouter comme bloc « Code HTML ».
fn code_panel(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let Some(sig) = app.current().cloned() else { return };
    // Même HTML que « Copier » (images en ligne, sinon intégrées).
    let out = crate::html::build(&app.project, &sig, crate::html::ImageMode::Linked, &mut app.cache);
    let full = if app.code_compact { out.html.clone() } else { crate::code::pretty(&out.html) };
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_max_width(ui.available_width().min(900.0));
        ui.label(Text::Heading.rich(lang.t("code.title")).color(tk::TEXT_PRIMARY));
        ui.add_space(tk::SPACE_2);
        ui.horizontal(|ui| {
            if ui_kit::button_icon(ui, ph::COPY, &lang.t("code.copy"), ButtonKind::Primary).clicked() {
                ui.ctx().copy_text(full.clone());
                app.toasts.push(Tone::Success, lang.t("code.copied"), String::new());
            }
            ui.add_space(tk::SPACE_3);
            // Interrupteur « Compact » : éteint, le code est lisible (indenté).
            let label = lang.t("code.compact");
            let mut compact = app.code_compact;
            ui_kit::slider2(ui, &mut compact, &label);
            app.code_compact = compact;
        });
        ui.label(Text::Caption.rich(lang.tf("code.size", &[("count", &format!("{:.1}", crate::checks::html_size(&out.html) as f32 / 1000.0))])).color(tk::TEXT_MUTED));
        ui.add_space(tk::SPACE_2);
        // Lecture seule, sélectionnable ; images intégrées raccourcies à l'affichage.
        let mut shown = crate::code::shorten_data_uris(&full);
        ui.add(egui::TextEdit::multiline(&mut shown).code_editor().interactive(true).desired_rows(14).desired_width(f32::INFINITY));

        ui.add_space(tk::SPACE_6);
        ui.separator();
        ui.label(Text::Heading.rich(lang.t("code.paste_title")).color(tk::TEXT_PRIMARY));
        ui.add(egui::Label::new(Text::Caption.rich(lang.t("code.paste_help")).color(tk::TEXT_SECONDARY)).wrap());
        ui.add_space(tk::SPACE_2);
        ui.add(egui::TextEdit::multiline(&mut app.paste_code).code_editor().desired_rows(10).desired_width(f32::INFINITY).hint_text("<table>…</table>"));
        if crate::code::has_removed_parts(&app.paste_code) {
            ui.label(Text::Caption.rich(lang.t("code.removed")).color(tk::WARNING));
        }
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!app.paste_code.trim().is_empty(), |ui| {
                if ui_kit::button_icon(ui, ph::TEXT_INDENT, &lang.t("code.format"), ButtonKind::Secondary).clicked() {
                    app.paste_code = crate::code::pretty(&crate::code::sanitize(&app.paste_code));
                }
                if ui_kit::button_icon(ui, ph::PLUS, &lang.t("code.add"), ButtonKind::Primary).clicked() {
                    let code = crate::code::pretty(&crate::code::sanitize(&app.paste_code));
                    let mut block = app.project.new_block(Kind::Html, &|k| lang.t(k));
                    block.kind = BlockKind::Html { code };
                    if let Some(s) = app.current().filter(|s| s.layout == Layout::Free) {
                        block.pos = Some(crate::layout::below_all(s, &app.project.theme));
                    }
                    insert_block(app, block);
                    app.paste_code.clear();
                    app.code_view = false;
                }
            });
        });
    });
}

/// Geste en cours sur la feuille.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// Déplacement : point saisi dans le bloc (px de la signature).
    Move { id: u64, grab: egui::Vec2 },
    /// Redimensionnement : déplacement cumulé (px de la signature), taille et position de départ.
    Resize { id: u64, acc: egui::Vec2, orig: (u16, u16), pos: Option<Pos> },
}

/// Fichier glissé au-dessus de la feuille : bloc visé et point de la signature.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DropHint {
    pub target: Option<u64>,
    pub at: Option<Pos>,
    pub inside: bool,
}

fn block_mut(app: &mut App, id: u64) -> Option<&mut Block> {
    app.current_mut()?.blocks.iter_mut().find(|b| b.id == id)
}

fn block_pos(app: &App, id: u64) -> Option<Pos> {
    app.current()?.blocks.iter().find(|b| b.id == id)?.pos
}

/// Passe la signature active en disposition libre, à partir du dernier dessin de la feuille.
pub fn switch_to_free(app: &mut App) {
    let (painted, content, scale) = app.last_painted.clone();
    ensure_free(app, &painted, content, scale);
}

/// Premier geste libre : la signature passe en disposition libre, chaque bloc gardant la
/// place où il est dessiné.
fn ensure_free(app: &mut App, painted: &[(u64, egui::Rect)], content: egui::Pos2, scale: f32) {
    let Some(sig) = app.current_mut() else { return };
    if sig.layout == Layout::Free {
        return;
    }
    let width = sig.width;
    for b in &mut sig.blocks {
        if let Some((_, r)) = painted.iter().find(|(id, _)| *id == b.id) {
            let v = (r.min - content) / scale;
            b.pos = Some(Pos::snapped(v.x, v.y, width));
        }
    }
    sig.layout = Layout::Free;
}

/// Applique un geste de poignée : taille calée sur la grille, position déplacée pour les
/// coins gauche et haut (disposition libre).
fn resize(app: &mut App, id: u64, rz: canvas::Resize, scale: f32, painted: &[(u64, egui::Rect)], content: egui::Pos2) {
    // Début du geste : taille et position de départ ; les coins gauche / haut déplacent
    // le bloc, donc la signature passe en disposition libre.
    let start = match app.gesture {
        Some(Gesture::Resize { id: gid, acc, orig, pos }) if gid == id => (acc, orig, pos),
        _ => {
            let (mx, my) = rz.corner.moves_origin();
            if mx || my {
                ensure_free(app, painted, content, scale);
            }
            let Some(b) = block_mut(app, id) else { return };
            let Some((w, h, _)) = b.kind.size() else { return };
            (egui::Vec2::ZERO, (w, h), b.pos)
        }
    };
    let (acc, orig, pos) = (start.0 + rz.delta / scale, start.1, start.2);
    app.gesture = Some(Gesture::Resize { id, acc, orig, pos });
    let Some(b) = block_mut(app, id) else { return };
    let Some((_, _, mode)) = b.kind.size() else { return };
    let sign = rz.corner.sign();
    let grid = model::GRID as f32;
    let snap = |v: f32| (canvas::snap(v, grid)).max(grid);
    let (mut w, mut h) = (snap(orig.0 as f32 + sign.x * acc.x), snap(orig.1 as f32 + sign.y * acc.y));
    if mode == model::Resize::Square {
        // Carré : le plus grand des deux changements.
        let d = (sign.x * acc.x).max(sign.y * acc.y);
        w = snap(orig.0 as f32 + d);
        h = w;
    }
    b.kind.set_size(w as u16, h.max(0.0) as u16);
    // Coins gauche / haut : le bord opposé reste en place.
    if let (Some(p0), Some((nw, nh, _))) = (pos, b.kind.size()) {
        let (mx, my) = rz.corner.moves_origin();
        let dx = if mx { orig.0 as i32 - nw as i32 } else { 0 };
        let dy = if my && mode != model::Resize::Width { orig.1 as i32 - nh as i32 } else { 0 };
        b.pos = Some(Pos { x: (p0.x as i32 + dx).max(0) as u16, y: (p0.y as i32 + dy).max(0) as u16 });
    }
}

/// Menu du clic droit sur un bloc : apparence (couleur, opacité), dupliquer, supprimer.
fn context_menu(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    let Some(i) = selected_index(app) else {
        ui.close_menu();
        return;
    };
    let kind = app.project.signatures[app.active].blocks[i].kind.kind();
    ui.label(Text::LabelStrong.rich(lang.t(kind.key())).color(tk::TEXT_PRIMARY));
    ui.separator();
    appearance(app, ui, i);
    ui.separator();
    if ui.button(lang.t("editor.duplicate")).clicked() {
        duplicate_selected(app);
        ui.close_menu();
    }
    if ui.button(lang.t("editor.delete")).clicked() {
        delete_selected(app);
        ui.close_menu();
    }
}

/// Couleur et opacité du bloc `i` (menu du clic droit et panneau des propriétés).
fn appearance(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let lang = app.lang.clone();
    let theme = app.project.theme.clone();
    let texts = canvas::AppearanceTexts { color: &lang.t("appearance.color"), reset: &lang.t("appearance.reset"), opacity: &lang.t("appearance.opacity") };
    let b = &mut app.project.signatures[app.active].blocks[i];
    let default = default_color(&b.kind, &theme);
    match &mut b.kind {
        // Une forme a sa propre couleur de remplissage.
        BlockKind::Shape { fill, .. } => {
            let mut c = Some([fill.0, fill.1, fill.2]);
            if canvas::appearance_menu(ui, &mut c, [fill.0, fill.1, fill.2], &mut b.style.opacity, &texts) {
                let c = c.unwrap_or([fill.0, fill.1, fill.2]);
                *fill = Rgb(c[0], c[1], c[2]);
            }
        }
        _ => {
            let mut c = b.style.color.map(|c| [c.0, c.1, c.2]);
            if canvas::appearance_menu(ui, &mut c, [default.0, default.1, default.2], &mut b.style.opacity, &texts) {
                b.style.color = c.map(|c| Rgb(c[0], c[1], c[2]));
            }
        }
    }
}

/// Couleur principale d'un bloc quand aucune n'est choisie (celle du thème).
fn default_color(kind: &BlockKind, theme: &model::Theme) -> Rgb {
    match kind {
        BlockKind::Legal { .. } => theme.muted,
        BlockKind::Button { .. } => theme.accent,
        BlockKind::Separator { .. } => crate::html::RULE,
        BlockKind::Photo { .. } => crate::html::INITIALS_BG,
        BlockKind::Shape { fill, .. } => *fill,
        _ => theme.text,
    }
}

/// Fichiers déposés sur la fenêtre : sur un objet qui prend une image, elle le remplit ;
/// sur un autre bloc, un logo est ajouté après lui ; ailleurs sur la feuille (disposition
/// libre), un logo est posé à cet endroit ; hors de la feuille, image du bloc choisi.
fn handle_drop(app: &mut App, path: &std::path::Path) {
    let hint = std::mem::take(&mut app.drop_hint);
    let takes_image = |app: &mut App, id: u64| block_mut(app, id).is_some_and(|b| b.kind.image().is_some());
    match hint.target {
        Some(id) if takes_image(app, id) => {
            app.selected = Some(id);
            set_image_from(app, path);
        }
        Some(id) => {
            app.selected = Some(id);
            insert_image_block(app, path, None);
        }
        None if hint.inside => insert_image_block(app, path, hint.at),
        None => {
            if selected_index(app).is_some_and(|i| app.project.signatures[app.active].blocks[i].kind.image().is_some()) {
                set_image_from(app, path);
            } else {
                insert_image_block(app, path, None);
            }
        }
    }
}

/// Nouveau bloc Logo avec l'image du fichier, après le bloc choisi (ou au point `at` en
/// disposition libre).
fn insert_image_block(app: &mut App, path: &std::path::Path, at: Option<Pos>) {
    let lang = app.lang.clone();
    let mut block = app.project.new_block(Kind::Logo, &|k| lang.t(k));
    let free = app.current().is_some_and(|s| s.layout == Layout::Free);
    if free {
        block.pos = at.or_else(|| app.current().map(|s| crate::layout::below_all(s, &app.project.theme)));
    }
    insert_block(app, block);
    set_image_from(app, path);
}

// ── Propriétés ──────────────────────────────────────────────────────────────

fn properties(app: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = tk::SPACE_2;
    match selected_index(app) {
        Some(i) => block_properties(app, ui, i),
        None => signature_properties(app, ui),
    }
    ui.add_space(tk::SPACE_4);
    ui.separator();
    let lang = app.lang.clone();
    pe::panel_title(ui, &lang.t("editor.insert"));
    let labels: Vec<String> = Kind::ALL.iter().map(|k| lang.t(k.short_key())).collect();
    let items: Vec<(&str, &str)> = Kind::ALL.iter().zip(&labels).map(|(k, l)| (k.icon(), l.as_str())).collect();
    if let Some(i) = pe::insert_palette(ui, &items) {
        insert(app, Kind::ALL[i]);
    }
}

/// Aucun bloc choisi : réglages de la signature et thème commun.
fn signature_properties(app: &mut App, ui: &mut egui::Ui) {
    let lang = app.lang.clone();
    ui.label(Text::Heading.rich(lang.t("editor.signature")).color(tk::TEXT_PRIMARY));
    let Some(sig) = app.project.signatures.get_mut(app.active) else { return };
    field(ui, &lang.t("editor.name"), &mut sig.name, false);
    ui_kit::setting_row(ui, &lang.t("editor.width_label"), None, |ui| {
        ui.add(egui::DragValue::new(&mut sig.width).range(300..=MAX_WIDTH).suffix(" px"));
    });
    let before = sig.layout;
    choice(ui, "layout", &lang.t("editor.layout"), &mut sig.layout, &[(Layout::Aside, lang.t("editor.layout_aside")), (Layout::Stacked, lang.t("editor.layout_stacked")), (Layout::Free, lang.t("editor.layout_free"))]);
    ui_kit::setting_row(ui, &lang.t("editor.accent_bar"), None, |ui| {
        let t = lang.t(if sig.accent_bar { "settings.on" } else { "settings.off" });
        ui_kit::slider2(ui, &mut sig.accent_bar, &t);
    });
    // Marges : autour de la signature et entre les blocs ; « Sans marge » remet tout à 0.
    pe::panel_title(ui, &lang.t("margins.title"));
    ui_kit::setting_row(ui, &lang.t("margins.padding"), None, |ui| {
        ui.add(egui::DragValue::new(&mut sig.padding).range(0..=model::MAX_PADDING).suffix(" px"));
    });
    ui_kit::setting_row(ui, &lang.t("margins.gap"), None, |ui| {
        ui.add(egui::DragValue::new(&mut sig.gap).range(0..=model::MAX_GAP).suffix(" px"));
    });
    if ui_kit::button(ui, &lang.t("margins.none"), ButtonKind::Secondary).clicked() {
        sig.padding = 0;
        sig.gap = 0;
    }
    // Fond : transparent, couleur ou image.
    pe::panel_title(ui, &lang.t("background.title"));
    let mut kind = match sig.background {
        model::Background::None => 0usize,
        model::Background::Color(_) => 1,
        model::Background::Image { .. } => 2,
    };
    let kinds = [lang.t("background.none"), lang.t("background.color"), lang.t("background.image")];
    ui_kit::setting_row(ui, &lang.t("background.kind"), None, |ui| {
        if ui_kit::select(ui, "bg_kind", &mut kind, &kinds) {
            sig.background = match kind {
                1 => model::Background::Color(Rgb(0xF6, 0xF7, 0xF9)),
                2 => model::Background::Image { image: Default::default(), fallback: Rgb(0xF6, 0xF7, 0xF9) },
                _ => model::Background::None,
            };
        }
    });
    let mut pick_bg = false;
    match &mut sig.background {
        model::Background::None => {
            ui.label(Text::Caption.rich(lang.t("background.none_help")).color(tk::TEXT_MUTED));
        }
        model::Background::Color(c) => color_row(ui, &lang.t("background.color"), c),
        model::Background::Image { image, fallback } => {
            if ui_kit::button_icon(ui, ph::IMAGE, &lang.t("image.choose_image"), ButtonKind::Secondary).clicked() {
                pick_bg = true;
            }
            field(ui, &lang.t("fields.image_url"), &mut image.url, true);
            color_row(ui, &lang.t("background.fallback"), fallback);
            ui.label(Text::Caption.rich(lang.t("background.image_help")).color(tk::TEXT_MUTED));
        }
    }
    if pick_bg {
        if let Some(path) = rfd::FileDialog::new().add_filter(lang.t("fields.images"), &["png", "jpg", "jpeg"]).pick_file() {
            match crate::project::import_image(&mut app.project, &path) {
                Ok(name) => {
                    if let Some(model::Background::Image { image, .. }) = app.project.signatures.get_mut(app.active).map(|s| &mut s.background) {
                        image.asset = Some(name);
                    }
                }
                Err(e) => {
                    app.toasts.push(Tone::Error, lang.t("fields.image_refused"), e.to_string());
                }
            }
        }
        return;
    }
    let Some(sig) = app.project.signatures.get_mut(app.active) else { return };
    // Passage à « Libre » : chaque bloc garde la place où il était dessiné.
    if sig.layout == Layout::Free && before != Layout::Free {
        sig.layout = before;
        switch_to_free(app);
    }
    let Some(_) = app.project.signatures.get(app.active) else { return };
    ui.add_space(tk::SPACE_2);
    pe::panel_title(ui, &lang.t("theme.title"));
    let theme = &mut app.project.theme;
    color_row(ui, &lang.t("theme.text"), &mut theme.text);
    color_row(ui, &lang.t("theme.muted"), &mut theme.muted);
    color_row(ui, &lang.t("theme.accent"), &mut theme.accent);
    let fonts: Vec<String> = SAFE_FONTS.iter().map(|(n, _)| n.to_string()).collect();
    let mut fi = SAFE_FONTS.iter().position(|(_, stack)| theme.fonts.first().map(String::as_str) == stack.first().copied()).unwrap_or(0);
    ui_kit::setting_row(ui, &lang.t("theme.font"), None, |ui| {
        if ui_kit::select(ui, "font", &mut fi, &fonts) {
            theme.fonts = SAFE_FONTS[fi].1.iter().map(|s| s.to_string()).collect();
        }
    });
    ui_kit::setting_row(ui, &lang.t("theme.size"), None, |ui| {
        ui.add(egui::DragValue::new(&mut theme.size).range(9..=18).suffix(" px"));
    });
    ui.label(Text::Caption.rich(lang.t("theme.font_help")).color(tk::TEXT_MUTED));
}

fn color_row(ui: &mut egui::Ui, label: &str, color: &mut Rgb) {
    ui_kit::setting_row(ui, label, None, |ui| {
        let mut c = [color.0, color.1, color.2];
        if egui::color_picker::color_edit_button_srgb(ui, &mut c).changed() {
            *color = Rgb(c[0], c[1], c[2]);
        }
        ui.label(Text::Mono.rich(color.hex()).color(tk::TEXT_SECONDARY));
    });
}

fn block_properties(app: &mut App, ui: &mut egui::Ui, i: usize) {
    let lang = app.lang.clone();
    let Some(sig) = app.current() else { return };
    let (count, kind) = (sig.blocks.len(), sig.blocks[i].kind.kind());
    ui.label(Text::Heading.rich(lang.t(kind.key())).color(tk::TEXT_PRIMARY));
    let icons = [(ph::ARROW_UP, lang.t("editor.move_up"), i > 0), (ph::ARROW_DOWN, lang.t("editor.move_down"), i + 1 < count), (ph::COPY, lang.t("editor.duplicate"), true)];
    let icons: Vec<(&str, &str, bool)> = icons.iter().map(|(a, b, c)| (*a, b.as_str(), *c)).collect();
    let delete = lang.t("editor.delete");
    match pe::item_actions(ui, &icons, (ph::TRASH, &delete)) {
        Some(0) => move_selected(app, -1),
        Some(1) => move_selected(app, 1),
        Some(2) => duplicate_selected(app),
        Some(3) => {
            delete_selected(app);
            return;
        }
        _ => {}
    }
    let Some(i) = selected_index(app) else { return };
    let mut pick_image = false;
    let mut remove_image = false;
    let mut refresh_web = false;
    let mut typed_url = false;
    let web_busy = app.web_busy(app.project.signatures[app.active].blocks[i].id);
    let Some(sig) = app.project.signatures.get_mut(app.active) else { return };
    let t = |k: &str| lang.t(k);
    match &mut sig.blocks[i].kind {
        BlockKind::Identity { first, last, job, department, company } => {
            field(ui, &t("fields.first_name"), first, false);
            field(ui, &t("fields.last_name"), last, false);
            field(ui, &t("fields.job"), job, false);
            field(ui, &t("fields.department"), department, false);
            field(ui, &t("fields.company"), company, false);
        }
        BlockKind::Contact { phone, mobile, email, website, address, prefixes, links } => {
            field(ui, &t("fields.phone"), phone, false);
            field(ui, &t("fields.mobile"), mobile, false);
            field(ui, &t("fields.email"), email, false);
            field(ui, &t("fields.website"), website, false);
            field(ui, &t("fields.address"), address, false);
            choice(ui, "prefixes", &t("fields.prefixes"), prefixes, &[(Prefixes::Letter, t("fields.prefix_letter")), (Prefixes::None, t("fields.prefix_none"))]);
            ui_kit::setting_row(ui, &t("fields.clickable_links"), None, |ui| {
                let label = t(if *links { "settings.on" } else { "settings.off" });
                ui_kit::slider2(ui, links, &label);
            });
        }
        BlockKind::Logo { image, link, width } | BlockKind::Banner { image, link, width } => {
            image_fields(ui, &lang, image, &mut pick_image, &mut remove_image);
            field(ui, &t("fields.link"), link, false);
            ui_kit::setting_row(ui, &t("fields.display_width"), None, |ui| {
                ui.add(egui::DragValue::new(width).range(16..=MAX_WIDTH).suffix(" px"));
            });
        }
        BlockKind::Photo { image, shape, size } => {
            image_fields(ui, &lang, image, &mut pick_image, &mut remove_image);
            choice(ui, "shape", &t("fields.shape"), shape, &[(Shape::Round, t("fields.shape_round")), (Shape::Rounded, t("fields.shape_rounded")), (Shape::Square, t("fields.shape_square"))]);
            ui_kit::setting_row(ui, &t("fields.size"), None, |ui| {
                ui.add(egui::DragValue::new(size).range(32..=160).suffix(" px"));
            });
            ui.label(Text::Caption.rich(t("fields.photo_help")).color(tk::TEXT_MUTED));
        }
        BlockKind::Social { links, size } => {
            let names: Vec<String> = Network::ALL.iter().map(|n| n.name().to_string()).collect();
            let mut remove = None;
            for (k, l) in links.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let mut ni = Network::ALL.iter().position(|n| *n == l.network).unwrap_or(0);
                    if ui_kit::select(ui, ("net", k), &mut ni, &names) {
                        l.network = Network::ALL[ni];
                    }
                    if ui_kit::icon_button(ui, ph::X, &t("editor.delete")).clicked() {
                        remove = Some(k);
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut l.url).font(Text::Mono.font()).hint_text("https://").desired_width(ui.available_width() - 8.0));
            }
            if let Some(k) = remove {
                links.remove(k);
            }
            if ui_kit::button_icon(ui, ph::PLUS, &t("fields.add_network"), ButtonKind::Secondary).clicked() {
                links.push(SocialLink { network: Network::LinkedIn, url: String::new() });
            }
            ui_kit::setting_row(ui, &t("fields.size"), None, |ui| {
                ui.add(egui::DragValue::new(size).range(14..=40).suffix(" px"));
            });
        }
        BlockKind::Separator { style, thickness } => {
            choice(ui, "sep", &t("fields.separator_style"), style, &[(SeparatorStyle::Line, t("fields.separator_line")), (SeparatorStyle::Space, t("fields.separator_space"))]);
            if *style == SeparatorStyle::Line {
                ui_kit::setting_row(ui, &t("fields.thickness"), None, |ui| {
                    ui.add(egui::DragValue::new(thickness).range(1..=4).suffix(" px"));
                });
            }
        }
        BlockKind::Button { text, link } => {
            field(ui, &t("fields.button_text"), text, false);
            field(ui, &t("fields.link"), link, false);
            ui.label(Text::Caption.rich(t("fields.button_help")).color(tk::TEXT_MUTED));
        }
        BlockKind::Shape { shape, width, height, fill, image, link } => {
            choice(ui, "shape_kind", &t("fields.shape"), shape, &[(Shape::Rounded, t("fields.shape_rounded")), (Shape::Square, t("fields.shape_rect")), (Shape::Round, t("fields.shape_round"))]);
            ui_kit::setting_row(ui, &t("fields.display_width"), None, |ui| {
                ui.add(egui::DragValue::new(width).range(4..=MAX_WIDTH).suffix(" px"));
            });
            ui_kit::setting_row(ui, &t("fields.height"), None, |ui| {
                ui.add(egui::DragValue::new(height).range(4..=crate::html::MAX_SHAPE_HEIGHT as u16).suffix(" px"));
            });
            color_row(ui, &t("fields.fill"), fill);
            image_fields(ui, &lang, image, &mut pick_image, &mut remove_image);
            ui.label(Text::Caption.rich(t("fields.shape_image_help")).color(tk::TEXT_MUTED));
            field(ui, &t("fields.link"), link, false);
        }
        BlockKind::Text { text, size, bold, align, link } => {
            super::area(ui, &t("fields.text"), text);
            ui_kit::setting_row(ui, &t("fields.size"), None, |ui| {
                ui.add(egui::DragValue::new(size).range(8..=32).suffix(" px"));
            });
            ui_kit::setting_row(ui, &t("fields.bold"), None, |ui| {
                let label = t(if *bold { "settings.on" } else { "settings.off" });
                ui_kit::slider2(ui, bold, &label);
            });
            choice(ui, "align", &t("fields.align"), align, &[(Align::Left, t("fields.align_left")), (Align::Center, t("fields.align_center")), (Align::Right, t("fields.align_right"))]);
            field(ui, &t("fields.link"), link, false);
        }
        BlockKind::Qr { content, size, url } => {
            field(ui, &t("fields.qr_content"), content, true);
            ui.label(Text::Caption.rich(t("fields.qr_help")).color(tk::TEXT_MUTED));
            ui_kit::setting_row(ui, &t("fields.size"), None, |ui| {
                ui.add(egui::DragValue::new(size).range(48..=240).suffix(" px"));
            });
            field(ui, &t("fields.image_url"), url, true);
            ui.label(Text::Caption.rich(t("fields.image_url_help")).color(tk::TEXT_MUTED));
        }
        BlockKind::Web { url, mode, width, height, live, image, title, description, caption } => {
            // Adresse : la page est lue toute seule quand la saisie s'arrête.
            if field(ui, &t("fields.web_url"), url, true) {
                typed_url = true;
            }
            if !url.trim().is_empty() && crate::web::page_url(url).is_none() {
                ui.label(Text::Caption.rich(t("fields.web_url_refused")).color(tk::DANGER));
            }
            let before_mode = *mode;
            // « Image arrondie » (ancien rendu) seulement pour les blocs qui l'utilisent déjà.
            let mut modes = vec![(model::WebMode::Full, t("fields.web_full")), (model::WebMode::Card, t("fields.web_card"))];
            if *mode == model::WebMode::Image {
                modes.push((model::WebMode::Image, t("fields.web_image")));
            }
            choice(ui, "web_mode", &t("fields.web_mode"), mode, &modes);
            if *mode != before_mode {
                typed_url = true;
            }
            // Instantané : explication discrète (survol ou clic sur « ? »).
            ui.horizontal(|ui| {
                ui.label(Text::Caption.rich(t("fields.web_snapshot")).color(tk::TEXT_MUTED));
                pe::help_badge(ui, egui::Id::new(("web_snapshot", *width)), &t("fields.web_snapshot_title"), &t("fields.web_snapshot_help"));
            });
            if *mode == model::WebMode::Full {
                ui_kit::setting_row(ui, &t("fields.web_caption"), None, |ui| {
                    let label = t(if *caption { "settings.on" } else { "settings.off" });
                    ui_kit::slider2(ui, caption, &label);
                });
            }
            ui_kit::setting_row(ui, &t("fields.display_width"), None, |ui| {
                ui.add(egui::DragValue::new(width).range(120..=MAX_WIDTH).suffix(" px"));
            });
            ui_kit::setting_row(ui, &t("fields.height"), None, |ui| {
                ui.add(egui::DragValue::new(height).range(48..=400).suffix(" px"));
            });
            ui.add_enabled_ui(!web_busy, |ui| {
                let label = t(if web_busy { "fields.web_loading" } else { "fields.web_refresh" });
                if ui_kit::button_icon(ui, ph::ARROWS_CLOCKWISE, &label, ButtonKind::Secondary).clicked() {
                    refresh_web = true;
                }
            });
            let help = match mode {
                model::WebMode::Image => "fields.web_image_help",
                model::WebMode::Card => "fields.web_card_help",
                model::WebMode::Full => "fields.web_full_help",
            };
            ui.label(Text::Caption.rich(t(help)).color(tk::TEXT_MUTED));
            ui_kit::setting_row(ui, &t("fields.web_live"), None, |ui| {
                let label = t(if *live { "settings.on" } else { "settings.off" });
                ui_kit::slider2(ui, live, &label);
            });
            ui.add(egui::Label::new(Text::Caption.rich(t("fields.web_live_help")).color(tk::TEXT_MUTED)).wrap());
            if *live {
                field(ui, &t("fields.web_live_image"), &mut image.url, true);
                ui.label(Text::Caption.rich(t("fields.web_live_image_help")).color(tk::TEXT_MUTED));
            }
            if *mode == model::WebMode::Card {
                field(ui, &t("fields.web_title"), title, false);
                super::area(ui, &t("fields.web_description"), description);
            }
        }
        BlockKind::Html { code } => {
            ui.label(Text::Label.rich(t("code.block_code")).color(tk::TEXT_SECONDARY));
            ui.add(egui::TextEdit::multiline(code).code_editor().desired_rows(12).desired_width(ui.available_width() - 8.0));
            ui.horizontal(|ui| {
                if ui_kit::button_icon(ui, ph::TEXT_INDENT, &t("code.format"), ButtonKind::Secondary).clicked() {
                    *code = crate::code::pretty(&crate::code::sanitize(code));
                }
            });
            if crate::code::has_removed_parts(code) {
                ui.label(Text::Caption.rich(t("code.removed")).color(tk::WARNING));
            }
            ui.label(Text::Caption.rich(t("code.block_help")).color(tk::TEXT_MUTED));
        }
        BlockKind::Legal { text, size } => {
            super::area(ui, &t("fields.legal_text"), text);
            ui_kit::setting_row(ui, &t("fields.size"), None, |ui| {
                ui.add(egui::DragValue::new(size).range(8..=16).suffix(" px"));
            });
        }
    }
    if remove_image {
        if let Some(img) = app.project.signatures[app.active].blocks[i].kind.image_mut() {
            img.asset = None;
        }
    }
    ui.add_space(tk::SPACE_2);
    pe::panel_title(ui, &lang.t("appearance.title"));
    appearance(app, ui, i);
    if refresh_web {
        let id = app.project.signatures[app.active].blocks[i].id;
        app.start_web_fetch(id);
    }
    if typed_url {
        let id = app.project.signatures[app.active].blocks[i].id;
        app.web_typing = Some((id, app.now));
    }
    if pick_image {
        if let Some(path) = rfd::FileDialog::new().add_filter(lang.t("fields.images"), &["png", "jpg", "jpeg"]).pick_file() {
            set_image_from(app, &path);
        }
    }
}

/// Champs communs des images : fichier (choisir, retirer), adresse en ligne, texte alternatif.
fn image_fields(ui: &mut egui::Ui, lang: &crate::lang::Lang, image: &mut crate::model::ImageRef, pick: &mut bool, remove: &mut bool) {
    ui.label(Text::Label.rich(lang.t("fields.image")).color(tk::TEXT_SECONDARY));
    ui.horizontal(|ui| {
        let label = lang.t(if image.asset.is_some() { "fields.image_replace" } else { "image.choose_image" });
        if ui_kit::button_icon(ui, ph::IMAGE, &label, ButtonKind::Secondary).clicked() {
            *pick = true;
        }
        if image.asset.is_some() && ui_kit::icon_button(ui, ph::X, &lang.t("fields.image_remove")).clicked() {
            *remove = true;
        }
    });
    ui.label(Text::Caption.rich(lang.t("fields.image_drop")).color(tk::TEXT_MUTED));
    field(ui, &lang.t("fields.image_url"), &mut image.url, true);
    ui.label(Text::Caption.rich(lang.t("fields.image_url_help")).color(tk::TEXT_MUTED));
    field(ui, &lang.t("fields.alt"), &mut image.alt, false);
}

/// Image du fichier `path` pour le bloc choisi (s'il prend une image).
fn set_image_from(app: &mut App, path: &std::path::Path) {
    let Some(i) = selected_index(app) else { return };
    if app.project.signatures[app.active].blocks[i].kind.image().is_none() {
        return;
    }
    match crate::project::import_image(&mut app.project, path) {
        Ok(name) => {
            if let Some(img) = app.project.signatures[app.active].blocks[i].kind.image_mut() {
                img.asset = Some(name);
            }
        }
        Err(e) => {
            app.toasts.push(Tone::Error, app.lang.t("fields.image_refused"), e.to_string());
        }
    }
}
