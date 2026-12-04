//! Atajos globales: andan con el foco en la reunion y con la ventana escondida.

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::{window, AppState};

/// (atajo, accion). La lista tambien la muestra la ayuda de la interfaz (`hotkeys_list`).
pub const KEYS: &[(&str, &str)] = &[
    ("ctrl+shift+space", "Show / hide Umbra"),
    ("ctrl+shift+enter", "Ask Claude about what was just said"),
    ("ctrl+shift+l", "Start / stop listening"),
    ("ctrl+shift+x", "Click-through on / off"),
    ("ctrl+shift+up", "Scroll the answer up"),
    ("ctrl+shift+down", "Scroll the answer down"),
];

fn action(app: &AppHandle, key: &str) {
    match key {
        "ctrl+shift+space" => window::toggle(app),
        "ctrl+shift+enter" => {
            app.state::<AppState>().hub.ask("manual", None);
        }
        "ctrl+shift+l" => {
            let hub = app.state::<AppState>().hub.clone();
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = hub.listen(!hub.is_listening()).await {
                    let _ = h.emit("error", e.to_string());
                }
            });
        }
        "ctrl+shift+x" => window::toggle_click_through(app),
        "ctrl+shift+up" => {
            let _ = app.emit("scroll", -1);
        }
        "ctrl+shift+down" => {
            let _ = app.emit("scroll", 1);
        }
        _ => {}
    }
}

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut: &Shortcut, ev| {
            if ev.state != ShortcutState::Pressed {
                return;
            }
            if let Some((k, _)) = KEYS.iter().find(|(k, _)| k.parse::<Shortcut>().is_ok_and(|s| s.id() == shortcut.id())) {
                action(app, k);
            }
        })
        .build()
}

/// Registra los atajos. Uno ocupado por otro programa se saltea y se avisa.
pub fn register(app: &AppHandle) -> Vec<String> {
    let mut busy = Vec::new();
    for (k, _) in KEYS {
        if app.global_shortcut().register(*k).is_err() {
            busy.push(k.to_string());
        }
    }
    busy
}
