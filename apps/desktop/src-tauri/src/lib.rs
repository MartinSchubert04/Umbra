//! App de escritorio: aloja el `Hub` (audio, transcripcion, preguntas), el servidor MCP,
//! el overlay y la bandeja. La ventana se esconde en vez de cerrarse: el proceso queda
//! escuchando y Claude sigue conectado.

mod commands;
mod hotkeys;
mod updater;
mod window;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use umbra_core::{Hub, Notifier};

pub struct AppState {
    pub hub: Arc<Hub>,
    pub click_through: AtomicBool,
    pub busy_hotkeys: Mutex<Vec<String>>,
    pub update: Mutex<updater::Pending>,
    /// Lo que se registra en Claude Code para el canal (ver updater::channel_exe).
    pub channel_exe: PathBuf,
}

/// Carpeta de datos (`%APPDATA%\app.umbra.desktop`, la misma que usa Tauri). Hace falta
/// tambien sin Tauri: el puente `--channel` lee de ahi el puerto y el token.
/// `UMBRA_DATA_DIR` permite probar con otra configuracion.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("UMBRA_DATA_DIR") {
        return PathBuf::from(d);
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("app.umbra.desktop")
}

struct UiNotifier(AppHandle);

impl Notifier for UiNotifier {
    fn event(&self, name: &str, payload: Value) {
        let _ = self.0.emit(name, payload);
        if name == "status" {
            refresh_tray(&self.0);
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show / hide\tCtrl+Shift+Space", true, None::<&str>)?;
    let listen = MenuItem::with_id(app, "listen", "Start listening\tCtrl+Shift+L", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &listen, &sep, &quit])?;
    let listen_item = listen.clone();
    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("sin icono"))
        .tooltip("Umbra")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, e| match e.id.as_ref() {
            "show" => window::toggle(app),
            "listen" => {
                let hub = app.state::<AppState>().hub.clone();
                let h = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = hub.listen(!hub.is_listening()).await {
                        let _ = h.emit("error", e.to_string());
                        window::show(&h);
                    }
                });
            }
            "quit" => {
                if let Some(w) = app.get_webview_window("main") {
                    window::remember(app, &w);
                }
                app.exit(0)
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                window::toggle(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(TrayListen(listen_item));
    Ok(())
}

struct TrayListen(MenuItem<tauri::Wry>);

fn refresh_tray(app: &AppHandle) {
    let (Some(item), Some(st)) = (app.try_state::<TrayListen>(), app.try_state::<AppState>()) else { return };
    let text = if st.hub.is_listening() { "Stop listening\tCtrl+Shift+L" } else { "Start listening\tCtrl+Shift+L" };
    let _ = item.0.set_text(text);
}

pub fn set_tray_visible(app: &AppHandle, on: bool) {
    if let Some(t) = app.tray_by_id("main") {
        let _ = t.set_visible(on);
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| window::show(app)))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(hotkeys::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::settings_set,
            commands::deepgram_key_set,
            commands::listen,
            commands::ask,
            commands::clear,
            commands::apps,
            commands::models_list,
            commands::model_download,
            commands::mcp_info,
            commands::copy,
            commands::window_hide,
            commands::click_through,
            commands::quit,
            updater::update_now,
            updater::update_check,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let rt = tauri::async_runtime::block_on(async { tokio::runtime::Handle::current() });
            let hub = Hub::new(&data_dir(), Arc::new(UiNotifier(handle.clone())), rt);
            let settings = hub.settings();
            app.manage(AppState {
                hub: hub.clone(),
                click_through: AtomicBool::new(false),
                busy_hotkeys: Mutex::new(Vec::new()),
                update: Mutex::new(updater::Pending::default()),
                channel_exe: updater::channel_exe(),
            });

            // MCP: si el puerto esta ocupado (otra copia, otro programa) se avisa en la barra.
            let h = hub.clone();
            tauri::async_runtime::spawn(async move {
                h.set_mcp_status("ok".into());
                if let Err(e) = umbra_core::mcp::serve(h.clone(), settings.port).await {
                    h.set_mcp_status(format!("port {} busy: {e}", settings.port));
                }
            });

            build_tray(&handle)?;
            set_tray_visible(&handle, settings.tray);
            *app.state::<AppState>().busy_hotkeys.lock().unwrap() = hotkeys::register(&handle);
            window::create(&handle)?;
            // Despues de actualizarse vuelve como estaba: si la ventana estaba escondida, sigue asi.
            if updater::take_relaunch().is_none_or(|r| r.show) {
                window::show(&handle);
            }
            updater::start(handle.clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no arranco Tauri")
        .run(|app, e| {
            if let RunEvent::ExitRequested { api, code, .. } = e {
                // Sin ventanas no se cierra: queda escuchando (Quit sale con codigo).
                if code.is_none() {
                    api.prevent_exit();
                }
                let _ = app;
            }
        });
}
