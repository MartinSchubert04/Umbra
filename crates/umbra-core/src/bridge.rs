//! El puente de channel: `umbra.exe --channel`. Claude Code lo lanza como servidor MCP por
//! stdio (los channels solo andan por stdio) y el puente:
//!
//! - contesta `initialize` declarando `claude/channel`, y `tools/list`, sin la app;
//! - reenvia cada `tools/call` al MCP HTTP de la app (`POST /mcp`);
//! - lee `GET /events` y escribe cada pregunta como `notifications/claude/channel`, asi
//!   Claude la recibe al instante sin estar esperando en `wait`.
//!
//! Puerto y token salen de `config.json` y se releen en cada conexion: la app puede abrirse
//! despues que Claude Code. El cliente HTTP es a mano (solo localhost, HTTP/1.1, con
//! `Transfer-Encoding: chunked`) para no sumar dependencias al binario.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::config::Settings;
use crate::mcp;

type Out = Arc<Mutex<std::io::Stdout>>;

fn send(out: &Out, v: &Value) {
    let mut o = out.lock().unwrap();
    let _ = writeln!(o, "{v}");
    let _ = o.flush();
}

pub fn run(dir: &Path) {
    let out: Out = Arc::new(Mutex::new(std::io::stdout()));
    {
        let out = out.clone();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || loop {
            let s = Settings::load(&dir);
            let _ = follow_events(s.port, &s.mcp_token, |line| {
                let Ok(ev) = serde_json::from_str::<Value>(line) else { return true };
                send(
                    &out,
                    &json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/claude/channel",
                        "params": {
                            "content": ev["content"],
                            "meta": { "ask_id": ev["ask_id"].to_string(), "kind": ev["kind"] },
                        }
                    }),
                );
                true
            });
            std::thread::sleep(Duration::from_secs(2));
        });
    }
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(resp) = answer(dir, &req) {
            send(&out, &resp);
        }
    }
}

/// La respuesta del puente a un mensaje de Claude Code (None para notificaciones).
fn answer(dir: &Path, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let result = match req["method"].as_str().unwrap_or_default() {
        "initialize" => mcp::initialize_result(req, true),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": mcp::tools() }),
        "tools/call" => {
            let s = Settings::load(dir);
            return Some(match http_post(s.port, &s.mcp_token, &req.to_string()) {
                Ok(body) => serde_json::from_str(&body).unwrap_or_else(|_| tool_error(&id, "Umbra sent an invalid answer")),
                Err(e) => tool_error(&id, &format!("Umbra is not running or not reachable ({e}). Ask the user to open it.")),
            });
        }
        m => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("unknown method {m}") } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tool_error(id: &Value, msg: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": { "content": [{ "type": "text", "text": msg }], "isError": true } })
}

fn connect(port: u16, read_timeout: Duration) -> Result<TcpStream, String> {
    let s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(read_timeout)).map_err(|e| e.to_string())?;
    s.set_nodelay(true).map_err(|e| e.to_string())?;
    Ok(s)
}

/// Lee la linea de estado y los encabezados. Devuelve el codigo y si viene en pedazos.
fn read_head(r: &mut impl BufRead) -> Result<(u16, bool, Option<usize>), String> {
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| e.to_string())?;
    let code = line.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or("bad HTTP answer")?;
    let (mut chunked, mut len) = (false, None);
    loop {
        line.clear();
        r.read_line(&mut line).map_err(|e| e.to_string())?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        let lower = l.to_ascii_lowercase();
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            chunked = true;
        } else if let Some(v) = lower.strip_prefix("content-length:") {
            len = v.trim().parse().ok();
        }
    }
    Ok((code, chunked, len))
}

/// Lee un pedazo de `Transfer-Encoding: chunked`. None al final.
fn read_chunk(r: &mut impl BufRead) -> Result<Option<Vec<u8>>, String> {
    let mut line = String::new();
    if r.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Ok(None);
    }
    let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("0"), 16).map_err(|_| "bad chunk")?;
    if size == 0 {
        return Ok(None);
    }
    let mut buf = vec![0u8; size + 2];
    r.read_exact(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(size);
    Ok(Some(buf))
}

