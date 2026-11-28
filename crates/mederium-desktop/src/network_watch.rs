//! Native change notifications invalidate dispatch synchronously. No OS changes.
use crate::{
    dispatch_permit::{PermitSignal, SignalPermit},
    network_observation::ObservationFailure,
};
use std::{ffi::c_void, sync::Arc};
use windows::Win32::{
    Foundation::HANDLE,
    NetworkManagement::IpHelper::{
        CancelMibChangeNotify2, NotifyIpInterfaceChange, NotifyRouteChange2,
        NotifyUnicastIpAddressChange, MIB_IPFORWARD_ROW2, MIB_IPINTERFACE_ROW,
        MIB_NOTIFICATION_TYPE, MIB_UNICASTIPADDRESS_ROW,
    },
    Networking::WinSock::AF_UNSPEC,
};

struct CallbackContext {
    signal: Arc<PermitSignal>,
}
pub struct NetworkWatch {
    handles: Vec<usize>,
    context: Option<Box<CallbackContext>>,
    signal: Arc<PermitSignal>,
}
impl NetworkWatch {
    pub fn start() -> Result<Self, ObservationFailure> {
        let signal = Arc::new(PermitSignal::new());
        let mut watch = Self {
            handles: Vec::new(),
            context: Some(Box::new(CallbackContext {
                signal: signal.clone(),
            })),
            signal,
        };
        let context = watch
            .context
            .as_deref()
            .ok_or(ObservationFailure::NetworkUnavailable)?
            as *const CallbackContext as *const c_void;
        let mut handle = HANDLE::default();
        let status = unsafe {
            NotifyIpInterfaceChange(
                AF_UNSPEC,
                Some(interface_changed),
                Some(context),
                false,
                &mut handle,
            )
        };
        if !handle.0.is_null() {
            watch.handles.push(handle.0 as usize);
        }
        if status.0 != 0 || handle.0.is_null() {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        handle = HANDLE::default();
        let status = unsafe {
            NotifyRouteChange2(AF_UNSPEC, Some(route_changed), context, false, &mut handle)
        };
        if !handle.0.is_null() {
            watch.handles.push(handle.0 as usize);
        }
        if status.0 != 0 || handle.0.is_null() {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        handle = HANDLE::default();
        let status = unsafe {
            NotifyUnicastIpAddressChange(
                AF_UNSPEC,
                Some(address_changed),
                Some(context),
                false,
                &mut handle,
            )
        };
        if !handle.0.is_null() {
            watch.handles.push(handle.0 as usize);
        }
        if status.0 != 0 || handle.0.is_null() {
            return Err(ObservationFailure::NetworkUnavailable);
        }
        watch.signal.activate();
        Ok(watch)
    }
    pub fn permit(&self) -> SignalPermit {
        self.signal.permit()
    }
}
impl Drop for NetworkWatch {
    fn drop(&mut self) {
        self.signal.close();
        // No signal mutex is held here. Cancel waits for callbacks and must
        // never run from inside a notification callback or its dependency lock.
        let mut cancelled = true;
        for handle in self.handles.drain(..) {
            if unsafe { CancelMibChangeNotify2(HANDLE(handle as *mut c_void)) }.0 != 0 {
                cancelled = false;
            }
        }
        if !cancelled {
            // Failed cancellation cannot justify freeing an OS-referenced
            // context. Keep the disabled, secret-free context until process exit.
            if let Some(context) = self.context.take() {
                let _ = Box::leak(context);
            }
        }
    }
}
unsafe fn changed(context: *const c_void) {
    if context.is_null() {
        return;
    }
    // The owned Box lives until all registrations are synchronously cancelled.
    let context = unsafe { &*(context as *const CallbackContext) };
    context.signal.invalidate();
}
unsafe extern "system" fn interface_changed(
    context: *const c_void,
    _: *const MIB_IPINTERFACE_ROW,
    _: MIB_NOTIFICATION_TYPE,
) {
    unsafe { changed(context) };
}
unsafe extern "system" fn route_changed(
    context: *const c_void,
    _: *const MIB_IPFORWARD_ROW2,
    _: MIB_NOTIFICATION_TYPE,
) {
    unsafe { changed(context) };
}
unsafe extern "system" fn address_changed(
    context: *const c_void,
    _: *const MIB_UNICASTIPADDRESS_ROW,
    _: MIB_NOTIFICATION_TYPE,
) {
    unsafe { changed(context) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch_permit::DispatchPermit;
    use windows::Win32::NetworkManagement::IpHelper::MibParameterNotification;
    #[test]
    fn callbacks_invalidate_without_dereferencing_optional_os_rows() {
        let signal = Arc::new(PermitSignal::new());
        signal.activate();
        let context = Box::new(CallbackContext {
            signal: signal.clone(),
        });
        let pointer = &*context as *const CallbackContext as *const c_void;
        let old = signal.permit();
        assert!(old.is_current());
        unsafe { interface_changed(pointer, std::ptr::null(), MibParameterNotification) };
        assert!(!old.is_current());
        let old = signal.permit();
        unsafe { route_changed(pointer, std::ptr::null(), MibParameterNotification) };
        assert!(!old.is_current());
        let old = signal.permit();
        unsafe { address_changed(pointer, std::ptr::null(), MibParameterNotification) };
        assert!(!old.is_current());
    }
    #[test]
    #[ignore = "Explicit read-only Windows notification registration/cancellation; no adapter changes"]
    fn windows_network_notifications_register_and_cancel() {
        let watcher =
            NetworkWatch::start().unwrap_or_else(|_| panic!("network registration failed"));
        assert_eq!(watcher.handles.len(), 3);
        let permit = watcher.permit();
        drop(watcher);
        assert!(!permit.is_current());
    }
}
