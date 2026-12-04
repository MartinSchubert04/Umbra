//! Decide si una frase del resto de la reunion es algo que hay que contestar: una pregunta
//! (con signo o con palabra interrogativa al principio) o un pedido ("contame", "explain").
//! Es una heuristica barata a proposito: corre en cada frase y no puede agregar latencia.

/// Arranques de pregunta o pedido, en minusculas y sin tildes. Se comparan con la frase
/// normalizada igual, palabra completa.
const STARTS: &[&str] = &[
    // español (las interrogativas con tilde van en ACCENTED)
    "podrias", "podes", "puedes", "podria", "sabes", "sabias", "conoces", "tenes", "tienes",
    "has", "hiciste", "usaste", "trabajaste", "es posible", "existe", "hay alguna", "hay algun",
    "contame", "cuentame", "contanos", "explicame", "explicanos", "explica", "describi",
    "describe", "decime", "dime", "hablame", "hablanos", "mencioname", "dame", "danos",
    "me podrias", "nos podrias", "me podes", "nos podes", "me puedes", "nos puedes", "me contas",
    "me explicas",
    // english
    "what", "whats", "how", "why", "when", "where", "who", "whom", "whose", "which",
    "can you", "could you", "would you", "will you", "do you", "did you", "have you", "are you",
    "were you", "is it", "is there", "are there", "is that", "does it", "should", "shall we",
    "tell me", "tell us", "explain", "describe", "walk me through", "walk us through",
    "give me", "give us", "talk about", "talk me through", "define", "compare",
    "what if", "any idea", "any thoughts",
];

/// Interrogativas del español: solo con tilde, porque sin ella ("como te decia", "que
/// bueno") casi nunca son pregunta. Se comparan con la frase en minusculas, con tildes.
const ACCENTED: &[&str] = &[
    "qué", "cómo", "cuál", "cuáles", "cuándo", "dónde", "quién", "quiénes", "cuánto", "cuánta",
    "cuántos", "cuántas", "por qué", "para qué", "en qué", "de qué", "con qué", "y qué", "y cómo",
];

/// Las mismas sin tilde (Whisper y Deepgram a veces la pierden, junto con el "?") cuentan solo
/// si la palabra que sigue, salteando pronombres, es un verbo en segunda persona o condicional
/// y no va seguida de coma: "como escalarias esto" si, "como sabes, el deploy..." y "como te
/// decia" no.
const PLAIN: &[&str] = &[
    "como", "que", "cual", "cuales", "donde", "quien", "quienes", "cuanto", "cuanta", "cuantos",
    "cuantas",
];
const PRONOUNS: &[&str] = &["te", "se", "lo", "la", "le", "los", "las", "les", "me", "nos", "vos", "tu", "usted"];
const SECOND_PERSON: &[&str] = &["rias", "ste", "as", "es", "is"];

/// Menos palabras que esto no es una pregunta para contestar ("¿sí?", "what?").
const MIN_WORDS: usize = 3;

pub fn is_question(text: &str) -> bool {
    let t = normalize(text);
    if t.split_whitespace().count() < MIN_WORDS {
        return false;
    }
    if text.contains('?') || text.contains('¿') {
        return true;
    }
    let lower = text.trim_start_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    starts_with_word(&t, STARTS) || starts_with_word(&lower, ACCENTED) || plain_question(&lower)
}

fn plain_question(lower: &str) -> bool {
    let toks: Vec<&str> = lower.split_whitespace().collect();
    let word = |i: usize| toks.get(i).map(|w| normalize(w)).unwrap_or_default();
    let mut i = if PLAIN.contains(&word(0).as_str()) && !toks[0].ends_with(',') {
        1
    } else if matches!(word(0).as_str(), "por" | "para") && word(1) == "que" {
        2
    } else {
        return false;
    };
    while PRONOUNS.contains(&word(i).as_str()) {
        i += 1;
    }
    let Some(raw) = toks.get(i) else { return false };
    let verb = word(i);
    !raw.ends_with(',') && verb.chars().count() >= 3 && SECOND_PERSON.iter().any(|s| verb.ends_with(s))
}

/// `text` empieza con alguna de `words`, como palabra completa.
fn starts_with_word(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| {
        text.starts_with(w) && text[w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric())
    })
}

/// Minusculas, sin tildes ni signos, espacios simples.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = true;
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            '\'' | '’' => continue,
            c => c,
        };
        if c.is_alphanumeric() || c == 'ñ' {
            out.push(c);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::is_question;

    #[test]
    fn preguntas() {
        for q in [
            "¿Cómo manejarías un deadlock en producción?",
            "Contame de tu experiencia con Kubernetes.",
            "Por qué elegiste Rust para ese proyecto",
            "What's the difference between a process and a thread",
            "Tell me about a time you failed.",
            "Can you walk me through your last project",
            "so how would you scale this?",
            "Cómo escalarías esto con más tráfico",
            "Como escalarías este servicio si el tráfico se multiplica por 10.",
            "Que harías si se cae la base de datos",
            "Como lo resolverías en producción",
            "Por que elegiste Postgres",
            "Como estas manejando el estado global",
        ] {
            assert!(is_question(q), "{q}");
        }
    }

    #[test]
    fn no_preguntas() {
        for q in [
            "Perfecto, sigamos con el siguiente punto.",
            "Okay that sounds good to me.",
            "¿Sí?",
            "What?",
            "Comoditas las sillas de la oficina nueva.",
            "Whatever works for the team is fine.",
            "Como te decía, el deploy salió bien.",
            "Que bueno que lo resolvieron rápido.",
            "Como sabés, el deploy es mañana.",
            "Como dijimos ayer, arrancamos el lunes.",
            "Que buen trabajo hicieron todos.",
            "Como ves, la latencia bajó bastante.",
        ] {
            assert!(!is_question(q), "{q}");
        }
    }
}
