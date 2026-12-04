//! Modelos de Whisper (formato ggml de whisper.cpp). No vienen con el instalador: se bajan
//! a pedido de Hugging Face a `<datos>/models/` y quedan ahi.

use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub struct Model {
    pub name: &'static str,
    pub file: &'static str,
    pub mb: u32,
    /// Para que sirve, en una linea (se muestra en Settings).
    pub note: &'static str,
}

pub const MODELS: &[Model] = &[
    Model { name: "tiny", file: "ggml-tiny.bin", mb: 75, note: "~0.15 s per sentence, rough in Spanish" },
    Model { name: "base", file: "ggml-base.bin", mb: 142, note: "~0.3 s per sentence, recommended" },
    Model { name: "small", file: "ggml-small.bin", mb: 466, note: "~1 s per sentence, more accurate" },
    Model { name: "turbo", file: "ggml-large-v3-turbo-q5_0.bin", mb: 547, note: "best text but 5-15 s per sentence on CPU: not live" },
];

const BASE_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/";

pub fn exists(name: &str) -> bool {
    MODELS.iter().any(|m| m.name == name)
}

pub fn path(dir: &Path, name: &str) -> Option<PathBuf> {
    MODELS.iter().find(|m| m.name == name).map(|m| dir.join("models").join(m.file))
}

#[derive(Serialize)]
pub struct ModelInfo {
    pub name: &'static str,
    pub mb: u32,
    pub note: &'static str,
    pub downloaded: bool,
}

pub fn list(dir: &Path) -> Vec<ModelInfo> {
    MODELS
        .iter()
        .map(|m| ModelInfo {
            name: m.name,
            mb: m.mb,
            note: m.note,
            downloaded: dir.join("models").join(m.file).is_file(),
        })
        .collect()
}

/// Baja un modelo (bloqueante: llamar desde un hilo aparte). `progress` recibe 0 a 100.
/// Se escribe a un `.part` y se renombra al final: uno cortado no queda como bueno.
pub fn download(dir: &Path, name: &str, progress: impl Fn(u8)) -> crate::Result<PathBuf> {
    let m = MODELS.iter().find(|m| m.name == name).ok_or_else(|| crate::Error::Invalid(format!("unknown model {name}")))?;
    let folder = dir.join("models");
    std::fs::create_dir_all(&folder)?;
    let dest = folder.join(m.file);
    if dest.is_file() {
        return Ok(dest);
    }
    let url = format!("{BASE_URL}{}", m.file);
    let resp = ureq::get(&url).call().map_err(|e| crate::Error::Stt(format!("download failed: {e}")))?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(m.mb as u64 * 1_000_000);
    let mut body = resp.into_body().into_reader();
    let part = folder.join(format!("{}.part", m.file));
    let mut out = std::io::BufWriter::new(std::fs::File::create(&part)?);
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut last) = (0u64, 255u8);
    loop {
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        done += n as u64;
        let pct = (done * 100 / total.max(1)).min(100) as u8;
        if pct != last {
            last = pct;
            progress(pct);
        }
    }
    out.flush()?;
    drop(out);
    std::fs::rename(&part, &dest)?;
    Ok(dest)
}
