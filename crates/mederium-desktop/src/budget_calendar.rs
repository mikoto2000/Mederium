//! IANA calendar conversion only; approval, uniqueness, grants and clock anomaly
//! policy belong to the domain/application boundary, never this adapter.
use jiff::{tz::TimeZone, Timestamp};
use mederium_domain::{
    budget::{PeriodWindow, RefillKind},
    Error,
};

/// Convert the civil period after the old period's final instant into the new
/// zone. The application uses this lower bound to avoid granting the same civil
/// day/month again when a westward timezone change repeats its label.
pub fn minimum_timezone_period(
    kind: RefillKind,
    old_zone: &str,
    new_zone: &str,
    old_end_ms: i64,
) -> Result<PeriodWindow, Error> {
    let old_zone = TimeZone::get(old_zone).map_err(|_| Error::InvalidInput)?;
    let new_zone_value = TimeZone::get(new_zone).map_err(|_| Error::InvalidInput)?;
    let final_instant =
        Timestamp::from_millisecond(old_end_ms.checked_sub(1).ok_or(Error::Overflow)?)
            .map_err(|_| Error::InvalidInput)?;
    let old_date = final_instant.to_zoned_datetime(old_zone).date();
    let next_date = match kind {
        RefillKind::Daily => old_date.tomorrow(),
        RefillKind::Monthly => old_date.last_of_month().tomorrow(),
        RefillKind::Manual => return Err(Error::InvalidInput),
    }
    .map_err(|_| Error::InvalidInput)?;
    let instant = next_date
        .to_zoned_datetime(new_zone_value)
        .map_err(|_| Error::InvalidInput)?
        .timestamp()
        .as_millisecond();
    calendar_window(kind, new_zone, instant)
}

pub fn calendar_window(kind: RefillKind, zone: &str, utc_ms: i64) -> Result<PeriodWindow, Error> {
    if kind == RefillKind::Manual {
        return Err(Error::InvalidInput);
    }
    let zone = TimeZone::get(zone).map_err(|_| Error::InvalidInput)?;
    let instant = Timestamp::from_millisecond(utc_ms).map_err(|_| Error::InvalidInput)?;
    let local = instant.to_zoned_datetime(zone.clone()).date();
    let (first, following) = match kind {
        RefillKind::Daily => (local, local.tomorrow().map_err(|_| Error::InvalidInput)?),
        RefillKind::Monthly => (
            local.first_of_month(),
            local
                .last_of_month()
                .tomorrow()
                .map_err(|_| Error::InvalidInput)?,
        ),
        RefillKind::Manual => return Err(Error::InvalidInput),
    };
    // Compatible disambiguation selects the earlier overlap and moves gaps
    // forward. Thus a missing local midnight starts at the first valid instant.
    let start = first
        .to_zoned_datetime(zone.clone())
        .map_err(|_| Error::InvalidInput)?
        .timestamp()
        .as_millisecond();
    let end = following
        .to_zoned_datetime(zone)
        .map_err(|_| Error::InvalidInput)?
        .timestamp()
        .as_millisecond();
    let window = PeriodWindow::new(start, end)?;
    if !window.contains(utc_ms) {
        return Err(Error::InvalidInput);
    }
    Ok(window)
}
