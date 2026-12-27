//! Keyboard shortcuts: reading, writing, naming and checking them.
//!
//! Written as "Control+Alt+Space", with key names from the web standard ("KeyA", "F5"). A shortcut
//! may also be modifiers alone, such as "Alt" or "AltRight", which only push to talk can use.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modifier {
    Control,
    Alt,
    Shift,
    Super,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Either,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Shortcut {
    pub modifiers: Vec<(Modifier, Side)>,
    pub key: Option<String>,
}

const ORDER: [(Modifier, &str); 4] = [
    (Modifier::Control, "Control"),
    (Modifier::Alt, "Alt"),
    (Modifier::Shift, "Shift"),
    (Modifier::Super, "Super"),
];

impl FromStr for Shortcut {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let (mut modifiers, mut key) = (vec![], None);
        for part in text.split('+').map(str::trim) {
            let modifier = ORDER.iter().find_map(|(modifier, name)| {
                Some((
                    *modifier,
                    match part.strip_prefix(name)? {
                        "" => Side::Either,
                        "Left" => Side::Left,
                        "Right" => Side::Right,
                        _ => return None,
                    },
                ))
            });
            match modifier {
                Some((modifier, _)) if modifiers.iter().any(|(m, _)| *m == modifier) => {
                    return Err(format!("\"{text}\" names a key twice"));
                }
                Some(found) => modifiers.push(found),
                None if key.is_none() && is_key(part) => key = Some(part.to_owned()),
                None => return Err(format!("\"{text}\" is not a shortcut")),
            }
        }
        if key.is_some() {
            // Systems cannot tell left from right in a full shortcut.
            modifiers.iter_mut().for_each(|(_, side)| *side = Side::Either);
        }
        modifiers.sort_by_key(|(modifier, _)| ORDER.iter().position(|(m, _)| m == modifier));
        Ok(Self { modifiers, key })
    }
}

fn is_key(name: &str) -> bool {
    !name.is_empty() && name.len() < 20 && name.chars().all(|c| c.is_ascii_alphanumeric())
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let modifiers = self.modifiers.iter().map(|(modifier, side)| {
            let name = ORDER.iter().find(|(m, _)| m == modifier).map_or("", |(_, name)| name);
            let side = match side {
                Side::Either => "",
                Side::Left => "Left",
                Side::Right => "Right",
            };
            format!("{name}{side}")
        });
        let parts: Vec<String> = modifiers.chain(self.key.clone()).collect();
        f.write_str(&parts.join("+"))
    }
}

impl TryFrom<String> for Shortcut {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
    }
}

impl From<Shortcut> for String {
    fn from(shortcut: Shortcut) -> Self {
        shortcut.to_string()
    }
}

impl Shortcut {
    /// How to say it to a person: "Right Option", "Control + Option + Space".
    pub fn label(&self) -> String {
        let mac = cfg!(target_os = "macos");
        let modifiers = self.modifiers.iter().map(|(modifier, side)| {
            let name = match modifier {
                Modifier::Control => "Control",
                Modifier::Alt => {
                    if mac {
                        "Option"
                    } else {
                        "Alt"
                    }
                }
                Modifier::Shift => "Shift",
                Modifier::Super => {
                    if mac {
                        "Command"
                    } else {
                        "Super"
                    }
                }
            };
            match side {
                Side::Either => name.to_owned(),
                Side::Left => format!("Left {name}"),
                Side::Right => format!("Right {name}"),
            }
        });
        let key = self.key.as_deref().map(|key| {
            let key = key.strip_prefix("Key").or(key.strip_prefix("Digit")).unwrap_or(key);
            key.strip_prefix("Arrow").map_or_else(|| key.to_owned(), |way| format!("{way} arrow"))
        });
        modifiers.chain(key).collect::<Vec<_>>().join(" + ")
    }

    fn has(&self, modifier: Modifier) -> bool {
        self.modifiers.iter().any(|(m, _)| *m == modifier)
    }

