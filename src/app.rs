//! État de Rusty Signature : projet ouvert, historique, sections, tâches du kit (réseau,
//! langues, mise à jour vérifiée, signature du programme) et châssis de la charte (menu
//! latéral, barre d'outils, barre d'état, fenêtres communes).

use crate::checks::{self, Check};
use crate::clients::Client;
use crate::html::ImageCache;
use crate::install::Destination;
use crate::lang::{self, Lang};
use crate::model::{Project, Signature, Theme};
use crate::render::Textures;
use rusty_core::settings::CommonSettings;
use rusty_core::update::{self, Release, UpdateStatus};
use rusty_ui::page_editor::Zoom;
use rusty_ui::rusty_logo::{Logo, LogoAnim};
use rusty_ui::{self as ui_kit, Tone};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Identifiant (dossier portable, journal, dépôt, mises à jour).
pub const APP_ID: &str = "rusty_signature";
pub const APP_NAME: &str = "Rusty Signature";
pub const LICENSE: &str = env!("CARGO_PKG_LICENSE");
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
pub const AUTHORS: &str = env!("CARGO_PKG_AUTHORS");

/// Historique : nombre d'états gardés, et délai sous lequel des modifications successives
/// (frappe dans un champ) forment une seule étape d'annulation.
const HISTORY_MAX: usize = 100;
const HISTORY_MERGE_SECS: f64 = 1.0;

/// Agent HTTP générique (jamais d'information personnelle).
pub fn user_agent() -> String {
    format!("{APP_ID}/{VERSION}")
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub common: CommonSettings,
    /// Menu réduit ou ouvert, par section (charte 12, §1).
    #[serde(default)]
    pub collapsed: BTreeMap<String, bool>,
    /// Dernier projet ouvert (sinon le projet par défaut du dossier de données).
    #[serde(default)]
    pub project: Option<PathBuf>,
}

/// Sections du menu (maquettes : quatre sections, charte 12 et 13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Library,
    Signature,
    Preview,
    Install,
}

impl Section {
    pub fn key(self) -> &'static str {
        match self {
            Section::Library => "library",
            Section::Signature => "signature",
            Section::Preview => "preview",
            Section::Install => "install",
        }
    }
}

/// (section, clé du libellé, icône Phosphor).
pub const SECTIONS: &[(Section, &str, &str)] = &[
    (Section::Library, "menu.library", rusty_ui::icons::phosphor::FOLDER),
    (Section::Signature, "menu.signature", rusty_ui::icons::phosphor::PEN_NIB),
    (Section::Preview, "menu.preview", rusty_ui::icons::phosphor::EYE),
    (Section::Install, "menu.install", rusty_ui::icons::phosphor::DOWNLOAD_SIMPLE),
];

/// Ce que l'annulation restaure (les images d'origine ne changent jamais : elles restent).
#[derive(Clone, PartialEq)]
pub struct Snapshot {
    pub theme: Theme,
    pub signatures: Vec<Signature>,
    pub next_id: u64,
}

pub struct App {
    pub lang: Lang,
    pub work_dir: PathBuf,
    pub settings: Settings,
    pub logo: Logo,
    pub toasts: ui_kit::Toasts,
    pub zones: ui_kit::Zones,
    pub key_help: ui_kit::KeyHelp,
    pub signature_badge: ui_kit::SignatureBadge,
    signature_rx: Option<Receiver<ui_kit::SignatureBadge>>,
    pub show_language: bool,
    pub show_settings: bool,
    pub show_update: bool,
    pub online: Option<bool>,
    net_rx: Option<Receiver<bool>>,
    lang_rx: Option<Receiver<Result<usize, String>>>,
    pub update: Option<Release>,
    update_rx: Option<Receiver<UpdateStatus>>,
    update_manual: bool,
    install_rx: Option<Receiver<Result<(), String>>>,
    args_rx: Receiver<Vec<String>>,

