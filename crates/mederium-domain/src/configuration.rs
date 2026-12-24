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

/// Identifies the one world and place a turn belongs to. Storage verifies ownership.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservationScope {
    pub world_id: WorldId,
    pub place_id: PlaceId,
}

impl ObservationScope {
    pub fn parse(world: &str, place: &str) -> Result<Self, Error> {
        Ok(Self {
            world_id: WorldId::parse(world)?,
            place_id: PlaceId::parse(place)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: String,
    pub markdown: String,
    pub revision: i64,
}
impl Definition {
    pub fn validate(&self) -> Result<(), Error> {
        if self.name.trim().is_empty() || self.name.chars().count() > 100 || self.revision < 0 {
            Err(Error::InvalidInput)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub id: WorldId,
    pub definition: Definition,
    pub interval_seconds: u32,
}
impl World {
    pub fn validate(&self) -> Result<(), Error> {
        self.definition.validate()?;
        if self.interval_seconds == 0 || self.interval_seconds > 86400 {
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
        };
        assert_eq!(w.validate(), Ok(()));
        w.interval_seconds = 0;
        assert_eq!(w.validate(), Err(Error::InvalidInput));
        w.interval_seconds = 180;
        w.definition.name = " ".into();
        assert!(w.validate().is_err());
    }
}
