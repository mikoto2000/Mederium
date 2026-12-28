use serde::{Deserialize, Serialize};
use std::io;
use tauri::{LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, Runtime, Window};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, SetWindowPlacement, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, WINDOWPLACEMENT,
};

mod geometry;
use geometry::{fit_axis, DisplayGeometry};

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
        window: &Window<R>,
        mode: WindowMode,
    ) -> tauri::Result<()> {
        match (mode, &self.normal) {
            (WindowMode::Compact, None) => {
                let normal_minimum = normal_minimum(window)?;
                let normal = Placement::capture(window)?;
                let switched = (|| {
                    window.set_min_size(None::<LogicalSize<f64>>)?;
                    window.unmaximize()?;
                    fit_work_area(window, COMPACT_MINIMUM, Some(COMPACT_SIZE), None)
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

struct Placement {
    native: WINDOWPLACEMENT,
    display: DisplayGeometry,
    normal_position: Option<PhysicalPosition<i32>>,
}

impl Placement {
    fn capture<R: Runtime>(window: &Window<R>) -> tauri::Result<Self> {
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
        // A maximized window's normal bounds are in the native placement.
        let normal_position = if native.showCmd == SW_SHOWMAXIMIZED as u32 {
            None
        } else {
            Some(window.outer_position()?)
        };
        Ok(Self {
            native,
            display: display_geometry(&current_monitor(window)?),
            normal_position,
        })
    }

    fn restore<R: Runtime>(
        &self,
        window: &Window<R>,
        minimum: LogicalSize<f64>,
    ) -> tauri::Result<()> {
        // Apply the saved restore bounds with the previous minimum released.
        // Resolve the destination monitor before applying its effective minimum.
        window.set_min_size(None::<LogicalSize<f64>>)?;
        let mut native = self.native;
        let maximized = native.showCmd == SW_SHOWMAXIMIZED as u32;
        if maximized {
            native.showCmd = SW_SHOWNORMAL as u32;
        }
        let handle = window.hwnd()?.0;
        // SAFETY: the window is still live on its owning thread. Win32 reads
        // the saved placement for this window, with its restore bounds intact.
        if unsafe { SetWindowPlacement(handle, &native) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        fit_work_area(window, minimum, None, Some(self))?;
        if maximized {
            window.maximize()?;
        }
        Ok(())
    }
}

fn normal_minimum<R: Runtime>(window: &Window<R>) -> tauri::Result<LogicalSize<f64>> {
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

fn current_monitor<R: Runtime>(window: &Window<R>) -> tauri::Result<Monitor> {
    if let Some(monitor) = window.current_monitor()? {
        return Ok(monitor);
    }
    window
        .primary_monitor()?
        .ok_or_else(|| io::Error::other("Observation monitor unavailable").into())
}

fn display_geometry(monitor: &Monitor) -> DisplayGeometry {
    let origin = monitor.position();
    let resolution = monitor.size();
    let area = monitor.work_area();
    DisplayGeometry {
        name: monitor.name().cloned(),
        origin: [origin.x, origin.y],
        resolution: [resolution.width, resolution.height],
        scale: monitor.scale_factor(),
        work_origin: [area.position.x, area.position.y],
        work_size: [area.size.width, area.size.height],
    }
}

fn fit_work_area<R: Runtime>(
    window: &Window<R>,
    minimum: LogicalSize<f64>,
    preferred: Option<LogicalSize<f64>>,
    saved: Option<&Placement>,
) -> tauri::Result<()> {
    let display = display_geometry(&current_monitor(window)?);
    let scale = window.scale_factor()?;
    let inner = window.inner_size()?;
    let outer = window.outer_size()?;
    let requested = preferred.map_or(inner, |size| size.to_physical::<u32>(scale));
    let minimum = minimum.to_physical::<u32>(scale);
    let width = fit_axis(
        display.work_size[0],
        outer.width.saturating_sub(inner.width),
        minimum.width,
        requested.width,
    );
    let height = fit_axis(
        display.work_size[1],
        outer.height.saturating_sub(inner.height),
        minimum.height,
        requested.height,
    );
    let minimum = PhysicalSize::new(width.minimum, height.minimum).to_logical::<f64>(scale);
    window.set_min_size(Some(minimum))?;
    let fitted = PhysicalSize::new(width.size, height.size);
    if fitted != window.inner_size()? {
        window.set_size(fitted)?;
    }
    let outer = window.outer_size()?;
    let current = window.outer_position()?;
    let saved = saved.map(|placement| {
        let position = placement.normal_position.unwrap_or(current);
        (&placement.display, [position.x, position.y])
    });
    let [x, y] = display.fit_position(
        [current.x, current.y],
        [outer.width, outer.height],
        saved,
        width.has_room && height.has_room,
    );
    let fitted = PhysicalPosition::new(x, y);
    if fitted != current {
        window.set_position(fitted)?;
    }
    Ok(())
}
