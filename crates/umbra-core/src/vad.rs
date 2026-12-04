//! Deteccion de voz por energia, para cortar frases cuando transcribe Whisper (Deepgram ya
//! corta solo). El umbral se adapta al ruido de fondo: sube despacio y baja rapido.

/// 20 ms a 16 kHz.
pub const FRAME: usize = 320;

/// Lo que paso con el ultimo pedazo de audio.
#[derive(Debug, PartialEq)]
pub enum Event {
    None,
    /// Empezo a hablar.
    Start,
    /// Termino una frase: el audio entero, desde un poco antes de que empezara.
    End(Vec<f32>),
}

pub struct Vad {
    floor: f32,
    speaking: bool,
    silence_frames: usize,
    speech_frames: usize,
    buf: Vec<f32>,
    /// Los ultimos frames antes de arrancar, para no perder el principio de la primera palabra.
    pre: std::collections::VecDeque<f32>,
    pending: Vec<f32>,
}

/// Silencio que cierra una frase.
const END_SILENCE_FRAMES: usize = 30; // 600 ms
/// Menos voz que esto es un ruido, no una frase.
const MIN_SPEECH_FRAMES: usize = 12; // 240 ms
/// Una frase larga se corta igual, para no esperar a que termine un monologo.
const MAX_FRAMES: usize = 50 * 20; // 20 s
const PRE_SAMPLES: usize = FRAME * 15; // 300 ms
/// Por debajo de esto es silencio aunque el piso de ruido sea muy bajo.
const MIN_LEVEL: f32 = 0.006;

impl Default for Vad {
    fn default() -> Self {
        Vad {
            floor: 0.002,
            speaking: false,
            silence_frames: 0,
            speech_frames: 0,
            buf: Vec::new(),
            pre: std::collections::VecDeque::with_capacity(PRE_SAMPLES),
            pending: Vec::new(),
        }
    }
}

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

impl Vad {
    pub fn speaking(&self) -> bool {
        self.speaking
    }

    /// Al cerrar el flujo: la frase en curso, si tiene voz suficiente (no se pierde lo que
    /// se estaba diciendo al dejar de escuchar).
    pub fn finish(&mut self) -> Option<Vec<f32>> {
        let audio = std::mem::take(&mut self.buf);
        let had = self.speaking && self.speech_frames >= MIN_SPEECH_FRAMES;
        self.speaking = false;
        had.then_some(audio)
    }

    /// Procesa audio a 16 kHz mono, de cualquier largo. Devuelve el evento mas importante.
    pub fn push(&mut self, samples: &[f32]) -> Event {
        self.pending.extend_from_slice(samples);
        let mut out = Event::None;
        let mut start = 0;
        while self.pending.len() - start >= FRAME {
            let frame: Vec<f32> = self.pending[start..start + FRAME].to_vec();
            start += FRAME;
            match self.frame(&frame) {
                Event::None => {}
                Event::Start if matches!(out, Event::End(_)) => {}
                e => out = e,
            }
        }
        self.pending.drain(..start);
        out
    }

    fn frame(&mut self, f: &[f32]) -> Event {
        let level = rms(f);
        let voice = level > (self.floor * 3.0).max(MIN_LEVEL);
        if !voice {
            // El piso sigue al ruido: baja rapido, sube despacio.
            let k = if level < self.floor { 0.2 } else { 0.01 };
            self.floor += (level - self.floor) * k;
        }
        if !self.speaking {
            if self.pre.len() + f.len() > PRE_SAMPLES {
                self.pre.drain(..(self.pre.len() + f.len() - PRE_SAMPLES));
            }
            self.pre.extend(f.iter().copied());
            if voice {
                self.speaking = true;
                self.speech_frames = 1;
                self.silence_frames = 0;
                self.buf = self.pre.drain(..).collect();
                return Event::Start;
            }
            return Event::None;
        }
        self.buf.extend_from_slice(f);
        if voice {
            self.speech_frames += 1;
            self.silence_frames = 0;
        } else {
            self.silence_frames += 1;
        }
        let frames = self.buf.len() / FRAME;
        if self.silence_frames >= END_SILENCE_FRAMES || frames >= MAX_FRAMES {
            self.speaking = false;
            let audio = std::mem::take(&mut self.buf);
            if self.speech_frames >= MIN_SPEECH_FRAMES {
                return Event::End(audio);
            }
        }
        Event::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: usize, amp: f32) -> Vec<f32> {
        (0..ms * 16).map(|i| amp * (i as f32 * 0.07).sin()).collect()
    }

    #[test]
    fn corta_una_frase() {
        let mut v = Vad::default();
        assert_eq!(v.push(&tone(500, 0.0005)), Event::None);
        assert_eq!(v.push(&tone(800, 0.2)), Event::Start);
        assert!(v.speaking());
        let Event::End(audio) = v.push(&tone(700, 0.0005)) else { panic!("no corto") };
        // Voz + silencio final + un poco de antes.
        assert!(audio.len() >= 800 * 16 && audio.len() <= 1_900 * 16);
        assert!(!v.speaking());
    }

    #[test]
    fn finish_entrega_la_frase_en_curso() {
        let mut v = Vad::default();
        v.push(&tone(300, 0.0005));
        v.push(&tone(900, 0.2));
        assert!(v.finish().is_some_and(|a| a.len() >= 900 * 16));
        assert!(v.finish().is_none());
    }

    #[test]
    fn un_click_no_es_frase() {
        let mut v = Vad::default();
        v.push(&tone(100, 0.2));
        assert_eq!(v.push(&tone(1_000, 0.0)), Event::None);
    }
}
