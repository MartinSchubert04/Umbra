//! Une todo: ajustes, captura, motores de transcripcion, transcripcion, preguntas y
//! respuesta. Es lo unico que usan la interfaz (comandos de Tauri) y el MCP.
//!
//! Escuchar arma un `Pipeline` (capturas + motores); dejar de escuchar lo suelta y con eso
//! se cierra todo en cadena (captura → `AudioTx` → motor → canal de eventos). Cada pipeline
//! tiene un numero: los eventos que llegan tarde de uno viejo se ignoran.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tokio::sync::{broadcast, mpsc, watch};

use crate::answer::{Answer, Ask};
use crate::config::{Engine, Settings, Source, Trigger};
use crate::stt::{self, SttEvent};
use crate::transcript::{self, Line, Transcript};
use crate::{now_ms, secret, trigger, Error, Result, Speaker};

/// Por donde salen los eventos para la interfaz (Tauri los reenvia tal cual).
pub trait Notifier: Send + Sync + 'static {
    fn event(&self, name: &str, payload: Value);
}

/// Cuanta reunion va como contexto con cada pregunta.
const CONTEXT_MS: u64 = 4 * 60 * 1000;
const CONTEXT_MAX_LINES: usize = 60;
/// Preguntas que se recuerdan (el MCP pide por cursor).
const KEEP_ASKS: usize = 200;
/// Cada cuanto como maximo se manda el nivel de audio a la interfaz.
const LEVEL_EVERY_MS: u64 = 80;

struct Pipeline {
    #[cfg(windows)]
    _captures: Vec<crate::audio::Capture>,
}

#[derive(Default)]
struct State {
    transcript: Transcript,
    asks: Vec<Ask>,
    next_ask: u64,
    answer: Answer,
    them: String,
    me: String,
}

#[derive(Clone, Serialize)]
pub struct Status {
    pub listening: bool,
    /// Estado de cada lado: "listening", "connected", un error.
    pub them: String,
    pub me: String,
    pub mcp: String,
}

pub struct Hub {
    dir: PathBuf,
    rt: tokio::runtime::Handle,
    ui: Arc<dyn Notifier>,
    settings: Mutex<Settings>,
    state: Mutex<State>,
    pipeline: Mutex<Option<Pipeline>>,
    generation: AtomicU64,
    whisper: Mutex<Option<(String, stt::whisper::Model)>>,
    mcp: Mutex<String>,
    /// El id de la ultima pregunta: `wait` del MCP espera a que cambie.
    last_ask: watch::Sender<u64>,
    asks: broadcast::Sender<Ask>,
}

