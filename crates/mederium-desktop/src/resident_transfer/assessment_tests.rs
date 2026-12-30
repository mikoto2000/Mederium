use super::*;
use crate::memory_trait_contract::{Assessment, Axis, Basis};
use mederium_domain::{
    memory::{MemoryLevel, MemoryUnits},
    resources::energy::StaminaLevel,
    Error,
};
use sha2::{Digest, Sha256};

fn provenance(soul: &str, version: &str) -> AssessmentOrigin {
    AssessmentProvenance {
        resident: ResidentOrigin {
            store_id: Uuid::new_v4(),
            world_id: Uuid::new_v4(),
            place_id: Some(Uuid::new_v4()),
            resident_id: Uuid::new_v4(),
        },
        execution_id: Uuid::new_v4(),
        version: version.into(),
        soul_sha256: Sha256::digest(soul.as_bytes()).into(),
    }
    .into()
}

fn state(soul: &str, raw: i64) -> AssessedState {
    AssessedState {
        stamina: StaminaLevel::new(3).unwrap(),
        stamina_origin: provenance(soul, crate::stamina_contract::VERSION),
        energy_capacity: 100_000,
        raw_energy: raw,
        memory_table_version: mederium_domain::memory::MEMORY_CAPACITY_TABLE_VERSION.into(),
        short_capacity: MemoryUnits::new(12_000),
        long_capacity: MemoryUnits::new(6_000),
        traits: TransferMemoryTraits::Provisional,
    }
}

#[test]
fn transfer_assessment_preserves_zero_and_negative_committed_energy() {
    for raw in [0, -125] {
        let assessment = state("本人のSOUL", raw);
        let energy = assessment.validate("本人のSOUL").unwrap();
        assert_eq!(
            (energy.capacity(), energy.raw(), energy.held()),
            (100_000, raw, 0)
        );
    }
    assert_eq!(
        state("元のSOUL", 0).validate("別のSOUL"),
        Err(Error::Conflict)
    );
    assert_eq!(
        state("本人のSOUL", 100_001).validate("本人のSOUL"),
        Err(Error::InvalidInput)
    );
}

#[test]
fn transfer_assessment_validates_traits_independently_of_stamina() {
    let soul = "本人のSOUL";
    let mut assessment = state(soul, 0);
    assessment.short_capacity = MemoryUnits::new(10_000);
    assert!(assessment.validate(soul).is_err()); // Only the known provisional pair is portable.
    assessment.traits = TransferMemoryTraits::Assessed {
        axes: Assessment {
            short: Axis {
                level: MemoryLevel::try_from(2).unwrap(),
                basis: Basis::Supported,
            },
            long: Axis {
                level: MemoryLevel::try_from(3).unwrap(),
                basis: Basis::Indeterminate,
            },
        },
        origin: provenance(soul, crate::memory_trait_contract::VERSION),
    };
    assert!(assessment.validate(soul).is_ok());
    assessment.long_capacity = MemoryUnits::new(6001);
    assert!(assessment.validate(soul).is_err());
    assessment.long_capacity = MemoryUnits::new(6000);
    assessment.memory_table_version = "unknown".into();
    assert!(assessment.validate(soul).is_err());
}
