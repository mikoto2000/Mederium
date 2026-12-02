//! Shared private experience and validated decision data; current turns use resource_turn.
use mederium_domain::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub current_activity: Option<String>,
    pub wants: bool,
    pub desire: u8,
    pub reason: String,
}
impl Decision {
    pub fn validate(&self) -> Result<(), Error> {
        let text = self.reason.trim();
        if self.desire > 100 || text.is_empty() || text.chars().count() > 500 || text.len() > 2048 {
            return Err(Error::InvalidInput);
        }
        if let Some(activity) = &self.current_activity {
            validate_activity(activity)?;
        }
        Ok(())
    }
}
/// Bounded plain observation. Semantic privacy also requires the prompt policy.
pub fn validate_activity(text: &str) -> Result<(), Error> {
    if text.trim() != text
        || text.is_empty()
        || text.chars().count() > 64
        || text.len() > 256
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '「' | '」' | '『' | '』' | '<' | '>'))
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Experience {
    Public(String),
    OwnReflection(String),
    MemorySummary(String),
    OwnDecision(Decision),
    OwnLottery { won: bool },
}
