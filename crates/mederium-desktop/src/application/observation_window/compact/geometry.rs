#[derive(PartialEq)]
pub(super) struct DisplayGeometry {
    pub name: Option<String>,
    pub origin: [i32; 2],
    pub resolution: [u32; 2],
    pub scale: f64,
    pub work_origin: [i32; 2],
    pub work_size: [u32; 2],
}

impl DisplayGeometry {
    pub(super) fn fit_position(
        &self,
        current: [i32; 2],
        outer: [u32; 2],
        saved: Option<(&Self, [i32; 2])>,
        dimensions_fit: bool,
    ) -> [i32; 2] {
        if let Some((display, position)) = saved {
            let still_visible = (0..2).all(|axis| {
                let start = i64::from(self.work_origin[axis]);
                let saved_start = i64::from(position[axis]);
                saved_start < start + i64::from(self.work_size[axis])
                    && start < saved_start + i64::from(outer[axis])
            });
            if display == self && dimensions_fit && still_visible {
                return position;
            }
        }
        std::array::from_fn(|axis| {
            let start = self.work_origin[axis];
            let end =
                i64::from(start) + i64::from(self.work_size[axis].saturating_sub(outer[axis]));
            current[axis].clamp(start, i32::try_from(end).unwrap_or(i32::MAX))
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct AxisFit {
    pub minimum: u32,
    pub size: u32,
    pub has_room: bool,
}

pub(super) fn fit_axis(work: u32, frame: u32, minimum: u32, requested: u32) -> AxisFit {
    let available = work.saturating_sub(frame);
    let has_room = minimum.max(requested).max(1) <= available;
    let available = available.max(1);
    let minimum = minimum.clamp(1, available);
    AxisFit {
        minimum,
        size: requested.clamp(minimum, available),
        has_room,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secondary() -> DisplayGeometry {
        DisplayGeometry {
            name: Some("secondary".into()),
            origin: [-1920, 0],
            resolution: [1920, 1120],
            scale: 1.0,
            work_origin: [-1920, 40],
            work_size: [1920, 1080],
        }
    }

    #[test]
    fn return_at_200_percent_fits_below_the_configured_logical_minimum() {
        let display = DisplayGeometry {
            scale: 2.0,
            ..secondary()
        };
        let width = fit_axis(1920, 32, 1720, 2360);
        let height = fit_axis(1080, 80, 1240, 1000);
        assert_eq!((width.minimum, width.size), (1720, 1888));
        assert_eq!((height.minimum, height.size), (1000, 1000));
        assert!(!height.has_room);
        let saved_position = [-1944, 350];
        assert_eq!(
            display.fit_position(
                saved_position,
                [width.size + 32, height.size + 80],
                Some((&display, saved_position)),
                width.has_room && height.has_room,
            ),
            [-1920, 40]
        );
    }

    #[test]
    fn a_roomy_monitor_keeps_the_configured_minimum_and_saved_size() {
        assert_eq!(
            fit_axis(1920, 16, 860, 1180),
            AxisFit {
                minimum: 860,
                size: 1180,
                has_room: true
            }
        );
        assert_eq!(
            fit_axis(1040, 40, 620, 800),
            AxisFit {
                minimum: 620,
                size: 800,
                has_room: true
            }
        );
    }

    #[test]
    fn same_display_keeps_a_partly_visible_position() {
        let display = secondary();
        let saved = [-1944, 40];
        assert_eq!(
            display.fit_position([-1920, 40], [1196, 840], Some((&display, saved)), true),
            saved
        );
    }

    #[test]
    fn missing_display_fits_the_window_to_the_remaining_work_area() {
        let removed = secondary();
        let remaining = DisplayGeometry {
            name: Some("primary".into()),
            origin: [0, 0],
            work_origin: [0, 40],
            ..secondary()
        };
        // The saved window still overlaps the remaining screen, but its
        // original screen held most of the window.
        let saved = [-700, 40];
        assert_eq!(
            remaining.fit_position(saved, [1196, 840], Some((&removed, saved)), true),
            [0, 40]
        );
    }

    #[test]
    fn a_frame_larger_than_the_work_area_is_anchored_at_its_start() {
        assert_eq!(
            fit_axis(40, 70, 620, 800),
            AxisFit {
                minimum: 1,
                size: 1,
                has_room: false
            }
        );
        let display = DisplayGeometry {
            work_origin: [-200, 40],
            work_size: [40, 40],
            ..secondary()
        };
        assert_eq!(
            display.fit_position([10, 50], [71, 71], None, false),
            [-200, 40]
        );
    }
}
