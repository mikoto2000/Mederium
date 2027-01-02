//! Native resident-transfer boundary. The file codec never receives a store handle.
mod assessment;
mod h1;
pub(crate) mod initial_memory;
pub use assessment::{
    AssessedState, AssessmentOrigin, AssessmentProvenance, RememberedResident, TransferMemoryTraits,
};
pub(crate) use assessment::{AssessmentKind, WorldSetAssessment, WorldSetAssessmentReceipt};
pub use h1::{
    EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot, ProjectedEvent, Projection,
    RetainedBlock, H1_REVISION, H1_SELECTION,
};
use uuid::Uuid;

/// Transfer metadata describes provenance. It does not grant write access.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidentOrigin {
    pub store_id: Uuid,
    pub world_id: Uuid,
    pub place_id: Option<Uuid>,
    pub resident_id: Uuid,
}

impl ResidentOrigin {
    pub(crate) fn validate(&self) -> Result<(), mederium_domain::Error> {
        if [self.store_id, self.world_id, self.resident_id]
            .iter()
            .any(Uuid::is_nil)
            || self.place_id.is_some_and(|id| id.is_nil())
        {
            return Err(mederium_domain::Error::InvalidInput);
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct ResidentDefinition {
    pub name: String,
    pub soul: String,
    pub icon_data_url: Option<String>,
}

/// The Native codec constructs this from a validated definition package.
pub struct DefinitionPackage {
    pub origin: ResidentOrigin,
    pub package_id: Uuid,
    pub fingerprint: [u8; 32],
    pub definition: ResidentDefinition,
}

/// Destination selected and confirmed through Native, independent of the file.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DestinationGuard {
    pub world_id: String,
    pub world_revision: i64,
    pub place_id: String,
    pub place_revision: i64,
}

/// A remembered file always creates an independent copy in the receiving store.
pub struct RememberedPackage {
    pub origin: ResidentOrigin,
    pub package_id: Uuid,
    pub fingerprint: [u8; 32],
    pub resident: RememberedResident,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceGuard {
    pub scope: DestinationGuard,
    pub resident_id: String,
    pub resident_revision: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum LocalTransferKind {
    Relocate,
    Copy,
    Move,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalTransferReceipt {
    pub operation_id: Uuid,
    pub world_id: String,
    pub place_id: String,
    pub resident_id: String,
    pub source_retired: bool,
}

pub struct CapturedRemembered {
    pub origin: ResidentOrigin,
    pub resident: RememberedResident,
    /// Binds versions checked at capture. The source must check it again before retirement.
    pub state_stamp: [u8; 32],
}

#[derive(Clone, Copy)]
pub enum PackageCopy {
    Existing,
    /// The user confirmed another copy after seeing this prior acceptance.
    Additional(Uuid),
}

#[derive(Debug, PartialEq, Eq)]
pub struct AcceptanceReceipt {
    pub acceptance_id: Uuid,
    pub store_id: Uuid,
    pub world_id: Option<String>,
    pub place_id: Option<String>,
    pub resident_id: String,
    pub world_name: Option<String>,
    pub place_name: Option<String>,
    pub deleted: bool,
}

#[cfg(test)]
mod h1_tests;

#[cfg(test)]
mod assessment_tests;

/// Shared, already decoded resident intake used by explicit local import.
pub enum ResidentIntake<'a> {
    Definition(&'a DefinitionPackage),
    Remembered(&'a RememberedPackage),
    WithInitial(&'a initial_memory::Package),
}
