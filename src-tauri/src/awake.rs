//! Keeps macOS from slowing the app down (App Nap) while its window is covered. That had held
//! packets of a test signal back by up to 0.4 s. The Mac may still go to sleep.

use std::any::Any;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};

struct Activity(Retained<ProtocolObject<dyn NSObjectProtocol>>);

/// Lasts until the returned value is dropped.
pub fn begin() -> Box<dyn Any> {
    let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep
        | NSActivityOptions::LatencyCritical;
    let reason = NSString::from_str("Sending a test signal at a steady rate");
    let info = NSProcessInfo::processInfo();
    Box::new(Activity(
        info.beginActivityWithOptions_reason(options, &reason),
    ))
}

impl Drop for Activity {
    fn drop(&mut self) {
        // SAFETY: it is the object that `beginActivityWithOptions:reason:` returned.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}
