#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// =============================================================================
// Rusty Signature : point d'entrée
//
// Éditeur de signatures e-mail en HTML compatible avec tous les clients : blocs, thème,
// aperçu simulé par client, vérificateur, copie et export. Avant l'interface : dossier de
// données portable, journal, réglages, contrôle de la dernière mise à jour (retour arrière
// automatique) et instance unique (un second lancement transmet son projet).
// =============================================================================

mod app;
mod checks;
mod clients;
mod code;
mod html;
mod images;
mod install;
mod keys;
mod lang;
mod web;
mod layout;
mod model;
mod project;
mod render;
mod templates;
mod ui;

use rusty_core::{instance, journal, settings, update};

fn main() -> eframe::Result<()> {
    let work_dir = rusty_core::paths::data_dir(app::APP_ID);
    journal::init(app::APP_ID, app::VERSION, &work_dir);
    rusty_core::lang::install_local(lang::PACKS, &work_dir, app::VERSION);

    let settings: app::Settings = settings::load(&work_dir);
    let rolled_back = match update::startup(&work_dir, app::VERSION) {
        update::Startup::Relaunched => return Ok(()),
        update::Startup::RolledBack(v) => Some(v),
        update::Startup::Normal => None,
    };
    // Projet passé en argument (« Ouvrir avec », glisser le dossier sur l'exécutable).
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args_rx = match instance::start(app::APP_ID, &args) {
        instance::Instance::Primary(rx) => rx,
        instance::Instance::Secondary => return Ok(()),
    };
    update::mark_healthy_later(work_dir.clone());

    let lang = lang::load(&work_dir, &settings.common.language);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            // Linux (Wayland) : identifiant = nom du lanceur du paquet (.desktop), pour que le dock et la barre des tâches affichent le logo du programme.
            .with_app_id("rusty_signature")
            .with_inner_size([1200.0, 720.0])
            .with_min_inner_size([900.0, 520.0])
            .with_title(app::APP_NAME)
            .with_drag_and_drop(true)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/img/logo-app-256.png")).unwrap_or_default()),
        // Centrée : la fenêtre reste au-dessus de la barre des tâches sur un écran 1080p à 150 %.
        centered: true,
        ..Default::default()
    };
    eframe::run_native(app::APP_NAME, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, lang, work_dir, settings, args_rx, rolled_back, args)))))
}
