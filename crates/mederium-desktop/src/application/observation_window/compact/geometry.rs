#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_at_200_percent_fits_below_the_configured_logical_minimum() {
        assert_eq!(fit_axis(1920, 32, 1720, 2360), (1720, 1888));
        assert_eq!(fit_axis(1080, 80, 1240, 1600), (1000, 1000));
        assert_eq!(fit_position(-1920, 1920, 1920, -120), -1920);
        assert_eq!(fit_position(40, 1080, 1080, 350), 40);
    }

    #[test]
    fn a_roomy_monitor_keeps_the_configured_minimum_and_saved_size() {
        assert_eq!(fit_axis(1920, 16, 860, 1180), (860, 1180));
        assert_eq!(fit_axis(1040, 40, 620, 800), (620, 800));
        assert_eq!(fit_position(-1920, 1920, 1196, -1770), -1770);
    }

    #[test]
    fn a_frame_larger_than_the_work_area_is_anchored_at_its_start() {
        assert_eq!(fit_axis(40, 70, 620, 800), (1, 1));
        assert_eq!(fit_position(-200, 40, 71, 10), -200);
    }
}
pub(super) fn fit_axis(work: u32, frame: u32, minimum: u32, requested: u32) -> (u32, u32) {
    let available = work.saturating_sub(frame).max(1);
    let minimum = minimum.clamp(1, available);
    (minimum, requested.clamp(minimum, available))
}

pub(super) fn fit_position(start: i32, work: u32, extent: u32, requested: i32) -> i32 {
    let end = i64::from(start) + i64::from(work.saturating_sub(extent));
    requested.clamp(start, i32::try_from(end).unwrap_or(i32::MAX))
}
