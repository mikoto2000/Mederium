use serde::{Deserialize, Serialize};
use std::io;
use tauri::{
    LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalRect, PhysicalSize, Runtime,
    WebviewWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, SetWindowPlacement, SW_SHOWMAXIMIZED, WINDOWPLACEMENT,
};

const COMPACT_SIZE: LogicalSize<f64> = LogicalSize::new(420.0, 340.0);
const COMPACT_MINIMUM: LogicalSize<f64> = LogicalSize::new(360.0, 280.0);

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(in crate::application) enum WindowMode {
    Normal,
    Compact,
}

#[derive(Default)]
pub(super) struct CompactWindow {
    normal: Option<Placement>,
}

impl CompactWindow {
    pub(super) fn mode(&self) -> WindowMode {
        if self.normal.is_some() {
            WindowMode::Compact
        } else {
            WindowMode::Normal
        }
    }

    // Both the IPC and the notification action run here on the owning UI thread.
    pub(super) fn set_mode<R: Runtime>(
        &mut self,
        window: &WebviewWindow<R>,
        mode: WindowMode,
    ) -> tauri::Result<()> {
        match (mode, &self.normal) {
            (WindowMode::Compact, None) => {
                let normal_minimum = normal_minimum(window)?;
                let normal = Placement::capture(window)?;
                let switched = (|| {
                    window.set_min_size(Some(COMPACT_MINIMUM))?;
                    window.set_size(COMPACT_SIZE)?;
                    fit_work_area(window, current_monitor(window)?.work_area())
                })();
                if let Err(error) = switched {
                    let _ = normal.restore(window, normal_minimum);
                    return Err(error);
                }
                self.normal = Some(normal);
            }
            (WindowMode::Normal, Some(normal)) => {
                let normal_minimum = normal_minimum(window)?;
                let compact = Placement::capture(window)?;
                if let Err(error) = normal.restore(window, normal_minimum) {
                    let _ = compact.restore(window, COMPACT_MINIMUM);
                    return Err(error);
                }
                self.normal = None;
            }
            (WindowMode::Normal, None) | (WindowMode::Compact, Some(_)) => {}
        }
        Ok(())
    }
}

type WorkArea = PhysicalRect<i32, u32>;

struct Placement {
    native: WINDOWPLACEMENT,
    work_area: WorkArea,
    scale: f64,
}

impl Placement {
    fn capture<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Self> {
        let monitor = current_monitor(window)?;
        let mut native = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let handle = window.hwnd()?.0;
        // SAFETY: the main window is live on its owning thread. The structure
        // is writable and is initialized with the size required by Win32.
        if unsafe { GetWindowPlacement(handle, &mut native) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        // Win32 preserves the restored bounds even when the window is maximized.
        Ok(Self {
            native,
            work_area: *monitor.work_area(),
            scale: monitor.scale_factor(),
        })
    }

    fn restore<R: Runtime>(
        &self,
        window: &WebviewWindow<R>,
        minimum: LogicalSize<f64>,
    ) -> tauri::Result<()> {
        window.set_min_size(Some(minimum))?;
        let handle = window.hwnd()?.0;
        // SAFETY: the window is still live on its owning thread. Win32 reads
        // the placement returned by GetWindowPlacement for this window.
        if unsafe { SetWindowPlacement(handle, &self.native) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        if self.native.showCmd != SW_SHOWMAXIMIZED as u32 {
            let monitor = current_monitor(window)?;
            let work_area = monitor.work_area();
            if self.work_area.position != work_area.position
                || self.work_area.size != work_area.size
                || self.scale != monitor.scale_factor()
            {
                fit_work_area(window, work_area)?;
            }
        }
        Ok(())
    }
}

fn normal_minimum<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<LogicalSize<f64>> {
    let config = window
        .app_handle()
        .config()
        .app
        .windows
        .iter()
        .find(|config| config.label == window.label())
        .ok_or_else(|| io::Error::other("Observation window configuration missing"))?;
    Ok(LogicalSize::new(
        config.min_width.unwrap_or(1.0),
        config.min_height.unwrap_or(1.0),
    ))
}

fn current_monitor<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<Monitor> {
    if let Some(monitor) = window.current_monitor()? {
        return Ok(monitor);
    }
    window
        .primary_monitor()?
        .ok_or_else(|| io::Error::other("Observation monitor unavailable").into())
}

fn fit_work_area<R: Runtime>(window: &WebviewWindow<R>, area: &WorkArea) -> tauri::Result<()> {
    let inner = window.inner_size()?;
    let outer = window.outer_size()?;
    let fitted = PhysicalSize::new(
        inner.width.min(
            area.size
                .width
                .saturating_sub(outer.width.saturating_sub(inner.width)),
        ),
        inner.height.min(
            area.size
                .height
                .saturating_sub(outer.height.saturating_sub(inner.height)),
        ),
    );
    if fitted != inner && fitted.width > 0 && fitted.height > 0 {
        window.set_size(fitted)?;
    }
    let outer = window.outer_size()?;
    let current = window.outer_position()?;
    let right = area
        .position
        .x
        .saturating_add(area.size.width.saturating_sub(outer.width) as i32);
    let bottom = area
        .position
        .y
        .saturating_add(area.size.height.saturating_sub(outer.height) as i32);
    let fitted = PhysicalPosition::new(
        current.x.clamp(area.position.x, right),
        current.y.clamp(area.position.y, bottom),
    );
    if fitted != current {
        window.set_position(fitted)?;
    }
    Ok(())
}
