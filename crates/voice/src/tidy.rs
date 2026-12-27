//! Instant cleanup by plain rules: "um", doubled words and spoken line breaks.
//! Anything that needs judgement is left for the AI.

const FILLERS: &[&str] = &["um", "umm", "uh", "uhh", "uhm", "erm", "er", "hmm", "mm"];

/// Words people double by accident. "Very very" and "had had" are left alone.
const STUTTERS: &[&str] = &[
    "a", "an", "and", "are", "at", "but", "can", "for", "from", "he", "i", "i'm", "if", "in", "is",
    "it", "it's", "my", "of", "on", "or", "our", "she", "so", "the", "their", "they", "this", "to",
    "was", "we", "when", "with", "you", "your",
];

const BREAKS: &[(&str, &str)] = &[
    ("new paragraph", "\n\n"),
    ("next paragraph", "\n\n"),
    ("new line", "\n"),
    ("next line", "\n"),
    ("line break", "\n"),
];

pub fn tidy(text: &str) -> String {
    let text = spoken_breaks(text);
    let lines: Vec<String> = text.split('\n').map(tidy_line).collect();
    lines.join("\n").trim().to_owned()
}

/// The word without surrounding punctuation.
fn core(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

fn is_filler(word: &str) -> bool {
    let core = core(word);
    // "ER" is a hospital room, not a pause.
    let shouted = core.len() > 1 && core.chars().all(char::is_uppercase);
    !shouted && FILLERS.contains(&core.to_lowercase().as_str())
}

fn tidy_line(line: &str) -> String {
    let mut words: Vec<String> = vec![];
    let mut capitalize = false;
    for word in line.split_whitespace() {
        if is_filler(word) {
            let starts_sentence = words.last().is_none_or(|w| w.ends_with(['.', '?', '!']));
            capitalize |= starts_sentence && word.starts_with(char::is_uppercase);
            if let Some(last) = words.last_mut() {
                if word.ends_with(['.', '?', '!']) && !last.ends_with(['.', '?', '!']) {
                    last.truncate(last.trim_end_matches(',').len());
                    last.push_str(&word[word.len() - 1..]);
                } else if word.ends_with(',') && last.ends_with(',') {
                    last.pop();
                }
            }
            continue;
        }
        let repeats = words.last().is_some_and(|last| {
            let (last, this) = (last.to_lowercase(), core(word).to_lowercase());
            last == this && STUTTERS.contains(&this.as_str())
        });
        if repeats {
            let first = words.pop().unwrap_or_default();
            let ending = &word[core(word).len().min(word.len())..];
            words.push(first + ending);
            continue;
        }
        words.push(if std::mem::take(&mut capitalize) {
            upper_first(word)
        } else {
            word.to_owned()
        });
    }
    words.join(" ")
}

pub(crate) fn upper_first(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// "New line" is a command only when it stands alone, between pauses. "Add a new line" is not.
fn spoken_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let alone_before = out.trim_end_matches(' ').ends_with(['.', ',', '?', '!', '\n'])
            || out.trim().is_empty();
        let found = alone_before
            .then(|| {
                BREAKS.iter().find_map(|(phrase, mark)| Some((*mark, after_phrase(rest, phrase)?)))
            })
            .flatten();
        if let Some((mark, after)) = found {
            let kept = out.trim_end_matches([' ', ',']).len();
            out.truncate(kept);
            if !out.is_empty() && !out.ends_with('\n') {
                if out.ends_with(char::is_alphanumeric) && mark == "\n\n" {
                    out.push('.');
                }
                out.push_str(mark);
            }
            let after = after.trim_start();
            let end = after.find(' ').unwrap_or(after.len());
            out.push_str(&upper_first(&after[..end]));
            rest = &after[end..];
            continue;
        }
        let end = rest.find(' ').map_or(rest.len(), |at| at + 1);
        out.push_str(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

/// What follows `phrase`, if `text` starts with it and then pauses or ends.
fn after_phrase<'a>(text: &'a str, phrase: &str) -> Option<&'a str> {
    let head = text.get(..phrase.len())?;
    let rest = &text[phrase.len()..];
    let pause = rest.trim().is_empty() || rest.starts_with(['.', ',', ':']);
    (head.eq_ignore_ascii_case(phrase) && pause).then(|| rest.trim_start_matches(['.', ',', ':']))
}

#[cfg(test)]
mod tests {
    use super::tidy;

    #[test]
    fn removes_fillers_and_their_commas() {
        assert_eq!(
            tidy("Um, I think the, uh, the second option is better."),
            "I think the second option is better."
        );
        assert_eq!(tidy("It works, um."), "It works.");
        assert_eq!(tidy("Is it, uh, done?"), "Is it done?");
        assert_eq!(tidy("Um."), "");
    }

    #[test]
    fn keeps_words_that_only_look_like_fillers() {
        let same = "Take her to the ER. I like it, you know.";
        assert_eq!(tidy(same), same);
    }

    #[test]
    fn fixes_stutters_but_not_emphasis() {
        assert_eq!(tidy("I went to to the the shop."), "I went to the shop.");
        assert_eq!(
            tidy("It is very very good, and I know that that works."),
            "It is very very good, and I know that that works."
        );
    }

    #[test]
    fn spoken_line_breaks() {
        assert_eq!(
            tidy("Hi Tom. New line. Thanks for your help."),
            "Hi Tom.\nThanks for your help."
        );
        assert_eq!(
            tidy("Thanks for that, new paragraph, I'll look tonight."),
            "Thanks for that.\n\nI'll look tonight."
        );
        assert_eq!(tidy("Done. New line."), "Done.");
    }

    #[test]
    fn talking_about_new_lines_is_not_a_command() {
        for same in [
            "Add a new line to the file.",
            "We need a new paragraph, I think.",
            "New line items are missing.",
        ] {
            assert_eq!(tidy(same), same);
        }
    }
}
