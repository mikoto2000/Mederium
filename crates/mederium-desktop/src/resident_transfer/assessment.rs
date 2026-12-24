//! Validates transferred assessment facts with the same value rules as local assessments.
use super::{H1Snapshot, ResidentDefinition, ResidentOrigin};
use crate::{memory_trait_contract, stamina_contract};
use mederium_domain::{
    memory::{MemoryLevel, MemoryUnits, MEMORY_CAPACITY_TABLE_VERSION},
    resources::energy::{Energy, StaminaLevel},
    Error,
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct AssessmentProvenance {
    pub resident: ResidentOrigin,
    /// Opaque source metadata. Never use it as a local execution ID.
    pub execution_id: Uuid,
    pub version: String,
    pub soul_sha256: [u8; 32],
}

impl AssessmentProvenance {
    fn validate_soul(&self, expected: &[u8; 32]) -> Result<(), Error> {
        self.resident.validate()?;
        if self.execution_id.is_nil() {
            return Err(Error::InvalidInput);
        }
        if &self.soul_sha256 != expected {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

pub enum TransferMemoryTraits {
    Provisional,
    Assessed {
        axes: memory_trait_contract::Assessment,
        origin: AssessmentProvenance,
    },
}

pub struct AssessedState {
    pub stamina: StaminaLevel,
    pub stamina_origin: AssessmentProvenance,
    pub energy_capacity: i64,
    pub raw_energy: i64,
    pub memory_table_version: String,
    pub short_capacity: MemoryUnits,
    pub long_capacity: MemoryUnits,
    pub traits: TransferMemoryTraits,
}

impl AssessedState {
    pub fn validate(&self, soul: &str) -> Result<Energy, Error> {
        let soul_hash = Sha256::digest(soul.as_bytes()).into();
        self.stamina_origin.validate_soul(&soul_hash)?;
        if self.stamina_origin.version != stamina_contract::VERSION
            || self.memory_table_version != MEMORY_CAPACITY_TABLE_VERSION
            || (soul.trim().is_empty() && self.stamina.value() != 3)
        {
            return Err(Error::InvalidInput);
        }

        let (short, long) = match &self.traits {
            TransferMemoryTraits::Provisional => {
                let default = MemoryLevel::try_from(3)?;
                (default.short_capacity(), default.long_capacity())
            }
            TransferMemoryTraits::Assessed { axes, origin } => {
                origin.validate_soul(&soul_hash)?;
                if !matches!(
                    origin.version.as_str(),
                    memory_trait_contract::VERSION | memory_trait_contract::RESPONSE_SCHEMA_VERSION
                ) {
                    return Err(Error::InvalidInput);
                }
                axes.short.validate()?;
                axes.long.validate()?;
                (
                    axes.short.level.short_capacity(),
                    axes.long.level.long_capacity(),
                )
            }
        };
        if (self.short_capacity, self.long_capacity) != (short, long) {
            return Err(Error::InvalidInput);
        }
        Energy::restore_assessed(self.stamina, self.energy_capacity, self.raw_energy, 0)
    }
}

pub struct RememberedResident {
    pub definition: ResidentDefinition,
    pub assessment: AssessedState,
    pub memory: H1Snapshot,
}

impl RememberedResident {
    /// Source quiescence and destination authorization are checked separately in storage.
    pub fn validate_assessment_and_memory(&self) -> Result<Energy, Error> {
        let energy = self.assessment.validate(&self.definition.soul)?;
        self.memory.validate(self.assessment.long_capacity)?;
        Ok(energy)
    }
}
