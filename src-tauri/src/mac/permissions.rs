//! Checks and asks for the two permissions macOS requires.

use std::process::Command;

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_application_services::{
    AXIsProcessTrusted, AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt,
};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CFBoolean, CFDictionary};
use objc2_foundation::{NSOperatingSystemVersion, NSProcessInfo};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Microphone {
    Allowed,
    /// Never asked yet.
    Ask,
    Denied,
}

pub fn microphone() -> Microphone {
    // SAFETY: plain status query with a media type the system provides.
    let status = unsafe {
        AVMediaTypeAudio.map(|audio| AVCaptureDevice::authorizationStatusForMediaType(audio))
    };
    match status {
        Some(AVAuthorizationStatus::Authorized) => Microphone::Allowed,
        Some(AVAuthorizationStatus::NotDetermined) => Microphone::Ask,
        _ => Microphone::Denied,
    }
}

/// Show the system question, or open Settings if it was already answered with no.
pub fn ask_microphone() {
    match microphone() {
        Microphone::Allowed => {}
        Microphone::Denied => open_settings("Privacy_Microphone"),
        Microphone::Ask => {
            let ignore = RcBlock::new(|_: Bool| {});
            // SAFETY: the block ignores its argument and is copied by the system.
            unsafe {
                if let Some(audio) = AVMediaTypeAudio {
                    AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &ignore);
                }
            }
        }
    }
}

pub fn accessibility_allowed() -> bool {
    // SAFETY: no arguments, no preconditions.
    unsafe { AXIsProcessTrusted() }
}

/// Since macOS 27.3, Accessibility is called "System & App Protection Override", and apps are added
/// with a button instead of a switch.
pub fn accessibility_renamed() -> bool {
    NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(NSOperatingSystemVersion {
        majorVersion: 27,
        minorVersion: 3,
        patchVersion: 0,
    })
}

/// Add the app to the Accessibility list and open that page in Settings.
pub fn ask_accessibility() {
    if accessibility_allowed() {
        return;
    }
    // SAFETY: the key is a system constant, and it expects a boolean value.
    unsafe {
        let options =
            CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
    }
    open_settings("Privacy_Accessibility");
}

fn open_settings(page: &str) {
    let address = format!("x-apple.systempreferences:com.apple.preference.security?{page}");
    if let Err(error) = Command::new("/usr/bin/open").arg(address).spawn() {
        eprintln!("could not open System Settings: {error}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_which_name_this_mac_uses() {
        let version =
            std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output();
        let version = String::from_utf8(version.unwrap().stdout).unwrap();
        let mut parts = version.trim().split('.').map(|part| part.parse::<u32>().unwrap());
        let version = (parts.next().unwrap(), parts.next().unwrap_or(0));
        assert_eq!(super::accessibility_renamed(), version >= (27, 3));
    }
}
