//! Prueba de punta a punta sin interfaz: escucha el audio del sistema con Whisper local y
//! muestra lo que transcribe y las preguntas que detecta.
//! `cargo run -p umbra-core --example transcribe <carpeta de datos> [segundos] [programa.exe | system] [modelo]`
use std::sync::Arc;

struct Print;
impl umbra_core::Notifier for Print {
    fn event(&self, name: &str, p: serde_json::Value) {
        match name {
            "line" => println!("{}: {}", p["speaker"].as_str().unwrap_or("?"), p["text"].as_str().unwrap_or("")),
            "ask" => println!("  >> question #{}: {}", p["id"], p["question"].as_str().unwrap_or("")),
            "status" => println!("  [status] them={}", p["them"]),
            _ => {}
        }
    }
}

#[tokio::main]
async fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("carpeta de datos"));
    let secs: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(15);
    umbra_core::models::download(&dir, "tiny", |p| if p % 25 == 0 { println!("  download {p}%") }).unwrap();
    let hub = umbra_core::Hub::new(&dir, Arc::new(Print), tokio::runtime::Handle::current());
    hub.update_settings(|s| {
        s.engine = umbra_core::config::Engine::Whisper;
        s.whisper_model = std::env::args().nth(4).unwrap_or_else(|| "tiny".into());
        if let Some(exe) = std::env::args().nth(3).filter(|e| e != "system") {
            s.source = umbra_core::config::Source::Process { exe };
        }
    })
    .unwrap();
    hub.listen(true).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
    hub.listen(false).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
}
