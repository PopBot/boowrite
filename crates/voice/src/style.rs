//! Formality: only capitals and punctuation change, so no AI is needed.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Formality {
    /// Capitals and full punctuation.
    #[default]
    Formal,
    /// Capitals, less punctuation.
    Casual,
    /// No capitals, less punctuation.
    VeryCasual,
}

const OPENERS: &[&str] = &[
    "hey", "hi", "hello", "yeah", "yes", "no", "ok", "okay", "so", "well", "oh", "thanks", "sorry",
];

pub fn apply(text: &str, formality: Formality) -> String {
    if formality == Formality::Formal {
        return text.to_owned();
    }
    let mut words: Vec<String> = text.split(' ').map(str::to_owned).collect();
    let mut starts = true;
    for word in &mut words {
        let opener = word
            .strip_suffix(',')
            .filter(|w| starts && OPENERS.contains(&w.to_lowercase().as_str()));
        if let Some(opener) = opener.map(str::to_owned) {
            *word = opener;
        }
        starts = word.ends_with(['.', '?', '!', '\n']);
        if formality == Formality::VeryCasual {
            *word = word.split('\n').map(relax).collect::<Vec<_>>().join("\n");
        }
    }
    let text = words.join(" ");
    match text.strip_suffix('.') {
        Some(rest) if !rest.ends_with('.') && !ends_with_initials(rest) => rest.to_owned(),
        _ => text,
    }
}

/// "p.m." and "U.S." keep their last dot.
fn ends_with_initials(text: &str) -> bool {
    let last = text.rsplit([' ', '\n']).next().unwrap_or_default();
    last.contains('.') && last.split('.').all(|part| part.chars().count() == 1)
}

/// Lowercase "Hello" and "I'm", but keep "API", "GitHub" and "settings.RS" readable.
fn relax(word: &str) -> String {
    let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
    let capitals = letters.iter().filter(|c| c.is_uppercase()).count();
    let plain = capitals == 1 && letters[0].is_uppercase();
    if plain { word.to_lowercase() } else { word.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::{Formality::*, apply};

    const SAMPLE: &str = "Hey, are you free for lunch tomorrow? Let's do 12 if that works for you.";

    #[test]
    fn three_levels() {
        assert_eq!(apply(SAMPLE, Formal), SAMPLE);
        assert_eq!(
            apply(SAMPLE, Casual),
            "Hey are you free for lunch tomorrow? Let's do 12 if that works for you"
        );
        assert_eq!(
            apply(SAMPLE, VeryCasual),
            "hey are you free for lunch tomorrow? let's do 12 if that works for you"
        );
    }

    #[test]
    fn keeps_code_acronyms_and_initials() {
        assert_eq!(
            apply("Push the API fix to GitHub at 4 p.m.", VeryCasual),
            "push the API fix to GitHub at 4 p.m."
        );
        assert_eq!(apply("To do:\n- Milk\n- Eggs", VeryCasual), "to do:\n- milk\n- eggs");
    }
}
