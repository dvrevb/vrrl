//! Hearing when the screen locks or the Mac goes to sleep, so the vault can
//! lock too. Written alongside Windows; first built in milestone 9.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2_app_kit::{NSWorkspace, NSWorkspaceWillSleepNotification};
use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSString};

use crate::platform::{SessionEvent, SessionFn, SessionWatcher};

pub struct MacSessionWatcher;

impl SessionWatcher for MacSessionWatcher {
    fn watch(&self, on_event: SessionFn) -> anyhow::Result<()> {
        let on_lock = on_event.clone();
        let locked = RcBlock::new(move |_: NonNull<NSNotification>| on_lock(SessionEvent::Locked));
        let sleeping = RcBlock::new(move |_: NonNull<NSNotification>| on_event(SessionEvent::Sleeping));
        // SAFETY: the names are valid NSStrings and the blocks are 'static.
        // The observers stay registered for as long as vrrl runs.
        unsafe {
            let screen_locked = NSString::from_str("com.apple.screenIsLocked");
            let observer = NSDistributedNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(Some(&screen_locked), None, None, &locked);
            std::mem::forget(observer);
            let observer = NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(Some(NSWorkspaceWillSleepNotification), None, None, &sleeping);
            std::mem::forget(observer);
        }
        Ok(())
    }
}
