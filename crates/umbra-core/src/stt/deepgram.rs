//! Deepgram en streaming (nova-3) por websocket. Se manda PCM 16 bits a 16 kHz y vuelven
//! resultados parciales cada ~300 ms. Una frase termina con `speech_final` (300 ms de
//! silencio) o con `UtteranceEnd` (respaldo cuando hay ruido). Si se corta, reconecta con
//! espera creciente y descarta el audio viejo: mas vale perder un pedazo que ir atrasado.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

use super::{AudioRx, EventTx, SttEvent};
use crate::Speaker;

pub fn url(language: &str) -> String {
    format!(
        "wss://api.deepgram.com/v1/listen?model=nova-3&language={language}&encoding=linear16&sample_rate={}\
         &channels=1&interim_results=true&endpointing=300&utterance_end_ms=1000&smart_format=true&punctuate=true",
        crate::SAMPLE_RATE
    )
}

#[derive(Deserialize)]
struct Msg {
    #[serde(rename = "type")]
    kind: String,
    channel: Option<Channel>,
    #[serde(default)]
    is_final: bool,
    #[serde(default)]
    speech_final: bool,
}

#[derive(Deserialize)]
struct Channel {
    alternatives: Vec<Alt>,
}

#[derive(Deserialize)]
struct Alt {
    transcript: String,
}

/// Arma las frases con los mensajes de Deepgram: los pedazos `is_final` se van sumando
/// hasta el fin de la frase.
#[derive(Default)]
pub struct Assembler {
    committed: String,
}

#[derive(Debug, PartialEq)]
pub enum Out {
    Partial(String),
    Final(String),
}

fn join(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a} {b}"),
    }
}

impl Assembler {
    pub fn on_text(&mut self, text: &str) -> Option<Out> {
        let m: Msg = serde_json::from_str(text).ok()?;
        match m.kind.as_str() {
            "Results" => {
                let t = m.channel?.alternatives.into_iter().next()?.transcript;
                let t = t.trim();
                if m.is_final {
                    self.committed = join(&self.committed, t);
                    if m.speech_final {
                        return self.flush();
                    }
                    (!self.committed.is_empty()).then(|| Out::Partial(self.committed.clone()))
                } else if t.is_empty() {
                    None
                } else {
                    Some(Out::Partial(join(&self.committed, t)))
                }
            }
            "UtteranceEnd" => self.flush(),
            _ => None,
        }
    }

    fn flush(&mut self) -> Option<Out> {
        let t = std::mem::take(&mut self.committed);
        (!t.is_empty()).then_some(Out::Final(t))
    }
}

/// Corre el flujo de un lado hasta que se suelta su `AudioTx`.
pub async fn run(speaker: Speaker, key: String, language: String, mut rx: AudioRx, ev: EventTx) {
    crate::tls_init();
    let status = |m: String| {
        let _ = ev.send(SttEvent::Status(speaker, m));
    };
    let mut backoff = 1u64;
    loop {
        let mut req = match url(&language).into_client_request() {
            Ok(r) => r,
            Err(e) => return status(format!("deepgram: {e}")),
        };
        req.headers_mut().insert("Authorization", format!("Token {key}").parse().expect("header"));
        let ws = match tokio_tungstenite::connect_async(req).await {
            Ok((ws, _)) => ws,
            Err(e) => {
                let msg = match &e {
                    tokio_tungstenite::tungstenite::Error::Http(r) if r.status() == 401 => "deepgram: invalid API key".to_string(),
                    _ => format!("deepgram: {e}"),
                };
                status(format!("{msg} (retry in {backoff}s)"));
                if !sleep_draining(&mut rx, backoff).await {
                    return;
                }
                backoff = (backoff * 2).min(30);
                continue;
            }
        };
        backoff = 1;
        status("connected".into());
        let (mut tx, mut read) = ws.split();
        let mut asm = Assembler::default();
        let mut pcm: Vec<u8> = Vec::with_capacity(6400);
        loop {
            tokio::select! {
                chunk = rx.recv() => {
                    let Some(chunk) = chunk else {
                        let _ = tx.send(Message::Text(r#"{"type":"CloseStream"}"#.into())).await;
                        return;
                    };
                    pcm.clear();
                    for s in chunk {
                        pcm.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
                    }
                    if tx.send(Message::Binary(pcm.clone().into())).await.is_err() {
                        break;
                    }
                }
                msg = read.next() => match msg {
                    Some(Ok(Message::Text(t))) => match asm.on_text(&t) {
                        Some(Out::Partial(p)) => { let _ = ev.send(SttEvent::Partial(speaker, p)); }
                        Some(Out::Final(f)) => { let _ = ev.send(SttEvent::Final(speaker, f)); }
                        None => {}
                    },
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
        status("deepgram: disconnected, reconnecting".into());
        if !sleep_draining(&mut rx, 1).await {
            return;
        }
    }
}

/// Espera `secs` tirando el audio que llega. Devuelve false si se cerro el flujo.
async fn sleep_draining(rx: &mut AudioRx, secs: u64) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        tokio::select! {
            c = rx.recv() => if c.is_none() { return false },
            _ = tokio::time::sleep_until(deadline) => return true,
        }
    }
}

/// Prueba una key: abre el websocket y lo cierra. Para el boton de Settings.
pub async fn check_key(key: &str) -> Result<(), String> {
    crate::tls_init();
    let mut req = url("en").into_client_request().map_err(|e| e.to_string())?;
    req.headers_mut().insert("Authorization", format!("Token {key}").parse().map_err(|_| "invalid key".to_string())?);
    match tokio::time::timeout(Duration::from_secs(8), tokio_tungstenite::connect_async(req)).await {
        Ok(Ok((mut ws, _))) => {
            let _ = ws.send(Message::Text(r#"{"type":"CloseStream"}"#.into())).await;
            Ok(())
        }
        Ok(Err(tokio_tungstenite::tungstenite::Error::Http(r))) if r.status() == 401 => Err("invalid API key".into()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("Deepgram did not answer".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res(t: &str, is_final: bool, speech_final: bool) -> String {
        serde_json::json!({
            "type": "Results", "is_final": is_final, "speech_final": speech_final,
            "channel": { "alternatives": [{ "transcript": t, "confidence": 0.9 }] }
        })
        .to_string()
    }

    #[test]
    fn arma_frases() {
        let mut a = Assembler::default();
        assert_eq!(a.on_text(&res("cómo", false, false)), Some(Out::Partial("cómo".into())));
        assert_eq!(a.on_text(&res("¿Cómo escalarías", true, false)), Some(Out::Partial("¿Cómo escalarías".into())));
        assert_eq!(a.on_text(&res("esto", false, false)), Some(Out::Partial("¿Cómo escalarías esto".into())));
        assert_eq!(a.on_text(&res("esto?", true, true)), Some(Out::Final("¿Cómo escalarías esto?".into())));
        assert_eq!(a.on_text(&res("", false, false)), None);
    }

    #[test]
    fn utterance_end_cierra_lo_pendiente() {
        let mut a = Assembler::default();
        a.on_text(&res("tell me about", true, false));
        assert_eq!(a.on_text(r#"{"type":"UtteranceEnd","last_word_end":2.1}"#), Some(Out::Final("tell me about".into())));
        assert_eq!(a.on_text(r#"{"type":"UtteranceEnd"}"#), None);
        assert_eq!(a.on_text(r#"{"type":"Metadata"}"#), None);
    }
}
