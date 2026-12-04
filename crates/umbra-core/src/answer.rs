//! Las preguntas que se le pasan a Claude (`Ask`) y la respuesta que muestra el overlay.
//! La respuesta llega por la tool `answer` del MCP, en uno o varios pedazos.

use serde::Serialize;

/// Una pregunta para Claude, con el contexto de la reunion hasta ese momento.
#[derive(Clone, Debug, Serialize)]
pub struct Ask {
    pub id: u64,
    /// La pregunta tal como se dijo (o lo ultimo que dijo el resto, si se pidio a mano).
    pub question: String,
    /// La transcripcion reciente, una linea por frase.
    pub context: String,
    /// "auto" (se detecto una pregunta) o "manual" (atajo o `:ask`).
    pub kind: &'static str,
    #[serde(skip)]
    pub at_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Answer {
    /// A que pregunta contesta (None si Claude escribio por su cuenta).
    pub ask_id: Option<u64>,
    pub text: String,
    pub done: bool,
    /// Desde la pregunta hasta el primer pedazo de respuesta.
    pub latency_ms: Option<u64>,
}

// Sin respuesta todavia no hay nada en curso: `done` arranca en true.
impl Default for Answer {
    fn default() -> Self {
        Answer { ask_id: None, text: String::new(), done: true, latency_ms: None }
    }
}

impl Answer {
    /// Aplica un pedazo que llego por la tool `answer`. Si contesta otra pregunta o no es
    /// `append`, reemplaza lo que habia.
    pub fn apply(&mut self, ask: Option<&Ask>, text: &str, append: bool, done: bool, now: u64) {
        let ask_id = ask.map(|a| a.id);
        if !append || ask_id != self.ask_id {
            self.text.clear();
            self.latency_ms = ask.map(|a| now.saturating_sub(a.at_ms));
        } else if !self.text.is_empty() && !text.is_empty() {
            self.text.push_str("\n\n");
        }
        self.ask_id = ask_id;
        self.text.push_str(text.trim());
        self.done = done;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(id: u64, at_ms: u64) -> Ask {
        Ask { id, question: "q".into(), context: String::new(), kind: "auto", at_ms }
    }

    #[test]
    fn pedazos_y_latencia() {
        let mut a = Answer::default();
        let q = ask(3, 1_000);
        a.apply(Some(&q), "Corto.", false, false, 1_800);
        assert_eq!(a.latency_ms, Some(800));
        a.apply(Some(&q), "- detalle", true, true, 2_500);
        assert_eq!(a.text, "Corto.\n\n- detalle");
        assert_eq!(a.latency_ms, Some(800));
        assert!(a.done);
        // Otra pregunta: reemplaza aunque venga como append.
        a.apply(Some(&ask(4, 3_000)), "Nueva", true, false, 3_100);
        assert_eq!(a.text, "Nueva");
        assert_eq!(a.latency_ms, Some(100));
    }
}