/// POST de un mensaje JSON-RPC al MCP de la app. Devuelve el cuerpo de la respuesta.
pub fn http_post(port: u16, token: &str, body: &str) -> Result<String, String> {
    let mut s = connect(port, Duration::from_millis(mcp::MAX_WAIT_MS + 15_000))?;
    write!(
        s,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\n\
         Accept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|e| e.to_string())?;
    let mut r = BufReader::new(s);
    let (code, chunked, len) = read_head(&mut r)?;
    let mut out = Vec::new();
    if chunked {
        while let Some(c) = read_chunk(&mut r)? {
            out.extend(c);
        }
    } else if let Some(n) = len {
        out.resize(n, 0);
        r.read_exact(&mut out).map_err(|e| e.to_string())?;
    } else {
        r.read_to_end(&mut out).map_err(|e| e.to_string())?;
    }
    let text = String::from_utf8_lossy(&out).into_owned();
    if code != 200 {
        return Err(format!("HTTP {code}: {text}"));
    }
    Ok(text)
}

/// Sigue `GET /events` y llama `on_line` con cada renglon no vacio, hasta que se corta o
/// `on_line` devuelve false.
pub fn follow_events(port: u16, token: &str, mut on_line: impl FnMut(&str) -> bool) -> Result<(), String> {
    // Llega un renglon (aunque sea vacio) cada 15 s: 40 s sin nada es una conexion muerta.
    let mut s = connect(port, Duration::from_secs(40))?;
    write!(s, "GET /events HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nAccept: application/x-ndjson\r\n\r\n")
        .map_err(|e| e.to_string())?;
    let mut r = BufReader::new(s);
    let (code, chunked, _) = read_head(&mut r)?;
    if code != 200 {
        return Err(format!("HTTP {code}"));
    }
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let data = if chunked {
            match read_chunk(&mut r)? {
                Some(c) => c,
                None => return Ok(()),
            }
        } else {
            let mut buf = vec![0u8; 4096];
            let n = r.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                return Ok(());
            }
            buf.truncate(n);
            buf
        };
        pending.extend(data);
        while let Some(i) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = pending.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            if !line.trim().is_empty() && !on_line(line.trim()) {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_declara_channel_y_tools_list_sin_app() {
        let d = tempfile::tempdir().unwrap();
        let r = answer(d.path(), &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })).unwrap();
        assert_eq!(r["result"]["capabilities"]["experimental"]["claude/channel"], json!({}));
        assert!(r["result"]["instructions"].as_str().unwrap().contains("<channel source=\"umbra\""));
        let r = answer(d.path(), &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert_eq!(r["result"]["tools"].as_array().unwrap().len(), 4);
        assert!(answer(d.path(), &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    }

    #[test]
    fn tools_call_sin_app_es_error_de_tool() {
        let d = tempfile::tempdir().unwrap();
        // Un puerto sin nadie escuchando.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut s = Settings::load(d.path());
        s.port = free;
        s.save(d.path()).unwrap();
        let r = answer(d.path(), &json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "status" } })).unwrap();
        assert_eq!(r["result"]["isError"], true);
    }

    #[test]
    fn lee_chunked() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhola\n\r\n3\r\nyo\n\r\n0\r\n\r\n";
        let mut r = BufReader::new(&raw[..]);
        let (code, chunked, _) = read_head(&mut r).unwrap();
        assert_eq!((code, chunked), (200, true));
        assert_eq!(read_chunk(&mut r).unwrap().unwrap(), b"hola\n");
        assert_eq!(read_chunk(&mut r).unwrap().unwrap(), b"yo\n");
        assert_eq!(read_chunk(&mut r).unwrap(), None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn eventos_de_punta_a_punta() {
        let (h, _d) = crate::hub::tests::hub();
        let token = h.settings().mcp_token;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = mcp::router(h.clone(), &token);
        tokio::spawn(async move { axum::serve(listener, app).await });
        let got = tokio::task::spawn_blocking(move || {
            let mut first = None;
            let _ = follow_events(port, &token, |l| {
                first = Some(l.to_string());
                false
            });
            first
        });
        tokio::time::sleep(Duration::from_millis(150)).await;
        h.ask("manual", Some("¿Qué es un mutex?".into()));
        let line = tokio::time::timeout(Duration::from_secs(5), got).await.unwrap().unwrap().unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["kind"], "manual");
        assert!(v["content"].as_str().unwrap().starts_with("Question: ¿Qué es un mutex?"));
    }
}
