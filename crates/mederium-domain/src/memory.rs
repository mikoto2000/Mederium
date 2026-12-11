//! Pure memory limits, selection and scalar coverage. Local memory units are
//! independent of model token counts and budgets.
use crate::Error;

pub const MEMORY_CAPACITY_TABLE_VERSION: &str = "resident-memory-capacity-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryLevel(u8);

impl TryFrom<u8> for MemoryLevel {
    type Error = Error;

    fn try_from(level: u8) -> Result<Self, Error> {
        if !(1..=5).contains(&level) {
            return Err(Error::InvalidInput);
        }
        Ok(Self(level))
    }
}

impl MemoryLevel {
    pub const fn get(self) -> u8 {
        self.0
    }

    pub const fn short_capacity(self) -> MemoryUnits {
        MemoryUnits::new(6_000 + 2_000 * self.0 as u64)
    }

    pub const fn long_capacity(self) -> MemoryUnits {
        MemoryUnits::new(3_000 + 1_000 * self.0 as u64)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub struct MemoryUnits(u64);

impl MemoryUnits {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
    pub fn from_text(value: &str) -> Self {
        Self::from_bytes(value.len() as u64)
    }
    pub fn from_bytes(value: u64) -> Self {
        Self(value.div_ceil(4))
    }
    pub fn fits_within(self, capacity: Self) -> bool {
        capacity.0 != 0 && self <= capacity
    }
    pub const fn get(self) -> u64 {
        self.0
    }
}

pub fn capacity_prefix(
    experiences: &[MemoryUnits],
    limit: MemoryUnits,
    pressure: bool,
) -> Result<usize, Error> {
    if limit.get() == 0 {
        return Err(Error::InvalidInput);
    }
    let mut remaining = experiences.iter().try_fold(0u64, |sum, units| {
        sum.checked_add(units.get()).ok_or(Error::Overflow)
    })?;
    if remaining < limit.get() && !pressure {
        return Ok(0);
    }
    // Pressure may arise even when the stored memory is below the normal threshold.
    let target = if pressure {
        remaining.min(limit.get()) / 2
    } else {
        limit.get() / 2
    };
    for (index, units) in experiences.iter().enumerate() {
        if remaining <= target {
            return Ok(index);
        }
        remaining -= units.get();
    }
    Ok(experiences.len())
}

const FIRST_SUMMARY_PERCENT: u64 = 90;
const RETRY_SUMMARY_PERCENT: u64 = 80;

pub fn capacity_summary_goal(limit: MemoryUnits, source: MemoryUnits, retry: bool) -> MemoryUnits {
    let percent = if retry {
        RETRY_SUMMARY_PERCENT
    } else {
        FIRST_SUMMARY_PERCENT
    };
    let scaled = (u128::from(limit.get()) * u128::from(percent) / 100) as u64;
    MemoryUnits::new(source.get().min(scaled).max(1))
}

/// Advisory source-size target only; never a generation, context or fee bound.
pub fn summary_target_tokens(source_tokens: u64) -> u64 {
    source_tokens.div_ceil(2).max(1)
}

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
    /// Completion is not conditional on a compression ratio. Generation still
    /// has a finite output bound, and callers validate provenance and context.
    pub fn accept_summary(&self, output_tokens: u64, maximum_output: u32) -> Result<(), Error> {
        if maximum_output == 0 {
            return Err(Error::InvalidInput);
        }
        if output_tokens > u64::from(maximum_output) {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct NodeState {
    pub ready: bool,
    pub group: u64,
    pub depth: u8,
}
pub struct WorkWindow {
    pub start: usize,
    pub length: usize,
    pub depth: u8,
}
/// Finish uncompressed leaves before merging their durable summaries. This
/// rule uses readiness and provenance only, never bytes as a token estimate.
pub fn next_window(nodes: &[NodeState]) -> Result<Option<WorkWindow>, Error> {
    if nodes.is_empty() || (nodes.len() == 1 && nodes[0].ready) {
        return Ok(None);
    }
    let start = nodes.iter().position(|n| !n.ready).unwrap_or(0);
    let length = if nodes[start].ready {
        nodes.len()
    } else {
        nodes[start..].iter().take_while(|n| !n.ready).count()
    };
    let depth = nodes[start..start + length]
        .iter()
        .map(|n| n.depth)
        .max()
        .ok_or(Error::InvariantViolation)?
        .checked_add(1)
        .ok_or(Error::Overflow)?;
    if depth > 16 {
        return Err(Error::GateClosed);
    }
    Ok(Some(WorkWindow {
        start,
        length,
        depth,
    }))
}
/// Refine whole turns first, then events. None means the one remaining source
/// needs scalar/grapheme splitting by split_range.
pub fn refine_window(
    nodes: &[NodeState],
    start: usize,
    length: usize,
) -> Result<Option<usize>, Error> {
    let end = start.checked_add(length).ok_or(Error::Overflow)?;
    let window = nodes.get(start..end).ok_or(Error::InvalidInput)?;
    if window.is_empty() {
        return Err(Error::InvalidInput);
    }
    if length == 1 {
        return Ok(None);
    }
    let cuts: Vec<_> = (1..length)
        .filter(|i| window[*i - 1].group != window[*i].group)
        .collect();
    Ok(Some(if cuts.is_empty() {
        length / 2
    } else {
        cuts[(cuts.len() - 1) / 2]
    }))
}
