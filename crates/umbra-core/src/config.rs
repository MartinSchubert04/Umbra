//! Ajustes en `config.json`, en la carpeta de datos de la app. La key de Deepgram va
//! cifrada con DPAPI (ver `secret.rs`); el token del MCP va en claro porque el puente
//! (`umbra.exe --channel`, ver `bridge.rs`) lo lee de aca para conectarse.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 47330;
pub const FILE: &str = "config.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// Streaming en la nube: parciales en ~300 ms.
    Deepgram,
    /// whisper.cpp en esta PC: nada sale de la maquina, transcribe al terminar cada frase.
    Whisper,
}

/// De donde sale la voz del resto de la reunion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// Todo lo que suena en la salida de audio por defecto.
    System,
    /// Solo un programa (y sus procesos hijos), por nombre: `chrome.exe`, `ms-teams.exe`.
    Process { exe: String },
}

/// Cuando se le pasa una pregunta a Claude.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// Cada vez que el resto de la reunion termina una frase que es pregunta.
    Auto,
    /// Solo con el atajo "Ask" (o `:ask`).
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowBox {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub engine: Engine,
    /// "multi" (español + ingles mezclados), "es" o "en".
    pub language: String,
    pub whisper_model: String,
    pub source: Source,
    /// Transcribir tambien el microfono (lo que dice la persona).
    pub mic: bool,
    pub trigger: Trigger,
    /// Excluir las ventanas de capturas y de compartir pantalla (WDA_EXCLUDEFROMCAPTURE).
    pub hide_from_capture: bool,
    pub tray: bool,
    /// Opacidad del fondo del overlay, 30 a 100.
    pub opacity: u8,
    pub port: u16,
    pub mcp_token: String,
    /// Key de Deepgram cifrada con DPAPI, en base64.
    pub deepgram_key: Option<String>,
    pub window: Option<WindowBox>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            engine: Engine::Deepgram,
            language: "multi".into(),
            whisper_model: "base".into(),
            source: Source::System,
            mic: false,
            trigger: Trigger::Auto,
            hide_from_capture: true,
            tray: true,
            opacity: 88,
            port: DEFAULT_PORT,
            mcp_token: String::new(),
            deepgram_key: None,
            window: None,
        }
    }
}

impl Settings {
    /// Lee `config.json`; si no existe o esta roto arranca con los valores por defecto.
    /// Siempre sale con un token del MCP (lo genera la primera vez).
    pub fn load(dir: &Path) -> Settings {
        let mut s: Settings = std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if s.mcp_token.len() < 32 {
            s.mcp_token = new_token();
        }
        s.opacity = s.opacity.clamp(30, 100);
        if !matches!(s.language.as_str(), "multi" | "es" | "en") {
            s.language = "multi".into();
        }
        if !crate::models::exists(&s.whisper_model) {
            s.whisper_model = "base".into();
        }
        s
    }

    pub fn save(&self, dir: &Path) -> crate::Result<()> {
        std::fs::create_dir_all(dir)?;
        // Escribir y renombrar: un corte a mitad de camino no deja el archivo vacio.
        let tmp = dir.join("config.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, dir.join(FILE))?;
        Ok(())
    }
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn new_token() -> String {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("sin fuente de azar");
    format!("umb_{}", hex::encode(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genera_token_y_lo_conserva() {
        let d = tempfile::tempdir().unwrap();
        let a = Settings::load(d.path());
        assert!(a.mcp_token.starts_with("umb_") && a.mcp_token.len() == 52);
        a.save(d.path()).unwrap();
        let b = Settings::load(d.path());
        assert_eq!(a.mcp_token, b.mcp_token);
    }

    #[test]
    fn valores_fuera_de_rango_vuelven_al_defecto() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(FILE), r#"{"opacity":5,"language":"fr","whisper_model":"enorme"}"#).unwrap();
        let s = Settings::load(d.path());
        assert_eq!(s.opacity, 30);
        assert_eq!(s.language, "multi");
        assert_eq!(s.whisper_model, "base");
    }

    #[test]
    fn source_con_proceso_se_lee() {
        let s: Source = serde_json::from_str(r#"{"kind":"process","exe":"ms-teams.exe"}"#).unwrap();
        assert_eq!(s, Source::Process { exe: "ms-teams.exe".into() });
    }
}