    pub section: Section,
    pub project: Project,
    pub project_path: PathBuf,
    pub dirty: bool,
    pub last_saved: Option<String>,
    /// Onglet (signature) actif et bloc choisi.
    pub active: usize,
    pub selected: Option<u64>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: f64,
    /// Augmente à chaque modification : le vérificateur ne tourne qu'après un changement.
    pub revision: u64,
    checks_key: Option<(u64, usize, Option<Client>)>,
    checks: Vec<Check>,
    pub cache: ImageCache,
    pub textures: Textures,
    pub zoom: Zoom,
    pub preview_client: Client,
    pub preview_dark: bool,
    pub destination: Destination,
    /// Mode d'image choisi par destination (indice dans `Destination::image_modes`).
    pub image_mode: BTreeMap<String, usize>,
    pub library_selected: usize,
    /// Bibliothèque : 0 blocs prêts à l'emploi, 1 modèles de signature.
    pub library_tab: usize,
    /// Heure de l'image en cours (animations du logo).
    pub now: f64,
    /// Geste en cours sur la feuille (déplacer, redimensionner).
    pub gesture: Option<crate::ui::editor::Gesture>,
    /// Fichier glissé au-dessus de la feuille : objet visé.
    pub drop_hint: crate::ui::editor::DropHint,
    /// Lectures de pages web en cours (bloc, résultat).
    web_jobs: Vec<(u64, crate::web::Job)>,
    /// Adresse de page en cours de saisie (bloc, moment de la dernière frappe) : lue toute
    /// seule une fois la saisie finie.
    pub web_typing: Option<(u64, f64)>,
    /// Vue du code HTML à la place de la feuille ; code compact (sinon lisible) ; code collé.
    pub code_view: bool,
    pub code_compact: bool,
    pub paste_code: String,
    /// Dernier dessin de la feuille : zone de chaque bloc, origine et échelle.
    pub last_painted: (Vec<(u64, egui::Rect)>, egui::Pos2, f32),
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, lang: Lang, work_dir: PathBuf, settings: Settings, args_rx: Receiver<Vec<String>>, rolled_back: Option<String>, args: Vec<String>) -> Self {
        ui_kit::install(&cc.egui_ctx);
        let tr = lang.clone();
        ui_kit::set_texts(&cc.egui_ctx, ui_kit::KitTexts::from_lookup(|k| tr.t(k)));
        let mut logo = Logo::new(LogoAnim::Scan);
        logo.play_launch(0.0);
        let project_path = settings.project.clone().unwrap_or_else(|| crate::project::default_path(&work_dir));
        let mut app = Self {
            lang,
            work_dir,
            settings,
            logo,
            toasts: ui_kit::Toasts::default(),
            zones: ui_kit::Zones::default(),
            key_help: ui_kit::KeyHelp::default(),
            signature_badge: ui_kit::SignatureBadge::Checking,
            signature_rx: Some(spawn_signature_check()),
            show_language: false,
            show_settings: false,
            show_update: false,
            online: None,
            net_rx: Some(rusty_core::net::check_in_background(user_agent())),
            lang_rx: None,
            update: None,
            update_rx: None,
            update_manual: false,
            install_rx: None,
            args_rx,
            section: Section::Signature,
            project: Project::default(),
            project_path: project_path.clone(),
            dirty: false,
            last_saved: None,
            active: 0,
            selected: None,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: f64::NEG_INFINITY,
            revision: 0,
            checks_key: None,
            checks: Vec::new(),
            cache: ImageCache::default(),
            textures: Textures::default(),
            zoom: Zoom::Scale(1.0),
            preview_client: Client::default(),
            preview_dark: false,
            destination: Destination::default(),
            image_mode: BTreeMap::new(),
            library_selected: 0,
            library_tab: 1,
            now: 0.0,
            gesture: None,
            drop_hint: Default::default(),
            web_jobs: Vec::new(),
            web_typing: None,
            last_painted: (Vec::new(), egui::Pos2::ZERO, 1.0),
            code_view: false,
            code_compact: false,
            paste_code: String::new(),
        };
        // Projet passé en argument (« Ouvrir avec »), sinon le dernier.
        let from_args = args.iter().map(PathBuf::from).find(|p| p.join("projet.toml").is_file());
        let path = from_args.unwrap_or(project_path);
        if path.join("projet.toml").is_file() {
            app.open_project(&path);
        } else {
            // Premier lancement : projet d'exemple, enregistré tout de suite à sa place.
            let lang = app.lang.clone();
            app.project = Project::new(&|k| lang.t(k));
            app.project_path = path;
            app.save();
        }
        if let Some(v) = rolled_back {
            let text = app.lang.tf("kit.update_restored_text", &[("version", &v)]);
            app.toasts.push(Tone::Warning, app.lang.t("kit.update_restored"), text);
        }
        app
    }

    // ── Projet ──────────────────────────────────────────────────────────────

    pub fn open_project(&mut self, path: &std::path::Path) {
        match crate::project::load(path) {
            Ok(p) => {
                self.project = p;
                self.project_path = path.to_path_buf();
                self.dirty = false;
                self.active = 0;
                self.selected = None;
                self.undo.clear();
                self.redo.clear();
                self.cache = ImageCache::default();
                self.textures = Textures::default();
                self.revision += 1;
                self.settings.project = Some(path.to_path_buf());
                self.save_settings();
                // Pages web suivies automatiquement : relues à l'ouverture.
                let live: Vec<u64> = self.project.signatures.iter().flat_map(|s| s.blocks.iter()).filter(|b| matches!(b.kind, crate::model::BlockKind::Web { live: true, .. })).map(|b| b.id).collect();
                for id in live {
                    self.start_web_fetch(id);
                }
            }
            Err(e) => {
                log::warn!("Projet illisible : {e}");
                self.toasts.push(Tone::Error, self.lang.t("project.open_failed"), e.to_string());
            }
        }
    }

    pub fn new_project(&mut self, path: PathBuf) {
        let lang = self.lang.clone();
        self.project = Project::new(&|k| lang.t(k));
        self.project_path = path;
        self.active = 0;
        self.selected = None;
        self.undo.clear();
        self.redo.clear();
        self.revision += 1;
        self.save();
        self.settings.project = Some(self.project_path.clone());
        self.save_settings();
    }

    pub fn save(&mut self) {
        for gone in crate::project::prune_images(&mut self.project) {
            self.cache.forget(&gone);
            self.textures.forget(&gone);
        }
        match crate::project::save(&self.project, &self.project_path) {
            Ok(()) => {
                self.dirty = false;
                self.last_saved = Some(chrono::Local::now().format("%H:%M").to_string());
            }
            Err(e) => {
                log::warn!("Projet non enregistré : {e}");
                self.toasts.push(Tone::Error, self.lang.t("project.save_failed"), e.to_string());
            }
        }
    }

    pub fn current(&self) -> Option<&Signature> {
        self.project.signatures.get(self.active)
    }

    pub fn current_mut(&mut self) -> Option<&mut Signature> {
        self.project.signatures.get_mut(self.active)
    }

    // ── Historique ──────────────────────────────────────────────────────────

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { theme: self.project.theme.clone(), signatures: self.project.signatures.clone(), next_id: self.project.next_id }
    }

    fn restore(&mut self, s: Snapshot) {
        self.project.theme = s.theme;
        self.project.signatures = s.signatures;
        self.project.next_id = s.next_id;
        self.active = self.active.min(self.project.signatures.len().saturating_sub(1));
        self.dirty = true;
        self.revision += 1;
    }

    /// À appeler après l'interface avec l'état d'avant : une modification ajoute une étape
    /// d'annulation (les frappes rapprochées n'en font qu'une).
    pub fn record(&mut self, before: Snapshot, now: f64) {
        if before == self.snapshot() {
            return;
        }
        if now - self.last_edit > HISTORY_MERGE_SECS {
            self.undo.push(before);
            if self.undo.len() > HISTORY_MAX {
                self.undo.remove(0);
            }
        }
        self.last_edit = now;
        self.redo.clear();
        self.dirty = true;
        self.revision += 1;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.restore(s);
            self.last_edit = f64::NEG_INFINITY;
        }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.restore(s);
            self.last_edit = f64::NEG_INFINITY;
        }
    }

    // ── Pages web ───────────────────────────────────────────────────────────

    pub fn web_busy(&self, id: u64) -> bool {
        self.web_jobs.iter().any(|(b, _)| *b == id)
    }

    /// Lit la page du bloc `id` en arrière-plan (capture ou carte selon son mode).
    pub fn start_web_fetch(&mut self, id: u64) {
        // Nouvelle lecture : le résultat d'une lecture précédente du même bloc est ignoré.
        self.web_jobs.retain(|(b, _)| *b != id);
        let Some(crate::model::BlockKind::Web { url, mode, width, height, .. }) = self.project.signatures.iter().flat_map(|s| s.blocks.iter()).find(|b| b.id == id).map(|b| b.kind.clone()) else { return };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let r = match mode {
                crate::model::WebMode::Image => crate::web::capture(&url, width as u32, height as u32),
                crate::model::WebMode::Card => crate::web::fetch_card(&url),
                crate::model::WebMode::Full => crate::web::fetch_full(&url, width as u32, height as u32),
            };
            let _ = tx.send(r.map(|f| (url, f)));
        });
        self.web_jobs.push((id, rx));
    }

    /// Résultats des lectures : image gardée dans le projet, titre, description, adresse
    /// de l'image d'aperçu du site (mise à jour automatique).
    fn poll_web(&mut self, ctx: &egui::Context) {
        // Saisie d'une adresse finie depuis 0,8 s : la page est lue toute seule.
        if let Some((id, at)) = self.web_typing {
            if self.now - at > 0.8 {
                self.web_typing = None;
                self.start_web_fetch(id);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        if self.web_jobs.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
        let mut done = Vec::new();
        self.web_jobs.retain(|(id, rx)| match rx.try_recv() {
            Ok(r) => {
                done.push((*id, r));
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => false,
        });
        for (id, r) in done {
            match r {
                Ok((asked, f)) => {
                    let asset = f.image.clone().and_then(|bytes| crate::project::add_image(&mut self.project, bytes).ok());
                    if let Some(crate::model::BlockKind::Web { url, mode, image, title, description, .. }) = self.project.signatures.iter_mut().flat_map(|s| s.blocks.iter_mut()).find(|b| b.id == id).map(|b| &mut b.kind) {
                        // Adresse résolue (redirections), si la saisie n'a pas changé entre-temps.
                        if *url == asked && !f.final_url.is_empty() && *url != f.final_url {
                            *url = f.final_url.clone();
                        }
                        if asset.is_some() {
                            image.asset = asset;
                        }
                        if !f.title.is_empty() {
                            *title = f.title;
                        }
                        if !f.description.is_empty() {
                            *description = f.description;
                        }
                        // Carte, Complète : l'image d'aperçu publiée par le site (suivie en mode auto).
                        if *mode != crate::model::WebMode::Image && !f.image_url.is_empty() {
                            image.url = f.image_url;
                        }
                        self.dirty = true;
                        self.revision += 1;
                    }
                }
                Err(crate::web::Error::NoBrowser) => {
                    self.toasts.push(Tone::Warning, self.lang.t("web.no_browser"), self.lang.t("web.no_browser_text"));
                }
                Err(e) => {
                    self.toasts.push(Tone::Error, self.lang.t("web.failed"), e.to_string());
                }
            }
        }
    }

    // ── Vérificateur ────────────────────────────────────────────────────────

    /// Vérifications de la signature active pour `client`, recalculées après modification.
    pub fn checks(&mut self, client: Option<Client>) -> Vec<Check> {
        let key = (self.revision, self.active, client);
        if self.checks_key != Some(key) {
            self.checks = match self.project.signatures.get(self.active) {
                Some(sig) => checks::run(&self.project, sig, client, &mut self.cache),
                None => Vec::new(),
            };
            self.checks_key = Some(key);
        }
        self.checks.clone()
    }

    // ── Kit ─────────────────────────────────────────────────────────────────

    pub fn save_settings(&self) {
        if let Err(e) = rusty_core::settings::save(&self.work_dir, &self.settings) {
            log::warn!("Réglages non enregistrés : {e}");
        }
    }

    pub fn reload_language(&mut self, ctx: &egui::Context) {
        self.lang = lang::load(&self.work_dir, &self.settings.common.language);
        let tr = self.lang.clone();
        ui_kit::set_texts(ctx, ui_kit::KitTexts::from_lookup(|k| tr.t(k)));
    }

    /// « Exporter le journal » (À propos) : dossier personnel et nom du compte masqués.
    pub fn export_log(&mut self) {
        let Some(dest) = rfd::FileDialog::new().set_file_name(format!("{APP_ID}-journal.log")).add_filter("Log", &["log", "txt"]).save_file() else {
            return;
        };
        let log = self.work_dir.join(format!("{APP_ID}.log"));
        match rusty_core::journal::export(&log, &dest) {
            Ok(()) => self.toasts.push(Tone::Success, self.lang.t("kit.log_exported"), dest.display().to_string()),
            Err(e) => self.toasts.push(Tone::Error, self.lang.t("kit.log_exported"), e.to_string()),
        };
    }

    /// Réseau, langues distantes, mise à jour, signature, second lancement.
    fn poll_kit(&mut self, ctx: &egui::Context) {
        if let Some(online) = self.net_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.net_rx = None;
            self.online = Some(online);
            if online {
                let (dir, ua) = (self.work_dir.clone(), user_agent());
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(rusty_core::lang::refresh_remote(APP_ID, lang::PACKS, &dir, &ua));
                });
                self.lang_rx = Some(rx);
                if self.settings.common.check_updates {
                    self.start_update_check(false);
                }
            }
        }
        if let Some(Ok(n)) = self.lang_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.lang_rx = None;
            if n > 0 {
                self.reload_language(ctx);
            }
        }
        if let Some(sig) = self.signature_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.signature_badge = sig;
            self.signature_rx = None;
        }
        if let Some(status) = self.update_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.update_rx = None;
            let manual = std::mem::take(&mut self.update_manual);
            match status {
                UpdateStatus::Available(release) => {
                    self.update = Some(release);
                    if manual {
                        self.show_update = true;
                    }
                }
                UpdateStatus::UpToDate => {
                    if manual {
                        self.toasts.push(Tone::Success, self.lang.t("kit.update_up_to_date"), String::new());
                    }
                }
                UpdateStatus::RateLimited => {
                    self.toasts.push(Tone::Warning, self.lang.t("kit.update_rate_limited"), String::new());
                }
                UpdateStatus::Failed(e) => {
                    log::warn!("Vérification des mises à jour impossible : {e}");
                    if manual {
                        self.toasts.push(Tone::Error, self.lang.t("kit.update_failed"), e);
                    }
                }
            }
        }
        if let Some(result) = self.install_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.install_rx = None;
            match result {
                Ok(()) => {
                    // Modifications enregistrées avant le redémarrage.
                    if self.dirty {
                        self.save();
                    }
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => {
                    self.show_update = false;
                    self.toasts.push(Tone::Error, self.lang.t("kit.update_failed"), e);
                }
            }
        }
        // Second lancement (« Ouvrir avec ») : le projet s'ouvre ici.
        for args in self.args_rx.try_iter().collect::<Vec<_>>() {
            if let Some(p) = args.iter().map(PathBuf::from).find(|p| p.join("projet.toml").is_file()) {
                if self.dirty {
                    self.save();
                }
                self.open_project(&p);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    pub fn start_update_check(&mut self, manual: bool) {
        if self.update_rx.is_some() {
            return;
        }
        let (dir, ua) = (self.work_dir.clone(), user_agent());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let f = if manual { update::check_now } else { update::check_throttled };
            let _ = tx.send(f(&dir, APP_ID, APP_ID, VERSION, &ua));
        });
        self.update_rx = Some(rx);
        self.update_manual = manual;
    }

    pub fn checking_update(&self) -> bool {
        self.update_rx.is_some()
    }

    fn start_install(&mut self) {
        let Some(release) = self.update.clone() else { return };
        let (dir, ua) = (self.work_dir.clone(), user_agent());
        let (checksum_text, unsigned_text) = (self.lang.t("kit.update_checksum"), self.lang.t("kit.update_unsigned"));
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let r = update::install(&release, VERSION, &dir, &ua).map_err(|e| match e {
                update::UpdateError::Checksum => checksum_text,
                update::UpdateError::Unsigned => unsigned_text,
                other => other.to_string(),
            });
            let _ = tx.send(r);
        });
        self.install_rx = Some(rx);
    }

    pub fn app_info(&self) -> ui_kit::AppInfo {
        ui_kit::AppInfo { name: APP_NAME.into(), description: self.lang.t("app.description"), version: VERSION.into() }
    }

    fn kit_windows(&mut self, ctx: &egui::Context) {
        let lang = self.lang.clone();
        let tr = |k: &str| lang.t(k);
        let langs: Vec<(String, String)> = rusty_core::lang::STEMS.iter().map(|s| (s.to_string(), rusty_core::lang::language_name(lang::PACKS, s))).collect();
        let folder = self.work_dir.join("lang").display().to_string();
        if let Some(stem) = ui_kit::language_window(ctx, &mut self.show_language, &tr, &lang.stem, &langs, &folder) {
            self.settings.common.language = stem;
            self.save_settings();
            self.reload_language(ctx);
        }
        crate::ui::settings::show(self, ctx);
        let rows = crate::keys::help_rows(&lang);
        ui_kit::help_window(ctx, &mut self.key_help, &tr, &rows);
        if let Some(v) = self.update.as_ref().map(|r| r.version.clone()) {
            let installing = self.install_rx.is_some();
            if ui_kit::update_window(ctx, &mut self.show_update, &tr, &v, installing) == ui_kit::UpdateChoice::Install && !installing {
                self.start_install();
            }
        }
    }

    /// Barre d'état, menu latéral (réduit mémorisé par section) et barre d'outils.
    fn chrome(&mut self, ctx: &egui::Context) -> ui_kit::ChromeAction {
        let lang = self.lang.clone();
        let languages = lang.tf("kit.languages_count", &[("count", &rusty_core::lang::STEMS.len().to_string())]);
        let update_version = self.update.as_ref().map(|r| r.version.clone());
        let saved = self.last_saved.as_ref().map(|t| lang.tf("common.saved_at", &[("time", t)]));
        let mut extras = Vec::new();
        if let Some(t) = &saved {
            extras.push(ui_kit::StatusExtra { icon: Some(ui_kit::icons::phosphor::FLOPPY_DISK), icon_color: rusty_ui::tokens::TEXT_SECONDARY, text: t, mono: false, hover: None });
        }
        let status = ui_kit::status_bar_with(ctx, &ui_kit::StatusInfo { online: self.online, languages: &languages, update: update_version.as_deref(), version: VERSION }, &extras);
        let mut action = status.action;
        let info = self.app_info();
        let labels: Vec<String> = SECTIONS.iter().map(|(_, key, _)| lang.t(key)).collect();
        let open = self.project.signatures.len();
        let entries: Vec<ui_kit::SidebarEntry> = SECTIONS
            .iter()
            .zip(&labels)
            .map(|((s, _, icon), label)| ui_kit::SidebarEntry { icon, label, count: (*s == Section::Signature).then_some(open), alert: 0 })
            .collect();
        let mut selected = SECTIONS.iter().position(|(s, _, _)| *s == self.section).unwrap_or(0);
        // Menu réduit par défaut partout (place aux feuilles, maquettes).
        let key = self.section.key();
        let mut collapsed = self.settings.collapsed.get(key).copied().unwrap_or(true);
        let before = collapsed;
        let a = ui_kit::sidebar_entries(ctx, &mut self.logo, &info, &entries, &mut selected, &mut collapsed);
        if a != ui_kit::ChromeAction::None {
            action = a;
        }
        if collapsed != before {
            self.settings.collapsed.insert(key.to_string(), collapsed);
            self.save_settings();
        }
        self.section = SECTIONS[selected.min(SECTIONS.len() - 1)].0;
        let title = labels[selected.min(labels.len() - 1)].clone();
        let mut toolbar = crate::ui::ToolbarAction::None;
        let a = ui_kit::toolbar_titled(ctx, &title, None, |ui| toolbar = crate::ui::toolbar(self, ui));
        if a != ui_kit::ChromeAction::None {
            action = a;
        }
        crate::ui::run_toolbar(self, ctx, toolbar);
        action
    }

    /// Raccourcis valables partout (les touches de l'éditeur sont dans `ui::editor`).
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers as M};
        // Rétablir avant annuler : egui laisse Maj facultative, Ctrl+Maj+Z serait lu comme Ctrl+Z.
        let (save, redo, undo, new_sig, open, next_tab, prev_tab) = ctx.input_mut(|i| {
            let save = i.consume_key(M::COMMAND, Key::S);
            let redo = i.consume_key(M::COMMAND | M::SHIFT, Key::Z) || i.consume_key(M::COMMAND, Key::Y);
            let undo = i.consume_key(M::COMMAND, Key::Z);
            let new_sig = i.consume_key(M::COMMAND, Key::N);
            let open = i.consume_key(M::COMMAND, Key::O);
            let prev_tab = i.consume_key(M::COMMAND | M::SHIFT, Key::Tab);
            let next_tab = i.consume_key(M::COMMAND, Key::Tab);
            (save, redo, undo, new_sig, open, next_tab, prev_tab)
        });
        if save {
            self.save();
        }
        // Annuler / rétablir agissent sur tout le projet, même depuis un champ : chaque
        // frappe est déjà une étape de l'historique. Le champ perd le focus pour afficher
        // la valeur restaurée.
        if undo || redo {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            if redo {
                self.redo();
            } else {
                self.undo();
            }
        }
        if new_sig {
            let lang = self.lang.clone();
            self.active = crate::templates::add(&mut self.project, crate::templates::DEFAULT, &|k| lang.t(k));
            self.selected = None;
            self.section = Section::Signature;
        }
        if open {
            crate::ui::run_toolbar(self, ctx, crate::ui::ToolbarAction::OpenProject);
        }
        let n = self.project.signatures.len().max(1);
        if next_tab {
            self.active = (self.active + 1) % n;
            self.selected = None;
        }
        if prev_tab {
            self.active = (self.active + n - 1) % n;
            self.selected = None;
        }
    }
}

