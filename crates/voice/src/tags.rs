//! Turns "tag settings dot rs" into "@src/settings.rs", using the real files in your projects.
//!
//! This happens in two steps around the AI cleanup. `mark` puts in a short "@settings.rs", which
//! the AI leaves alone, and `expand` swaps in the full path at the very end.

use std::{
    cmp::Reverse,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use ignore::WalkBuilder;

/// Big enough for real projects, small enough to never keep you waiting.
const MOST_FILES: usize = 60_000;
const LONGEST_LOOK: Duration = Duration::from_millis(1500);
/// "Tag docker compose dot override dot yaml" is seven words after "tag".
const LONGEST_NAME: usize = 8;
/// Folders full of other people's files, for projects without a .gitignore.
const SKIP: &[&str] = &["node_modules", "target", "dist", "build", "venv", "__pycache__", "Pods"];

struct File {
    /// Relative to the project folder, with "/" between the parts.
    path: String,
    project: usize,
    changed: SystemTime,
    /// "userauth.tsx" without symbols: "userauthtsx", and without the ending: "userauth".
    full: String,
    stem: String,
}

pub struct Files {
    files: Vec<File>,
    /// The project you seem to be working in. Its files win.
    current: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    name: String,
    path: String,
}

/// Letters and digits only, in lowercase, so "User-Auth" and "user auth" compare equal.
fn key(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl File {
    fn new(path: String, project: usize, changed: SystemTime) -> Self {
        let name = file_name(&path);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        Self { full: key(name), stem: key(stem), path, project, changed }
    }

    /// Does any folder on the way to this file have this name?
    fn is_under(&self, folder: &str) -> bool {
        self.path.rsplit_once('/').is_some_and(|(way, _)| way.split('/').any(|f| key(f) == folder))
    }
}

impl Files {
    /// Look through the projects. `window` is the title of the window you are in, which usually
    /// names the project. Files that git ignores are left out.
    pub fn look(projects: &[PathBuf], window: &str) -> Self {
        let start = Instant::now();
        let window = key(window);
        let current = projects.iter().position(|project| {
            let name = project.file_name().map(|name| key(&name.to_string_lossy()));
            name.is_some_and(|name| name.len() > 2 && window.contains(&name))
        });
        let mut files = vec![];
        for (number, project) in projects.iter().enumerate() {
            let walk = WalkBuilder::new(project)
                .hidden(false)
                .require_git(false)
                .filter_entry(|entry| {
                    let name = entry.file_name().to_string_lossy();
                    name != ".git" && !(entry.depth() > 0 && SKIP.contains(&name.as_ref()))
                })
                .build();
            for entry in walk.flatten() {
                if files.len() >= MOST_FILES || start.elapsed() > LONGEST_LOOK {
                    break;
                }
                if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                    continue;
                }
                let Some(path) = relative(entry.path(), project) else { continue };
                let changed = entry.metadata().ok().and_then(|data| data.modified().ok());
                files.push(File::new(path, number, changed.unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
        Self { files, current }
    }

    /// The best of several files with the same name: in the current project, then the one changed
    /// last, because that is the one you are working on.
    fn best<'a>(&'a self, found: impl Iterator<Item = &'a File>) -> Option<&'a File> {
        found.max_by_key(|file| {
            (self.current == Some(file.project), file.changed, Reverse(file.path.len()))
        })
    }

    /// `spoken` is a run of words. `strict` wants the ending too, as in "settings.rs".
    fn find(&self, spoken: &[&str], strict: bool) -> Option<&File> {
        // Folders may come first: "voice lib.rs".
        (0..spoken.len().min(3)).find_map(|folders| {
            let (folders, name) = spoken.split_at(folders);
            let name: String = name.iter().map(|word| key(word)).collect();
            let folders: Vec<String> = folders.iter().map(|word| key(word)).collect();
            if name.len() < 2 {
                return None;
            }
            let inside = |file: &&File| folders.iter().all(|folder| file.is_under(folder));
            self.best(self.files.iter().filter(|file| file.full == name).filter(inside)).or_else(
                || {
                    let stems = self.files.iter().filter(|file| file.stem == name);
                    (!strict).then(|| self.best(stems.filter(inside))).flatten()
                },
            )
        })
    }

    /// For a name that was misheard a little: "recoder.rs". Only used after the word "tag", and
    /// only when one file is clearly the closest.
    fn close(&self, spoken: &[&str]) -> Option<&File> {
        let name: String = spoken.iter().map(|word| key(word)).collect();
        if name.len() < 6 {
            return None;
        }
        let allowed = if name.len() < 10 { 1 } else { 2 };
        let near = |file: &&File| distance(&file.full, &name) <= allowed;
        let mut names: Vec<_> = self.files.iter().filter(near).map(|file| &file.full).collect();
        names.sort();
        names.dedup();
        match names[..] {
            [only] => self.best(self.files.iter().filter(|file| file.full == *only)),
            _ => None,
        }
    }
}

/// `None` for paths that are not safe to type. A downloaded project could hide control characters
/// in a file name, and typing those into a terminal could do harm.
fn relative(file: &Path, project: &Path) -> Option<String> {
    let parts = file.strip_prefix(project).ok()?.components();
    let parts: Option<Vec<_>> = parts.map(|part| part.as_os_str().to_str()).collect();
    let path = parts?.join("/");
    path.chars().all(is_safe).then_some(path)
}

/// Only letters, digits, accents and a few symbols. The list leaves out everything a shell acts on,
/// such as `$`, `;` and quotes, and everything invisible. Brackets stay, because web projects use
/// names like "[id]" and "(group)".
fn is_safe(c: char) -> bool {
    // These count as letters but show nothing.
    let blank = matches!(c, '\u{115F}' | '\u{1160}' | '\u{3164}' | '\u{FFA0}');
    let accent = matches!(c, '\u{300}'..='\u{36F}') && c != '\u{34F}';
    (c.is_alphanumeric() && !blank) || accent || "/._-+@~,= ()[]".contains(c)
}

/// How many letters must change to turn one word into the other.
fn distance(a: &str, b: &str) -> usize {
    if a.len().abs_diff(b.len()) > 2 {
        return usize::MAX;
    }
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let swap = corner + usize::from(x != *y);
            let best = swap.min(row[j + 1] + 1).min(row[j] + 1);
            corner = std::mem::replace(&mut row[j + 1], best);
        }
    }
    row[b.len()]
}

/// Could this text name a file? Saves looking through folders for most dictations.
pub fn may_tag(text: &str, every: bool) -> bool {
    let text = text.to_lowercase();
    text.contains("tag") || (every && (text.contains(" dot ") || has_dotted_word(&text)))
}

fn has_dotted_word(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
        word.rsplit_once('.').is_some_and(|(name, ending)| !name.is_empty() && !ending.is_empty())
    })
}

/// Replace spoken file names with short marks such as "@settings.rs". With `every`, a full name
/// with its ending counts even without the word "tag".
pub fn mark(text: &str, files: &Files, every: bool) -> (String, Vec<Tag>) {
    let mut tags: Vec<Tag> = vec![];
    let lines: Vec<String> =
        text.split('\n').map(|line| mark_line(line, files, every, &mut tags)).collect();
    (lines.join("\n"), tags)
}

fn mark_line(line: &str, files: &Files, every: bool, tags: &mut Vec<Tag>) -> String {
    let words: Vec<&str> = line.split(' ').collect();
    let mut out: Vec<String> = vec![];
    let mut at = 0;
    while at < words.len() {
        let before = at.checked_sub(1).map(|at| key(words[at]));
        if let Some((file, used)) = name_at(&words[at..], before.as_deref(), files, every) {
            let last = words[at + used - 1];
            let ending = &last[last.trim_end_matches(|c: char| !c.is_alphanumeric()).len()..];
            let tag = Tag { name: file_name(&file.path).to_owned(), path: file.path.clone() };
            out.push(format!("@{}{ending}", written_name(&tag)));
            tags.push(tag);
            at += used;
        } else {
            out.push(words[at].to_owned());
            at += 1;
        }
    }
    out.join(" ")
}

/// The file named at the start of `words`, and how many words that took.
fn name_at<'a>(
    words: &[&str],
    before: Option<&str>,
    files: &'a Files,
    every: bool,
) -> Option<(&'a File, usize)> {
    let first = key(words[0]);
    // The speech engine sometimes joins the words: "tagmain.rs".
    let joined = words[0].get(..3).is_some_and(|start| start.eq_ignore_ascii_case("tag"));
    let said_tag = first == "tag" || first == "tagged";
    if said_tag || (joined && first.len() > 4) {
        let name: Vec<&str> =
            if said_tag { words[1..].to_vec() } else { [&[&words[0][3..]], &words[1..]].concat() };
        let skipped = usize::from(said_tag);
        // "Add the tag button" talks about a tag. "The tag button.tsx" still names a file.
        let noun = before.is_some_and(|word| {
            ["a", "an", "the", "this", "that", "new", "html", "git", "each", "every"]
                .contains(&word)
        });
        let runs = || spoken_runs(&name);
        let found = runs().find_map(|(run, used)| Some((files.find(&run, noun)?, used)));
        let found =
            found.or_else(|| runs().find_map(|(run, used)| Some((files.close(&run)?, used))));
        return found.map(|(file, used)| (file, used + skipped));
    }
    if !every {
        return None;
    }
    spoken_runs(words)
        .filter(|(run, _)| run.iter().any(|word| word.contains('.')))
        .find_map(|(run, used)| Some((files.find(&run, true)?, used)))
}

