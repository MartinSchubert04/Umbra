//! Servidor MCP (Streamable HTTP, JSON-RPC escrito a mano como en Ethereon) en
//! `127.0.0.1:<port>/mcp`, con el token de `config.json` como Bearer.
//!
//! Herramientas: `wait` (espera la proxima pregunta), `answer` (la muestra en el overlay),
//! `transcript` y `status`. Con MCP comun Claude hace el ciclo wait → answer → wait.
//!
//! `GET /events` es interno: un renglon JSON por pregunta (ndjson). Lo lee el puente
//! (`bridge.rs`) para empujarle cada pregunta a Claude Code como evento de channel, sin
//! que Claude tenga que estar esperando en `wait`.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use serde_json::{json, Value};

use crate::Hub;

const PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
/// `wait` no espera mas que esto: Claude Code corta un POST sin respuesta a los 60 s.
pub const MAX_WAIT_MS: u64 = 50_000;

const STYLE: &str = "How to answer: the user is in a live call and reads your answer on a small overlay while \
talking. Lead with the answer itself in one or two sentences they can say out loud, in the language of the \
question, phrased in first person as the user. Then, only if it helps, up to four short bullets with specifics \
(numbers, names, trade-offs, a command). No preamble, no restating the question, no headings. Speed beats \
polish: call answer right away with the short version (done=false), then optionally once more with append=true \
and done=true for the bullets. If the transcript is garbled, answer the most likely question.";

pub fn instructions() -> String {
    format!(
        "Umbra listens to the user's live meeting (Google Meet, Teams, Zoom or any other app) and transcribes it: \
`them` is everyone else, `me` is the user. Your job is to answer the questions the user gets, fast. \
Loop: call wait (it blocks until the next question and returns it with the recent transcript and an ask_id), \
then call answer with that ask_id, then call wait again with the cursor it returned. Keep looping until the \
user tells you to stop; when wait returns no question, just call it again. Use transcript for more context. \
{STYLE}"
    )
}

/// Las del puente: las preguntas llegan solas como eventos de channel.
pub fn channel_instructions() -> String {
    format!(
        "Umbra listens to the user's live meeting (Google Meet, Teams, Zoom or any other app) and transcribes it: \
`them` is everyone else, `me` is the user. Each question the user gets arrives as a \
<channel source=\"umbra\" ask_id=\"…\" kind=\"auto|manual\"> event whose body has the question and the recent \
transcript. Answer every event immediately by calling the answer tool with its ask_id: the user cannot see the \
terminal during the call, only the overlay. If several events arrived, answer only the newest. Do not call wait \
in this mode. Use transcript only if you need more context. {STYLE}"
    )
}

pub fn tools() -> Value {
    json!([
        {
            "name": "wait",
            "description": "Wait for the next question asked in the meeting (or one the user sent with the Ask hotkey). \
                Returns ask_id, the question, the recent transcript and a cursor; or question: null if none came within \
                wait_ms. Pass the returned cursor next time.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "cursor": { "type": "integer", "minimum": 0, "description": "The cursor the previous wait returned. Omit the first time.", "default": 0 },
                    "wait_ms": { "type": "integer", "minimum": 0, "maximum": MAX_WAIT_MS, "default": MAX_WAIT_MS }
                },
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "answer",
            "description": "Show your answer on the user's overlay (invisible to screen sharing). Plain text with light \
                markdown (**bold**, `code`, - bullets, ```code blocks```). The first call for an ask_id replaces the \
                previous answer; append=true adds to it.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string" },
                    "ask_id": { "type": "integer", "description": "The ask_id of the question you are answering." },
                    "append": { "type": "boolean", "default": false, "description": "Add to the answer already shown for this ask_id." },
                    "done": { "type": "boolean", "default": true, "description": "false while you still plan to append more." }
                },
                "required": ["text"],
                "additionalProperties": false
            }
        },
        {
            "name": "transcript",
            "description": "The meeting transcript, one line per sentence (`them:` or `me:`), plus what is being said right now. \
                With since (a cursor) only what came after it; otherwise the last last_secs seconds (default 240).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "since": { "type": "integer", "minimum": 0 },
                    "last_secs": { "type": "integer", "minimum": 1, "maximum": 14400 }
                },
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true }
        },
        {
            "name": "status",
            "description": "Whether Umbra is listening, to what (whole system or one app), with which engine, and the last question.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "readOnlyHint": true }
        }
    ])
}

