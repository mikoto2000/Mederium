//! Browser form storage is a separate gate from native OS credential storage.
use mederium_domain::Error;
use std::sync::atomic::{AtomicBool, Ordering};

trait Settings {
    fn disable_general_autofill(&self) -> Result<(), Error>;
    fn disable_password_saving(&self) -> Result<(), Error>;
    fn general_autofill_enabled(&self) -> Result<bool, Error>;
    fn password_saving_enabled(&self) -> Result<bool, Error>;
}
pub(crate) fn allowed_navigation(url: &url::Url, development: bool) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) | ("http", Some("tauri.localhost"), None) => true,
        ("http", Some("127.0.0.1"), Some(1426)) => development,
        _ => false,
    }
}
fn disable_browser_storage(settings: &impl Settings, gate: &AtomicBool) -> Result<(), Error> {
    gate.store(false, Ordering::Release);
    settings.disable_general_autofill()?;
    settings.disable_password_saving()?;
    if settings.general_autofill_enabled()? || settings.password_saving_enabled()? {
        return Err(Error::GateClosed);
    }
    gate.store(true, Ordering::Release);
    Ok(())
}

#[cfg(all(windows, any(feature = "app-shell", feature = "memory-dev")))]
mod native {
    use super::*;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings4;
    use windows::core::{Interface, BOOL};
    struct BrowserSettings(ICoreWebView2Settings4);
    impl Settings for BrowserSettings {
        fn disable_general_autofill(&self) -> Result<(), Error> {
            // SAFETY: this adapter never leaves the owning WebView UI callback.
            unsafe { self.0.SetIsGeneralAutofillEnabled(false) }.map_err(|_| Error::GateClosed)
        }
        fn disable_password_saving(&self) -> Result<(), Error> {
            // SAFETY: same owned UI-thread COM object; no user data is accessed.
            unsafe { self.0.SetIsPasswordAutosaveEnabled(false) }.map_err(|_| Error::GateClosed)
        }
        fn general_autofill_enabled(&self) -> Result<bool, Error> {
            let mut value = BOOL::default();
            // SAFETY: BOOL is writable and the COM object belongs to this thread.
            unsafe { self.0.IsGeneralAutofillEnabled(&mut value) }
                .map_err(|_| Error::GateClosed)?;
            Ok(value.as_bool())
        }
        fn password_saving_enabled(&self) -> Result<bool, Error> {
            let mut value = BOOL::default();
            // SAFETY: BOOL is writable and the COM object belongs to this thread.
            unsafe { self.0.IsPasswordAutosaveEnabled(&mut value) }
                .map_err(|_| Error::GateClosed)?;
            Ok(value.as_bool())
        }
    }
    pub(crate) fn install<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        gate: std::sync::Arc<AtomicBool>,
    ) -> Result<(), Error> {
        gate.store(false, Ordering::Release);
        window
            .with_webview(move |platform| {
                // SAFETY: Tauri invokes this closure on the owning WebView thread.
                let settings = unsafe {
                    platform
                        .controller()
                        .CoreWebView2()
                        .and_then(|webview| webview.Settings())
                        .and_then(|settings| settings.cast::<ICoreWebView2Settings4>())
                };
                if let Ok(settings) = settings {
                    let _ = disable_browser_storage(&BrowserSettings(settings), &gate);
                }
                // Unsupported or failed settings keep the native key gate closed.
            })
            .map_err(|_| Error::GateClosed)
    }
}
#[cfg(all(windows, any(feature = "app-shell", feature = "memory-dev")))]
pub(crate) use native::install;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Fake {
        calls: Cell<usize>,
        fail_at: usize,
        ignores_disable: bool,
        general: Cell<bool>,
        password: Cell<bool>,
    }
    impl Fake {
        fn new(fail_at: usize, ignores_disable: bool) -> Self {
            Self {
                calls: Cell::new(0),
                fail_at,
                ignores_disable,
                general: Cell::new(true),
                password: Cell::new(true),
            }
        }
        fn step(&self) -> Result<(), Error> {
            self.calls.set(self.calls.get() + 1);
            if self.calls.get() == self.fail_at {
                Err(Error::GateClosed)
            } else {
                Ok(())
            }
        }
    }
    impl Settings for Fake {
        fn disable_general_autofill(&self) -> Result<(), Error> {
            self.step()?;
            if !self.ignores_disable {
                self.general.set(false);
            }
            Ok(())
        }
        fn disable_password_saving(&self) -> Result<(), Error> {
            self.step()?;
            if !self.ignores_disable {
                self.password.set(false);
            }
            Ok(())
        }
        fn general_autofill_enabled(&self) -> Result<bool, Error> {
            self.step()?;
            Ok(self.general.get())
        }
        fn password_saving_enabled(&self) -> Result<bool, Error> {
            self.step()?;
            Ok(self.password.get())
        }
    }
    #[test]
    fn native_credential_gate_requires_disabled_browser_storage_readback() {
        let gate = AtomicBool::new(false);
        let settings = Fake::new(0, false);
        disable_browser_storage(&settings, &gate).unwrap();
        assert!(!settings.general.get());
        assert!(!settings.password.get());
        assert!(gate.load(Ordering::Acquire));
    }
    #[test]
    fn platform_errors_or_ignored_settings_cannot_leave_an_old_gate_open() {
        for fail_at in 1..=4 {
            let gate = AtomicBool::new(true);
            assert_eq!(
                disable_browser_storage(&Fake::new(fail_at, false), &gate),
                Err(Error::GateClosed)
            );
            assert!(!gate.load(Ordering::Acquire));
        }
        let gate = AtomicBool::new(true);
        assert_eq!(
            disable_browser_storage(&Fake::new(0, true), &gate),
            Err(Error::GateClosed)
        );
        assert!(!gate.load(Ordering::Acquire));
    }
    #[test]
    fn navigation_allows_only_the_exact_embedded_origin_and_explicit_development_origin() {
        for value in ["tauri://localhost/", "http://tauri.localhost/index.html"] {
            assert!(allowed_navigation(&url::Url::parse(value).unwrap(), false));
        }
        for value in [
            "tauri://localhost:1337/",
            "http://tauri.localhost:1337/",
            "http://user@tauri.localhost/",
            "http://user:password@tauri.localhost/",
            "https://tauri.localhost/",
            "https://remote.invalid/",
            "file:///test.html",
            "http://127.0.0.1:1420/",
        ] {
            assert!(!allowed_navigation(&url::Url::parse(value).unwrap(), false));
            assert!(!allowed_navigation(&url::Url::parse(value).unwrap(), true));
        }
        let dev = url::Url::parse("http://127.0.0.1:1426/").unwrap();
        assert!(allowed_navigation(&dev, true));
        assert!(!allowed_navigation(&dev, false));
    }
}
