//! Captura de audio con WASAPI, cada fuente en su hilo:
//!
//! - `System`: loopback de la salida por defecto (todo lo que suena en la PC).
//! - `Process`: loopback de un solo programa y sus hijos (Windows 10 2004+). Asi se escucha
//!   la reunion (Chrome con Meet, `ms-teams.exe`, Zoom) sin la musica ni las notificaciones.
//! - `Mic`: el microfono por defecto.
//!
//! Todo sale a 16 kHz mono f32: se le pide a Windows que convierta (AUTOCONVERTPCM) y, si
//! no acepta, se baja aca. En loopback Windows no manda nada mientras no suena nada: cada
//! 100 ms sin datos se manda silencio, para que el reloj y Deepgram no se corten.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use serde::Serialize;
use wasapi::{
    initialize_mta, AudioClient, DeviceEnumerator, Direction, SampleType, SessionState, StreamMode, WaveFormat,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

use crate::SAMPLE_RATE;

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    System,
    Process(String),
    Mic,
}

/// Un programa que se puede elegir como fuente.
#[derive(Clone, Debug, Serialize)]
pub struct AppAudio {
    pub exe: String,
    /// Que suele ser: "Chrome · Meet, Teams web, Zoom web".
    pub hint: Option<&'static str>,
    /// Esta sonando ahora.
    pub active: bool,
    /// Tiene una sesion de audio abierta (aunque este callado).
    pub has_session: bool,
}

/// Programas de reuniones conocidos: aparecen en la lista aunque todavia no hayan sonado.
const KNOWN: &[(&str, &str)] = &[
    ("chrome.exe", "Chrome · Meet, Teams web, Zoom web"),
    ("msedge.exe", "Edge · Meet, Teams web"),
    ("firefox.exe", "Firefox · Meet, Teams web"),
    ("brave.exe", "Brave · Meet, Teams web"),
    ("opera.exe", "Opera · Meet, Teams web"),
    ("arc.exe", "Arc · Meet, Teams web"),
    ("ms-teams.exe", "Microsoft Teams"),
    ("teams.exe", "Microsoft Teams (classic)"),
    ("zoom.exe", "Zoom"),
    ("discord.exe", "Discord"),
    ("slack.exe", "Slack huddles"),
    ("webex.exe", "Webex"),
    ("ciscocollabhost.exe", "Webex"),
    ("skype.exe", "Skype"),
    ("whatsapp.exe", "WhatsApp calls"),
    ("telegram.exe", "Telegram calls"),
];

pub fn hint(exe: &str) -> Option<&'static str> {
    let e = exe.to_ascii_lowercase();
    KNOWN.iter().find(|(k, _)| *k == e).map(|(_, h)| *h)
}

struct Proc {
    exe: String,
    parent: u32,
}

/// Todos los procesos: pid → nombre del ejecutable y padre.
fn processes() -> HashMap<u32, Proc> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let exe = String::from_utf16_lossy(&e.szExeFile[..n]);
            out.insert(e.th32ProcessID, Proc { exe, parent: e.th32ParentProcessID });
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Procesos con sesion de audio en la salida por defecto: pid → esta sonando.
fn sessions() -> HashMap<u32, bool> {
    let mut out = HashMap::new();
    let _ = initialize_mta();
    let Ok(dev) = DeviceEnumerator::new().and_then(|e| e.get_default_device(Direction::Render)) else { return out };
    let Ok(en) = dev.get_iaudiosessionmanager().and_then(|m| m.get_audiosessionenumerator()) else { return out };
    for i in 0..en.get_count().unwrap_or(0) {
        let Ok(s) = en.get_session(i) else { continue };
        let Ok(pid) = s.get_process_id() else { continue };
        if pid == 0 {
            continue; // sonidos del sistema
        }
        let active = matches!(s.get_state(), Ok(SessionState::Active));
        *out.entry(pid).or_insert(false) |= active;
    }
    out
}

/// Programas para elegir como fuente: los que tienen audio y los de reuniones abiertos.
pub fn list_apps() -> Vec<AppAudio> {
    let procs = processes();
    let sess = sessions();
    let mut by_exe: HashMap<String, AppAudio> = HashMap::new();
    for (pid, active) in &sess {
        let Some(p) = procs.get(pid) else { continue };
        let key = p.exe.to_ascii_lowercase();
        let a = by_exe.entry(key.clone()).or_insert(AppAudio { exe: key.clone(), hint: hint(&key), active: false, has_session: true });
        a.active |= *active;
    }
    for p in procs.values() {
        let key = p.exe.to_ascii_lowercase();
        if hint(&key).is_some() {
            by_exe.entry(key.clone()).or_insert(AppAudio { exe: key.clone(), hint: hint(&key), active: false, has_session: false });
        }
    }
    let mut v: Vec<AppAudio> = by_exe.into_values().collect();
    v.sort_by(|a, b| b.active.cmp(&a.active).then(b.hint.is_some().cmp(&a.hint.is_some())).then(a.exe.cmp(&b.exe)));
    v
}

