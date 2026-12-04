//! Whisper local (whisper.cpp). Cada lado corre en su hilo con su propio estado sobre el
//! mismo modelo: corta las frases con `vad.rs`, avisa "…" mientras se habla y transcribe
//! cada frase al terminar. Greedy y sin contexto: es lo mas rapido y evita que repita.
//! "multi" es solo español o ingles (ver `run_multi`), y lo que Whisper marca como "no es
//! habla" se descarta (ver `NO_SPEECH`).

use std::path::Path;
use std::sync::Arc;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperError, WhisperState};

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
            let multi = language == "multi";
            let lang = if multi { "auto".to_string() } else { language };
            let mut vad = Vad::default();
            // La primera pasada reserva buffers y tarda varias veces mas: se hace con 1 s de
            // silencio al cargar, no con la primera frase de la reunion.
            let _ = run(&mut state, &[0f32; crate::SAMPLE_RATE as usize], &lang, threads);
            let transcribe = |state: &mut WhisperState, audio: &[f32]| {
                let text = if multi { run_multi(state, audio, threads) } else { run(state, audio, &lang, threads) };
                let text = text.unwrap_or_else(|e| {
                    let _ = ev.send(SttEvent::Status(speaker, format!("whisper: {e}")));
                    String::new()
                });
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

/// Idiomas de "multi" (Spanish + English). Con "auto" Whisper elige entre sus 99 idiomas y,
/// con frases cortas o ruido, a veces sale tamil, arabe o persa.
const MULTI: [&str; 2] = ["es", "en"];

/// Por encima de esta probabilidad de "no es habla" el segmento se descarta: es lo que
/// Whisper escribe sobre ruido, musica o una respiracion.
const NO_SPEECH: f32 = 0.6;

/// Una pasada de Whisper sobre la frase, en `lang` ("auto" para que lo detecte). Greedy, sin
/// contexto y en un solo segmento: lo mas rapido.
fn run(state: &mut WhisperState, audio: &[f32], lang: &str, threads: i32) -> Result<String, WhisperError> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(Some(lang));
    p.set_n_threads(threads);
    p.set_no_context(true);
    p.set_single_segment(true);
    p.set_audio_ctx(audio_ctx(audio.len()));
    p.set_no_timestamps(true);
    p.set_suppress_blank(true);
    p.set_print_special(false);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_timestamps(false);
    state.full(p, audio)?;
    Ok(state
        .as_iter()
        .filter(|s| s.no_speech_probability() <= NO_SPEECH)
        .filter_map(|s| s.to_str_lossy().ok().map(|t| t.into_owned()))
        .collect::<Vec<_>>()
        .join(" "))
}

/// "multi": Whisper detecta solo el idioma; si no es español ni ingles, se vuelve a
/// transcribir en el mas probable de los dos. Lo comun (acierta) cuesta una sola pasada.
fn run_multi(state: &mut WhisperState, audio: &[f32], threads: i32) -> Result<String, WhisperError> {
    let text = run(state, audio, "auto", threads)?;
    let detected = state.full_lang_id_from_state();
    let ids = MULTI.map(|l| whisper_rs::get_lang_id(l).unwrap_or(-1));
    if ids.contains(&detected) {
        return Ok(text);
    }
    state.pcm_to_mel(audio, threads as usize)?;
    let (_, probs) = state.lang_detect(0, threads as usize)?;
    let prob = |id: i32| probs.get(id as usize).copied().unwrap_or(0.0);
    let best = if prob(ids[1]) > prob(ids[0]) { MULTI[1] } else { MULTI[0] };
    run(state, audio, best, threads)
}

/// Lo que Whisper inventa sobre silencio o musica: etiquetas entre corchetes o parentesis y
/// las frases de cierre de video con las que se entreno.
const HALLUCINATIONS: &[&str] = &[
    "thank you.", "thanks for watching!", "thanks for watching.", "you", "bye.",
    "gracias.", "gracias por ver el video.", "¡gracias por ver el video!", "subtítulos realizados por la comunidad de amara.org",
    "suscríbete al canal", "¡suscríbete!",
];

/// Contexto del encoder a la medida de la frase. whisper.cpp siempre codifica 30 s (1500
/// cuadros, 50 por segundo) aunque la frase dure 3; recortarlo al largo real con margen lo
/// hace varias veces mas rapido. Margen de 2.5 s, multiplo de 64 y nunca menos de 384 (con
/// muy poco contexto el modelo repite o inventa).
fn audio_ctx(samples: usize) -> i32 {
    let frames = samples * 50 / crate::SAMPLE_RATE as usize;
    ((frames + 128).div_ceil(64) * 64).clamp(384, 1500) as i32
}

/// Saca las oraciones repetidas seguidas ("X. X. X." → "X."): con contexto recortado los
/// modelos chicos a veces entran en bucle.
fn dedupe(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut start = 0;
    let b = text.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        let end = matches!(c, b'.' | b'?' | b'!') && (i + 1 == b.len() || b[i + 1] == b' ');
        if end || i + 1 == b.len() {
            let s = text[start..=i].trim();
            if !s.is_empty() && !out.last().is_some_and(|l| l.eq_ignore_ascii_case(s)) {
                out.push(s);
            }
            start = i + 1;
        }
    }
    out.join(" ")
}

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
    let out = dedupe(&out.split_whitespace().collect::<Vec<_>>().join(" "));
    if HALLUCINATIONS.contains(&out.to_lowercase().as_str()) {
        return String::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{audio_ctx, clean};

    #[test]
    fn saca_oraciones_repetidas() {
        assert_eq!(clean("Hola, que tal? Hola, que tal? Bien."), "Hola, que tal? Bien.");
        assert_eq!(clean("Uno. Dos. Uno."), "Uno. Dos. Uno.");
        assert_eq!(clean("version 1.5 lista"), "version 1.5 lista");
    }

    #[test]
    fn audio_ctx_a_la_medida() {
        assert_eq!(audio_ctx(16_000), 384);
        assert_eq!(audio_ctx(16_000 * 8), 576);
        assert_eq!(audio_ctx(16_000 * 40), 1500);
    }

    #[test]
    fn limpia_alucinaciones() {
        assert_eq!(clean(" [BLANK_AUDIO] "), "");
        assert_eq!(clean("(música) Hola,  ¿cómo   estás?"), "Hola, ¿cómo estás?");
        assert_eq!(clean("Gracias por ver el video."), "");
        assert_eq!(clean("Thank you. Next question please"), "Thank you. Next question please");
    }
}
