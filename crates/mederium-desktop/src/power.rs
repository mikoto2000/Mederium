//! Owned-window power notifications. Focus/visibility changes are not sleep.
#![deny(unsafe_op_in_unsafe_fn)]
use crate::driver::{Driver, PowerEvent};
use mederium_domain::Error;
use std::sync::Arc;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::Power::{
        RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification, HPOWERNOTIFY,
    },
    UI::{
        Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const SUBCLASS_ID: usize = 0x4d454445;
struct Context {
    driver: Arc<Driver>,
    registration: HPOWERNOTIFY,
}
pub fn classify(message: u32, event: usize) -> Option<PowerEvent> {
    if message != WM_POWERBROADCAST {
        return None;
    }
    match event as u32 {
        PBT_APMSUSPEND => Some(PowerEvent::Suspend),
        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => Some(PowerEvent::Resume),
        _ => None,
    }
}
/// Attach to the one owned native window; no IPC exposes an HWND or this API.
///
/// # Safety
/// `hwnd` must be a live window owned by the calling thread. Its native destroy
/// callback must run so the subscription and boxed context can be released.
pub unsafe fn install(hwnd: HWND, driver: Arc<Driver>) -> Result<(), Error> {
    if hwnd.is_null() {
        return Err(Error::InvalidInput);
    }
    let mut existing = 0;
    // SAFETY: hwnd ownership is the caller's contract; the output is valid.
    if unsafe { GetWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID, &mut existing) } != 0 {
        return Err(Error::Conflict);
    }
    // SAFETY: a window handle recipient is explicitly selected, never a callback pointer.
    let registration =
        unsafe { RegisterSuspendResumeNotification(hwnd, DEVICE_NOTIFY_WINDOW_HANDLE) };
    if registration == 0 {
        return Err(Error::Storage);
    }
    let context = Box::into_raw(Box::new(Context {
        driver,
        registration,
    }));
    // SAFETY: ownership of this box transfers to WM_NCDESTROY only on success.
    if unsafe { SetWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID, context as usize) } == 0 {
        // SAFETY: installation failed, so no callback owns the box or subscription.
        unsafe {
            UnregisterSuspendResumeNotification(registration);
            drop(Box::from_raw(context));
        }
        return Err(Error::Storage);
    }
    Ok(())
}
unsafe extern "system" fn subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let pointer = data as *mut Context;
    if message == WM_NCDESTROY {
        // SAFETY: install transferred exactly one box to this owned-window callback.
        // Keep it alive while forwarding destruction, including possible reentrancy.
        let context = unsafe { Box::from_raw(pointer) };
        unsafe {
            RemoveWindowSubclass(hwnd, Some(subclass), SUBCLASS_ID);
            UnregisterSuspendResumeNotification(context.registration);
        }
        let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
        drop(context);
        return result;
    }
    let event = classify(message, wparam);
    if let Some(event) = event {
        // SAFETY: the box stays alive until the destruction branch above.
        unsafe {
            (*pointer).driver.notify_power(event);
        }
    }
    // SAFETY: forward the original message parameters on the owning window thread.
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    if event.is_some() {
        1
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::PowerEvent;
    #[test]
    fn only_real_power_message_kinds_map_to_suspend_or_resume_signals() {
        assert!(matches!(
            classify(WM_POWERBROADCAST, PBT_APMSUSPEND as usize),
            Some(PowerEvent::Suspend)
        ));
        assert!(matches!(
            classify(WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC as usize),
            Some(PowerEvent::Resume)
        ));
        assert!(matches!(
            classify(WM_POWERBROADCAST, PBT_APMRESUMESUSPEND as usize),
            Some(PowerEvent::Resume)
        ));
        assert!(classify(WM_ACTIVATE, 0).is_none());
        assert!(classify(WM_SHOWWINDOW, 0).is_none());
        assert!(classify(WM_POWERBROADCAST, PBT_APMPOWERSTATUSCHANGE as usize).is_none());
    }
}
