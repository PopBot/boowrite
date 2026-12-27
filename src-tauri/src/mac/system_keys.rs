//! The shortcuts macOS itself uses, such as Spotlight and screenshots.

use std::ptr::NonNull;

use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use voice::shortcut::{Modifier, Shortcut, Side};

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C-unwind" {
    /// Apple's list of system shortcuts, with the changes made in System Settings.
    fn CopySymbolicHotKeys(keys: *mut *const CFArray) -> i32;
}

/// The key code macOS uses for each key on a US keyboard, with its web-standard name.
const KEYS: &[(i64, &str)] = &[
    (0, "KeyA"),
    (1, "KeyS"),
    (2, "KeyD"),
    (3, "KeyF"),
    (4, "KeyH"),
    (5, "KeyG"),
    (6, "KeyZ"),
    (7, "KeyX"),
    (8, "KeyC"),
    (9, "KeyV"),
    (11, "KeyB"),
    (12, "KeyQ"),
    (13, "KeyW"),
    (14, "KeyE"),
    (15, "KeyR"),
    (16, "KeyY"),
    (17, "KeyT"),
    (18, "Digit1"),
    (19, "Digit2"),
    (20, "Digit3"),
    (21, "Digit4"),
    (22, "Digit6"),
    (23, "Digit5"),
    (24, "Equal"),
    (25, "Digit9"),
    (26, "Digit7"),
    (27, "Minus"),
    (28, "Digit8"),
    (29, "Digit0"),
    (30, "BracketRight"),
    (31, "KeyO"),
    (32, "KeyU"),
    (33, "BracketLeft"),
    (34, "KeyI"),
    (35, "KeyP"),
    (36, "Enter"),
    (37, "KeyL"),
    (38, "KeyJ"),
    (39, "Quote"),
    (40, "KeyK"),
    (41, "Semicolon"),
    (42, "Backslash"),
    (43, "Comma"),
    (44, "Slash"),
    (45, "KeyN"),
    (46, "KeyM"),
    (47, "Period"),
    (48, "Tab"),
    (49, "Space"),
    (50, "Backquote"),
    (51, "Backspace"),
    (53, "Escape"),
    (96, "F5"),
    (97, "F6"),
    (98, "F7"),
    (99, "F3"),
    (100, "F8"),
    (101, "F9"),
    (103, "F11"),
    (105, "F13"),
    (107, "F14"),
    (109, "F10"),
    (111, "F12"),
    (113, "F15"),
    (118, "F4"),
    (120, "F2"),
    (122, "F1"),
    (123, "ArrowLeft"),
    (124, "ArrowRight"),
    (125, "ArrowDown"),
    (126, "ArrowUp"),
];

const MODIFIERS: [(i64, Modifier); 4] = [
    (0x1000, Modifier::Control),
    (0x800, Modifier::Alt),
    (0x200, Modifier::Shift),
    (0x100, Modifier::Super),
];

pub fn list() -> Vec<Shortcut> {
    let mut keys: *const CFArray = std::ptr::null();
    // SAFETY: `keys` is valid for writing, and on success we own the array.
    let keys = unsafe {
        let failed = CopySymbolicHotKeys(&mut keys) != 0;
        let Some(keys) = NonNull::new(keys.cast_mut()).filter(|_| !failed) else { return vec![] };
        CFRetained::from_raw(keys)
    };
    // SAFETY: the documentation says it is an array of dictionaries with string keys.
    let keys = unsafe { keys.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    keys.iter().filter_map(|key| read(&key)).collect()
}

fn read(key: &CFDictionary<CFString, CFType>) -> Option<Shortcut> {
    let number = |name: &'static str| {
        key.get(&CFString::from_static_str(name))?.downcast::<CFNumber>().ok()?.as_i64()
    };
    let on = key.get(&CFString::from_static_str("kHISymbolicHotKeyEnabled"))?;
    if !on.downcast::<CFBoolean>().ok()?.as_bool() {
        return None;
    }
    let (code, flags) = (number("kHISymbolicHotKeyCode")?, number("kHISymbolicHotKeyModifiers")?);
    let known: i64 = MODIFIERS.iter().map(|(flag, _)| flag).sum();
    if flags & !known != 0 {
        return None;
    }
    let (_, name) = KEYS.iter().find(|(known, _)| *known == code)?;
    let modifiers = MODIFIERS.iter().filter(|(flag, _)| flags & flag != 0);
    Some(Shortcut {
        modifiers: modifiers.map(|(_, modifier)| (*modifier, Side::Either)).collect(),
        key: Some((*name).to_owned()),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_force_quit() {
        // Command+Option+Escape cannot be turned off, so every Mac lists it.
        let found = super::list();
        assert!(found.contains(&"Super+Alt+Escape".parse().unwrap()), "{} found", found.len());
    }
}
