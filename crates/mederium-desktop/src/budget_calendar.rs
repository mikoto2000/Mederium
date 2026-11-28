//! IANA calendar conversion only; approval, uniqueness, grants and clock anomaly
//! policy belong to the domain/application boundary, never this adapter.
use jiff::{tz::TimeZone, Timestamp};
use mederium_domain::{
    budget::{PeriodWindow, RefillKind},
    Error,
};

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
