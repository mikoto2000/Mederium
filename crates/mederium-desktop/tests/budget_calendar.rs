use mederium_desktop::budget_calendar::calendar_window;
use mederium_domain::{budget::RefillKind, Error};

fn ms(value: &str) -> i64 {
    value.parse::<jiff::Timestamp>().unwrap().as_millisecond()
}

#[test]
fn timezone_transition_minimum_never_reuses_the_previous_civil_day_or_month() {
    use mederium_desktop::budget_calendar::minimum_timezone_period;
    let next = minimum_timezone_period(
        RefillKind::Monthly,
        "UTC",
        "America/New_York",
        ms("2026-12-01T00:00:00Z"),
    )
    .unwrap();
    assert_eq!(next.start_ms(), ms("2026-12-01T05:00:00Z"));
    assert_eq!(next.end_ms(), ms("2027-01-01T05:00:00Z"));
    let next = minimum_timezone_period(
        RefillKind::Daily,
        "Asia/Tokyo",
        "UTC",
        ms("2026-11-28T15:00:00Z"),
    )
    .unwrap();
    assert_eq!(next.start_ms(), ms("2026-11-29T00:00:00Z"));
    assert_eq!(next.end_ms(), ms("2026-11-30T00:00:00Z"));
    assert!(minimum_timezone_period(RefillKind::Manual, "UTC", "Asia/Tokyo", 0).is_err());
}

#[test]
fn local_midnight_is_half_open_and_daily_dst_periods_are_not_fixed_24_hours() {
    for (instant, start, end, hours) in [
        (
            "2026-03-08T16:00:00Z",
            "2026-03-08T05:00:00Z",
            "2026-03-09T04:00:00Z",
            23,
        ),
        (
            "2026-11-01T16:00:00Z",
            "2026-11-01T04:00:00Z",
            "2026-11-02T05:00:00Z",
            25,
        ),
        (
            "2026-11-28T15:00:00Z",
            "2026-11-28T05:00:00Z",
            "2026-11-29T05:00:00Z",
            24,
        ),
    ] {
        let period = calendar_window(RefillKind::Daily, "America/New_York", ms(instant)).unwrap();
        assert_eq!(period.start_ms(), ms(start));
        assert_eq!(period.end_ms(), ms(end));
        assert_eq!(period.end_ms() - period.start_ms(), hours * 3_600_000);
        assert!(period.contains(ms(start)));
        assert!(!period.contains(ms(end)));
        let next = calendar_window(RefillKind::Daily, "America/New_York", ms(end)).unwrap();
        assert_eq!(next.start_ms(), period.end_ms());
    }
    let tokyo =
        calendar_window(RefillKind::Daily, "Asia/Tokyo", ms("2026-11-28T15:00:00Z")).unwrap();
    assert_eq!(tokyo.start_ms(), ms("2026-11-28T15:00:00Z"));
    assert_eq!(tokyo.end_ms(), ms("2026-11-29T15:00:00Z"));
}

#[test]
fn monthly_periods_follow_local_month_starts_including_leap_years_and_dst() {
    let leap = calendar_window(RefillKind::Monthly, "UTC", ms("2024-02-29T23:00:00Z")).unwrap();
    assert_eq!(leap.start_ms(), ms("2024-02-01T00:00:00Z"));
    assert_eq!(leap.end_ms(), ms("2024-03-01T00:00:00Z"));
    let march = calendar_window(
        RefillKind::Monthly,
        "America/New_York",
        ms("2026-03-20T00:00:00Z"),
    )
    .unwrap();
    assert_eq!(march.start_ms(), ms("2026-03-01T05:00:00Z"));
    assert_eq!(march.end_ms(), ms("2026-04-01T04:00:00Z"));
    let december = calendar_window(
        RefillKind::Monthly,
        "Asia/Tokyo",
        ms("2026-12-31T12:00:00Z"),
    )
    .unwrap();
    assert_eq!(december.end_ms(), ms("2026-12-31T15:00:00Z"));
}

#[test]
fn midnight_gaps_and_skipped_civil_dates_do_not_create_overlapping_periods() {
    let gap = calendar_window(
        RefillKind::Daily,
        "America/Sao_Paulo",
        ms("2015-10-18T12:00:00Z"),
    )
    .unwrap();
    assert_eq!(gap.start_ms(), ms("2015-10-18T03:00:00Z")); // Local 01:00, midnight did not exist.
    assert_eq!(gap.end_ms(), ms("2015-10-19T02:00:00Z"));
    let before = calendar_window(
        RefillKind::Daily,
        "Pacific/Apia",
        ms("2011-12-29T12:00:00Z"),
    )
    .unwrap();
    let after = calendar_window(RefillKind::Daily, "Pacific/Apia", before.end_ms()).unwrap();
    assert_eq!(after.start_ms(), before.end_ms());
    assert!(after.contains(before.end_ms()));
}

#[test]
fn invalid_zones_ranges_and_manual_refills_have_no_automatic_calendar_fallback() {
    for zone in ["", "Invalid/Zone", "../UTC", "+09:00"] {
        assert_eq!(
            calendar_window(RefillKind::Daily, zone, 0),
            Err(Error::InvalidInput)
        );
    }
    assert_eq!(
        calendar_window(RefillKind::Daily, "UTC", i64::MAX),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        calendar_window(RefillKind::Manual, "UTC", 0),
        Err(Error::InvalidInput)
    );
}
