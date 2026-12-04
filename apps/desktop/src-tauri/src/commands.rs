//! Comandos de la interfaz. Finitos: la logica esta en `umbra-core`.

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use umbra_core::config::Settings;
use umbra_core::{models, Error};

use crate::{hotkeys, window, AppState};

/// Todo lo que la interfaz necesita al arrancar.
#[tauri::command]
pub fn snapshot(st: State<AppState>) -> Value {
    let mut v = st.hub.snapshot();
    v["settings"] = json!(public_settings(&st.hub.settings()));
    v["has_key"] = json!(st.hub.has_deepgram_key());
    v["status"] = json!(st.hub.status());
    v["click_through"] = json!(st.click_through.load(std::sync::atomic::Ordering::SeqCst));
    v["hotkeys"] = json!(hotkeys::KEYS.iter().map(|(k, d)| json!({ "keys": k, "action": d })).collect::<Vec<_>>());
    v["busy_hotkeys"] = json!(*st.busy_hotkeys.lock().unwrap());
    v
}

/// Los ajustes sin la key de Deepgram (ni cifrada sale de Rust).
fn public_settings(s: &Settings) -> Settings {
    Settings { deepgram_key: None, ..s.clone() }
}

#[tauri::command]
pub async fn settings_set(app: AppHandle, settings: Settings) -> Result<Settings, Error> {
    let hub = app.state::<AppState>().hub.clone();
    let saved = hub.apply_settings(settings).await?;
    window::set_hidden_from_capture(&app, saved.hide_from_capture);
    crate::set_tray_visible(&app, saved.tray);
    Ok(public_settings(&saved))
}

#[tauri::command]
pub async fn deepgram_key_set(app: AppHandle, key: String) -> Result<bool, Error> {
    let hub = app.state::<AppState>().hub.clone();
    hub.set_deepgram_key(&key).await?;
    Ok(hub.has_deepgram_key())
}

#[tauri::command]
pub async fn listen(app: AppHandle, on: bool) -> Result<(), Error> {
    let hub = app.state::<AppState>().hub.clone();
    hub.listen(on).await
}

#[tauri::command]
pub fn ask(st: State<AppState>, question: Option<String>) {
    let q = question.map(|q| q.trim().to_string()).filter(|q| !q.is_empty());
    st.hub.ask("manual", q);
}

#[tauri::command]
pub fn clear(st: State<AppState>) {
    st.hub.clear();
}

#[cfg(windows)]
#[tauri::command]
pub async fn apps() -> Vec<umbra_core::audio::AppAudio> {
    tauri::async_runtime::spawn_blocking(umbra_core::audio::list_apps).await.unwrap_or_default()
}

#[tauri::command]
pub fn models_list(st: State<AppState>) -> Vec<models::ModelInfo> {
    models::list(st.hub.dir())
}

/// Baja un modelo de fondo; el progreso llega como evento `model` (0 a 100, o error).
#[tauri::command]
pub fn model_download(app: AppHandle, name: String) {
    let dir = app.state::<AppState>().hub.dir().to_path_buf();
    std::thread::spawn(move || {
        let r = models::download(&dir, &name, |pct| {
            let _ = app.emit("model", json!({ "name": name, "pct": pct }));
        });
        let done = match r {
            Ok(_) => json!({ "name": name, "pct": 100, "done": true }),
            Err(e) => json!({ "name": name, "error": e.to_string() }),
        };
        let _ = app.emit("model", done);
    });
}

/// Como conectar Claude Code: por channel (las preguntas le llegan solas) o MCP comun.
#[tauri::command]
pub fn mcp_info(st: State<AppState>) -> Value {
    let s = st.hub.settings();
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "umbra.exe".into());
    json!({
        "channel_add": format!("claude mcp add umbra -- \"{exe}\" --channel"),
        "channel_run": "claude --dangerously-load-development-channels server:umbra",
        "http_add": format!(
            "claude mcp add --transport http umbra http://127.0.0.1:{}/mcp --header \"Authorization: Bearer {}\"",
            s.port, s.mcp_token
        ),
        "http_prompt": "Use the umbra MCP: loop wait → answer until I say stop.",
    })
}

#[tauri::command]
pub fn copy(app: AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn window_hide(app: AppHandle) {
    window::hide(&app);
}

#[tauri::command]
pub fn click_through(app: AppHandle, on: bool) {
    window::set_click_through(&app, on);
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        window::remember(&app, &w);
    }
    app.exit(0);
}
