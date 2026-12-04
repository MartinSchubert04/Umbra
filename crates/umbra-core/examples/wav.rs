//! Whisper sobre archivos WAV (16 kHz, mono, 16 bits), sin parlantes ni captura: los manda
//! en pedazos de 20 ms como si fueran audio en vivo y muestra lo que transcribe, si es
//! pregunta y cuanto tardo cada frase desde que termino el audio.
//! `cargo run -p umbra-core --release --example wav <carpeta de datos> <modelo> <idioma> a.wav [b.wav ...]`
use std::time::Instant;

use umbra_core::stt::{self, SttEvent};
use umbra_core::Speaker;

fn read_wav(path: &str) -> Vec<f32> {
    let b = std::fs::read(path).expect("wav");
    // Busca el bloque "data" (System.Speech agrega bloques antes).
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if id == b"data" {
            return b[i + 8..(i + 8 + len).min(b.len())].chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect();
        }
        i += 8 + len + (len & 1);
    }
    panic!("sin bloque data en {path}");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&a[1]);
    let (model, lang) = (&a[2], &a[3]);
    let path = umbra_core::models::download(&dir, model, |_| {}).unwrap();
    let ctx = stt::whisper::load(&path).unwrap();
    let (tx, rx) = stt::audio_channel();
    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::unbounded_channel();
    stt::whisper::spawn(ctx, Speaker::Them, lang.clone(), rx, ev_tx);
    // Como en la app: el modelo se carga (y se calienta) antes de que alguien hable.
    std::thread::sleep(std::time::Duration::from_secs(3));
    for f in &a[4..] {
        let pcm = read_wav(f);
        // Audio + 1 s de silencio, a velocidad de tiempo real no hace falta: el VAD cuenta muestras.
        for c in pcm.chunks(320).chain(std::iter::repeat_n(&[0f32; 320][..], 50)) {
            tx.blocking_send(c.to_vec()).unwrap();
        }
        let end = Instant::now();
        loop {
            match ev_rx.blocking_recv() {
                Some(SttEvent::Final(_, t)) => {
                    println!("{:>5} ms  question={:<5} {}", end.elapsed().as_millis(), umbra_core::trigger::is_question(&t), t);
                    break;
                }
                Some(_) => {}
                None => return,
            }
        }
    }
}