/// Every run of words a name could be, longest first, with "dot" and "slash" taken out. A name
/// cannot continue past a comma or the end of a sentence.
fn spoken_runs<'a>(words: &[&'a str]) -> impl Iterator<Item = (Vec<&'a str>, usize)> {
    const SYMBOLS: &[&str] = &["dot", "slash", "dash", "hyphen", "underscore"];
    let pause = words.iter().position(|word| word.ends_with([',', '.', '?', '!', ';', ':']));
    let most = pause.map_or(words.len(), |at| at + 1).min(LONGEST_NAME);
    let words = words[..most].to_vec();
    (1..=most).rev().map(move |used| {
        let run = words[..used].iter().copied();
        let run = run.filter(|word| !SYMBOLS.contains(&key(word).as_str()));
        // Keep a spoken dot visible, so "settings dot rs" counts as having an ending.
        let dotted = words[..used].iter().any(|word| key(word) == "dot");
        let mut run: Vec<&str> = run.collect();
        if dotted {
            run.push(".");
        }
        (run, used)
    })
}

/// Put the full paths in. Files with the same name are taken in the order they were said.
pub fn expand(text: &str, tags: &[Tag]) -> String {
    let mut unused: Vec<&Tag> = tags.iter().collect();
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('@') {
        let here = &rest[at + 1..];
        // Prefer the longest name, so "a.rs.bak" is not read as "a.rs".
        let found = (0..unused.len())
            .filter(|tag| {
                let name = written_name(unused[*tag]);
                here.get(..name.len()).is_some_and(|start| start.eq_ignore_ascii_case(&name))
            })
            .max_by_key(|tag| (unused[*tag].name.len(), Reverse(*tag)));
        let Some(found) = found else {
            out.push_str(&rest[..=at]);
            rest = here;
            continue;
        };
        let tag = unused.remove(found);
        let after = &here[written_name(tag).len()..];
        // Coding tools do not see a tag inside `code marks`.
        let quoted = rest[..at].ends_with('`') && after.starts_with('`');
        out.push_str(if quoted { &rest[..at - 1] } else { &rest[..at] });
        rest = if quoted { &after[1..] } else { after };
        // They read a path with spaces only when it is in quotes.
        if tag.path.contains(' ') {
            out.push_str(&format!("@\"{}\"", tag.path));
        } else {
            out.push_str(&format!("@{}", tag.path));
        }
    }
    out + rest
}

