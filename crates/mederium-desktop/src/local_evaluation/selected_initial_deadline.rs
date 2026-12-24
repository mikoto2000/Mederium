use crate::local_evaluation::storage::TrialStorage;
use mederium_domain::Error;
use serde::Serialize;
use serde_json::json;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The UTC bounds persist the first approval. Active work uses the paired
/// monotonic deadline and never derives a fresh duration from the wall clock.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct InitialDeadline {
    pub started_at_utc_ms: i64,
    pub deadline_at_utc_ms: i64,
    #[serde(skip)]
    started: Instant,
    #[serde(skip)]
    anchor_utc_ms: i64,
    #[serde(skip)]
    pub deadline: Instant,
}

fn millis(duration: Duration) -> Result<i64, Error> {
    i64::try_from(duration.as_millis()).map_err(|_| Error::Overflow)
}

impl InitialDeadline {
    pub(super) fn now(duration: Duration) -> Result<Self, Error> {
        Self::at(Instant::now(), Self::utc_now()?, duration)
    }

    pub(super) fn utc_now() -> Result<i64, Error> {
        millis(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Error::GateClosed)?,
        )
    }

    pub(super) fn from_saved(value: &serde_json::Value, now: i64) -> Result<Self, Error> {
        let started_at_utc_ms = value["startedAtUtcMs"].as_i64().ok_or(Error::Conflict)?;
        let deadline_at_utc_ms = value["deadlineAtUtcMs"].as_i64().ok_or(Error::Conflict)?;
        if started_at_utc_ms <= 0 || deadline_at_utc_ms < started_at_utc_ms {
            return Err(Error::Conflict);
        }
        let started = Instant::now();
        let remaining = deadline_at_utc_ms.saturating_sub(now).max(0) as u64;
        let deadline = started
            .checked_add(Duration::from_millis(remaining))
            .ok_or(Error::Overflow)?;
        Ok(Self {
            started_at_utc_ms,
            deadline_at_utc_ms,
            started,
            anchor_utc_ms: now,
            deadline,
        })
    }

    fn at(started: Instant, started_at_utc_ms: i64, duration: Duration) -> Result<Self, Error> {
        Ok(Self {
            started_at_utc_ms,
            deadline_at_utc_ms: started_at_utc_ms
                .checked_add(millis(duration)?)
                .ok_or(Error::Overflow)?,
            started,
            anchor_utc_ms: started_at_utc_ms,
            deadline: started.checked_add(duration).ok_or(Error::Overflow)?,
        })
    }

    pub(super) fn utc_at(self, instant: Instant) -> Result<i64, Error> {
        let elapsed = instant
            .checked_duration_since(self.started)
            .ok_or(Error::GateClosed)?;
        self.anchor_utc_ms
            .checked_add(millis(elapsed)?)
            .ok_or(Error::Overflow)
    }

    pub(super) fn child(self, started: Instant, duration: Duration) -> Result<Self, Error> {
        let remaining = self
            .deadline
            .checked_duration_since(started)
            .filter(|remaining| !remaining.is_zero())
            .ok_or(Error::BudgetInsufficient)?;
        let utc = self.utc_at(started)?;
        let mut child = Self::at(started, utc, duration.min(remaining))?;
        if child.deadline == self.deadline {
            child.deadline_at_utc_ms = self.deadline_at_utc_ms;
        }
        Ok(child)
    }

    pub(super) fn publish(
        self,
        files: &TrialStorage,
        scope_id: &str,
        started_sha256: &str,
    ) -> Result<(), Error> {
        let record = json!({
            "formatVersion": 1,
            "scopeId": scope_id,
            "startedSha256": started_sha256,
            "window": self,
        });
        files
            .publish("initial-deadline", &record)
            .map_err(|_| Error::Storage)?;
        let read = TrialStorage::read_document(&files.directory, "initial-deadline.json", 4096)
            .map_err(|_| Error::Storage)?;
        if read != record {
            return Err(Error::InvariantViolation);
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn child_keeps_the_parent_absolute_deadline() {
    let start = Instant::now();
    let parent = InitialDeadline::at(start, 1_800_000_000_000, Duration::from_secs(100)).unwrap();
    let child = parent
        .child(start + Duration::from_secs(90), Duration::from_secs(30))
        .unwrap();
    assert_eq!(child.started_at_utc_ms, 1_800_000_090_000);
    assert_eq!(child.deadline_at_utc_ms, parent.deadline_at_utc_ms);
    assert_eq!(child.deadline, parent.deadline);
    assert!(matches!(
        parent.child(parent.deadline, Duration::from_secs(1)),
        Err(Error::BudgetInsufficient)
    ));
}
