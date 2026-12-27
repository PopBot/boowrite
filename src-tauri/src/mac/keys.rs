//! Watches the keyboard for push to talk when it is made of modifiers alone, such as Option.
//! Full shortcuts like Control+Space are handled by `hotkeys`.
//!
//! The tap only listens. It can never block or delay your typing, even if this app hangs.

use std::{ffi::c_void, ptr::NonNull, sync::Mutex, thread, time::Duration};

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopDefaultMode};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};
use voice::{
    shortcut::{Modifier, Side},
    trigger::Input,
};

use super::permissions;

/// Marks key presses this app sends, so it does not react to itself.
pub const OWN_EVENT: i64 = 0x43_57_48_53;
const ESCAPE: i64 = 53;

type Modifiers = Vec<(Modifier, Side)>;

/// The modifiers to watch for. Empty means none.
static WANTED: Mutex<Modifiers> = Mutex::new(vec![]);

pub fn set_talk(modifiers: Modifiers) {
    *WANTED.lock().unwrap() = modifiers;
}

/// For each modifier: its flag, then the flags for its left and right key.
const FLAGS: [(Modifier, u64, u64, u64); 4] = [
    (Modifier::Control, 0x40000, 0x1, 0x2000),
    (Modifier::Shift, 0x20000, 0x2, 0x4),
    (Modifier::Super, 0x100000, 0x8, 0x10),
    (Modifier::Alt, 0x80000, 0x20, 0x40),
];

/// Are all wanted modifiers down, and is any other modifier down?
fn held(flags: u64, wanted: &[(Modifier, Side)]) -> (bool, bool) {
    let (mut all, mut others) = (!wanted.is_empty(), false);
    for (modifier, either, left, right) in FLAGS {
        let down = flags & either != 0;
        match wanted.iter().find(|(m, _)| *m == modifier) {
            None => others |= down,
            Some((_, Side::Either)) => all &= down,
            Some((_, side)) => {
                let (mine, other) = if *side == Side::Left { (left, right) } else { (right, left) };
                all &= down && flags & mine != 0;
                others |= down && flags & other != 0;
            }
        }
    }
    (all, others)
}

struct Watcher {
    send: Box<dyn Fn(Input)>,
    key_down: bool,
    others_down: bool,
}

/// Run forever on its own thread. Waits quietly until Accessibility is allowed.
pub fn watch(send: impl Fn(Input) + Send + 'static) {
    thread::spawn(move || {
        let mut watcher = Watcher { send: Box::new(send), key_down: false, others_down: false };
        loop {
            if permissions::accessibility_allowed()
                && let Some(tap) = open_tap(&mut watcher)
            {
                while permissions::accessibility_allowed() {
                    if !CGEvent::tap_is_enabled(&tap) {
                        CGEvent::tap_enable(&tap, true);
                    }
                    // SAFETY: reading a constant provided by the system.
                    CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, 1.0, false);
                }
                tap.invalidate();
                watcher.release();
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}

impl Watcher {
    /// Forget held keys when we can no longer see the keyboard.
    fn release(&mut self) {
        if std::mem::take(&mut self.key_down) {
            (self.send)(Input::KeyUp);
        }
        self.others_down = false;
    }

    fn handle(&mut self, kind: CGEventType, event: &CGEvent) {
        if CGEvent::integer_value_field(Some(event), CGEventField::EventSourceUserData) == OWN_EVENT
        {
            return;
        }
        let wanted = WANTED.lock().unwrap().clone();
        if wanted.is_empty() {
            return self.release();
        }
        match kind {
            CGEventType::FlagsChanged => self.modifiers(CGEvent::flags(Some(event)).0, &wanted),
            CGEventType::KeyDown => {
                let code =
                    CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventKeycode);
                (self.send)(if code == ESCAPE { Input::Escape } else { Input::OtherKey });
            }
            CGEventType::LeftMouseDown
            | CGEventType::RightMouseDown
            | CGEventType::OtherMouseDown => {
                (self.send)(Input::Click);
            }
            _ => {}
        }
    }

    fn modifiers(&mut self, flags: u64, wanted: &[(Modifier, Side)]) {
        let (key, others) = held(flags, wanted);
        let others_pressed = others && !self.others_down;
        let key_changed = key != self.key_down;
        (self.key_down, self.others_down) = (key, others);
        if key_changed {
            if !key {
                (self.send)(Input::KeyUp);
            } else if !others {
                (self.send)(Input::KeyDown);
            }
        }
        if others_pressed {
            (self.send)(Input::OtherKey);
        }
    }
}

fn open_tap(watcher: &mut Watcher) -> Option<CFRetained<CFMachPort>> {
    let mask = [
        CGEventType::FlagsChanged,
        CGEventType::KeyDown,
        CGEventType::LeftMouseDown,
        CGEventType::RightMouseDown,
        CGEventType::OtherMouseDown,
    ]
    .iter()
    .fold(0u64, |mask, kind| mask | 1 << kind.0);
    // SAFETY: `watcher` lives on this thread's stack for as long as the tap is valid, and the
    // callback only runs on this thread, inside `run_in_mode`.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::TailAppendEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            (watcher as *mut Watcher).cast(),
        )
    }?;
    let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0)?;
    // SAFETY: reading a constant provided by the system.
    CFRunLoop::current()?.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
    Some(tap)
}

unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    watcher: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: see `open_tap`. The event is valid for the length of this call.
    let (watcher, seen) = unsafe { (&mut *watcher.cast::<Watcher>(), event.as_ref()) };
    if kind != CGEventType::TapDisabledByTimeout && kind != CGEventType::TapDisabledByUserInput {
        watcher.handle(kind, seen);
    }
    event.as_ptr()
}

#[cfg(test)]
mod tests {
    use super::{Modifier::*, Side::*, *};

    const LEFT_OPTION: u64 = 0x80020;
    const RIGHT_OPTION: u64 = 0x80040;
    const LEFT_CONTROL: u64 = 0x40001;

    #[test]
    fn either_side_or_one_side() {
        assert_eq!(held(LEFT_OPTION, &[(Alt, Either)]), (true, false));
        assert_eq!(held(RIGHT_OPTION, &[(Alt, Right)]), (true, false));
        assert_eq!(held(LEFT_OPTION, &[(Alt, Right)]), (false, true));
        assert_eq!(held(0, &[(Alt, Either)]), (false, false));
    }

    #[test]
    fn combinations_and_extra_keys() {
        let both = [(Control, Either), (Alt, Either)];
        assert_eq!(held(LEFT_CONTROL, &both), (false, false));
        assert_eq!(held(LEFT_CONTROL | LEFT_OPTION, &both), (true, false));
        assert_eq!(held(LEFT_CONTROL | LEFT_OPTION, &[(Alt, Either)]), (true, true));
    }
}
