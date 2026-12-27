//! How much room is left on the disk.

use std::path::Path;

use objc2_foundation::{
    NSArray, NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityForImportantUsageKey,
};

/// Free bytes on the disk that holds this folder, counting what macOS would clear to make room.
/// `None` when macOS cannot tell.
pub fn free(folder: &Path) -> Option<u64> {
    let place = NSURL::fileURLWithPath(&NSString::from_str(folder.to_str()?));
    // SAFETY: a constant the system provides.
    let key = unsafe { NSURLVolumeAvailableCapacityForImportantUsageKey };
    let values = place.resourceValuesForKeys_error(&NSArray::from_slice(&[key])).ok()?;
    let free = values.objectForKey(key)?.downcast::<NSNumber>().ok()?.as_i64();
    // Some outside disks answer zero, which only means "unknown".
    u64::try_from(free).ok().filter(|free| *free > 0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_room_on_this_disk() {
        assert!(super::free(&std::env::temp_dir()).is_some());
        assert_eq!(super::free(std::path::Path::new("/no/such/folder")), None);
    }
}
