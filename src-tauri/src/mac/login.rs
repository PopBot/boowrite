//! Start with the computer. macOS keeps this setting, so it is always asked, never stored.

use anyhow::{Result, anyhow};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

pub fn enabled() -> bool {
    // SAFETY: a plain status query.
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

pub fn set(on: bool) -> Result<()> {
    if on == enabled() {
        return Ok(());
    }
    // SAFETY: registers or removes this app only.
    let done = unsafe {
        let service = SMAppService::mainAppService();
        if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() }
    };
    done.map_err(|error| anyhow!("{}", error.localizedDescription()))
}
