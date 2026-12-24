use super::{
    format_sha256,
    protection::{decode_memory, encode_memory},
    traits::encode_traits,
    Definition, MemoryEntries, Passphrase, Source,
};
use crate::resident_transfer::{
    CapturedRemembered, DefinitionPackage, RememberedPackage, RememberedResident,
};
use mederium_domain::Error;
use uuid::Uuid;

pub struct RememberedFile {
    pub package: RememberedPackage,
    pub source: Source,
}

/// An export serializes a read-only capture as a copy. It creates no source-side operation.
pub fn encode_captured_remembered(
    package_id: Uuid,
    captured: &CapturedRemembered,
    passphrase: Passphrase,
) -> Result<Vec<u8>, Error> {
    let origin = &captured.origin;
    let source = Source {
        source_store_id: origin.store_id.to_string(),
        source_world_id: origin.world_id.to_string(),
        source_place_id: origin.place_id.ok_or(Error::InvalidInput)?.to_string(),
        source_resident_id: origin.resident_id.to_string(),
        source_snapshot_revision: format_sha256(&captured.state_stamp),
        snapshot_version: 1,
    };
    let resident = &captured.resident;
    let definition = Definition::from_data_url(
        &resident.definition.name,
        &resident.definition.soul,
        resident.definition.icon_data_url.as_deref(),
    )?;
    let traits = encode_traits(&resident.assessment, &definition.soul)?;
    let memory =
        MemoryEntries::from_h1(traits, &resident.memory, resident.assessment.long_capacity)?;
    encode_memory(
        &package_id.to_string(),
        &definition,
        &source,
        &memory,
        passphrase,
    )
}

/// Private wire data is validated before it can become a shared snapshot.
pub fn decode_remembered(bytes: &[u8], passphrase: Passphrase) -> Result<RememberedFile, Error> {
    let file = decode_memory(bytes, passphrase)?;
    let assessment = file.memory.decode_traits(&file.package.definition().soul)?;
    let memory = file.memory.decode_h1(assessment.long_capacity)?;
    let DefinitionPackage {
        package_id,
        fingerprint,
        definition,
        origin,
    } = file.package.into_shared()?;
    let resident = RememberedResident {
        definition,
        assessment,
        memory,
    };
    Ok(RememberedFile {
        package: RememberedPackage {
            origin,
            package_id,
            fingerprint,
            resident,
        },
        source: file.source,
    })
}
