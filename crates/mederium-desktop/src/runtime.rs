use mederium_domain::Error;
use mederium_engine::{Clock, RandomSource};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Native power signals shared by the OS adapter and the generation-2 actor.
#[derive(Clone, Copy)]
pub enum PowerEvent {
    Suspend,
    Resume,
}

#[derive(Clone)]
pub struct SystemClock {
    started: Instant,
}
impl Default for SystemClock {
    fn default() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn monotonic_millis(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        let duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::InvalidInput)?;
        i64::try_from(duration.as_secs()).map_err(|_| Error::Overflow)
    }
}
pub struct SystemRandom;
impl RandomSource for SystemRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        system_random()
    }
}
#[cfg(windows)]
fn system_random() -> Result<u64, Error> {
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    let mut bytes = [0u8; 8];
    // SAFETY: the fixed buffer is writable for exactly eight bytes; the system
    // provider flag requires a null algorithm handle. No pointer escapes this call.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            8,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status == 0 {
        Ok(u64::from_ne_bytes(bytes))
    } else {
        Err(Error::Storage)
    }
}
#[cfg(not(windows))]
fn system_random() -> Result<u64, Error> {
    Err(Error::GateClosed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mederium_engine::{Clock, RandomSource};
    #[test]
    #[cfg(windows)]
    #[ignore = "Explicit Windows clock/CSPRNG smoke only; no keys, network or power changes"]
    fn windows_clock_and_system_random_are_available() {
        let clock = SystemClock::default();
        let first = clock.monotonic_millis();
        assert!(clock.monotonic_millis() >= first);
        assert!(clock.accounting_utc_seconds().unwrap() > 0);
        let mut random = SystemRandom;
        for _ in 0..4 {
            random.next_u64().unwrap();
        }
    }
}
