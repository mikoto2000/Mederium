//! Closed traits.json format for the shared assessment and energy facts.
use super::{invalid, parse_sha256, valid_uuid, wire_decimal, DefinitionOrigin, MemoryEntries};
use crate::{
    memory_trait_contract::{Assessment, Axis, Basis},
    resident_transfer::{
        AssessedState, AssessmentProvenance, ResidentOrigin, TransferMemoryTraits,
    },
};
use mederium_domain::{
    memory::{MemoryLevel, MemoryUnits},
    resources::energy::StaminaLevel,
    Error,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

const ENERGY_CAPACITY_VERSION: &str = "resident-energy-capacity-v1";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Traits {
    stamina_level: u8,
    stamina_origin: EvaluationOrigin,
    energy_capacity_version: String,
    energy_capacity: String,
    energy_raw: String,
    memory_table_version: String,
    short_capacity: String,
    long_capacity: String,
    memory: Memory,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EvaluationOrigin {
    resident: DefinitionOrigin,
    assessment_reference: String,
    version: String,
    soul_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
enum Memory {
    Provisional,
    Assessed {
        short: WireAxis,
        long: WireAxis,
        origin: EvaluationOrigin,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireAxis {
    level: u8,
    basis: Basis,
}

impl From<&Axis> for WireAxis {
    fn from(axis: &Axis) -> Self {
        Self {
            level: axis.level.get(),
            basis: axis.basis,
        }
    }
}

impl TryFrom<WireAxis> for Axis {
    type Error = Error;
    fn try_from(axis: WireAxis) -> Result<Self, Error> {
        Ok(Self {
            level: MemoryLevel::try_from(axis.level)?,
            basis: axis.basis,
        })
    }
}

impl From<&AssessmentProvenance> for EvaluationOrigin {
    fn from(origin: &AssessmentProvenance) -> Self {
        Self {
            resident: DefinitionOrigin {
                source_store_id: origin.resident.store_id.to_string(),
                source_world_id: origin.resident.world_id.to_string(),
                source_place_id: origin.resident.place_id.map(|id| id.to_string()),
                source_resident_id: origin.resident.resident_id.to_string(),
            },
            assessment_reference: portable_reference(origin).to_string(),
            version: origin.version.clone(),
            soul_sha256: super::format_sha256(&origin.soul_sha256),
        }
    }
}

impl TryFrom<EvaluationOrigin> for AssessmentProvenance {
    type Error = Error;

    fn try_from(origin: EvaluationOrigin) -> Result<Self, Error> {
        let resident = origin.resident;
        if ![
            &resident.source_store_id,
            &resident.source_world_id,
            &resident.source_resident_id,
        ]
        .into_iter()
        .all(|id| valid_uuid(id))
            || !resident.source_place_id.as_deref().is_none_or(valid_uuid)
        {
            return Err(Error::InvalidInput);
        }
        let parse = |value: &str| Uuid::parse_str(value).map_err(invalid);
        let reference = parse(&origin.assessment_reference)?;
        if !is_portable_reference(reference) || reference.to_string() != origin.assessment_reference
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            resident: ResidentOrigin {
                store_id: parse(&resident.source_store_id)?,
                world_id: parse(&resident.source_world_id)?,
                place_id: resident.source_place_id.as_deref().map(parse).transpose()?,
                resident_id: parse(&resident.source_resident_id)?,
            },
            execution_id: reference,
            version: origin.version,
            soul_sha256: parse_sha256(&origin.soul_sha256)?,
        })
    }
}

// Product executions use v4 IDs. File-origin references use an application-defined
// v8 UUID so that a later export can preserve the first portable reference.
fn is_portable_reference(id: Uuid) -> bool {
    id.get_version_num() == 8 && id.get_variant() == uuid::Variant::RFC4122
}

fn portable_reference(origin: &AssessmentProvenance) -> Uuid {
    if is_portable_reference(origin.execution_id) {
        return origin.execution_id;
    }
    let mut hash = Sha256::new();
    hash.update(b"mederium-resident-assessment-reference-v1");
    hash.update(origin.resident.store_id.as_bytes());
    hash.update(origin.execution_id.as_bytes());
    let digest = hash.finalize();
    let mut reference = [0u8; 16];
    reference.copy_from_slice(&digest[..16]);
    reference[6] = (reference[6] & 0x0f) | 0x80;
    reference[8] = (reference[8] & 0x3f) | 0x80;
    Uuid::from_bytes(reference)
}

pub(super) fn encode_traits(
    assessment: &AssessedState,
    soul: &str,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    assessment.validate(soul)?;
    let memory = match &assessment.traits {
        TransferMemoryTraits::Provisional => Memory::Provisional,
        TransferMemoryTraits::Assessed { axes, origin } => Memory::Assessed {
            short: (&axes.short).into(),
            long: (&axes.long).into(),
            origin: origin.into(),
        },
    };
    let traits = Traits {
        stamina_level: assessment.stamina.value(),
        stamina_origin: (&assessment.stamina_origin).into(),
        energy_capacity_version: ENERGY_CAPACITY_VERSION.into(),
        energy_capacity: assessment.energy_capacity.to_string(),
        energy_raw: assessment.raw_energy.to_string(),
        memory_table_version: assessment.memory_table_version.clone(),
        short_capacity: assessment.short_capacity.get().to_string(),
        long_capacity: assessment.long_capacity.get().to_string(),
        memory,
    };
    serde_json::to_vec(&traits)
        .map(Zeroizing::new)
        .map_err(invalid)
}

impl MemoryEntries {
    pub fn decode_traits(&self, soul: &str) -> Result<AssessedState, Error> {
        let traits: Traits = serde_json::from_slice(&self.traits).map_err(invalid)?;
        if traits.energy_capacity_version != ENERGY_CAPACITY_VERSION {
            return Err(Error::InvalidInput);
        }
        let traits = AssessedState {
            stamina: StaminaLevel::new(traits.stamina_level)?,
            stamina_origin: traits.stamina_origin.try_into()?,
            energy_capacity: wire_decimal(&traits.energy_capacity)?,
            raw_energy: wire_decimal(&traits.energy_raw)?,
            memory_table_version: traits.memory_table_version,
            short_capacity: MemoryUnits::new(wire_decimal(&traits.short_capacity)?),
            long_capacity: MemoryUnits::new(wire_decimal(&traits.long_capacity)?),
            traits: match traits.memory {
                Memory::Provisional => TransferMemoryTraits::Provisional,
                Memory::Assessed {
                    short,
                    long,
                    origin,
                } => TransferMemoryTraits::Assessed {
                    axes: Assessment {
                        short: short.try_into()?,
                        long: long.try_into()?,
                    },
                    origin: origin.try_into()?,
                },
            },
        };
        traits.validate(soul)?;
        Ok(traits)
    }
}
