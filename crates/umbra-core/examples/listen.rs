//! Prueba de captura sin interfaz: lista los programas con audio y escucha 3 s de una
//! fuente, mostrando el nivel. `cargo run -p umbra-core --example listen [exe]`
use std::sync::{Arc, Mutex};

fn main() {
    for a in umbra_core::audio::list_apps() {
        println!("{:<24} active={} session={} {}", a.exe, a.active, a.has_session, a.hint.unwrap_or(""));
    }
    let input = match std::env::args().nth(1) {
        Some(exe) => umbra_core::audio::Input::Process(exe),
        None => umbra_core::audio::Input::System,
    };
    let stats = Arc::new(Mutex::new((0usize, 0f32)));
    let s = stats.clone();
    let cap = umbra_core::audio::start(
        input,
        move |pcm| {
            let mut s = s.lock().unwrap();
            s.0 += pcm.len();
            s.1 = s.1.max(umbra_core::vad::rms(pcm));
        },
        |m| println!("status: {m}"),
    );
    std::thread::sleep(std::time::Duration::from_secs(3));
    drop(cap);
    let (n, peak) = *stats.lock().unwrap();
    println!("samples={n} (~{:.1}s at 16k) peak_rms={peak:.4}", n as f32 / 16000.0);
}
