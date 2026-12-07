//! Raccourcis clavier : une seule table, utilisée par la fenêtre d'aide F1 et par les
//! étiquettes affichées quand F1 est maintenue (voir `rusty_ui::help`). Les touches
//! elles-mêmes sont lues dans `App::shortcuts` et dans l'éditeur (`ui::editor`).

pub const SAVE: &str = "Ctrl+S";
pub const UNDO: &str = "Ctrl+Z";
pub const REDO: &str = "Ctrl+Y / Ctrl+Maj+Z";
pub const NEW: &str = "Ctrl+N";
pub const OPEN: &str = "Ctrl+O";
pub const TABS: &str = "Ctrl+Tab / Ctrl+Maj+Tab";
pub const COPY: &str = "Ctrl+C";
pub const CUT: &str = "Ctrl+X";
pub const PASTE: &str = "Ctrl+V";
pub const DUPLICATE: &str = "Ctrl+D";
pub const DELETE: &str = "Suppr / Retour arrière";
pub const DESELECT: &str = "Échap";
pub const PREV_NEXT: &str = "↑ / ↓";
pub const NUDGE: &str = "← → ↑ ↓ (Maj : 1 px)";
pub const MOVE: &str = "Alt+↑ / Alt+↓";
pub const ZOOM: &str = "Ctrl+molette / Ctrl+0";

/// (touches, clé de texte de l'action).
pub const SHORTCUTS: &[(&str, &str)] = &[
    (SAVE, "common.save"),
    (UNDO, "common.undo"),
    (REDO, "common.redo"),
    (NEW, "common.new_signature"),
    (OPEN, "project.open"),
    (TABS, "keys.tabs"),
    (COPY, "keys.copy"),
    (CUT, "keys.cut"),
    (PASTE, "keys.paste"),
    (DUPLICATE, "editor.duplicate"),
    (DELETE, "editor.delete"),
    (DESELECT, "keys.deselect"),
    (PREV_NEXT, "keys.choose"),
    (NUDGE, "keys.nudge"),
    (MOVE, "keys.move"),
    (ZOOM, "keys.zoom"),
];

/// Lignes de la fenêtre d'aide, traduites.
pub fn help_rows(lang: &crate::lang::Lang) -> Vec<(String, String)> {
    SHORTCUTS.iter().map(|(k, t)| (k.to_string(), lang.t(t))).collect()
}