/// Signature de l'exécutable, lue en arrière-plan au démarrage.
fn spawn_signature_check() -> Receiver<ui_kit::SignatureBadge> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        use rusty_core::signature::{check_self, Signature};
        let badge = match check_self() {
            Signature::Trusted { signer, timestamped } => ui_kit::SignatureBadge::Signed { signer, timestamped },
            Signature::Unknown(_) if !cfg!(windows) => ui_kit::SignatureBadge::Unsupported,
            _ => ui_kit::SignatureBadge::NotSigned,
        };
        let _ = tx.send(badge);
    });
    rx
}

impl eframe::App for App {
    /// Fermeture : les modifications en attente sont enregistrées.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty {
            self.save();
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        self.now = now;
        self.zones.begin_frame(ctx);
        self.key_help.begin_frame(ctx);
        self.poll_kit(ctx);
        self.poll_web(ctx);
        self.shortcuts(ctx);

        let before = self.snapshot();
        let action = self.chrome(ctx);
        match action {
            // « À propos » est dans la fenêtre des paramètres (rouage).
            ui_kit::ChromeAction::Settings | ui_kit::ChromeAction::About => self.show_settings = true,
            ui_kit::ChromeAction::Language => self.show_language = true,
            ui_kit::ChromeAction::Update => self.show_update = true,
            ui_kit::ChromeAction::None => {}
        }
        match self.section {
            Section::Library => crate::ui::library::show(self, ctx),
            Section::Signature => crate::ui::editor::show(self, ctx),
            Section::Preview => crate::ui::preview::show(self, ctx),
            Section::Install => crate::ui::install::show(self, ctx),
        }
        self.record(before, now);

        self.kit_windows(ctx);
        self.toasts.show(ctx);
        self.zones.end_frame(ctx);
    }
}





