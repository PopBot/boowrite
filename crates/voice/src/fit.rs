//! Fits new text to what is already around the cursor.

use crate::tidy::upper_first;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    pub before: String,
    pub after: String,
}

/// Longer "sentences" are usually not prose, such as a page of code.
const LONGEST_START: usize = 40;

impl Surroundings {
    /// The unfinished sentence before the cursor, if there is one.
    pub fn sentence_start(&self) -> Option<&str> {
        let line = self.before.rsplit('\n').next()?;
        let mut start = 0;
        let mut chars = line.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let ends = matches!(c, '.' | '?' | '!')
                && chars.peek().is_none_or(|(_, next)| next.is_whitespace());
            if ends {
                start = at + 1;
            }
        }
        let start =
            line[start..].trim_matches(|c: char| !c.is_alphanumeric() && !"\"'(`)".contains(c));
        let count = start.split_whitespace().count();
        (start.contains(char::is_alphabetic) && count <= LONGEST_START).then_some(start)
    }

    /// Add the spaces, and drop a full stop that would land mid-sentence.
    pub fn fit(&self, text: &str) -> String {
        let mut text = text.to_owned();
        if self.before.ends_with(' ') {
            // A comma after a space would look wrong, and the space cannot be taken back.
            text = text.trim_start_matches([',', '.', ';', ':', ' ']).to_owned();
        }
        let follows = self.after.trim_start_matches(' ');
        if follows.starts_with(|c: char| c.is_lowercase() || ",.;:?!".contains(c))
            && !text.contains('\n')
        {
            text.truncate(text.trim_end_matches('.').len());
        }
        let joins = text.starts_with(|c: char| ",.;:?!".contains(c));
        let open =
            self.before.ends_with(|c: char| c.is_whitespace() || "([{\"'`@#/\\-_“‘".contains(c));
        if !self.before.is_empty() && !open && !joins {
            text.insert(0, ' ');
        }
        if self.after.starts_with(char::is_alphanumeric) {
            text.push(' ');
        }
        text
    }
}

/// Take the part you dictated out of a whole cleaned sentence. `None` if the start was changed.
pub fn without_start(sentence: &str, start: &str) -> Option<String> {
    let mut wanted =
        start.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).peekable();
    let mut end = 0;
    for (at, c) in sentence.char_indices() {
        if wanted.peek().is_none() {
            break;
        }
        if c.is_alphanumeric() {
            for lower in c.to_lowercase() {
                if wanted.next()? != lower {
                    return None;
                }
            }
        }
        end = at + c.len_utf8();
    }
    let rest = &sentence[end..];
    let whole_word = !rest.starts_with(char::is_alphanumeric);
    (wanted.peek().is_none() && whole_word && !rest.trim().is_empty())
        .then(|| rest.trim_start_matches(' ').to_owned())
}

/// Continue a sentence: "Send it" becomes "send it", but "I" and "API" stay.
pub fn continue_sentence(text: &str) -> String {
    let word = text.split_whitespace().next().unwrap_or_default();
    let first = word.split('\'').next().unwrap_or_default();
    let capitals = word.chars().filter(|c| c.is_uppercase()).count();
    if capitals != 1 || first == "I" || !word.starts_with(char::is_uppercase) {
        return text.to_owned();
    }
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

/// Start a sentence with a capital, unless it starts with code such as `npm` or `fetchUser`.
pub fn start_sentence(text: &str) -> String {
    let word = text.split_whitespace().next().unwrap_or_default();
    let plain =
        word.trim_end_matches([',', '.', '?', '!']).chars().all(|c| c.is_lowercase() || c == '\'');
    if plain { upper_first(text) } else { text.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(before: &str, after: &str) -> Surroundings {
        Surroundings { before: before.into(), after: after.into() }
    }

    #[test]
    fn finds_an_unfinished_sentence() {
        assert_eq!(around("All good. Can you ", "").sentence_start(), Some("Can you"));
        assert_eq!(around("Use settings.rs and", "").sentence_start(), Some("Use settings.rs and"));
        for finished in ["", "All good.", "All good. ", "Really?\n", "Title\n", "- "] {
            assert_eq!(around(finished, "").sentence_start(), None, "{finished:?}");
        }
    }

    #[test]
    fn takes_the_start_back_out() {
        assert_eq!(
            without_start("Can you send me the report?", "can you").as_deref(),
            Some("send me the report?")
        );
        assert_eq!(
            without_start("See you at 4. Bring the files.", "See you at 4").as_deref(),
            Some(". Bring the files.")
        );
        assert_eq!(without_start("Could you send it?", "can you"), None);
        assert_eq!(without_start("Candles burn", "can"), None);
    }

    #[test]
    fn spaces_and_full_stops() {
        assert_eq!(around("", "").fit("Hello."), "Hello.");
        assert_eq!(around("All good.", "").fit("Thanks."), " Thanks.");
        assert_eq!(around("Can you ", "").fit("help?"), "help?");
        assert_eq!(around("See you at 4", "").fit(". Bring it."), ". Bring it.");
        assert_eq!(around("Open the (", ") now").fit("main file."), "main file.");
        assert_eq!(around("The ", " is slow").fit("login page."), "login page");
        assert_eq!(around("The ", "page is slow").fit("login."), "login ");
    }

    #[test]
    fn capitals_follow_position() {
        assert_eq!(continue_sentence("Send it to Sam."), "send it to Sam.");
        for same in ["I'm late.", "API keys", "GitHub is down"] {
            assert_eq!(continue_sentence(same), same);
        }
        assert_eq!(start_sentence("hello there"), "Hello there");
        assert_eq!(start_sentence("fetchUser is broken"), "fetchUser is broken");
    }
}