pub fn initialize_result(req: &Value, channel: bool) -> Value {
    let asked = req["params"]["protocolVersion"].as_str().unwrap_or(PROTOCOLS[0]);
    let version = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOLS[0] };
    let mut caps = json!({ "tools": {} });
    if channel {
        caps["experimental"] = json!({ "claude/channel": {} });
    }
    json!({
        "protocolVersion": version,
        "capabilities": caps,
        "serverInfo": { "name": "umbra", "version": env!("CARGO_PKG_VERSION") },
        "instructions": if channel { channel_instructions() } else { instructions() },
    })
}

fn ok(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: &Value, code: i64, msg: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } })
}

fn text_result(v: Value, is_error: bool) -> Value {
    let text = if let Value::String(s) = &v { s.clone() } else { serde_json::to_string_pretty(&v).unwrap_or_default() };
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// Atiende un mensaje JSON-RPC. Las notificaciones (sin id) no tienen respuesta.
pub async fn handle(hub: &Hub, req: Value) -> Option<Value> {
    let id = req.get("id").cloned()?;
    let method = req["method"].as_str().unwrap_or_default();
    Some(match method {
        "initialize" => ok(&id, initialize_result(&req, false)),
        "ping" => ok(&id, json!({})),
        "tools/list" => ok(&id, json!({ "tools": tools() })),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or_default();
            let args = &req["params"]["arguments"];
            match call(hub, name, args).await {
                Ok(v) => ok(&id, text_result(v, false)),
                Err(e) => ok(&id, text_result(Value::String(e), true)),
            }
        }
        _ => rpc_error(&id, -32601, &format!("unknown method {method}")),
    })
}

async fn call(hub: &Hub, name: &str, a: &Value) -> Result<Value, String> {
    match name {
        "wait" => {
            let cursor = a["cursor"].as_u64().unwrap_or(0);
            let ms = a["wait_ms"].as_u64().unwrap_or(MAX_WAIT_MS).min(MAX_WAIT_MS);
            let listening = hub.is_listening();
            Ok(match hub.agent_wait(cursor, Duration::from_millis(ms)).await {
                Some(ask) => json!({
                    "ask_id": ask.id,
                    "question": ask.question,
                    "kind": ask.kind,
                    "transcript": ask.context,
                    "cursor": ask.id,
                }),
                None => json!({
                    "question": null,
                    "cursor": cursor,
                    "note": if listening { "No question yet. Call wait again." } else { "Umbra is not listening (the user can start it with Ctrl+Shift+L). Call wait again." },
                }),
            })
        }
        "answer" => {
            let text = a["text"].as_str().ok_or("text is required")?;
            hub.agent_answer(text, a["ask_id"].as_u64(), a["append"].as_bool().unwrap_or(false), a["done"].as_bool().unwrap_or(true))
                .map_err(|e| e.to_string())
        }
        "transcript" => Ok(hub.agent_transcript(a["since"].as_u64(), a["last_secs"].as_u64())),
        "status" => Ok(hub.agent_status()),
        _ => Err(format!("unknown tool {name}")),
    }
}

/// El texto del evento de channel para una pregunta.
pub fn channel_content(question: &str, context: &str) -> String {
    let ctx = if context.trim().is_empty() { "(empty)" } else { context.trim_end() };
    format!("Question: {question}\n\nRecent transcript:\n{ctx}")
}

#[derive(Clone)]
struct Ctx {
    hub: Arc<Hub>,
    token: Arc<str>,
}

fn authorized(ctx: &Ctx, h: &HeaderMap) -> bool {
    let want = format!("Bearer {}", ctx.token);
    h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).is_some_and(|v| v == want)
}

