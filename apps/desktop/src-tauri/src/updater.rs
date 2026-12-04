//! Actualizaciones automaticas, como en Ethereon:
//!
//! 1. Al minuto de arrancar y despues cada 5 minutos mira `latest.json` del ultimo Release de
//!    GitHub.
//! 2. Si hay una version nueva, la baja de fondo y verifica la firma.
//! 3. Se instala sola en cuanto Umbra no esta escuchando: nunca corta una reunion. Mientras
//!    tanto la statusline muestra "update X.Y.Z" (un click la instala ya).
//! 4. El instalador es silencioso y vuelve a abrir la app como estaba (ventana visible o no).
//!
//! El puente `--channel` de Claude Code no corre desde umbra.exe sino desde una copia (ver
//! `channel_exe`): el instalador cierra todo `umbra.exe` y Claude perderia el canal.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::AppState;

const FIRST_CHECK: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(5 * 60);
const IDLE_POLL: Duration = Duration::from_secs(15);

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    /// "downloading" o "ready".
    pub status: String,
}

#[derive(Default)]
pub struct Pending {
    pub info: Option<UpdateInfo>,
    ready: Option<(Update, Vec<u8>)>,
}

/// Como estaba la app antes de actualizarse.
#[derive(Serialize, Deserialize)]
pub struct Relaunch {
    pub show: bool,
}

fn relaunch_path() -> PathBuf {
    crate::data_dir().join("relaunch.json")
}

/// Lo que dejo la version anterior antes de actualizarse (se lee una sola vez).
pub fn take_relaunch() -> Option<Relaunch> {
    let path = relaunch_path();
    let r = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let _ = std::fs::remove_file(&path);
    r
}

fn set_info(app: &AppHandle, info: Option<UpdateInfo>) {
    app.state::<AppState>().update.lock().unwrap().info = info.clone();
    let _ = app.emit("update", info);
}

pub fn status(app: &AppHandle) -> Option<UpdateInfo> {
    app.state::<AppState>().update.lock().unwrap().info.clone()
}

pub fn start(app: AppHandle) {
    // En desarrollo no: la version de `npm run dev` no esta publicada.
    if cfg!(debug_assertions) {
        return;
    }
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if let Err(e) = check_and_download(&a).await {
                log::warn!("no se pudo buscar actualizaciones: {e}");
            }
            tokio::time::sleep(EVERY).await;
        }
    });
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(IDLE_POLL).await;
            let ready = app.state::<AppState>().update.lock().unwrap().ready.is_some();
            if ready && !app.state::<AppState>().hub.is_listening() {
                apply(&app).await;
            }
        }
    });
}

async fn check_and_download(app: &AppHandle) -> Result<(), String> {
    if status(app).is_some() {
        return Ok(());
    }
    let Some(update) = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let version = update.version.clone();
    set_info(app, Some(UpdateInfo { version: version.clone(), status: "downloading".into() }));
    match update.download(|_, _| {}, || {}).await {
        Ok(bytes) => {
            app.state::<AppState>().update.lock().unwrap().ready = Some((update, bytes));
            set_info(app, Some(UpdateInfo { version, status: "ready".into() }));
            Ok(())
        }
        Err(e) => {
            set_info(app, None); // se reintenta en el proximo chequeo
            Err(e.to_string())
        }
    }
}

/// Instala lo que se bajo. No vuelve: el instalador cierra la app y la vuelve a abrir.
pub async fn apply(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Some((update, bytes)) = state.update.lock().unwrap().ready.take() else { return };
    let show = app.get_webview_window("main").and_then(|w| w.is_visible().ok()).unwrap_or(true);
    if let Some(w) = app.get_webview_window("main") {
        crate::window::remember(app, &w);
    }
    let _ = std::fs::write(relaunch_path(), serde_json::to_vec(&Relaunch { show }).unwrap_or_default());
    spawn_relaunch_watchdog();
    if let Err(e) = update.install(&bytes) {
        let _ = std::fs::remove_file(relaunch_path());
        set_info(app, None);
        log::error!("no se pudo actualizar: {e}");
    }
}

/// Boton "Check for updates" de Settings: busca ya, sin esperar los 5 minutos. Si hay una
/// version nueva la baja antes de volver (el evento "update" avisa "downloading" mientras
/// tanto); devuelve lo que quedo pendiente, o nada si ya esta al dia.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    if cfg!(debug_assertions) {
        return Err("Updates only work in the installed app".into());
    }
    check_and_download(&app).await?;
    Ok(status(&app))
}

/// Click en "update X.Y.Z" de la statusline: instala ya aunque este escuchando.
#[tauri::command]
pub async fn update_now(app: AppHandle) {
    apply(&app).await;
}

/// Respaldo por si el instalador no vuelve a abrir la app (lo hace "como el usuario del
/// escritorio" y eso puede fallar, por ejemplo en una sesion remota). Un PowerShell oculto
/// espera a que se reemplace el ejecutable y, si Umbra no arranco sola, la abre.
fn spawn_relaunch_watchdog() {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe_ps = exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$exe = '{exe_ps}'; $antes = (Get-Item $exe).LastWriteTime; \
         for ($i = 0; $i -lt 120; $i++) {{ \
           Start-Sleep 1; \
           if ((Get-Item $exe -ErrorAction SilentlyContinue).LastWriteTime -ne $antes) {{ break }} \
         }}; \
         Start-Sleep 6; \
         if (-not (Get-Process | Where-Object {{ $_.Path -eq $exe }})) {{ Start-Process $exe }}"
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Solo CREATE_NO_WINDOW: con DETACHED_PROCESS PowerShell se cierra sin hacer nada.
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
}

/// El ejecutable que hay que registrar en Claude Code para el canal: una copia de umbra.exe
/// en la carpeta de datos (`bridge\umbra-channel.exe`), que el instalador no cierra al
/// actualizar. Se refresca en cada arranque; si la vieja esta corriendo (Claude Code abierto)
/// se la renombra, cosa que Windows si permite, y la nueva queda para la proxima sesion.
pub fn channel_exe() -> PathBuf {
    let Ok(exe) = std::env::current_exe() else { return PathBuf::from("umbra.exe") };
    if cfg!(debug_assertions) {
        return exe;
    }
    let dir = crate::data_dir().join("bridge");
    let dest = dir.join("umbra-channel.exe");
    // Restos de copias renombradas que ya no estan en uso.
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().ends_with(".old") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let same = match (std::fs::metadata(&exe), std::fs::metadata(&dest)) {
        (Ok(a), Ok(b)) => a.len() == b.len() && a.modified().ok() <= b.modified().ok(),
        _ => false,
    };
    if same {
        return dest;
    }
    let _ = std::fs::create_dir_all(&dir);
    if dest.exists() && std::fs::remove_file(&dest).is_err() {
        let old = dir.join(format!("umbra-channel-{}.old", umbra_core::now_ms()));
        if std::fs::rename(&dest, &old).is_err() {
            return dest; // ni se pudo mover: sigue la que estaba
        }
    }
    if let Err(e) = std::fs::copy(&exe, &dest) {
        log::warn!("no se pudo copiar el puente del canal: {e}");
        return exe;
    }
    dest
}
