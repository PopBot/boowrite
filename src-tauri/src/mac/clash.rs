//! Finds running apps that use the same push-to-talk key.

use objc2_app_kit::NSRunningApplication;
use objc2_foundation::NSString;

/// Wispr Flow listens to the keyboard privately, so its shortcut cannot be read. Only its
/// presence can be detected.
pub fn running() -> Option<&'static str> {
    let id = NSString::from_str("com.electron.wispr-flow");
    let found = !NSRunningApplication::runningApplicationsWithBundleIdentifier(&id).is_empty();
    found.then_some("Wispr Flow")
}