/// El pid a capturar para un programa: la raiz del arbol de procesos con ese nombre (el
/// loopback de proceso incluye a los hijos). Si hay varias raices (dos perfiles de Chrome),
/// la que tiene audio.
pub fn resolve_pid(exe: &str) -> Option<u32> {
    let procs = processes();
    let same = |pid: u32| procs.get(&pid).is_some_and(|p| p.exe.eq_ignore_ascii_case(exe));
    let roots: Vec<u32> = procs
        .iter()
        .filter(|(_, p)| p.exe.eq_ignore_ascii_case(exe) && !same(p.parent))
        .map(|(pid, _)| *pid)
        .collect();
    let root_of = |mut pid: u32| {
        for _ in 0..64 {
            match procs.get(&pid) {
                Some(p) if same(p.parent) && p.parent != pid => pid = p.parent,
                _ => break,
            }
        }
        pid
    };
    let sess = sessions();
    roots
        .iter()
        .copied()
        .find(|r| sess.keys().any(|s| same(*s) && root_of(*s) == *r))
        .or_else(|| roots.first().copied())
}

/// Una captura en marcha. Al soltarla se detiene.
pub struct Capture {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Arranca la captura. `on_audio` recibe pedazos a 16 kHz mono; `on_status` el estado en
/// texto ("listening", "waiting for ms-teams.exe", un error) cada vez que cambia.
pub fn start(
    input: Input,
    mut on_audio: impl FnMut(&[f32]) + Send + 'static,
    on_status: impl Fn(String) + Send + 'static,
) -> Capture {
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let thread = std::thread::Builder::new()
        .name(format!("umbra-audio-{input:?}"))
        .spawn(move || {
            let _ = initialize_mta();
            let mut last = String::new();
            let status = |m: String, last: &mut String| {
                if *last != m {
                    *last = m.clone();
                    on_status(m);
                }
            };
            while !s.load(Ordering::SeqCst) {
                match open(&input) {
                    Ok(stream) => {
                        status("listening".into(), &mut last);
                        if let Err(e) = pump(stream, &input, &s, &mut on_audio) {
                            status(format!("audio error: {e}"), &mut last);
                        }
                    }
                    Err(e) => status(e, &mut last),
                }
                // Reintenta (el programa se cerro, cambio el dispositivo) sin trabar el stop.
                for _ in 0..20 {
                    if s.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        })
        .expect("no se pudo crear el hilo de audio");
    Capture { stop, thread: Some(thread) }
}

struct Stream {
    client: AudioClient,
    channels: usize,
    rate: u32,
}

fn open(input: &Input) -> Result<Stream, String> {
    let mut client = match input {
        Input::System => DeviceEnumerator::new()
            .and_then(|e| e.get_default_device(Direction::Render))
            .and_then(|d| d.get_iaudioclient())
            .map_err(|e| format!("no output device: {e}"))?,
        Input::Mic => DeviceEnumerator::new()
            .and_then(|e| e.get_default_device(Direction::Capture))
            .and_then(|d| d.get_iaudioclient())
            .map_err(|e| format!("no microphone: {e}"))?,
        Input::Process(exe) => {
            let pid = resolve_pid(exe).ok_or_else(|| format!("waiting for {exe}"))?;
            AudioClient::new_application_loopback_client(pid, true).map_err(|e| format!("can't capture {exe}: {e}"))?
        }
    };
    // Primero 16 kHz mono convertido por Windows; si no, 48 kHz estereo y se baja aca.
    let mut last_err = String::new();
    for (rate, ch) in [(SAMPLE_RATE, 1u16), (48_000, 2)] {
        let fmt = WaveFormat::new(32, 32, SampleType::Float, rate as usize, ch as usize, None);
        let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 200_000 };
        match client.initialize_client(&fmt, Direction::Capture, mode, None) {
            Ok(()) => return Ok(Stream { client, channels: ch as usize, rate }),
            Err(e) => last_err = e.to_string(),
        }
        // Un cliente que fallo al inicializar no se reusa.
        client = match input {
            Input::Process(exe) => {
                let pid = resolve_pid(exe).ok_or_else(|| format!("waiting for {exe}"))?;
                AudioClient::new_application_loopback_client(pid, true).map_err(|e| e.to_string())?
            }
            Input::System => DeviceEnumerator::new()
                .and_then(|e| e.get_default_device(Direction::Render))
                .and_then(|d| d.get_iaudioclient())
                .map_err(|e| e.to_string())?,
            Input::Mic => DeviceEnumerator::new()
                .and_then(|e| e.get_default_device(Direction::Capture))
                .and_then(|d| d.get_iaudioclient())
                .map_err(|e| e.to_string())?,
        };
    }
    Err(format!("unsupported audio format: {last_err}"))
}

fn pump(st: Stream, input: &Input, stop: &AtomicBool, on_audio: &mut impl FnMut(&[f32])) -> Result<(), String> {
    let e = |e: wasapi::WasapiError| e.to_string();
    let event = st.client.set_get_eventhandle().map_err(e)?;
    let cap = st.client.get_audiocaptureclient().map_err(e)?;
    st.client.start_stream().map_err(e)?;
    let loopback = *input != Input::Mic;
    let mut res = Resampler::new(st.rate, st.channels);
    let mut raw: VecDeque<u8> = VecDeque::new();
    let mut out: Vec<f32> = Vec::with_capacity(4096);
    let silence = vec![0f32; SAMPLE_RATE as usize / 10];
    while !stop.load(Ordering::SeqCst) {
        if event.wait_for_event(100).is_err() {
            if loopback {
                on_audio(&silence);
            }
            continue;
        }
        while let Some(n) = cap.get_next_packet_size().map_err(e)? {
            if n == 0 {
                break;
            }
            cap.read_from_device_to_deque(&mut raw).map_err(e)?;
        }
        let usable = raw.len() - raw.len() % (4 * st.channels);
        if usable == 0 {
            continue;
        }
        let bytes: Vec<u8> = raw.drain(..usable).collect();
        out.clear();
        res.push(&bytes, &mut out);
        if !out.is_empty() {
            on_audio(&out);
        }
    }
    let _ = st.client.stop_stream();
    Ok(())
}

/// Bytes f32 intercalados → 16 kHz mono. Promedia los canales y baja la frecuencia con
/// interpolacion lineal (alcanza para voz; Windows suele convertir antes y esto no corre).
pub struct Resampler {
    step: f64,
    pos: f64,
    channels: usize,
    prev: f32,
}

impl Resampler {
    pub fn new(rate: u32, channels: usize) -> Self {
        Resampler { step: rate as f64 / SAMPLE_RATE as f64, pos: 0.0, channels: channels.max(1), prev: 0.0 }
    }

    pub fn push(&mut self, bytes: &[u8], out: &mut Vec<f32>) {
        let mono: Vec<f32> = bytes
            .chunks_exact(4 * self.channels)
            .map(|f| {
                f.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).sum::<f32>() / self.channels as f32
            })
            .collect();
        if self.step == 1.0 {
            out.extend_from_slice(&mono);
            return;
        }
        // `pos` es relativo a `prev` (indice -1) seguido de `mono`.
        while self.pos < mono.len() as f64 {
            let i = self.pos.floor() as isize;
            let t = (self.pos - i as f64) as f32;
            let a = if i < 1 { self.prev } else { mono[i as usize - 1] };
            let b = if i < 0 { self.prev } else { mono[i as usize] };
            out.push(a + (b - a) * t);
            self.pos += self.step;
        }
        self.pos -= mono.len() as f64;
        if let Some(l) = mono.last() {
            self.prev = *l;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    #[test]
    fn baja_48k_estereo_a_16k_mono() {
        let mut r = Resampler::new(48_000, 2);
        let mut out = Vec::new();
        // 0.1 s de estereo constante: L=0.5, R=0.1 → 0.3
        let frames: Vec<f32> = (0..4800).flat_map(|_| [0.5f32, 0.1]).collect();
        r.push(&bytes(&frames), &mut out);
        assert!((out.len() as i64 - 1600).abs() <= 1, "{}", out.len());
        assert!(out[10..].iter().all(|x| (x - 0.3).abs() < 1e-5));
    }

    #[test]
    fn mono_16k_pasa_igual() {
        let mut r = Resampler::new(16_000, 1);
        let mut out = Vec::new();
        r.push(&bytes(&[0.1, 0.2, 0.3]), &mut out);
        assert_eq!(out, vec![0.1, 0.2, 0.3]);
    }

    #[test]
    fn pistas_de_programas() {
        assert_eq!(hint("MS-Teams.exe"), Some("Microsoft Teams"));
        assert_eq!(hint("notepad.exe"), None);
    }
}
