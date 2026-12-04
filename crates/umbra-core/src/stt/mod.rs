//! Motores de transcripcion. Cada lado (them / me) tiene su propio flujo: se le manda audio
//! a 16 kHz por un `AudioTx` y devuelve `SttEvent` por un canal comun. Soltar el `AudioTx`
//! cierra ese flujo.
//!
//! - `deepgram`: websocket en streaming, parciales mientras se habla.
//! - `whisper`: whisper.cpp local; corta las frases con `vad.rs` y transcribe cada una.

pub mod deepgram;
pub mod whisper;

use crate::Speaker;

#[derive(Debug, Clone, PartialEq)]
pub enum SttEvent {
    /// La frase en curso, todavia puede cambiar.
    Partial(Speaker, String),
    /// Una frase terminada.
    Final(Speaker, String),
    /// El estado del motor en texto ("connected", "reconnecting: ...").
    Status(Speaker, String),
}

pub type EventTx = tokio::sync::mpsc::UnboundedSender<SttEvent>;
/// Audio para un flujo. Acotado: si el motor se atrasa, se descarta audio en vez de
/// acumular latencia.
pub type AudioTx = tokio::sync::mpsc::Sender<Vec<f32>>;
pub type AudioRx = tokio::sync::mpsc::Receiver<Vec<f32>>;

pub fn audio_channel() -> (AudioTx, AudioRx) {
    tokio::sync::mpsc::channel(512)
}
