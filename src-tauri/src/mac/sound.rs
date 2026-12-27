//! Short start and stop sounds, and muting other sound while you dictate.

use std::{cell::RefCell, ffi::c_void, ptr::NonNull, sync::Mutex};

use objc2::{AllocAnyThread, rc::Retained};
use objc2_app_kit::NSSound;
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectPropertyScope, AudioObjectPropertySelector, AudioObjectSetPropertyData,
    kAudioDevicePropertyMute, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};
use objc2_foundation::NSData;
use tauri::AppHandle;

#[derive(Clone, Copy)]
pub enum Cue {
    Start,
    Stop,
    Problem,
}

pub fn play(app: &AppHandle, cue: Cue) {
    thread_local! {
        /// Keeps the sound alive until the next one.
        static LAST: RefCell<Option<Retained<NSSound>>> = const { RefCell::new(None) };
    }
    let bytes: &'static [u8] = match cue {
        Cue::Start => include_bytes!("../../sounds/start.wav"),
        Cue::Stop => include_bytes!("../../sounds/stop.wav"),
        Cue::Problem => include_bytes!("../../sounds/problem.wav"),
    };
    let _ = app.run_on_main_thread(move || {
        if let Some(sound) = NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(bytes)) {
            sound.play();
            LAST.with(|last| last.replace(Some(sound)));
        }
    });
}

/// The speaker this app muted, so it can undo exactly that.
static MUTED: Mutex<Option<AudioObjectID>> = Mutex::new(None);

/// Leaves things alone if the sound is already off, or the speaker cannot be muted.
pub fn mute_others() {
    let Some(speaker) = get(kAudioObjectSystemObject as AudioObjectID, default_output()) else {
        return;
    };
    let mut muted = MUTED.lock().unwrap();
    if muted.is_none() && get(speaker, mute()) == Some(0) && set(speaker, mute(), 1) {
        *muted = Some(speaker);
    }
}

pub fn unmute_others() {
    if let Some(speaker) = MUTED.lock().unwrap().take() {
        set(speaker, mute(), 0);
    }
}

fn address(
    selector: AudioObjectPropertySelector,
    scope: AudioObjectPropertyScope,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn default_output() -> AudioObjectPropertyAddress {
    address(kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal)
}

fn mute() -> AudioObjectPropertyAddress {
    address(kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput)
}

fn get(object: AudioObjectID, mut what: AudioObjectPropertyAddress) -> Option<u32> {
    let (mut value, mut size) = (0u32, size_of::<u32>() as u32);
    // SAFETY: every pointer is valid for the call, and both properties used here are 32 bits.
    let error = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut what),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (error == 0).then_some(value)
}

fn set(object: AudioObjectID, mut what: AudioObjectPropertyAddress, mut value: u32) -> bool {
    // SAFETY: as in `get`.
    let error = unsafe {
        AudioObjectSetPropertyData(
            object,
            NonNull::from(&mut what),
            0,
            std::ptr::null(),
            size_of::<u32>() as u32,
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    error == 0
}
