//! Types text into the focused app by pasting it, then puts your clipboard back.

use std::{thread, time::Duration};

use anyhow::{Context, Result, anyhow, ensure};
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
};
use objc2_foundation::{NSArray, NSString};

use super::{context, keys::OWN_EVENT, permissions};

const V_KEY: u16 = 9;
/// Slow apps read the clipboard late. Restoring sooner would paste the old contents.
const RESTORE_AFTER: Duration = Duration::from_millis(700);
/// Clipboard managers such as Alfred skip entries marked with these types.
const PRIVATE_MARKS: [&str; 2] =
    ["org.nspasteboard.TransientType", "org.nspasteboard.ConcealedType"];

pub fn copy(text: &str) -> Result<()> {
    autoreleasepool(|_| write_text(text, false).map(|_| ()))
}

/// Paste at the cursor, but only if `target` is still the app in front. Blocks until the clipboard
/// is restored.
pub fn insert(text: &str, target: i32) -> Result<()> {
    ensure!(permissions::accessibility_allowed(), "Pasting needs the Accessibility permission.");
    // Only text belongs in a dictation. Other control characters could act as commands in a terminal.
    let text: String =
        text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    autoreleasepool(|_| {
        let saved = save();
        let ours = write_text(&text, true)?;
        wait_for_modifiers();
        let sent = if context::front_app() == target {
            let sent = press_command_v();
            thread::sleep(RESTORE_AFTER);
            sent
        } else {
            Err(anyhow!("You switched apps, so nothing was typed."))
        };
        // If the count moved, you copied something new. Leave that alone.
        let board = NSPasteboard::generalPasteboard();
        if board.changeCount() == ours {
            board.clearContents();
            if !saved.is_empty() {
                board.writeObjects(&NSArray::from_retained_slice(&saved));
            }
        }
        sent
    })
}

/// Copy every item in every format, so images and files survive as well as text.
fn save() -> Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
    let Some(items) = NSPasteboard::generalPasteboard().pasteboardItems() else {
        return vec![];
    };
    items
        .iter()
        .map(|item| {
            let copy = NSPasteboardItem::new();
            for kind in item.types().iter() {
                if let Some(data) = item.dataForType(&kind) {
                    copy.setData_forType(&data, &kind);
                }
            }
            ProtocolObject::from_retained(copy)
        })
        .collect()
}

/// Returns the clipboard's change count, which identifies this write.
fn write_text(text: &str, private: bool) -> Result<isize> {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    let item = NSPasteboardItem::new();
    // SAFETY: reading a constant provided by the system.
    let mut written =
        item.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    if private {
        for mark in PRIVATE_MARKS {
            item.setString_forType(&NSString::from_str(""), &NSString::from_str(mark));
        }
    }
    written &=
        board.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::from_retained(item)]));
    ensure!(written, "The clipboard could not be used.");
    Ok(board.changeCount())
}

/// A held key would turn Command+V into a different shortcut. Give you a moment to let go.
fn wait_for_modifiers() {
    let held = CGEventFlags::MaskAlternate
        | CGEventFlags::MaskShift
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskCommand;
    for _ in 0..50 {
        if !CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).intersects(held)
        {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn press_command_v() -> Result<()> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), V_KEY, down)
            .context("The paste shortcut could not be sent.")?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        CGEvent::set_integer_value_field(
            Some(&event),
            CGEventField::EventSourceUserData,
            OWN_EVENT,
        );
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pastes into whichever app is in front, so it only runs when asked for by name.
    #[test]
    #[ignore = "types into the focused app"]
    fn pastes_and_restores_the_clipboard() {
        let contents = || {
            let mut all = vec![];
            for item in NSPasteboard::generalPasteboard().pasteboardItems().into_iter().flatten() {
                for kind in item.types().iter() {
                    all.push((kind.to_string(), item.dataForType(&kind).map(|data| data.to_vec())));
                }
            }
            all
        };
        let before = contents();
        insert("Pasted by BooWrite — “it’s working”.", context::front_app()).unwrap();
        assert!(before == contents(), "the clipboard changed");
        assert!(insert("This must not be typed.", -1).is_err());
        assert!(before == contents(), "the clipboard changed");
        println!("clipboard formats kept: {}", before.len());
    }
}
