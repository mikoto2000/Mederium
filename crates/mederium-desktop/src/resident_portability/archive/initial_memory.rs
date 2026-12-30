//! Isolated format candidate. Native resident-file dispatch still supports v1 and v2.
use super::*;
use crate::{
    generation2::world_set_storage::initial_memory::{InitialMemory, InitialMemoryOrigin},
    resident_portability::{remembered::source_for_capture, traits::encode_traits},
    resident_transfer::{
        initial_memory::{Captured, Package, Placement},
        RememberedPackage, RememberedResident,
    },
};
use uuid::Uuid;

const VERSION: u32 = 3;
const SCOPE: &str = "memory-with-initial-memory";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    format: String,
    format_version: u32,
    scope: String,
    package_id: String,
    name: String,
    files: Vec<Entry>,
    intent: MemoryIntent,
    source: Source,
    initial: Initial,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Initial {
    origin: InitialMemoryOrigin,
    slot: usize,
    start: usize,
    bytes: usize,
}

pub(crate) fn encode(id: Uuid, capture: &Captured) -> Result<Zeroizing<Vec<u8>>, Error> {
    let resident = &capture.base.resident;
    let definition = Definition::from_data_url(
        &resident.definition.name,
        &resident.definition.soul,
        resident.definition.icon_data_url.as_deref(),
    )?;
    validate_definition(&definition.name, &definition.soul)?;
    let source = source_for_capture(&capture.base)?;
    let memory = MemoryEntries::from_h1_with_initial(
        encode_traits(&resident.assessment, &definition.soul)?,
        &resident.memory,
        resident.assessment.long_capacity,
    )?;
    let (body, start) = capture
        .initial
        .compose(&resident.memory, resident.assessment.long_capacity)?;
    let body = Zeroizing::new(body);
    let icon = definition
        .icon_png
        .as_deref()
        .map(normalize_icon)
        .transpose()?;
    let mut files = memory_files(&definition, &icon, &memory);
    files.push((LONG, body.as_bytes()));
    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: VERSION,
        scope: SCOPE.into(),
        package_id: id.to_string(),
        name: definition.name.clone(),
        files: manifest_entries(&files)?,
        intent: MemoryIntent::Copy,
        source,
        initial: Initial {
            origin: capture.initial.seed.origin().clone(),
            slot: capture.initial.slot,
            start,
            bytes: capture.initial.seed.body().len(),
        },
    };
    let manifest = Zeroizing::new(serde_json::to_vec(&manifest).map_err(invalid)?);
    let bytes = write_zip(&manifest, &files, true)?;
    decode(&bytes)?;
    Ok(bytes)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Package, Error> {
    let mut files = read_zip(bytes, true)?;
    let manifest = take(&mut files, MANIFEST)?;
    let meta: Manifest = serde_json::from_slice(&manifest).map_err(invalid)?;
    checked_entries(
        &files,
        &meta.files,
        &meta.package_id,
        &meta.format,
        meta.format_version,
        VERSION,
    )?;
    if meta.scope != SCOPE {
        return Err(Error::InvalidInput);
    }
    meta.source.validate()?;
    let definition = take_definition(&mut files, meta.name)?;
    let mut memory = take_memory(&mut files)?;
    let complete = memory.long.take().ok_or(Error::InvalidInput)?;
    let body = std::str::from_utf8(&complete).map_err(invalid)?;
    let Initial {
        origin,
        slot,
        start,
        bytes,
    } = meta.initial;
    let end = start.checked_add(bytes).ok_or(Error::InvalidInput)?;
    let seed = body.get(start..end).ok_or(Error::InvalidInput)?;
    let initial = Placement {
        seed: InitialMemory::from_portable(origin, seed.to_owned())?,
        slot,
    };
    let mut left = &body[..start];
    let mut right = &body[end..];
    if right.is_empty() {
        if !left.is_empty() {
            left = left.strip_suffix('\n').ok_or(Error::InvalidInput)?;
        }
    } else {
        right = right.strip_prefix('\n').ok_or(Error::InvalidInput)?;
    }
    if !left.is_empty() || !right.is_empty() {
        memory.long = Some(Zeroizing::new([left.as_bytes(), right.as_bytes()].concat()));
    }
    let assessment = memory.decode_traits(&definition.soul)?;
    let experience = memory.decode_h1_with_initial(assessment.long_capacity)?;
    if initial.compose(&experience, assessment.long_capacity)? != (body.to_owned(), start) {
        return Err(Error::Conflict);
    }
    let source = meta.source;
    let base = DefinitionPackage {
        id: meta.package_id,
        manifest_digest: sha256(&manifest),
        origin: DefinitionOrigin {
            source_store_id: source.source_store_id,
            source_world_id: source.source_world_id,
            source_place_id: Some(source.source_place_id),
            source_resident_id: source.source_resident_id,
        },
        definition,
    }
    .into_shared()?;
    Package::checked(
        RememberedPackage {
            origin: base.origin,
            package_id: base.package_id,
            fingerprint: base.fingerprint,
            resident: RememberedResident {
                definition: base.definition,
                assessment,
                memory: experience,
            },
        },
        initial,
    )
}

pub(crate) fn assert_rejects_invalid_metadata(bytes: &[u8]) {
    let mut files = read_zip(bytes, true).unwrap();
    let original = take(&mut files, MANIFEST).unwrap();
    let files: Vec<_> = files
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_slice()))
        .collect();
    for change in [
        |manifest: &mut Manifest| manifest.format_version = 4,
        |manifest: &mut Manifest| manifest.initial.slot = usize::MAX,
        |manifest: &mut Manifest| manifest.initial.start = usize::MAX,
        |manifest: &mut Manifest| manifest.initial.bytes -= 1,
        |manifest: &mut Manifest| {
            manifest
                .files
                .iter_mut()
                .find(|file| file.path == LONG)
                .unwrap()
                .sha256 = "0".repeat(64)
        },
    ] {
        let mut manifest: Manifest = serde_json::from_slice(&original).unwrap();
        change(&mut manifest);
        let manifest = Zeroizing::new(serde_json::to_vec(&manifest).unwrap());
        let invalid = write_zip(&manifest, &files, true).unwrap();
        assert!(decode(&invalid).is_err());
    }
}
