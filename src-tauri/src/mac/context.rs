//! Reads a little text around the cursor, so new words fit the sentence that is already there.
//! It is used once for the current dictation and never stored.

use std::ptr::NonNull;

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_application_services::{AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFRange, CFRetained, CFString, CFType};
use voice::fit::Surroundings;

const BEFORE: isize = 600;
const AFTER: isize = 40;
/// Do not keep you waiting for an app that is slow to answer.
const TIMEOUT: f32 = 0.25;

/// Terminals report the whole screen as one text, so "before the cursor" means nothing there.
const TERMINALS: &[&str] = &[
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "com.github.wez.wezterm",
    "dev.warp.Warp-Stable",
];

/// The process id of the app you are in. 0 if there is none.
pub fn front_app() -> i32 {
    NSWorkspace::sharedWorkspace().frontmostApplication().map_or(0, |app| app.processIdentifier())
}

pub fn app_name(id: i32) -> String {
    NSRunningApplication::runningApplicationWithProcessIdentifier(id)
        .and_then(|app| app.localizedName())
        .map_or_else(String::new, |name| name.to_string())
}

/// Apps where people write code, or talk to tools that do.
const CODING: &[&str] = &[
    "com.microsoft.VSCode",
    "com.todesktop.230313mzl4w4u92",
    "com.exafunction.windsurf",
    "com.jetbrains.",
    "com.apple.dt.Xcode",
    "com.anthropic.claudefordesktop",
    "com.openai.codex",
    "ai.opencode.",
    "dev.zed.Zed",
];

pub fn is_coding_app(id: i32) -> bool {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(id);
    let Some(id) = app.and_then(|app| app.bundleIdentifier()) else { return false };
    let id = id.to_string();
    TERMINALS.contains(&id.as_str()) || CODING.iter().any(|known| id.starts_with(known))
}

/// The title of the window you are in. Editors and terminals usually name the project there.
pub fn window_title(id: i32) -> String {
    // SAFETY: an id that no longer exists only makes the questions below fail.
    let app = unsafe { AXUIElement::new_application(id) };
    // SAFETY: a positive timeout on a valid element.
    unsafe { app.set_messaging_timeout(TIMEOUT) };
    attribute(&app, "AXFocusedWindow")
        .and_then(|window| window.downcast::<AXUIElement>().ok())
        .and_then(|window| attribute(&window, "AXTitle"))
        .and_then(text)
        .unwrap_or_default()
}

/// Is the cursor in a password box? What goes there must not end up in the history.
pub fn in_password_box(id: i32) -> bool {
    // SAFETY: an id that no longer exists only makes the questions below fail.
    let app = unsafe { AXUIElement::new_application(id) };
    focused_field(&app).is_some_and(|field| is_password(&field))
}

/// Empty when the app does not share its text.
pub fn around_cursor() -> Surroundings {
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return Surroundings::default();
    };
    let id = app.bundleIdentifier().map(|id| id.to_string());
    if id.is_some_and(|id| TERMINALS.contains(&id.as_str())) {
        return Surroundings::default();
    }
    // Ask the app itself. Asking for the focus of the whole system fails on background threads.
    // SAFETY: the process id comes from the system.
    let app = unsafe { AXUIElement::new_application(app.processIdentifier()) };
    read(&app).unwrap_or_default()
}

fn focused_field(app: &AXUIElement) -> Option<CFRetained<AXUIElement>> {
    // SAFETY: a positive timeout on a valid element.
    unsafe { app.set_messaging_timeout(TIMEOUT) };
    let field = attribute(app, "AXFocusedUIElement")?.downcast::<AXUIElement>().ok()?;
    // SAFETY: as above.
    unsafe { field.set_messaging_timeout(TIMEOUT) };
    Some(field)
}

fn is_password(field: &AXUIElement) -> bool {
    attribute(field, "AXSubrole").and_then(text).as_deref() == Some("AXSecureTextField")
}

fn read(app: &AXUIElement) -> Option<Surroundings> {
    let field = focused_field(app)?;
    if is_password(&field) {
        return None;
    }
    let selection = selected(&field)?;
    let start = (selection.location - BEFORE).max(0);
    let before = part(&field, start, selection.location - start)?;
    let end = selection.location + selection.length;
    let total = attribute(&field, "AXNumberOfCharacters")
        .and_then(|n| n.downcast::<objc2_core_foundation::CFNumber>().ok())
        .and_then(|n| n.as_i64())
        .map_or(end, |n| n as isize);
    let after = part(&field, end, (total - end).clamp(0, AFTER)).unwrap_or_default();
    Some(Surroundings { before, after })
}

fn attribute(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut value: *const CFType = std::ptr::null();
    // SAFETY: `value` is valid for writing, and on success we own what it points to.
    unsafe {
        let error =
            element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value));
        let value = NonNull::new(value.cast_mut())?;
        let value = CFRetained::from_raw(value);
        (error == AXError::Success).then_some(value)
    }
}

fn text(value: CFRetained<CFType>) -> Option<String> {
    value.downcast::<CFString>().ok().map(|text| text.to_string())
}

fn selected(field: &AXUIElement) -> Option<CFRange> {
    let value = attribute(field, "AXSelectedTextRange")?.downcast::<AXValue>().ok()?;
    let mut range = CFRange { location: 0, length: 0 };
    // SAFETY: the pointer is valid and its type matches the requested one.
    let read = unsafe { value.value(AXValueType::CFRange, NonNull::from(&mut range).cast()) };
    (read && range.location >= 0 && range.length >= 0).then_some(range)
}

fn part(field: &AXUIElement, location: isize, length: isize) -> Option<String> {
    if length <= 0 {
        return Some(String::new());
    }
    let mut range = CFRange { location, length };
    let mut value: *const CFType = std::ptr::null();
    // SAFETY: both pointers are valid for the calls, and on success we own the result.
    unsafe {
        let range = AXValue::new(AXValueType::CFRange, NonNull::from(&mut range).cast())?;
        let name = CFString::from_static_str("AXStringForRange");
        let error =
            field.copy_parameterized_attribute_value(&name, &range, NonNull::from(&mut value));
        let value = CFRetained::from_raw(NonNull::new(value.cast_mut())?);
        (error == AXError::Success).then(|| text(value)).flatten()
    }
}

#[cfg(test)]
mod tests {
    /// Give the process ids of two apps: one with the cursor in a password box, one in a normal box.
    #[test]
    #[ignore = "needs two test windows and the Accessibility permission"]
    fn knows_a_password_box() {
        let id = |name: &str| std::env::var(name).unwrap().parse().unwrap();
        assert!(super::in_password_box(id("SECRET_APP")));
        assert!(!super::in_password_box(id("PLAIN_APP")));
    }
}
