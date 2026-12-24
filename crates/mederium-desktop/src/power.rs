//! Owned-window power notifications. Focus/visibility changes are not sleep.
#![deny(unsafe_op_in_unsafe_fn)]
use crate::runtime::PowerEvent;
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
/// Native-only receiver for the owned window subscription. No IPC accepts a
/// receiver, window handle or synthetic power notification.
pub trait NativePowerSink: Send + Sync {
    fn on_power(&self, event: PowerEvent);
}
impl<C: mederium_engine::Clock + Send + Sync, D: mederium_engine::RandomSource + Send>
    NativePowerSink for crate::resource_driver::ResourceDriver<C, D>
{
    fn on_power(&self, event: PowerEvent) {
        self.notify_power(matches!(event, PowerEvent::Suspend));
    }
}
impl<F: Fn(PowerEvent) + Send + Sync> NativePowerSink for F {
    fn on_power(&self, event: PowerEvent) {
        self(event);
    }
}
struct Context {
    driver: Arc<dyn NativePowerSink>,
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
pub unsafe fn install(hwnd: HWND, driver: Arc<dyn NativePowerSink>) -> Result<(), Error> {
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
            (*pointer).driver.on_power(event);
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
    use crate::runtime::PowerEvent;
    #[tokio::test]
    async fn resource_power_sink_invalidates_intent_on_suspend_and_resume() {
        struct Time;
        impl mederium_engine::Clock for Time {
            fn monotonic_millis(&self) -> u64 {
                0
            }
            fn accounting_utc_seconds(&self) -> Result<i64, Error> {
                Ok(1)
            }
        }
        struct Random;
        impl mederium_engine::RandomSource for Random {
            fn next_u64(&mut self) -> Result<u64, Error> {
                panic!("power must not draw")
            }
        }
        let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
        let store = Arc::new(store);
        let driver = crate::resource_driver::ResourceDriver::new(store.clone(), Time, Random)
            .await
            .unwrap();
        let signal = Arc::new(crate::dispatch_permit::PermitSignal::new());
        signal.activate();
        driver.start_fixture(signal.permit()).await.unwrap();
        assert!(driver.status().await.run_intent);
        let sink: Arc<dyn NativePowerSink> = driver.clone();
        sink.on_power(PowerEvent::Suspend);
        assert!(!driver.status().await.run_intent);
        sink.on_power(PowerEvent::Resume);
        assert!(!driver.status().await.run_intent);
        let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(executions, 1, "only the prior fixture assessment");
        drop(sink);
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
    #[tokio::test(flavor = "current_thread")]
    #[ignore = "Owned native HWND fixture; sends only synthetic messages to its own window"]
    async fn windows_native_resource_power_window_invalidates_context_and_releases_subscription() {
        use crate::runtime::{SystemClock, SystemRandom};
        struct Window(HWND);
        impl Drop for Window {
            fn drop(&mut self) {
                // SAFETY: this test creates and drops the window on its UI thread.
                unsafe {
                    DestroyWindow(self.0);
                }
            }
        }
        let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
        let store = Arc::new(store);
        let driver = crate::resource_driver::ResourceDriver::new(
            store.clone(),
            SystemClock::default(),
            SystemRandom,
        )
        .await
        .unwrap();
        let signal = Arc::new(crate::dispatch_permit::PermitSignal::new());
        signal.activate();
        driver.start_fixture(signal.permit()).await.unwrap();
        let before = serde_json::to_value(driver.operation_context()).unwrap();
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: built-in class, valid strings, no parent or foreign HWND.
        let window = Window(unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        });
        assert!(!window.0.is_null());
        let owners = Arc::strong_count(&driver);
        // SAFETY: this test exclusively owns the live HWND on this thread.
        unsafe {
            install(window.0, driver.clone()).unwrap();
        }
        assert_eq!(Arc::strong_count(&driver), owners + 1);
        // SAFETY: synchronous messages target only the test's own HWND.
        unsafe {
            SendMessageW(window.0, WM_ACTIVATE, 0, 0);
        }
        assert!(driver.status().await.run_intent);
        assert_eq!(
            serde_json::to_value(driver.operation_context()).unwrap(),
            before
        );
        unsafe {
            SendMessageW(window.0, WM_POWERBROADCAST, PBT_APMSUSPEND as usize, 0);
        }
        assert!(!driver.status().await.run_intent);
        assert_ne!(
            serde_json::to_value(driver.operation_context()).unwrap(),
            before
        );
        unsafe {
            SendMessageW(
                window.0,
                WM_POWERBROADCAST,
                PBT_APMRESUMEAUTOMATIC as usize,
                0,
            );
        }
        assert!(!driver.status().await.run_intent);
        drop(window);
        assert_eq!(
            Arc::strong_count(&driver),
            owners,
            "WM_NCDESTROY releases subscription owner"
        );
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
    }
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
