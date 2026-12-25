//! Rules for the local observation companion.

use crate::Error;

pub const MEMORY_MAX_BYTES: usize = 64 * 1024;
pub const MEMORY_DEFAULT_BYTES: usize = 8 * 1024;
pub const SOUL_MAX_BYTES: usize = 8 * 1024;
pub const REPORT_MAX_BYTES: usize = 24 * 1024;
pub const REPORT_MAX_TURNS: usize = 128;

pub fn validate_profile(name: &str, soul: &str, memory_bytes: usize) -> Result<(), Error> {
    if name.trim().is_empty()
        || name.chars().count() > 80
        || name.chars().any(char::is_control)
        || soul.trim().is_empty()
        || soul.len() > SOUL_MAX_BYTES
        || soul.contains('\0')
        || memory_bytes > MEMORY_MAX_BYTES
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

/// Select an ordered prefix so a report never confirms half of a turn or
/// skips an oversized earlier turn in the report candidate set.
pub fn prefix_that_fits(
    sizes: impl IntoIterator<Item = usize>,
    max_turns: usize,
    max_bytes: usize,
) -> usize {
    let mut remaining = max_bytes;
    sizes
        .into_iter()
        .take(max_turns)
        .take_while(|&size| {
            let Some(next) = remaining.checked_sub(size) else {
                return false;
            };
            remaining = next;
            true
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_limits_count_utf8_and_allow_zero_memory() {
        assert_eq!(validate_profile("監視文鳥", "観察する。", 0), Ok(()));
        assert_eq!(validate_profile("観察仲間", "文", 65_536), Ok(()));
        assert_eq!(
            validate_profile("観察仲間", "文", 65_537),
            Err(crate::Error::InvalidInput)
        );
        assert_eq!(
            validate_profile(" ", "文", 0),
            Err(crate::Error::InvalidInput)
        );
        assert_eq!(
            validate_profile("文鳥", &"文".repeat(3000), 0),
            Err(crate::Error::InvalidInput)
        );
    }

    #[test]
    fn only_oldest_whole_turns_fit_the_diary_input() {
        assert_eq!(prefix_that_fits([10, 20, 5], 128, 32), 2);
        assert_eq!(prefix_that_fits([33, 1], 128, 32), 0);
        assert_eq!(prefix_that_fits([10, 1, 1], 2, 32), 2);
    }
}