    /// True if pressing one could also trigger the other.
    fn same_as(&self, other: &Self) -> bool {
        let covers = |a: &Self, b: &Self| {
            a.modifiers.iter().all(|(modifier, side)| {
                b.modifiers.iter().any(|(m, s)| {
                    m == modifier && (s == side || *s == Side::Either || *side == Side::Either)
                })
            })
        };
        self.key == other.key && covers(self, other) && covers(other, self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Purpose {
    Talk,
    HandsFree,
    PasteLast,
    OpenSettings,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcuts {
    pub talk: Option<Shortcut>,
    pub hands_free: Option<Shortcut>,
    pub paste_last: Option<Shortcut>,
    pub open_settings: Option<Shortcut>,
}

impl Default for Shortcuts {
    fn default() -> Self {
        let read = |text: &str| text.parse().ok();
        Self {
            talk: read("Alt"),
            hands_free: None,
            paste_last: read("Control+Alt+KeyV"),
            open_settings: read("Control+Alt+Comma"),
        }
    }
}

impl Shortcuts {
    pub fn all(&self) -> [(Purpose, Option<&Shortcut>); 4] {
        [
            (Purpose::Talk, self.talk.as_ref()),
            (Purpose::HandsFree, self.hands_free.as_ref()),
            (Purpose::PasteLast, self.paste_last.as_ref()),
            (Purpose::OpenSettings, self.open_settings.as_ref()),
        ]
    }
}

impl Purpose {
    pub fn name(self) -> &'static str {
        match self {
            Self::Talk => "Hold to talk",
            Self::HandsFree => "Hands-free",
            Self::PasteLast => "Paste last transcript",
            Self::OpenSettings => "Open settings",
        }
    }
}

/// What is wrong with a shortcut, in words for the person choosing it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase", tag = "kind", content = "why")]
pub enum Verdict {
    Fine,
    /// Usable, but it may clash.
    Careful(String),
    /// Not usable.
    No(String),
}

/// Taking these over would break everyday work in every app.
const EVERYDAY: &[&str] = &[
    "KeyA", "KeyC", "KeyF", "KeyH", "KeyM", "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT",
    "KeyV", "KeyW", "KeyX", "KeyZ", "Tab", "Comma",
];

/// `system` holds the shortcuts the operating system itself uses.
pub fn check(
    purpose: Purpose,
    wanted: &Shortcut,
    current: &Shortcuts,
    system: &[Shortcut],
) -> Verdict {
    let label = wanted.label();
    let no = |why: String| Verdict::No(why);
    match &wanted.key {
        None if purpose != Purpose::Talk => {
            return no(
                "Add a normal key too. If you did, your system is already using that shortcut."
                    .into(),
            );
        }
        None if wanted.modifiers.iter().all(|(m, _)| *m == Modifier::Shift) => {
            return no("Shift alone is needed for typing capitals.".into());
        }
        Some(key) => {
            let function = key.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
            let modified = wanted.modifiers.iter().any(|(m, _)| *m != Modifier::Shift);
            if key == "Escape" {
                return no("Escape cancels a dictation, so it cannot be used here.".into());
            }
            if !function && !modified {
                return no(
                    "Add Control, Option or Command, or it would fire while you type.".into()
                );
            }
        }
        None => {}
    }
    let taken = current
        .all()
        .into_iter()
        .find(|(other, shortcut)| *other != purpose && shortcut.is_some_and(|s| s.same_as(wanted)));
    if let Some((other, _)) = taken {
        return no(format!("{label} is already used for \"{}\".", other.name()));
    }
    let main = if cfg!(target_os = "macos") { Modifier::Super } else { Modifier::Control };
    let everyday = wanted.modifiers.len() == 1
        && wanted.has(main)
        && wanted.key.as_deref().is_some_and(|key| EVERYDAY.contains(&key));
    if everyday {
        return no(format!("{label} is used by almost every app."));
    }
    if system.iter().any(|s| s.same_as(wanted)) {
        return Verdict::Careful(format!(
            "Your system already uses {label}. Both may react, or only the system."
        ));
    }
    let types_symbols =
        wanted.modifiers.iter().all(|(m, _)| matches!(m, Modifier::Alt | Modifier::Shift));
    if cfg!(target_os = "macos")
        && wanted.key.is_some()
        && wanted.has(Modifier::Alt)
        && types_symbols
    {
        return Verdict::Careful(format!("{label} normally types a special character."));
    }
    Verdict::Fine
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    fn verdict(purpose: Purpose, text: &str) -> Verdict {
        check(purpose, &read(text), &Shortcuts::default(), &[read("Super+Space")])
    }

    #[test]
    fn reads_and_writes() {
        for same in ["Alt", "AltRight", "Control+Alt+Space", "Control+Shift+KeyD", "F5"] {
            assert_eq!(read(same).to_string(), same);
        }
        assert_eq!(read("Shift+ControlLeft+KeyD").to_string(), "Control+Shift+KeyD");
        for bad in ["", "Alt+", "Alt+Alt", "KeyA+KeyB", "Alt+<b>"] {
            assert!(bad.parse::<Shortcut>().is_err(), "{bad}");
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn labels_use_the_words_on_the_keys() {
        assert_eq!(read("AltRight").label(), "Right Option");
        assert_eq!(read("Control+Alt+KeyV").label(), "Control + Option + V");
        assert_eq!(read("Super+ArrowUp").label(), "Command + Up arrow");
    }

    #[test]
    fn refuses_what_would_break_typing() {
        for bad in ["KeyA", "Shift+KeyA", "Control+Escape", "Alt"] {
            assert!(matches!(verdict(Purpose::HandsFree, bad), Verdict::No(_)), "{bad}");
        }
        assert!(matches!(verdict(Purpose::Talk, "Shift"), Verdict::No(_)));
    }

    #[test]
    fn finds_clashes() {
        assert!(matches!(verdict(Purpose::HandsFree, "Control+Alt+KeyV"), Verdict::No(_)));
        assert!(matches!(verdict(Purpose::HandsFree, "Super+Space"), Verdict::Careful(_)));
        assert_eq!(verdict(Purpose::PasteLast, "Control+Alt+KeyV"), Verdict::Fine);
        for fine in ["AltRight", "Control+Alt", "F13", "Control+Shift+Space"] {
            assert_eq!(verdict(Purpose::Talk, fine), Verdict::Fine, "{fine}");
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn protects_everyday_shortcuts() {
        assert!(matches!(verdict(Purpose::HandsFree, "Super+KeyC"), Verdict::No(_)));
        assert!(matches!(verdict(Purpose::HandsFree, "Alt+KeyC"), Verdict::Careful(_)));
        assert_eq!(verdict(Purpose::HandsFree, "Super+Shift+KeyC"), Verdict::Fine);
    }
}