/// A mark must be one word, so the AI treats it as one.
fn written_name(tag: &Tag) -> String {
    tag.name.replace(' ', "_")
}

/// Did the AI leave the marks alone? It may drop one, because you may have corrected yourself, but
/// it may not invent one or turn one into plain text.
pub fn kept(before: &str, after: &str) -> bool {
    let marks = |text: &str| -> Vec<String> {
        let words =
            text.split_whitespace().map(|w| w.trim_matches(['`', '"', '\'', '(', ')', '*']));
        words.filter(|word| word.starts_with('@')).map(key).collect()
    };
    let (mut missing, written) = (marks(before), marks(after));
    let known = written
        .iter()
        .all(|mark| missing.iter().position(|m| m == mark).map(|at| missing.remove(at)).is_some());
    let plain: Vec<String> =
        after.split_whitespace().filter(|word| !word.contains('@')).map(key).collect();
    known && !missing.iter().any(|mark| plain.contains(mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(paths: &[&str]) -> Files {
        let age = |at: usize| SystemTime::UNIX_EPOCH + Duration::from_secs(at as u64);
        let file = |(at, path): (usize, &&str)| File::new((*path).to_owned(), 0, age(at));
        Files { files: paths.iter().enumerate().map(file).collect(), current: None }
    }

    fn sample() -> Files {
        files(&[
            "crates/voice/src/lib.rs",
            "crates/voice/src/recorder.rs",
            "src-tauri/src/settings.rs",
            "src-tauri/src/main.rs",
            "web/src/useAuth.tsx",
            "web/package.json",
            "web/src/lib.rs",
            "docker-compose.yaml",
            "README.md",
            "Makefile",
            "docs/my notes.md",
            "web/button.tsx",
        ])
    }

    fn tag(text: &str) -> String {
        let (marked, tags) = mark(text, &sample(), false);
        expand(&marked, &tags)
    }

    #[test]
    fn tags_what_the_speech_engine_hears() {
        for (said, want) in [
            ("Tag settings.rs and change it.", "@src-tauri/src/settings.rs and change it."),
            ("Look at tagmain.rs, then stop.", "Look at @src-tauri/src/main.rs, then stop."),
            ("What does tag use auth.tsx do?", "What does @web/src/useAuth.tsx do?"),
            ("Update tag readme.md.", "Update @README.md."),
            ("Tag docker compose.yaml needs a port.", "@docker-compose.yaml needs a port."),
            ("Tag settings dot RS please", "@src-tauri/src/settings.rs please"),
            ("Tag Recorder and tag makefile", "@crates/voice/src/recorder.rs and @Makefile"),
            ("Tag my notes.md", "@\"docs/my notes.md\""),
        ] {
            assert_eq!(tag(said), want);
        }
    }

    #[test]
    fn folders_choose_between_equal_names() {
        assert_eq!(tag("Tag voice lib.rs"), "@crates/voice/src/lib.rs");
        assert_eq!(tag("Tag web lib.rs"), "@web/src/lib.rs");
        // Otherwise the one changed last.
        assert_eq!(tag("Tag lib.rs"), "@web/src/lib.rs");
    }

    #[test]
    fn small_mishearings_are_fine_but_guesses_are_not() {
        assert_eq!(tag("Tag recoder.rs"), "@crates/voice/src/recorder.rs");
        for same in
            ["Tag unknown.rs", "Add a tag to the header.", "Tag it.", "Press the tag button."]
        {
            assert_eq!(tag(same), same);
        }
    }

    #[test]
    fn full_names_without_tag_only_when_asked() {
        let said = "Open settings.rs and check the recorder.";
        assert_eq!(tag(said), said);
        let (marked, tags) = mark(said, &sample(), true);
        assert_eq!(
            expand(&marked, &tags),
            "Open @src-tauri/src/settings.rs and check the recorder."
        );
        assert!(may_tag(said, true) && !may_tag(said, false));
    }

    #[test]
    fn same_name_twice_keeps_its_order() {
        assert_eq!(
            tag("Compare tag voice lib.rs with tag web lib.rs."),
            "Compare @crates/voice/src/lib.rs with @web/src/lib.rs."
        );
    }

    #[test]
    fn survives_lowercase_and_notices_lost_marks() {
        let (marked, tags) = mark("Tag readme.md and tag useauth.tsx", &sample(), false);
        assert_eq!(marked, "@README.md and @useAuth.tsx");
        assert_eq!(expand(&marked.to_lowercase(), &tags), "@README.md and @web/src/useAuth.tsx");
        assert!(kept(&marked, "`@README.md` and @useAuth.tsx."));
        assert!(!kept(&marked, "README.md and @useAuth.tsx"));
        assert!(!kept(&marked, "@README.md, @useAuth.tsx and @extra.rs"));
        assert!(kept("Open @a.rs, no, @b.rs.", "Open @b.rs."));
    }

    #[test]
    fn code_marks_around_a_tag_are_removed() {
        let (_, tags) = mark("Tag settings.rs and tag main.rs", &sample(), false);
        let wrote = "Fix `@main.rs`, then `cargo test`, then @settings.rs. Mail me@main.rs.";
        let want = "Fix @src-tauri/src/main.rs, then `cargo test`, then @src-tauri/src/settings.rs. Mail me@main.rs.";
        assert_eq!(expand(wrote, &tags), want);
    }

    #[test]
    fn unsafe_names_are_never_used() {
        let project = Path::new("/p");
        for bad in ["a\nrm.rs", "a\u{1b}[2J.rs", "a\".rs", "a`b.rs", "x\r/ok.rs", "a\u{202E}sr.rs"]
        {
            assert_eq!(relative(&project.join(bad), project), None, "{bad:?}");
        }
        assert_eq!(
            relative(Path::new("/p/é/my file.rs"), project).as_deref(),
            Some("é/my file.rs")
        );
    }

    #[test]
    fn only_plain_visible_names_are_used() {
        let project = Path::new("/p");
        let bad = "$;|&<>'\\!*{}?\u{AD}\u{61C}\u{180E}\u{FE0F}\u{E0041}\u{3164}\u{34F}\u{200B}";
        for c in bad.chars() {
            assert_eq!(relative(&project.join(format!("a{c}b/ok.rs")), project), None, "{c:?}");
        }
        for good in ["app/(shop)/[id]/page.tsx", "e\u{301}t\u{e9}.md", "a-b_c+d@2x.png"] {
            assert_eq!(relative(&project.join(good), project).as_deref(), Some(good));
        }
    }

    #[test]
    fn looks_in_real_folders() {
        let project = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
        let files = Files::look(&[project.to_owned()], "boowrite – tags.rs");
        assert_eq!(files.current, Some(0));
        assert!(
            files
                .files
                .iter()
                .all(|f| !f.path.starts_with("target/") && !f.path.starts_with(".git/"))
        );
        let (marked, tags) = mark("Tag tags.rs", &files, false);
        assert_eq!(expand(&marked, &tags), "@crates/voice/src/tags.rs");
    }
}
