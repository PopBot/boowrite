//! Makes the pill float over everything without ever taking focus or clicks.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSScreen, NSStatusWindowLevel, NSWindow, NSWindowCollectionBehavior};
use objc2_foundation::NSPoint;
use tauri::WebviewWindow;

/// Gap between the pill's window and the Dock or screen edge.
const MARGIN: f64 = 4.0;

/// Call on the main thread, once.
pub fn float(window: &WebviewWindow) {
    with_native(window, |native, _| {
        native.setLevel(NSStatusWindowLevel);
        native.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        native.setIgnoresMouseEvents(true);
        native.setHasShadow(false);
        // Unlike a normal "show", this never activates the app.
        native.orderFrontRegardless();
    });
}

/// Move to the bottom centre of the screen that has keyboard focus. Main thread only.
pub fn follow_focus(window: &WebviewWindow) {
    with_native(window, |native, main| {
        let Some(screen) = NSScreen::mainScreen(main) else {
            return;
        };
        let (area, size) = (screen.visibleFrame(), native.frame().size);
        let x = area.origin.x + (area.size.width - size.width) / 2.0;
        let target = NSPoint::new(x.round(), area.origin.y + MARGIN);
        if native.frame().origin != target {
            native.setFrameOrigin(target);
        }
    });
}

fn with_native(window: &WebviewWindow, action: impl FnOnce(&NSWindow, MainThreadMarker)) {
    let (Some(main), Ok(native)) = (MainThreadMarker::new(), window.ns_window()) else {
        return;
    };
    // SAFETY: Tauri returns its live NSWindow, and we are on the main thread.
    if let Some(native) = unsafe { native.cast::<NSWindow>().as_ref() } {
        action(native, main);
    }
}
