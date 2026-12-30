//! E10-A H1 selection. Source text is immutable and ranks are job-local.
use super::MemoryUnits;
use crate::Error;
use std::collections::BTreeSet;

/// A rating identifier outside the observed experience ID namespace.
pub const INITIAL_MEMORY_ID: &str = "I";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Block<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub parent: bool,
}

fn research_whitespace(c: char) -> bool {
    c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')
}

pub fn select<'a>(
    candidates: &[(Block<'a>, u8)],
    capacity: MemoryUnits,
) -> Result<Vec<Block<'a>>, Error> {
    select_blocks(candidates, capacity, None)
}

/// Applies the same ranking, duplicate handling and capacity limit as H1.
/// The imported candidate already has canonical text, so it takes no new
/// turn label in the final summary.
pub fn select_with_initial_memory<'a>(
    experiences: &[(Block<'a>, u8)],
    initial: (&'a str, u8),
    capacity: MemoryUnits,
) -> Result<Vec<Block<'a>>, Error> {
    let mut candidates = Vec::with_capacity(experiences.len() + 1);
    candidates.extend_from_slice(experiences);
    candidates.push((
        Block {
            id: INITIAL_MEMORY_ID,
            text: initial.0,
            parent: true,
        },
        initial.1,
    ));
    select_blocks(&candidates, capacity, Some(INITIAL_MEMORY_ID))
}

fn select_blocks<'a>(
    candidates: &[(Block<'a>, u8)],
    capacity: MemoryUnits,
    unprefixed_id: Option<&str>,
) -> Result<Vec<Block<'a>>, Error> {
    let mut ids = BTreeSet::new();
    if capacity.get() == 0
        || candidates.iter().any(|(block, level)| {
            block.id.is_empty() || !ids.insert(block.id) || !(1..=5).contains(level)
        })
    {
        return Err(Error::InvalidInput);
    }
    let mut ranked = candidates.to_vec();
    ranked.sort_by_key(|(block, level)| (std::cmp::Reverse(*level), block.id));
    let mut chosen = Vec::new();
    let mut texts = BTreeSet::new();
    let mut bytes = 0u64;
    for (block, _) in ranked {
        let key = block.text.trim_matches(research_whitespace);
        if key.is_empty() || texts.contains(key) {
            continue;
        }
        let prefix_bytes = if unprefixed_id == Some(block.id) {
            0
        } else {
            block.id.len() as u64 + 3
        };
        let added = prefix_bytes + block.text.len() as u64 + u64::from(!chosen.is_empty());
        let next = bytes.checked_add(added).ok_or(Error::Overflow)?;
        if MemoryUnits::from_bytes(next).fits_within(capacity) {
            bytes = next;
            texts.insert(key);
            chosen.push(block);
        }
    }
    chosen.sort_by_key(|block| (!block.parent, block.id));
    Ok(chosen)
}

pub fn render(chosen: &[Block<'_>]) -> String {
    chosen
        .iter()
        .map(|block| format!("[{}] {}", block.id, block.text))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
#[path = "h1_tests.rs"]
mod tests;
