//! Small Windows icons for the existing normal window and observation tray.
use tauri::{image::Image, Window, WindowEvent};

macro_rules! icon {
    ($name:literal, $size:literal) => {{
        const RGBA: &[u8; $size * $size * 4] =
            include_bytes!(concat!("../../icons/small/rgba/", $name, ".rgba"));
        Image::new(RGBA, $size, $size)
    }};
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Play,
    Pause,
    Moon,
    Warning,
}

pub(super) fn mark_icon(mark: Mark) -> Image<'static> {
    match mark {
        Mark::Play => icon!("tray-play-32", 32),
        Mark::Pause => icon!("tray-pause-32", 32),
        Mark::Moon => icon!("tray-moon-32", 32),
        Mark::Warning => icon!("tray-warning-32", 32),
    }
}

fn window_icon(scale_factor: f64) -> Image<'static> {
    // Pick the closest asset to the 16 px caption icon at 100% scale.
    match (16.0 * scale_factor).round() as u32 {
        0..=17 => icon!("window-16", 16),
        18..=21 => icon!("window-20", 20),
        22..=27 => icon!("window-24", 24),
        _ => icon!("window-32", 32),
    }
}

fn apply_window_icon(window: &Window, scale_factor: f64) {
    if window.set_icon(window_icon(scale_factor)).is_err() {
        eprintln!("Mederium could not set the small window icon.");
    }
}

pub(super) fn install_window_icon(window: &Window) {
    apply_window_icon(window, window.scale_factor().unwrap_or(1.0));
    let window_with_icon = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::ScaleFactorChanged { scale_factor, .. } = event {
            apply_window_icon(&window_with_icon, *scale_factor);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_uses_each_authored_scale_and_caps_at_32_px() {
        for (scale, size) in [(1.0, 16), (1.25, 20), (1.5, 24), (2.0, 32), (3.0, 32)] {
            let image = window_icon(scale);
            assert_eq!((image.width(), image.height()), (size, size));
            assert_eq!(image.rgba().len(), size as usize * size as usize * 4);
        }
    }
}

#[cfg(all(test, feature = "custom-protocol", feature = "small-icon-window-proof"))]
mod windows_test;