async fn post_mcp(State(ctx): State<Ctx>, h: HeaderMap, Json(req): Json<Value>) -> Response {
    if !authorized(&ctx, &h) {
        return (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response();
    }
    match handle(&ctx.hub, req).await {
        Some(v) => Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// Las preguntas, un renglon JSON cada una, y un renglon vacio cada 15 s para que el
/// puente sepa que la conexion sigue viva.
async fn events(State(ctx): State<Ctx>, h: HeaderMap) -> Response {
    if !authorized(&ctx, &h) {
        return (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response();
    }
    let rx = ctx.hub.subscribe_asks();
    let asks = futures_util::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(a) => {
                    let line = format!("{}\n", json!({ "ask_id": a.id, "kind": a.kind, "content": channel_content(&a.question, &a.context) }));
                    return Some((line, rx));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return None,
            }
        }
    });
    let beats = futures_util::stream::unfold((), |_| async {
        tokio::time::sleep(Duration::from_secs(15)).await;
        Some(("\n".to_string(), ()))
    });
    let body = futures_util::stream::select(asks, beats).map(Ok::<_, std::convert::Infallible>);
    ([(header::CONTENT_TYPE, "application/x-ndjson"), (header::CACHE_CONTROL, "no-cache")], Body::from_stream(body))
        .into_response()
}

pub fn router(hub: Arc<Hub>, token: &str) -> Router {
    let ctx = Ctx { hub, token: token.into() };
    Router::new()
        .route("/mcp", post(post_mcp).get(|| async { StatusCode::METHOD_NOT_ALLOWED }).delete(|| async { StatusCode::OK }))
        .route("/events", get(events))
        .route("/health", get(|| async { "umbra" }))
        .with_state(ctx)
}

pub async fn serve(hub: Arc<Hub>, port: u16) -> std::io::Result<()> {
    let token = hub.settings().mcp_token;
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).await?;
    axum::serve(listener, router(hub, &token)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::tests::hub;
    use crate::stt::SttEvent;
    use crate::Speaker;

    async fn rpc(h: &Hub, method: &str, params: Value) -> Value {
        handle(h, json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).await.unwrap()
    }

    #[tokio::test]
    async fn initialize_y_tools() {
        let (h, _d) = hub();
        let r = rpc(&h, "initialize", json!({ "protocolVersion": "2025-03-26" })).await;
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert!(r["result"]["capabilities"].get("experimental").is_none());
        let names: Vec<String> = rpc(&h, "tools/list", json!({})).await["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["wait", "answer", "transcript", "status"]);
        assert!(handle(&h, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await.is_none());
        let c = initialize_result(&json!({}), true);
        assert_eq!(c["capabilities"]["experimental"]["claude/channel"], json!({}));
    }

    #[tokio::test]
    async fn wait_y_answer_por_tools() {
        let (h, _d) = hub();
        let r = rpc(&h, "tools/call", json!({ "name": "wait", "arguments": { "wait_ms": 5 } })).await;
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("\"question\": null"));
        h.on_stt(SttEvent::Final(Speaker::Them, "What is a mutex?".into()));
        let r = rpc(&h, "tools/call", json!({ "name": "wait", "arguments": { "wait_ms": 5 } })).await;
        let v: Value = serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["question"], "What is a mutex?");
        let r = rpc(&h, "tools/call", json!({ "name": "answer", "arguments": { "text": "A lock.", "ask_id": v["ask_id"] } })).await;
        assert_eq!(r["result"]["isError"], false);
        let r = rpc(&h, "tools/call", json!({ "name": "answer", "arguments": {} })).await;
        assert_eq!(r["result"]["isError"], true);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn http_pide_token() {
        let (h, _d) = hub();
        let token = h.settings().mcp_token;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = router(h.clone(), &token);
        tokio::spawn(async move { axum::serve(listener, app).await });
        let body = r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#;
        let (bad, good) = tokio::task::spawn_blocking(move || {
            (crate::bridge::http_post(port, "umb_mal", body), crate::bridge::http_post(port, &token, body))
        })
        .await
        .unwrap();
        let bad = bad.unwrap_err();
        assert!(bad.contains("401"), "{bad}");
        let good = good.unwrap();
        assert_eq!(serde_json::from_str::<Value>(&good).unwrap()["id"], 7);
    }
}
