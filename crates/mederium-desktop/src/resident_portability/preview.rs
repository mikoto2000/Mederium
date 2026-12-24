//! A preview retains the already-read Native data and guard until confirmation.
use mederium_domain::Error;
use std::time::Instant;

struct Pending<T> {
    id: String,
    expiry: Instant,
    value: T,
}

pub struct PreviewSlot<T> {
    pending: Option<Pending<T>>,
}

impl<T> Default for PreviewSlot<T> {
    fn default() -> Self {
        Self { pending: None }
    }
}

impl<T> PreviewSlot<T> {
    pub fn replace(&mut self, id: String, expiry: Instant, value: T) -> Result<(), Error> {
        if !super::valid_uuid(&id) {
            return Err(Error::InvalidInput);
        }
        self.pending = Some(Pending { id, expiry, value });
        Ok(())
    }

    pub fn expire(&mut self, now: Instant) {
        if self.pending.as_ref().is_some_and(|p| p.expiry <= now) {
            self.pending = None;
        }
    }

    pub fn cancel(&mut self, id: &str) {
        if self.pending.as_ref().is_some_and(|p| p.id == id) {
            self.pending = None;
        }
    }

    pub fn take(&mut self, id: &str, now: Instant) -> Result<T, Error> {
        self.expire(now);
        match self.pending.as_ref() {
            Some(pending) if pending.id == id => {
                self.pending.take().map(|p| p.value).ok_or(Error::Conflict)
            }
            _ => Err(Error::Conflict),
        }
    }
}
