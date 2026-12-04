//! La transcripcion de la reunion: frases terminadas (con id creciente, que sirve de cursor
//! para el MCP) y la frase en curso de cada lado, que todavia puede cambiar.

use serde::Serialize;

use crate::Speaker;

/// Cuantas frases se guardan. Una reunion de dos horas cabe de sobra.
const KEEP: usize = 5000;

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub id: u64,
    pub speaker: Speaker,
    pub text: String,
    /// Cuando termino, en `now_ms()`.
    pub at_ms: u64,
}

#[derive(Default)]
pub struct Transcript {
    lines: Vec<Line>,
    next_id: u64,
    partial_them: String,
    partial_me: String,
}

impl Transcript {
    /// Agrega una frase terminada y la devuelve. Las vacias no cuentan.
    pub fn push(&mut self, speaker: Speaker, text: &str, at_ms: u64) -> Option<Line> {
        *self.partial_mut(speaker) = String::new();
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        self.next_id += 1;
        let line = Line { id: self.next_id, speaker, text: text.to_string(), at_ms };
        self.lines.push(line.clone());
        if self.lines.len() > KEEP {
            self.lines.drain(..self.lines.len() - KEEP);
        }
        Some(line)
    }

    pub fn set_partial(&mut self, speaker: Speaker, text: &str) {
        *self.partial_mut(speaker) = text.trim().to_string();
    }

    pub fn partial(&self, speaker: Speaker) -> &str {
        match speaker {
            Speaker::Them => &self.partial_them,
            Speaker::Me => &self.partial_me,
        }
    }

    fn partial_mut(&mut self, speaker: Speaker) -> &mut String {
        match speaker {
            Speaker::Them => &mut self.partial_them,
            Speaker::Me => &mut self.partial_me,
        }
    }

    /// Las frases con id mayor que `cursor`.
    pub fn since(&self, cursor: u64) -> &[Line] {
        let i = self.lines.partition_point(|l| l.id <= cursor);
        &self.lines[i..]
    }

    /// Las frases de los ultimos `ms` milisegundos antes de `now`.
    pub fn last_ms(&self, now: u64, ms: u64) -> &[Line] {
        let from = now.saturating_sub(ms);
        let i = self.lines.partition_point(|l| l.at_ms < from);
        &self.lines[i..]
    }

    pub fn all(&self) -> &[Line] {
        &self.lines
    }

    pub fn cursor(&self) -> u64 {
        self.next_id
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.partial_them.clear();
        self.partial_me.clear();
    }
}

/// Texto plano para Claude: una linea por frase, `them:` o `me:` adelante.
pub fn render(lines: &[Line]) -> String {
    let mut s = String::new();
    for l in lines {
        s.push_str(l.speaker.label());
        s.push_str(": ");
        s.push_str(&l.text);
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_y_ventanas() {
        let mut t = Transcript::default();
        t.set_partial(Speaker::Them, "hola co");
        assert_eq!(t.partial(Speaker::Them), "hola co");
        t.push(Speaker::Them, "hola, ¿cómo estás?", 1_000);
        assert_eq!(t.partial(Speaker::Them), "");
        assert!(t.push(Speaker::Me, "   ", 1_500).is_none());
        t.push(Speaker::Me, "bien", 2_000);
        t.push(Speaker::Them, "¿qué es Rust?", 9_000);
        assert_eq!(t.cursor(), 3);
        assert_eq!(t.since(1).len(), 2);
        assert_eq!(t.since(3).len(), 0);
        assert_eq!(t.last_ms(9_000, 7_500).len(), 2);
        assert_eq!(render(t.since(2)), "them: ¿qué es Rust?\n");
    }
}
