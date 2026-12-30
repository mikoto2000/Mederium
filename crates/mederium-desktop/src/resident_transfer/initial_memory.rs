use super::{CapturedRemembered, H1Snapshot, RememberedPackage};
use crate::generation2::initial_memory_storage::InitialMemory;
use mederium_domain::{memory::MemoryUnits, Error};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placement {
    pub seed: InitialMemory,
    pub slot: usize,
}

impl Placement {
    pub(crate) fn compose(
        &self,
        experience: &H1Snapshot,
        capacity: MemoryUnits,
    ) -> Result<(String, usize), Error> {
        let before = if self.slot == experience.blocks.len() {
            experience.canonical.len()
        } else {
            let block = experience
                .blocks
                .get(self.slot)
                .ok_or(Error::InvalidInput)?;
            block
                .byte_range
                .start
                .checked_sub(block.id.len() + 3)
                .ok_or(Error::InvalidInput)?
        };
        let (left, right) = (
            experience
                .canonical
                .get(..before)
                .ok_or(Error::InvalidInput)?,
            experience
                .canonical
                .get(before..)
                .ok_or(Error::InvalidInput)?,
        );
        let mut body = left.to_owned();
        if right.is_empty() && !left.is_empty() {
            body.push('\n');
        }
        let start = body.len();
        body.push_str(self.seed.body());
        if !right.is_empty() {
            body.push('\n');
            body.push_str(right);
        }
        if !MemoryUnits::from_text(&body).fits_within(capacity) {
            return Err(Error::MemoryCapacityExceeded);
        }
        Ok((body, start))
    }
}

pub(crate) struct Captured {
    pub base: CapturedRemembered,
    pub initial: Option<Placement>,
}

impl Captured {
    pub(crate) fn requires_v3(&self) -> Result<bool, Error> {
        Ok(self.initial.is_some() || self.base.resident.assessment.world_set_receipt()?.is_some())
    }
}

pub struct Package {
    base: RememberedPackage,
    initial: Option<Placement>,
}

impl Package {
    pub(crate) fn checked(
        base: RememberedPackage,
        initial: Option<Placement>,
    ) -> Result<Self, Error> {
        base.origin.validate()?;
        if base.package_id.is_nil() {
            return Err(Error::InvalidInput);
        }
        base.resident
            .assessment
            .validate(&base.resident.definition.soul)?;
        let receipt = base.resident.assessment.world_set_receipt()?;
        match initial.as_ref() {
            Some(initial) => {
                if receipt.is_some_and(|receipt| {
                    !initial.seed.origin().same_world_set_acceptance(receipt)
                }) {
                    return Err(Error::Conflict);
                }
                base.resident
                    .memory
                    .validate_with_initial(base.resident.assessment.long_capacity)?;
            }
            None if receipt.is_some() => base
                .resident
                .memory
                .validate(base.resident.assessment.long_capacity)?,
            None => return Err(Error::InvalidInput),
        }
        let package = Self { base, initial };
        package.body()?;
        Ok(package)
    }

    pub(crate) fn from_capture(id: Uuid, captured: Captured) -> Result<Self, Error> {
        Self::checked(
            RememberedPackage {
                origin: captured.base.origin,
                resident: captured.base.resident,
                package_id: id,
                fingerprint: captured.base.state_stamp,
            },
            captured.initial,
        )
    }

    pub(crate) fn base(&self) -> &RememberedPackage {
        &self.base
    }

    pub(crate) fn initial(&self) -> Option<&Placement> {
        self.initial.as_ref()
    }

    pub(crate) fn body(&self) -> Result<String, Error> {
        match self.initial.as_ref() {
            Some(initial) => initial
                .compose(
                    &self.base.resident.memory,
                    self.base.resident.assessment.long_capacity,
                )
                .map(|(body, _)| body),
            None => Ok(self.base.resident.memory.canonical.clone()),
        }
    }
}
