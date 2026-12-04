//! Whisper local (whisper.cpp). Cada lado corre en su hilo con su propio estado sobre el
//! mismo modelo: corta las frases con `vad.rs`, avisa "…" mientras se habla y transcribe
//! cada frase al terminar. Greedy y sin contexto: es lo mas rapido y evita que repita.

use std::path::Path;
use std::sync::Arc;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use super::{AudioRx, EventTx, SttEvent};
use crate::vad::{Event, Vad};
use crate::Speaker;

pub type Model = Arc<WhisperContext>;

/// Carga el modelo (tarda: llamar fuera del hilo de la interfaz).
pub fn load(path: &Path) -> Result<Model, String> {
    whisper_rs::install_logging_hooks();
    let mut p = WhisperContextParameters::default();
    p.use_gpu(false);
    WhisperContext::new_with_params(path, p).map(Arc::new).map_err(|e| format!("whisper: {e}"))
}

/// Corre el flujo de un lado hasta que se suelta su `AudioTx`.
pub fn spawn(model: Model, speaker: Speaker, language: String, mut rx: AudioRx, ev: EventTx) {
    std::thread::Builder::new()
        .name(format!("umbra-whisper-{}", speaker.label()))
        .spawn(move || {
            let mut state = match model.create_state() {
                Ok(s) => s,
                Err(e) => {
                    let _ = ev.send(SttEvent::Status(speaker, format!("whisper: {e}")));
                    return;
                }
            };
            let _ = ev.send(SttEvent::Status(speaker, "connected".into()));
            let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 8) as i32;
            let lang = if language == "multi" { "auto".to_string() } else { language };
            let mut vad = Vad::default();
            let transcribe = |state: &mut whisper_rs::WhisperState, audio: &[f32]| {
                let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
                p.set_language(Some(&lang));
                p.set_n_threads(threads);
                p.set_no_context(true);
                p.set_no_timestamps(true);
                p.set_suppress_blank(true);
                p.set_print_special(false);
                p.set_print_progress(false);
                p.set_print_realtime(false);
                p.set_print_timestamps(false);
                let text = match state.full(p, audio) {
                    Ok(()) => state.as_iter().filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned())).collect::<Vec<_>>().join(" "),
                    Err(e) => {
                        let _ = ev.send(SttEvent::Status(speaker, format!("whisper: {e}")));
                        String::new()
                    }
                };
                let _ = ev.send(SttEvent::Final(speaker, clean(&text)));
            };
            while let Some(chunk) = rx.blocking_recv() {
                match vad.push(&chunk) {
                    Event::None => {}
                    Event::Start => {
                        let _ = ev.send(SttEvent::Partial(speaker, "…".into()));
                    }
                    Event::End(audio) => transcribe(&mut state, &audio),
                }
            }
            if let Some(audio) = vad.finish() {
                transcribe(&mut state, &audio);
            }
        })
        .expect("no se pudo crear el hilo de whisper");
}

/// Lo que Whisper inventa sobre silencio o musica: etiquetas entre corchetes o parentesis y
/// las frases de cierre de video con las que se entreno.
const HALLUCINATIONS: &[&str] = &[
    "thank you.", "thanks for watching!", "thanks for watching.", "you", "bye.",
    "gracias.", "gracias por ver el video.", "¡gracias por ver el video!", "subtítulos realizados por la comunidad de amara.org",
    "suscríbete al canal", "¡suscríbete!",
];

pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0i32;
    for c in text.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = (depth - 1).max(0),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if HALLUCINATIONS.contains(&out.to_lowercase().as_str()) {
        return String::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn limpia_alucinaciones() {
        assert_eq!(clean(" [BLANK_AUDIO] "), "");
        assert_eq!(clean("(música) Hola,  ¿cómo   estás?"), "Hola, ¿cómo estás?");
        assert_eq!(clean("Gracias por ver el video."), "");
        assert_eq!(clean("Thank you. Next question please"), "Thank you. Next question please");
    }
}
