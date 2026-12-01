//! Public action text and its private recovery kind change together.
use crate::Error;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActivityKind {
    #[default]
    Normal,
    Rest,
    Maintenance,
}
impl ActivityKind {
    pub fn parse(value: &str) -> Result<Self, Error> {
        match value {
            "NORMAL" => Ok(Self::Normal),
            "REST" => Ok(Self::Rest),
            "MAINTENANCE" => Ok(Self::Maintenance),
            _ => Err(Error::InvalidInput),
        }
    }
    pub fn value(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::Rest => "REST",
            Self::Maintenance => "MAINTENANCE",
        }
    }
}
pub fn validate_activity(text: &str) -> Result<(), Error> {
    if text.trim() != text
        || text.is_empty()
        || text.chars().count() > 64
        || text.len() > 256
        || text.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\u{2028}' | '\u{2029}' | '「' | '」' | '『' | '』' | '<' | '>'
                )
        })
    {
        Err(Error::InvalidInput)
    } else {
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activity {
    text: String,
    kind: ActivityKind,
}
impl Activity {
    pub fn new(text: String, kind: ActivityKind) -> Result<Self, Error> {
        validate_activity(&text)?;
        Ok(Self { text, kind })
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn kind(&self) -> ActivityKind {
        self.kind
    }
    pub fn recovery_kind(current: Option<&Self>) -> ActivityKind {
        current.map(Self::kind).unwrap_or_default()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivityUpdate {
    Keep,
    Set(Activity),
}
impl ActivityUpdate {
    pub fn resolve(
        current: Option<&Activity>,
        text: Option<&str>,
        kind: Option<ActivityKind>,
    ) -> Result<Self, Error> {
        match (text, kind) {
            (None, None) => Ok(Self::Keep),
            (Some(text), Some(kind)) => {
                let next = Activity::new(text.into(), kind)?;
                if let Some(old) = current.filter(|old| old.text() == next.text()) {
                    return if old.kind() == kind {
                        Ok(Self::Keep)
                    } else {
                        Err(Error::InvalidInput)
                    };
                }
                Ok(Self::Set(next))
            }
            _ => Err(Error::InvalidInput),
        }
    }
    pub fn apply(self, current: Option<&Activity>) -> Option<Activity> {
        match self {
            Self::Keep => current.cloned(),
            Self::Set(next) => Some(next),
        }
    }
}
