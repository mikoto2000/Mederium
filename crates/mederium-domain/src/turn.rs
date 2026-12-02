//! Shared public utterance validation; current scheduling/lottery live in resources.
use crate::Error;

pub fn validated_utterance(text: &str) -> Result<&str, Error> {
    let text = text.trim();
    if text.is_empty() || text.len() > 16384 || text.chars().count() > 4000 {
        return Err(Error::InvalidInput);
    }
    Ok(text)
}
