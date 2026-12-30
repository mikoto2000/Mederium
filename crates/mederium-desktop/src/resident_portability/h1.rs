//! File metadata and JSONL for the shared H1 snapshot, with no alternate memory rules.
use super::{format_sha256, invalid, parse_sha256, valid_uuid, wire_decimal, MemoryEntries};
use crate::resident_transfer::{
    EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot, ProjectedEvent, Projection,
    RetainedBlock,
};
use mederium_domain::{memory::MemoryUnits, Error};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

const MEASUREMENT: &str = "memory-units-v1";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Index {
    revision: String,
    selection: String,
    measurement_version: String,
    compacted_through: String,
    experience_high_water: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Origin {
    store_id: String,
    world_id: String,
    place_id: String,
    resident_id: String,
    turn_id: String,
}

impl From<&ExperienceOrigin> for Origin {
    fn from(origin: &ExperienceOrigin) -> Self {
        Self {
            store_id: origin.store_id.to_string(),
            world_id: origin.world_id.to_string(),
            place_id: origin.place_id.to_string(),
            resident_id: origin.resident_id.to_string(),
            turn_id: origin.turn_id.to_string(),
        }
    }
}

impl TryFrom<Origin> for ExperienceOrigin {
    type Error = Error;

    fn try_from(origin: Origin) -> Result<Self, Error> {
        Ok(Self {
            store_id: wire_id(&origin.store_id)?,
            world_id: wire_id(&origin.world_id)?,
            place_id: wire_id(&origin.place_id)?,
            resident_id: wire_id(&origin.resident_id)?,
            turn_id: wire_id(&origin.turn_id)?,
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Event {
    event_id: String,
    sequence: String,
    speaker: Option<String>,
}

impl From<&EventOrigin> for Event {
    fn from(event: &EventOrigin) -> Self {
        Self {
            event_id: event.event_id.to_string(),
            sequence: event.sequence.to_string(),
            speaker: event.speaker.clone(),
        }
    }
}

impl TryFrom<Event> for EventOrigin {
    type Error = Error;

    fn try_from(event: Event) -> Result<Self, Error> {
        Ok(Self {
            event_id: wire_id(&event.event_id)?,
            sequence: wire_decimal(&event.sequence)?,
            speaker: event.speaker,
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Visibility {
    ExperiencedPublic,
    SelfOnly,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Projected {
    origin: Event,
    visibility: Visibility,
    text: String,
}

impl From<&ProjectedEvent> for Projected {
    fn from(event: &ProjectedEvent) -> Self {
        Self {
            origin: (&event.origin).into(),
            text: event.text.clone(),
            visibility: match event.visibility {
                Projection::ExperiencedPublic => Visibility::ExperiencedPublic,
                Projection::SelfOnly => Visibility::SelfOnly,
            },
        }
    }
}

impl TryFrom<Projected> for ProjectedEvent {
    type Error = Error;

    fn try_from(event: Projected) -> Result<Self, Error> {
        Ok(Self {
            origin: event.origin.try_into()?,
            text: event.text,
            visibility: match event.visibility {
                Visibility::ExperiencedPublic => Projection::ExperiencedPublic,
                Visibility::SelfOnly => Projection::SelfOnly,
            },
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Recent {
    memory_position: String,
    origin: Origin,
    events: Vec<Projected>,
}

impl From<&ExperienceTurn> for Recent {
    fn from(turn: &ExperienceTurn) -> Self {
        Self {
            memory_position: turn.position.to_string(),
            origin: (&turn.origin).into(),
            events: turn.events.iter().map(Projected::from).collect(),
        }
    }
}

impl TryFrom<Recent> for ExperienceTurn {
    type Error = Error;

    fn try_from(turn: Recent) -> Result<Self, Error> {
        Ok(Self {
            position: wire_decimal(&turn.memory_position)?,
            origin: turn.origin.try_into()?,
            events: turn
                .events
                .into_iter()
                .map(ProjectedEvent::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Long {
    memory_position: String,
    candidate_id: String,
    start_byte: String,
    end_byte: String,
    sha256: String,
    origin: Origin,
    events: Vec<Event>,
}

impl From<&RetainedBlock> for Long {
    fn from(block: &RetainedBlock) -> Self {
        Self {
            memory_position: block.position.to_string(),
            candidate_id: block.id.clone(),
            start_byte: block.byte_range.start.to_string(),
            end_byte: block.byte_range.end.to_string(),
            sha256: format_sha256(&block.checksum),
            origin: (&block.origin).into(),
            events: block.events.iter().map(Event::from).collect(),
        }
    }
}

impl TryFrom<Long> for RetainedBlock {
    type Error = Error;

    fn try_from(block: Long) -> Result<Self, Error> {
        let checksum = parse_sha256(&block.sha256)?;
        Ok(Self {
            position: wire_decimal(&block.memory_position)?,
            id: block.candidate_id,
            byte_range: wire_decimal(&block.start_byte)?..wire_decimal(&block.end_byte)?,
            checksum,
            origin: block.origin.try_into()?,
            events: block
                .events
                .into_iter()
                .map(EventOrigin::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl MemoryEntries {
    /// Builds file entries from the shared H1 snapshot. Evaluation remains a
    /// distinct input and must pass the shared evaluation validator.
    pub fn from_h1(
        traits: Zeroizing<Vec<u8>>,
        snapshot: &H1Snapshot,
        long_capacity: MemoryUnits,
    ) -> Result<Self, Error> {
        snapshot.validate(long_capacity)?;
        Self::write_h1(traits, snapshot)
    }

    #[cfg(any(test, all(windows, feature = "app-shell")))]
    pub(crate) fn from_h1_with_initial(
        traits: Zeroizing<Vec<u8>>,
        snapshot: &H1Snapshot,
        long_capacity: MemoryUnits,
    ) -> Result<Self, Error> {
        snapshot.validate_with_initial(long_capacity)?;
        Self::write_h1(traits, snapshot)
    }

    fn write_h1(traits: Zeroizing<Vec<u8>>, snapshot: &H1Snapshot) -> Result<Self, Error> {
        let index = Index {
            revision: snapshot.revision.clone(),
            selection: snapshot.selection.clone(),
            measurement_version: MEASUREMENT.into(),
            compacted_through: snapshot.compacted_through.to_string(),
            experience_high_water: snapshot.high_water.to_string(),
        };
        Ok(Self {
            traits,
            index: Zeroizing::new(serde_json::to_vec(&index).map_err(invalid)?),
            short: write_jsonl(snapshot.recent.iter().map(Recent::from))?,
            h1: write_jsonl(snapshot.blocks.iter().map(Long::from))?,
            long: (!snapshot.canonical.is_empty())
                .then(|| Zeroizing::new(snapshot.canonical.as_bytes().to_vec())),
        })
    }

    pub fn decode_h1(&self, long_capacity: MemoryUnits) -> Result<H1Snapshot, Error> {
        let snapshot = self.read_h1()?;
        snapshot.validate(long_capacity)?;
        Ok(snapshot)
    }

    pub(crate) fn decode_h1_with_initial(
        &self,
        long_capacity: MemoryUnits,
    ) -> Result<H1Snapshot, Error> {
        let snapshot = self.read_h1()?;
        snapshot.validate_with_initial(long_capacity)?;
        Ok(snapshot)
    }

    fn read_h1(&self) -> Result<H1Snapshot, Error> {
        let index: Index = serde_json::from_slice(&self.index).map_err(invalid)?;
        if index.measurement_version != MEASUREMENT {
            return Err(Error::InvalidInput);
        }
        let canonical = self
            .long
            .as_deref()
            .map_or(Ok(""), |bytes| std::str::from_utf8(bytes))
            .map_err(invalid)?;
        if canonical.is_empty() && self.long.is_some() {
            return Err(Error::InvalidInput);
        }
        Ok(H1Snapshot {
            revision: index.revision,
            selection: index.selection,
            canonical: canonical.into(),
            blocks: read_jsonl::<Long, RetainedBlock>(&self.h1)?,
            compacted_through: wire_decimal(&index.compacted_through)?,
            high_water: wire_decimal(&index.experience_high_water)?,
            recent: read_jsonl::<Recent, ExperienceTurn>(&self.short)?,
        })
    }
}

fn wire_id(text: &str) -> Result<Uuid, Error> {
    if !valid_uuid(text) {
        return Err(Error::InvalidInput);
    }
    Uuid::parse_str(text).map_err(invalid)
}

fn write_jsonl<T: Serialize>(
    rows: impl IntoIterator<Item = T>,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let mut contents = Zeroizing::new(Vec::new());
    for row in rows {
        serde_json::to_writer(&mut *contents, &row).map_err(invalid)?;
        contents.push(b'\n');
    }
    Ok(contents)
}

fn read_jsonl<W: DeserializeOwned, T: TryFrom<W, Error = Error>>(
    bytes: &[u8],
) -> Result<Vec<T>, Error> {
    std::str::from_utf8(bytes)
        .map_err(invalid)?
        .lines()
        .map(|line| serde_json::from_str::<W>(line).map_err(invalid)?.try_into())
        .collect()
}
