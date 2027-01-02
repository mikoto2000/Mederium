//! Private transfer material. The codec validates it in Native before preview or persistence.
use crate::memory::{h1, snapshot::check_resource_size};
use mederium_domain::{memory::MemoryUnits, Error};
use std::{collections::BTreeSet, ops::Range};
use uuid::Uuid;

pub const H1_REVISION: &str = h1::REVISION;
pub const H1_SELECTION: &str = h1::SELECTION;

/// The location where the resident experienced the turn, retained on later transfers.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperienceOrigin {
    pub store_id: Uuid,
    pub world_id: Uuid,
    pub place_id: Uuid,
    pub resident_id: Uuid,
    pub turn_id: Uuid,
}

impl ExperienceOrigin {
    fn validate_identity(&self) -> Result<(Uuid, Uuid, Uuid), Error> {
        if [
            self.store_id,
            self.world_id,
            self.place_id,
            self.resident_id,
            self.turn_id,
        ]
        .iter()
        .any(Uuid::is_nil)
        {
            return Err(Error::InvalidInput);
        }
        Ok((self.store_id, self.resident_id, self.turn_id))
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventOrigin {
    pub event_id: Uuid,
    pub sequence: i64,
    pub speaker: Option<String>,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Projection {
    ExperiencedPublic,
    SelfOnly,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectedEvent {
    pub origin: EventOrigin,
    pub visibility: Projection,
    pub text: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperienceTurn {
    pub position: i64,
    pub origin: ExperienceOrigin,
    pub events: Vec<ProjectedEvent>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedBlock {
    pub position: i64,
    pub id: String,
    pub byte_range: Range<usize>,
    pub checksum: [u8; 32],
    pub origin: ExperienceOrigin,
    pub events: Vec<EventOrigin>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct H1Snapshot {
    pub revision: String,
    pub selection: String,
    pub canonical: String,
    pub blocks: Vec<RetainedBlock>,
    pub compacted_through: i64,
    pub high_water: i64,
    /// In strictly increasing resident positions. A normal turn may have no projected events.
    pub recent: Vec<ExperienceTurn>,
}

impl H1Snapshot {
    /// Validates the already projected snapshot. The producer must also prove visibility
    /// from Native experience rows. File provenance is a claim, never an authorization.
    pub fn validate(&self, long_capacity: MemoryUnits) -> Result<(), Error> {
        self.validate_layout(long_capacity, false)
    }

    pub(crate) fn validate_with_initial(&self, long_capacity: MemoryUnits) -> Result<(), Error> {
        self.validate_layout(long_capacity, true)
    }

    fn validate_layout(&self, long_capacity: MemoryUnits, has_initial: bool) -> Result<(), Error> {
        if self.revision != H1_REVISION
            || self.selection != H1_SELECTION
            || self.compacted_through < 0
            || self.high_water < self.compacted_through
            || self.high_water == i64::MAX
            || (!has_initial && self.blocks.is_empty() != (self.compacted_through == 0))
            || self
                .recent
                .last()
                .map_or(self.compacted_through, |turn| turn.position)
                != self.high_water
        {
            return Err(Error::InvalidInput);
        }
        if !MemoryUnits::from_text(&self.canonical).fits_within(long_capacity) {
            return Err(Error::MemoryCapacityExceeded);
        }
        let mut count = self.blocks.len().saturating_add(self.recent.len());
        let mut bytes = self.canonical.len();
        check_resource_size(count as i64, bytes as i64)?;
        for block in &self.blocks {
            count = count
                .checked_add(block.events.len())
                .ok_or(Error::Overflow)?;
            check_resource_size(count as i64, bytes as i64)?;
        }
        for turn in &self.recent {
            count = count
                .checked_add(turn.events.len())
                .ok_or(Error::Overflow)?;
            check_resource_size(count as i64, bytes as i64)?;
            for event in &turn.events {
                bytes = bytes.checked_add(event.text.len()).ok_or(Error::Overflow)?;
                check_resource_size(count as i64, bytes as i64)?;
            }
        }

        let mut sources = BTreeSet::new();
        for block in &self.blocks {
            if block.id != format!("E{:03}", block.position)
                || block.events.is_empty()
                || !sources.insert(block.origin.validate_identity()?)
            {
                return Err(Error::InvalidInput);
            }
            validate_events(block.events.iter())?;
        }
        let mut previous = self.compacted_through;
        for turn in &self.recent {
            if turn.position <= previous || !sources.insert(turn.origin.validate_identity()?) {
                return Err(Error::InvalidInput);
            }
            validate_events(turn.events.iter().map(|event| &event.origin))?;
            previous = turn.position;
        }
        h1::validate_transfer_head(&self.canonical, &self.blocks, self.compacted_through)
    }
}

fn validate_events<'a>(events: impl IntoIterator<Item = &'a EventOrigin>) -> Result<(), Error> {
    let mut prior = 0;
    let mut event_ids = BTreeSet::new();
    for event in events {
        if event.sequence <= prior
            || event.event_id.is_nil()
            || !event_ids.insert(event.event_id)
            || event
                .speaker
                .as_deref()
                .is_some_and(|speaker| speaker.chars().count() > 100)
        {
            return Err(Error::InvalidInput);
        }
        prior = event.sequence;
    }
    Ok(())
}
