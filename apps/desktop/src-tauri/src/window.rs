//! El overlay: una sola ventana chica, siempre arriba, sin marco y transparente. Para que
//! no se vea de ninguna forma al compartir pantalla:
//!
//! - `WDA_EXCLUDEFROMCAPTURE` (content protection de Tauri): Meet, Teams, Zoom, OBS y las
//!   capturas de Windows ven lo que hay detras, como si no existiera.
//! - Sin boton en la barra de tareas y `WS_EX_TOOLWINDOW`: tampoco aparece en Alt+Tab.
//! - Click-through opcional: los clics la atraviesan, para dejarla encima de la reunion.
//!
//! Se muestra y esconde con el atajo global (ver hotkeys.rs), no se destruye: asi aparece
//! al instante.

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use umbra_core::config::WindowBox;

use crate::AppState;

const SIZE: (f64, f64) = (460.0, 620.0);
const MIN: (f64, f64) = (360.0, 380.0);

pub fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let s = app.state::<AppState>().hub.settings();
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Umbra")
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(MIN.0, MIN.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .content_protected(s.hide_from_capture)
        .visible(false)
        .build()?;
    hide_from_alt_tab(&w);
    match s.window.filter(|b| b.width > 0 && on_screen(&w, b)) {
        Some(b) => {
            let _ = w.set_size(PhysicalSize::new(b.width, b.height));
            let _ = w.set_position(PhysicalPosition::new(b.x, b.y));
        }
        None => top_right(&w),
    }
    Ok(w)
}

/// Arriba a la derecha del monitor principal, con un margen.
fn top_right(w: &WebviewWindow) {
    if let (Ok(Some(m)), Ok(size)) = (w.primary_monitor(), w.outer_size()) {
        let margin = (24.0 * m.scale_factor()) as i32;
        let x = m.position().x + m.size().width as i32 - size.width as i32 - margin;
        let _ = w.set_position(PhysicalPosition::new(x, m.position().y + margin));
    }
}

fn on_screen(w: &WebviewWindow, b: &WindowBox) -> bool {
    w.available_monitors().unwrap_or_default().iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        b.x + 40 >= p.x && b.x < p.x + s.width as i32 - 40 && b.y >= p.y - 10 && b.y < p.y + s.height as i32 - 40
    })
}

#[cfg(windows)]
fn hide_from_alt_tab(w: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW};
    if let Ok(hwnd) = w.hwnd() {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let style = (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
    }
}

#[cfg(not(windows))]
fn hide_from_alt_tab(_: &WebviewWindow) {}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

pub fn show(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        let _ = w.show();
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        remember(app, &w);
        let _ = w.hide();
    }
}

pub fn toggle(app: &AppHandle) {
    match main_window(app).map(|w| w.is_visible().unwrap_or(false)) {
        Some(true) => hide(app),
        _ => show(app),
    }
}

/// Guarda donde quedo la ventana, para abrirla ahi la proxima vez.
pub fn remember(app: &AppHandle, w: &WebviewWindow) {
    if let (Ok(p), Ok(s)) = (w.outer_position(), w.outer_size()) {
        let b = WindowBox { x: p.x, y: p.y, width: s.width, height: s.height };
        let _ = app.state::<AppState>().hub.update_settings(|st| st.window = Some(b));
    }
}

pub fn set_hidden_from_capture(app: &AppHandle, on: bool) {
    if let Some(w) = main_window(app) {
        let _ = w.set_content_protected(on);
    }
}

/// Los clics atraviesan la ventana. Se sale con el mismo atajo (no se puede clickear).
pub fn set_click_through(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    st.click_through.store(on, std::sync::atomic::Ordering::SeqCst);
    if let Some(w) = main_window(app) {
        let _ = w.set_ignore_cursor_events(on);
    }
    let _ = app.emit("click_through", on);
}

pub fn toggle_click_through(app: &AppHandle) {
    let on = app.state::<AppState>().click_through.load(std::sync::atomic::Ordering::SeqCst);
    set_click_through(app, !on);
}
