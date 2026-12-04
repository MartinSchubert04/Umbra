//! Umbra sin audio ni interfaz, para probar el MCP y el puente: levanta el Hub y el MCP con
//! la carpeta de datos dada y toma frases de stdin (`them: ...` o `me: ...`) como si las
//! hubiera transcripto un motor. Muestra las preguntas y las respuestas que llegan.
//! `cargo run -p umbra-core --example sim <carpeta de datos> <puerto>`
//! `... --example sim --channel <carpeta de datos>`: el puente stdio, como `umbra.exe --channel`.
use std::io::BufRead;
use std::sync::Arc;

use umbra_core::stt::SttEvent;
use umbra_core::Speaker;

struct Print;
impl umbra_core::Notifier for Print {
    fn event(&self, name: &str, p: serde_json::Value) {
        match name {
            "ask" => println!("ASK #{} {}", p["id"], p["question"].as_str().unwrap_or("")),
            "answer" => println!("ANSWER latency_ms={} done={} text={}", p["latency_ms"], p["done"], serde_json::to_string(&p["text"]).unwrap()),
            _ => {}
        }
    }
}

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("--channel") {
        let dir = std::path::PathBuf::from(std::env::args().nth(2).expect("carpeta de datos"));
        return tokio::task::spawn_blocking(move || umbra_core::bridge::run(&dir)).await.unwrap();
    }
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("carpeta de datos"));
    let port: u16 = std::env::args().nth(2).and_then(|s| s.parse().ok()).expect("puerto");
    let hub = umbra_core::Hub::new(&dir, Arc::new(Print), tokio::runtime::Handle::current());
    hub.update_settings(|s| s.port = port).unwrap();
    let h = hub.clone();
    tokio::spawn(async move { umbra_core::mcp::serve(h, port).await.expect("mcp") });
    println!("READY");
    let h = hub.clone();
    tokio::task::spawn_blocking(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let (who, text) = match line.split_once(": ") {
                Some(("me", t)) => (Speaker::Me, t.to_string()),
                Some((_, t)) => (Speaker::Them, t.to_string()),
                None => continue,
            };
            h.inject(SttEvent::Final(who, text));
        }
    })
    .await
    .unwrap();
}
