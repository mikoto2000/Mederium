use crate::Error;

macro_rules! identifier {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $name(String);
        impl $name {
            pub fn parse(value: &str) -> Result<Self, Error> {
                let b = value.as_bytes();
                if b.len() != 36
                    || b[14] != b'4'
                    || !matches!(b[19], b'8' | b'9' | b'a' | b'b')
                    || !b.iter().enumerate().all(|(i, c)| {
                        if [8, 13, 18, 23].contains(&i) {
                            *c == b'-'
                        } else {
                            c.is_ascii_digit() || (b'a'..=b'f').contains(c)
                        }
                    })
                {
                    return Err(Error::InvalidInput);
                }
                Ok(Self(value.into()))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}
identifier!(WorldId);
identifier!(PlaceId);
identifier!(AgentId);
identifier!(ConnectionId);
identifier!(ModelProfileId);
identifier!(BudgetAccountId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: String,
    pub markdown: String,
    pub revision: i64,
}
impl Definition {
    pub fn validate(&self) -> Result<(), Error> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 100
            || self.markdown.len() > 64 * 1024
            || self.revision < 0
        {
            Err(Error::InvalidInput)
        } else {
            Ok(())
        }
    }
}

/// A draft has no registered body. Configuration metadata is independent of it.
pub fn validate_registered_markdown(
    registered: Option<&str>,
    candidate: &str,
) -> Result<(), Error> {
    if registered.is_some_and(|body| body != candidate) {
        Err(Error::DefinitionImmutable)
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub id: WorldId,
    pub definition: Definition,
    pub interval_seconds: u32,
    pub memory_turns: u32,
    pub compression_percent: u8,
}
impl World {
    pub fn validate(&self) -> Result<(), Error> {
        self.definition.validate()?;
        if self.interval_seconds == 0
            || self.interval_seconds > 86400
            || self.memory_turns == 0
            || !(1..=100).contains(&self.compression_percent)
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub id: PlaceId,
    pub world_id: WorldId,
    pub definition: Definition,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub id: AgentId,
    pub world_id: WorldId,
    pub definition: Definition,
    pub model_profile_id: Option<ModelProfileId>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_markdown_is_editable_and_registered_markdown_is_exactly_fixed() {
        assert_eq!(validate_registered_markdown(None, "draft one"), Ok(()));
        assert_eq!(validate_registered_markdown(None, "draft two"), Ok(()));
        assert_eq!(
            validate_registered_markdown(Some("registered\r\n"), "registered\r\n"),
            Ok(())
        );
        assert_eq!(
            validate_registered_markdown(Some("registered\r\n"), "registered\n"),
            Err(Error::DefinitionImmutable)
        );
        assert_eq!(
            validate_registered_markdown(Some(""), "new"),
            Err(Error::DefinitionImmutable)
        );
    }
    #[test]
    fn typed_ids_definitions_and_configuration_bounds() {
        assert!(AgentId::parse("path/../secret").is_err());
        let id = WorldId::parse("11111111-1111-4111-8111-111111111111").unwrap();
        let mut w = World {
            id,
            definition: Definition {
                name: "世界".into(),
                markdown: String::new(),
                revision: 0,
            },
            interval_seconds: 180,
            memory_turns: 100,
            compression_percent: 20,
        };
        assert_eq!(w.validate(), Ok(()));
        w.compression_percent = 0;
        assert_eq!(w.validate(), Err(Error::InvalidInput));
        w.compression_percent = 20;
        w.definition.name = " ".into();
        assert!(w.validate().is_err());
    }
}
