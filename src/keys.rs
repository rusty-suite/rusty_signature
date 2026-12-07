//! Raccourcis clavier : une seule table, utilisée par la fenêtre d'aide F1 et par les
//! étiquettes affichées quand F1 est maintenue (voir `rusty_ui::help`). Les touches
//! elles-mêmes sont lues dans `App::shortcuts` et dans l'éditeur (`ui::editor`).

pub const SAVE: &str = "Ctrl+S";
pub const UNDO: &str = "Ctrl+Z";
pub const REDO: &str = "Ctrl+Y";
pub const PREV_NEXT: &str = "↑ / ↓";
pub const MOVE: &str = "Alt+↑ / Alt+↓";
pub const DUPLICATE: &str = "Ctrl+D";
pub const DELETE: &str = "Suppr";
pub const ZOOM: &str = "Ctrl+molette / Ctrl+0";

/// (touches, clé de texte de l'action).
pub const SHORTCUTS: &[(&str, &str)] = &[
    (SAVE, "common.save"),
    (UNDO, "common.undo"),
    (REDO, "common.redo"),
    (PREV_NEXT, "keys.choose"),
    (MOVE, "keys.move"),
    (DUPLICATE, "editor.duplicate"),
    (DELETE, "editor.delete"),
    (ZOOM, "keys.zoom"),
];

/// Lignes de la fenêtre d'aide, traduites.
pub fn help_rows(lang: &crate::lang::Lang) -> Vec<(String, String)> {
    SHORTCUTS.iter().map(|(k, t)| (k.to_string(), lang.t(t))).collect()
}
