use super::super::LocalEvaluation;
use std::{
    ffi::c_void,
    ptr::null_mut,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};
use windows_sys::Win32::{
    System::{
        Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT},
        Power::{
            PowerRegisterSuspendResumeNotification, PowerUnregisterSuspendResumeNotification,
            DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS,
        },
    },
    UI::WindowsAndMessaging::{
        DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND,
    },
};

static SERVICE: OnceLock<LocalEvaluation> = OnceLock::new();
static CONSOLE_STOP: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn console(kind: u32) -> windows_sys::core::BOOL {
    if matches!(kind, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        CONSOLE_STOP.store(true, Ordering::Release);
        1
    } else {
        0
    }
}

unsafe extern "system" fn power(_: *const c_void, event: u32, _: *const c_void) -> u32 {
    if let Some(evaluation) = SERVICE.get() {
        match event {
            PBT_APMSUSPEND => evaluation.notify_selected_power(true),
            PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => {
                evaluation.notify_selected_power(false)
            }
            _ => {}
        }
    }
    0
}

pub(super) struct Signals {
    console: bool,
    power: *mut c_void,
    // Keep the OS subscription parameters alive until unregister returns.
    _parameters: Option<Box<DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS>>,
}

impl Signals {
    pub(super) fn install(evaluation: Option<&LocalEvaluation>) -> Result<Self, &'static str> {
        // SAFETY: the console handler is a static function that updates an atomic.
        let mut signals = Self {
            console: unsafe { SetConsoleCtrlHandler(Some(console), 1) } != 0,
            power: null_mut(),
            _parameters: None,
        };
        if let Some(evaluation) = evaluation {
            SERVICE
                .set(evaluation.clone())
                .map_err(|_| "EvaluationPowerUnavailable")?;
            let mut parameters = Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
                Callback: Some(power),
                Context: null_mut(),
            });
            // SAFETY: callback and context have process lifetime. The boxed
            // input and registration output remain valid for the native call.
            let result = unsafe {
                PowerRegisterSuspendResumeNotification(
                    DEVICE_NOTIFY_CALLBACK,
                    (&mut *parameters as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast(),
                    &mut signals.power,
                )
            };
            if result != 0 {
                return Err("EvaluationPowerUnavailable");
            }
            signals._parameters = Some(parameters);
        }
        Ok(signals)
    }

    pub(super) fn console_stop(&self) -> bool {
        CONSOLE_STOP.load(Ordering::Acquire)
    }
}

impl Drop for Signals {
    fn drop(&mut self) {
        // SAFETY: these handles/function addresses refer to our registrations.
        unsafe {
            if !self.power.is_null() {
                PowerUnregisterSuspendResumeNotification(self.power as isize);
            }
            if self.console {
                SetConsoleCtrlHandler(Some(console), 0);
            }
        }
    }
}
