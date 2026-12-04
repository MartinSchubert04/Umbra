//! Nucleo de Umbra, sin interfaz: captura el audio de la reunion, lo transcribe, detecta
//! las preguntas y se las pasa a Claude por MCP. La app de escritorio y el MCP usan solo
//! `Hub`; nada de aca sabe que existe Tauri.

pub mod answer;
#[cfg(windows)]
pub mod audio;
pub mod bridge;
pub mod config;
pub mod hub;
pub mod mcp;
pub mod models;
pub mod secret;
pub mod stt;
pub mod transcript;
pub mod trigger;
pub mod vad;

pub use hub::{Hub, Notifier};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Audio(String),
    #[error("{0}")]
    Stt(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
}

// Los comandos de Tauri devuelven el error como texto a la interfaz.
impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Frecuencia de todo el audio que circula adentro: la que esperan Whisper y Deepgram.
pub const SAMPLE_RATE: u32 = 16_000;

/// Quien habla: el resto de la reunion (lo que suena en la PC) o la persona (el microfono).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    Them,
    Me,
}

impl Speaker {
    pub fn label(self) -> &'static str {
        match self {
            Speaker::Them => "them",
            Speaker::Me => "me",
        }
    }
}

/// rustls con ring (compila en Windows sin NASM), instalado una sola vez para el proceso.
/// ring no trae los algoritmos post-cuanticos; para un websocket a Deepgram no importa.
#[allow(deprecated)]
pub fn tls_init() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Milisegundos desde que arranco el proceso: alcanza para medir latencias y ordenar.
pub fn now_ms() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}