impl Hub {
    pub fn new(dir: &Path, ui: Arc<dyn Notifier>, rt: tokio::runtime::Handle) -> Arc<Hub> {
        let settings = Settings::load(dir);
        let _ = settings.save(dir);
        Arc::new(Hub {
            dir: dir.to_path_buf(),
            rt,
            ui,
            settings: Mutex::new(settings),
            state: Mutex::new(State::default()),
            pipeline: Mutex::new(None),
            generation: AtomicU64::new(0),
            whisper: Mutex::new(None),
            mcp: Mutex::new("starting".into()),
            last_ask: watch::channel(0).0,
            asks: broadcast::channel(64).0,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Cambia los ajustes con `f` y los guarda.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let mut s = self.settings.lock().unwrap();
        f(&mut s);
        s.save(&self.dir)?;
        Ok(s.clone())
    }

    /// Los ajustes que manda la interfaz. Lo que no se edita desde ahi (token, key, ventana,
    /// puerto) se conserva. Si cambia algo del audio mientras escucha, rearma el pipeline.
    pub async fn apply_settings(self: &Arc<Self>, new: Settings) -> Result<Settings> {
        let old = self.settings();
        let saved = self.update_settings(|s| {
            let keep = (s.mcp_token.clone(), s.deepgram_key.clone(), s.window, s.port);
            *s = new;
            (s.mcp_token, s.deepgram_key, s.window, s.port) = keep;
            s.opacity = s.opacity.clamp(30, 100);
        })?;
        let audio_changed = old.engine != saved.engine
            || old.language != saved.language
            || old.whisper_model != saved.whisper_model
            || old.source != saved.source
            || old.mic != saved.mic;
        if audio_changed && self.is_listening() {
            self.listen(true).await?;
        }
        self.emit_status();
        Ok(saved)
    }

    pub fn has_deepgram_key(&self) -> bool {
        self.settings.lock().unwrap().deepgram_key.is_some()
    }

    /// Prueba la key contra Deepgram y, si anda, la guarda cifrada.
    pub async fn set_deepgram_key(self: &Arc<Self>, key: &str) -> Result<()> {
        let key = key.trim();
        if key.is_empty() {
            self.update_settings(|s| s.deepgram_key = None)?;
            return Ok(());
        }
        stt::deepgram::check_key(key).await.map_err(Error::Stt)?;
        let sealed = secret::seal(key).ok_or_else(|| Error::Invalid("could not encrypt the key".into()))?;
        self.update_settings(|s| s.deepgram_key = Some(sealed))?;
        if self.is_listening() {
            self.listen(true).await?;
        }
        Ok(())
    }

    pub fn is_listening(&self) -> bool {
        self.pipeline.lock().unwrap().is_some()
    }

    pub fn set_mcp_status(&self, s: String) {
        *self.mcp.lock().unwrap() = s;
        self.emit_status();
    }

    pub fn status(&self) -> Status {
        let st = self.state.lock().unwrap();
        Status {
            listening: self.is_listening(),
            them: st.them.clone(),
            me: if self.settings.lock().unwrap().mic { st.me.clone() } else { "off".into() },
            mcp: self.mcp.lock().unwrap().clone(),
        }
    }

    fn emit_status(&self) {
        self.ui.event("status", json!(self.status()));
    }

    fn set_side_status(&self, who: Speaker, msg: String) {
        {
            let mut st = self.state.lock().unwrap();
            match who {
                Speaker::Them => st.them = msg,
                Speaker::Me => st.me = msg,
            }
        }
        self.emit_status();
    }

    /// Prende (o rearma) o apaga la escucha.
    pub async fn listen(self: &Arc<Self>, on: bool) -> Result<()> {
        // Primero se suelta el anterior: un solo pipeline a la vez.
        let old = self.pipeline.lock().unwrap().take();
        drop(old);
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if !on {
            let mut st = self.state.lock().unwrap();
            st.them.clear();
            st.me.clear();
            st.transcript.set_partial(Speaker::Them, "");
            st.transcript.set_partial(Speaker::Me, "");
            drop(st);
            self.emit_status();
            return Ok(());
        }
        let s = self.settings();
        let (ev_tx, ev_rx) = mpsc::unbounded_channel::<SttEvent>();
        let mut sides = vec![Speaker::Them];
        if s.mic {
            sides.push(Speaker::Me);
        }
        let mut feeds = Vec::new();
        match s.engine {
            Engine::Deepgram => {
                let key = s
                    .deepgram_key
                    .as_deref()
                    .and_then(secret::open)
                    .ok_or_else(|| Error::Invalid("add a Deepgram API key in Settings".into()))?;
                for who in &sides {
                    let (tx, rx) = stt::audio_channel();
                    self.rt.spawn(stt::deepgram::run(*who, key.clone(), s.language.clone(), rx, ev_tx.clone()));
                    feeds.push((*who, tx));
                }
            }
            Engine::Whisper => {
                let model = self.whisper_model(&s.whisper_model).await?;
                for who in &sides {
                    let (tx, rx) = stt::audio_channel();
                    stt::whisper::spawn(model.clone(), *who, s.language.clone(), rx, ev_tx.clone());
                    feeds.push((*who, tx));
                }
            }
        }
        drop(ev_tx);
        self.spawn_events(gen, ev_rx);
        let pipeline = self.start_capture(&s.source, feeds);
        *self.pipeline.lock().unwrap() = Some(pipeline);
        self.emit_status();
        Ok(())
    }

    #[cfg(windows)]
    fn start_capture(self: &Arc<Self>, source: &Source, feeds: Vec<(Speaker, stt::AudioTx)>) -> Pipeline {
        use crate::audio::{self, Input};
        let mut captures = Vec::new();
        for (who, tx) in feeds {
            let input = match (who, source) {
                (Speaker::Me, _) => Input::Mic,
                (Speaker::Them, Source::System) => Input::System,
                (Speaker::Them, Source::Process { exe }) => Input::Process(exe.clone()),
            };
            let ui = self.ui.clone();
            let mut last_level = 0u64;
            let on_audio = move |pcm: &[f32]| {
                let _ = tx.try_send(pcm.to_vec());
                let now = now_ms();
                if now - last_level >= LEVEL_EVERY_MS {
                    last_level = now;
                    ui.event("level", json!({ "who": who, "rms": crate::vad::rms(pcm) }));
                }
            };
            let hub = Arc::downgrade(self);
            let on_status = move |m: String| {
                if let Some(h) = hub.upgrade() {
                    h.set_side_status(who, m);
                }
            };
            captures.push(audio::start(input, on_audio, on_status));
        }
        Pipeline { _captures: captures }
    }

    #[cfg(not(windows))]
    fn start_capture(self: &Arc<Self>, _source: &Source, _feeds: Vec<(Speaker, stt::AudioTx)>) -> Pipeline {
        Pipeline {}
    }

    /// El modelo de Whisper cargado (se carga una vez y queda en memoria).
    async fn whisper_model(&self, name: &str) -> Result<stt::whisper::Model> {
        if let Some((n, m)) = self.whisper.lock().unwrap().as_ref() {
            if n == name {
                return Ok(m.clone());
            }
        }
        let path = crate::models::path(&self.dir, name).ok_or_else(|| Error::Invalid(format!("unknown model {name}")))?;
        if !path.is_file() {
            return Err(Error::Invalid(format!("download the Whisper model \"{name}\" first (Settings)")));
        }
        let m = tokio::task::spawn_blocking(move || stt::whisper::load(&path))
            .await
            .map_err(|e| Error::Stt(e.to_string()))?
            .map_err(Error::Stt)?;
        *self.whisper.lock().unwrap() = Some((name.to_string(), m.clone()));
        Ok(m)
    }

    fn spawn_events(self: &Arc<Self>, gen: u64, mut rx: mpsc::UnboundedReceiver<SttEvent>) {
        let hub = Arc::downgrade(self);
        self.rt.spawn(async move {
            while let Some(e) = rx.recv().await {
                let Some(h) = hub.upgrade() else { return };
                if h.generation.load(Ordering::SeqCst) != gen {
                    return;
                }
                h.on_stt(e);
            }
        });
    }

    /// Mete un evento como si viniera de un motor de transcripcion. Para los ejemplos y
    /// las pruebas sin audio (examples/sim.rs).
    pub fn inject(&self, e: SttEvent) {
        self.on_stt(e);
    }

    pub(crate) fn on_stt(&self, e: SttEvent) {
        match e {
            SttEvent::Status(who, m) => {
                let m = if m == "connected" { "listening".to_string() } else { m };
                self.set_side_status(who, m);
            }
            SttEvent::Partial(who, text) => {
                self.state.lock().unwrap().transcript.set_partial(who, &text);
                self.ui.event("partial", json!({ "who": who, "text": text }));
            }
            SttEvent::Final(who, text) => {
                let line = self.state.lock().unwrap().transcript.push(who, &text, now_ms());
                self.ui.event("partial", json!({ "who": who, "text": "" }));
                let Some(line) = line else { return };
                self.ui.event("line", json!(line));
                let auto = self.settings.lock().unwrap().trigger == Trigger::Auto;
                if auto && who == Speaker::Them && trigger::is_question(&line.text) {
                    self.ask("auto", Some(line.text.clone()));
                }
            }
        }
    }

    /// Le pasa una pregunta a Claude. Sin `question` (atajo o `:ask`), la pregunta es lo
    /// ultimo que dijo el resto de la reunion.
    pub fn ask(&self, kind: &'static str, question: Option<String>) -> Ask {
        let now = now_ms();
        let ask = {
            let mut st = self.state.lock().unwrap();
            let recent = st.transcript.last_ms(now, CONTEXT_MS);
            let recent = &recent[recent.len().saturating_sub(CONTEXT_MAX_LINES)..];
            let context = transcript::render(recent);
            let question = question.unwrap_or_else(|| last_from_them(st.transcript.all(), st.transcript.partial(Speaker::Them), now));
            st.next_ask += 1;
            let ask = Ask { id: st.next_ask, question, context, kind, at_ms: now };
            st.asks.push(ask.clone());
            if st.asks.len() > KEEP_ASKS {
                st.asks.remove(0);
            }
            ask
        };
        let _ = self.asks.send(ask.clone());
        self.last_ask.send_replace(ask.id);
        self.ui.event("ask", json!(ask));
        ask
    }

    pub fn clear(&self) {
        let mut st = self.state.lock().unwrap();
        st.transcript.clear();
        st.answer = Answer::default();
        drop(st);
        self.ui.event("cleared", json!({}));
    }

    /// Todo lo que la interfaz necesita al abrir la ventana.
    pub fn snapshot(&self) -> Value {
        let st = self.state.lock().unwrap();
        let lines = st.transcript.all();
        json!({
            "lines": &lines[lines.len().saturating_sub(400)..],
            "partial_them": st.transcript.partial(Speaker::Them),
            "partial_me": st.transcript.partial(Speaker::Me),
            "answer": st.answer,
            "last_ask": st.asks.last(),
        })
    }

    // ---- Lado del agente (MCP) ----

    pub fn subscribe_asks(&self) -> broadcast::Receiver<Ask> {
        self.asks.subscribe()
    }

    /// La transcripcion para el agente: desde un cursor, o los ultimos `last_secs`.
    pub fn agent_transcript(&self, since: Option<u64>, last_secs: Option<u64>) -> Value {
        let st = self.state.lock().unwrap();
        let t = &st.transcript;
        let lines: &[Line] = match (since, last_secs) {
            (Some(c), _) => t.since(c),
            (None, Some(s)) => t.last_ms(now_ms(), s * 1000),
            (None, None) => t.last_ms(now_ms(), CONTEXT_MS),
        };
        json!({
            "transcript": transcript::render(lines),
            "speaking_now": { "them": t.partial(Speaker::Them), "me": t.partial(Speaker::Me) },
            "cursor": t.cursor(),
        })
    }

    /// Espera la proxima pregunta con id mayor que `cursor`. Si se juntaron varias, devuelve
    /// la ultima (las viejas ya no importan en una reunion en vivo).
    pub async fn agent_wait(&self, cursor: u64, wait: Duration) -> Option<Ask> {
        let mut rx = self.last_ask.subscribe();
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            if let Some(a) = self.state.lock().unwrap().asks.last().filter(|a| a.id > cursor) {
                return Some(a.clone());
            }
            match tokio::time::timeout_at(deadline, rx.changed()).await {
                Ok(Ok(())) => continue,
                _ => return None,
            }
        }
    }

    pub fn agent_answer(&self, text: &str, ask_id: Option<u64>, append: bool, done: bool) -> Result<Value> {
        let mut st = self.state.lock().unwrap();
        let ask = match ask_id {
            Some(id) => Some(
                st.asks.iter().find(|a| a.id == id).cloned().ok_or_else(|| Error::Invalid(format!("no question with ask_id {id}")))?,
            ),
            None => None,
        };
        st.answer.apply(ask.as_ref(), text, append, done, now_ms());
        let a = st.answer.clone();
        let newer = st.asks.last().map(|l| l.id).filter(|l| ask_id.is_some_and(|id| *l > id));
        drop(st);
        self.ui.event("answer", json!(a));
        Ok(json!({ "shown": true, "latency_ms": a.latency_ms, "newer_question": newer }))
    }

    pub fn agent_status(&self) -> Value {
        let s = self.settings();
        let st = self.state.lock().unwrap();
        json!({
            "listening": self.is_listening(),
            "engine": s.engine,
            "source": s.source,
            "mic": s.mic,
            "trigger": s.trigger,
            "them": st.them,
            "last_question": st.asks.last().map(|a| json!({ "ask_id": a.id, "question": a.question })),
            "cursor": st.transcript.cursor(),
        })
    }
}

/// Lo ultimo que dijo el resto: las frases de los ultimos 20 s (y la que esta diciendo).
fn last_from_them(lines: &[Line], partial: &str, now: u64) -> String {
    let mut parts: Vec<&str> = lines
        .iter()
        .rev()
        .take_while(|l| now.saturating_sub(l.at_ms) < 20_000)
        .filter(|l| l.speaker == Speaker::Them)
        .map(|l| l.text.as_str())
        .collect();
    parts.reverse();
    if parts.is_empty() {
        if let Some(l) = lines.iter().rev().find(|l| l.speaker == Speaker::Them) {
            parts.push(&l.text);
        }
    }
    if !partial.is_empty() && partial != "…" {
        parts.push(partial);
    }
    if parts.is_empty() {
        "(nothing said yet: answer from the recent transcript)".into()
    } else {
        parts.join(" ")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub struct Quiet;
    impl Notifier for Quiet {
        fn event(&self, _: &str, _: Value) {}
    }

    pub fn hub() -> (Arc<Hub>, tempfile::TempDir) {
        let d = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Handle::current();
        (Hub::new(d.path(), Arc::new(Quiet), rt), d)
    }

    #[tokio::test]
    async fn pregunta_detectada_llega_a_wait() {
        let (h, _d) = hub();
        h.on_stt(SttEvent::Final(Speaker::Them, "Bueno, arranquemos.".into()));
        assert!(h.agent_wait(0, Duration::from_millis(10)).await.is_none());
        let h2 = h.clone();
        let waiter = tokio::spawn(async move { h2.agent_wait(0, Duration::from_secs(2)).await });
        tokio::time::sleep(Duration::from_millis(20)).await;
        h.on_stt(SttEvent::Final(Speaker::Them, "¿Cómo escalarías este servicio?".into()));
        let a = waiter.await.unwrap().expect("no llego la pregunta");
        assert_eq!(a.question, "¿Cómo escalarías este servicio?");
        assert!(a.context.contains("them: Bueno, arranquemos."));
        // Lo que dice la persona no dispara preguntas.
        h.on_stt(SttEvent::Final(Speaker::Me, "¿Qué opinan ustedes del tema?".into()));
        assert!(h.agent_wait(a.id, Duration::from_millis(10)).await.is_none());
    }

    #[tokio::test]
    async fn manual_y_respuesta() {
        let (h, _d) = hub();
        h.update_settings(|s| s.trigger = Trigger::Manual).unwrap();
        h.on_stt(SttEvent::Final(Speaker::Them, "Contame de tu último proyecto.".into()));
        assert!(h.agent_wait(0, Duration::from_millis(10)).await.is_none());
        let a = h.ask("manual", None);
        assert_eq!(a.question, "Contame de tu último proyecto.");
        let r = h.agent_answer("Uno corto.", Some(a.id), false, false).unwrap();
        assert_eq!(r["shown"], true);
        assert!(h.agent_answer("x", Some(99), false, true).is_err());
    }

    #[tokio::test]
    async fn transcript_por_cursor() {
        let (h, _d) = hub();
        h.on_stt(SttEvent::Final(Speaker::Them, "uno".into()));
        h.on_stt(SttEvent::Final(Speaker::Me, "dos".into()));
        let v = h.agent_transcript(Some(1), None);
        assert_eq!(v["transcript"], "me: dos\n");
        assert_eq!(v["cursor"], 2);
    }

    #[tokio::test]
    async fn deepgram_sin_key_avisa() {
        let (h, _d) = hub();
        let e = h.listen(true).await.unwrap_err();
        assert!(e.to_string().contains("Deepgram"));
        assert!(!h.is_listening());
    }
}
