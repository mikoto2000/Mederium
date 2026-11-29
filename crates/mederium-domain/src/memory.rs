//! Pure memory limits, selection and scalar coverage. Bytes are addresses only,
//! never a token metric. Runtime adapters supply model-specific measurements.
use crate::Error;

pub fn compression_turn_count(
    experienced: u64,
    maximum: u32,
    percent: u8,
    token_pressure: bool,
) -> Result<u64, Error> {
    if maximum == 0 || !(1..=100).contains(&percent) {
        return Err(Error::InvalidInput);
    }
    if experienced == 0 || (experienced < u64::from(maximum) && !token_pressure) {
        return Ok(0);
    }
    // Large backlogs retain the same floor rule; subsequent maintenance may
    // still be needed. Selection never silently drops the unselected range.
    Ok(((u128::from(experienced) * u128::from(percent)) / 100).max(1) as u64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fragment {
    pub start: usize,
    pub end: usize,
}

/// A native adapter may prefer a grapheme boundary. If none fits (including a
/// single huge grapheme), bisect by Unicode scalars without losing source bytes.
pub fn split_range(
    source: &str,
    range: Fragment,
    preferred: Option<usize>,
) -> Result<[Fragment; 2], Error> {
    let text = source
        .get(range.start..range.end)
        .ok_or(Error::InvalidInput)?;
    let count = text.chars().count();
    if count < 2 {
        return Err(Error::InvalidInput);
    }
    let cut = match preferred {
        Some(value)
            if value > range.start && value < range.end && source.is_char_boundary(value) =>
        {
            value
        }
        Some(_) => return Err(Error::InvalidInput),
        None => {
            range.start
                + text
                    .char_indices()
                    .nth(count / 2)
                    .ok_or(Error::InvariantViolation)?
                    .0
        }
    };
    Ok([
        Fragment {
            start: range.start,
            end: cut,
        },
        Fragment {
            start: cut,
            end: range.end,
        },
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobLimits {
    depth: u8,
    maximum_steps: u16,
    started_steps: u16,
}
impl JobLimits {
    pub fn new(depth: u8, steps: u16) -> Result<Self, Error> {
        Self::restore(depth, steps, 0)
    }
    pub fn restore(depth: u8, steps: u16, started: u16) -> Result<Self, Error> {
        if !(1..=16).contains(&depth) || !(1..=128).contains(&steps) || started > steps {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            depth,
            maximum_steps: steps,
            started_steps: started,
        })
    }
    pub fn start_step(&mut self, depth: u8) -> Result<(), Error> {
        if depth == 0 || depth > self.depth || self.started_steps >= self.maximum_steps {
            return Err(Error::GateClosed);
        }
        self.started_steps += 1;
        Ok(())
    }
    pub fn started_steps(&self) -> u16 {
        self.started_steps
    }
    pub fn accept_progress(&self, before_tokens: u64, after_tokens: u64) -> Result<(), Error> {
        if after_tokens >= before_tokens {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}
