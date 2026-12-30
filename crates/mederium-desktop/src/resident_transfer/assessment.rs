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
#[serde(deny_unknown_fields)]
pub struct AssessmentProvenance {
    pub resident: ResidentOrigin,
    /// Opaque source metadata. Never use it as a local execution ID.
    pub execution_id: Uuid,
    pub version: String,
    pub soul_sha256: [u8; 32],
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum AssessmentOrigin {
    Execution(AssessmentProvenance),
    #[cfg(test)]
    WorldSet(WorldSetAssessment),
}

impl From<AssessmentProvenance> for AssessmentOrigin {
    fn from(origin: AssessmentProvenance) -> Self {
        Self::Execution(origin)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AssessmentKind {
    Stamina,
    MemoryTraits,
}

#[cfg(test)]
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldSetAssessment {
    pub receipt: WorldSetAssessmentReceipt,
    pub version: String,
    pub soul_sha256: [u8; 32],
    pub(crate) kind: AssessmentKind,
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldSetAssessmentReceipt {
    pub store_id: Uuid,
    pub world_id: Uuid,
    pub resident_id: Uuid,
    pub acceptance_id: Uuid,
    pub package_id: Uuid,
    pub package_sha256: String,
}

impl AssessmentOrigin {
    #[cfg(test)]
    pub(crate) fn world_set_receipt(&self) -> Option<&WorldSetAssessmentReceipt> {
        match self {
            Self::Execution(_) => None,
            Self::WorldSet(origin) => Some(&origin.receipt),
        }
    }

    pub(crate) fn execution(&self) -> Result<&AssessmentProvenance, Error> {
        match self {
            Self::Execution(origin) => Ok(origin),
            #[cfg(test)]
            Self::WorldSet(_) => Err(Error::GateClosed),
        }
    }

    pub(crate) fn version(&self) -> &str {
        match self {
            Self::Execution(origin) => &origin.version,
            #[cfg(test)]
            Self::WorldSet(origin) => &origin.version,
        }
    }

    pub(crate) fn soul_sha256(&self) -> &[u8; 32] {
        match self {
            Self::Execution(origin) => &origin.soul_sha256,
            #[cfg(test)]
            Self::WorldSet(origin) => &origin.soul_sha256,
        }
    }

    fn validate_soul(&self, expected: &[u8; 32], _kind: AssessmentKind) -> Result<(), Error> {
        match self {
            Self::Execution(origin) => {
                origin.resident.validate()?;
                if origin.execution_id.is_nil() {
                    return Err(Error::InvalidInput);
                }
            }
            #[cfg(test)]
            Self::WorldSet(origin) => origin.validate(_kind)?,
        }
        if self.soul_sha256() != expected {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

#[cfg(test)]
impl WorldSetAssessment {
    fn validate(&self, kind: AssessmentKind) -> Result<(), Error> {
        let receipt = &self.receipt;
        if self.kind != kind
            || [
                receipt.store_id,
                receipt.world_id,
                receipt.resident_id,
                receipt.acceptance_id,
                receipt.package_id,
            ]
            .iter()
            .any(Uuid::is_nil)
            || receipt.package_sha256.len() != 64
            || !receipt
                .package_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

pub enum TransferMemoryTraits {
    Provisional,
    Assessed {
        axes: memory_trait_contract::Assessment,
        origin: AssessmentOrigin,
    },
}

pub struct AssessedState {
    pub stamina: StaminaLevel,
    pub stamina_origin: AssessmentOrigin,
    pub energy_capacity: i64,
    pub raw_energy: i64,
    pub memory_table_version: String,
    pub short_capacity: MemoryUnits,
    pub long_capacity: MemoryUnits,
    pub traits: TransferMemoryTraits,
}

impl AssessedState {
    #[cfg(test)]
    pub(crate) fn world_set_receipt(&self) -> Result<Option<&WorldSetAssessmentReceipt>, Error> {
        let stamina = self.stamina_origin.world_set_receipt();
        let traits = match &self.traits {
            TransferMemoryTraits::Assessed { origin, .. } => origin.world_set_receipt(),
            TransferMemoryTraits::Provisional => None,
        };
        if let (Some(stamina), Some(traits)) = (stamina, traits) {
            if stamina != traits {
                return Err(Error::Conflict);
            }
        }
        Ok(stamina.or(traits))
    }

    pub fn validate(&self, soul: &str) -> Result<Energy, Error> {
        #[cfg(test)]
        self.world_set_receipt()?;
        let soul_hash = Sha256::digest(soul.as_bytes()).into();
        self.stamina_origin
            .validate_soul(&soul_hash, AssessmentKind::Stamina)?;
        if self.stamina_origin.version() != stamina_contract::VERSION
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
                origin.validate_soul(&soul_hash, AssessmentKind::MemoryTraits)?;
                if !matches!(
                    origin.version(),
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
        self.assessment.stamina_origin.execution()?;
        if let TransferMemoryTraits::Assessed { origin, .. } = &self.assessment.traits {
            origin.execution()?;
        }
        let energy = self.assessment.validate(&self.definition.soul)?;
        self.memory.validate(self.assessment.long_capacity)?;
        Ok(energy)
    }
}
