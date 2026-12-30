//! Resident copy ZIPs that carry initial memory or a world-set assessment receipt.
use super::*;
use crate::{
    generation2::initial_memory_storage::{InitialMemory, InitialMemoryOrigin},
    resident_transfer::{
        initial_memory::{Package, Placement},
        RememberedPackage, RememberedResident,
    },
};
#[cfg(any(test, all(windows, feature = "app-shell")))]
use crate::{
    resident_portability::{remembered::source_for_capture, traits::encode_traits_v3},
    resident_transfer::initial_memory::Captured,
};
#[cfg(any(test, all(windows, feature = "app-shell")))]
use uuid::Uuid;

const VERSION: u32 = 3;
const SCOPE: &str = "memory-with-initial-memory";
const ASSESSMENT_SCOPE: &str = "memory-with-world-set-assessment";

pub(super) fn matches_manifest(scope: &str, version: u32) -> bool {
    version == VERSION && matches!(scope, SCOPE | ASSESSMENT_SCOPE)
}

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
    #[serde(skip_serializing_if = "Option::is_none")]
    initial: Option<Initial>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Initial {
    origin: InitialMemoryOrigin,
    slot: usize,
    start: usize,
    bytes: usize,
}

#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(crate) fn encode(id: Uuid, capture: &Captured) -> Result<Zeroizing<Vec<u8>>, Error> {
    let resident = &capture.base.resident;
    let definition = Definition::from_data_url(
        &resident.definition.name,
        &resident.definition.soul,
        resident.definition.icon_data_url.as_deref(),
    )?;
    validate_definition(&definition.name, &definition.soul)?;
    let source = source_for_capture(&capture.base)?;
    let traits = encode_traits_v3(&resident.assessment, &definition.soul)?;
    let capacity = resident.assessment.long_capacity;
    let (memory, initial, complete) = if let Some(initial) = &capture.initial {
        let (body, start) = initial.compose(&resident.memory, capacity)?;
        let metadata = Initial {
            origin: initial.seed.origin().clone(),
            slot: initial.slot,
            start,
            bytes: initial.seed.body().len(),
        };
        (
            MemoryEntries::from_h1_with_initial(traits, &resident.memory, capacity)?,
            Some(metadata),
            Some(Zeroizing::new(body.into_bytes())),
        )
    } else {
        (
            MemoryEntries::from_h1(traits, &resident.memory, capacity)?,
            None,
            None,
        )
    };
    let icon = definition
        .icon_png
        .as_deref()
        .map(normalize_icon)
        .transpose()?;
    let mut files = memory_files(&definition, &icon, &memory);
    if let Some(long) = complete.as_ref().or(memory.long.as_ref()) {
        files.push((LONG, long));
    }
    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: VERSION,
        scope: if initial.is_some() {
            SCOPE
        } else {
            ASSESSMENT_SCOPE
        }
        .into(),
        package_id: id.to_string(),
        name: definition.name.clone(),
        files: manifest_entries(&files)?,
        intent: MemoryIntent::Copy,
        source,
        initial,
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
    if !matches!(
        (meta.scope.as_str(), meta.initial.is_some()),
        (SCOPE, true) | (ASSESSMENT_SCOPE, false)
    ) {
        return Err(Error::InvalidInput);
    }
    meta.source.validate()?;
    let definition = take_definition(&mut files, meta.name)?;
    let mut memory = take_memory(&mut files)?;
    let assessment = memory.decode_traits_v3(&definition.soul)?;
    let (experience, initial) = match meta.initial {
        Some(metadata) => {
            let complete = memory.long.take().ok_or(Error::InvalidInput)?;
            let body = std::str::from_utf8(&complete).map_err(invalid)?;
            let declared_start = metadata.start;
            let initial = separate_initial(&mut memory, body, metadata)?;
            let experience = memory.decode_h1_with_initial(assessment.long_capacity)?;
            let (expected, start) = initial.compose(&experience, assessment.long_capacity)?;
            if expected != body || start != declared_start {
                return Err(Error::Conflict);
            }
            (experience, Some(initial))
        }
        None => (memory.decode_h1(assessment.long_capacity)?, None),
    };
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

fn separate_initial(
    memory: &mut MemoryEntries,
    body: &str,
    metadata: Initial,
) -> Result<Placement, Error> {
    let Initial {
        origin,
        slot,
        start,
        bytes,
    } = metadata;
    let end = start.checked_add(bytes).ok_or(Error::InvalidInput)?;
    let seed = body.get(start..end).ok_or(Error::InvalidInput)?;
    let (mut left, mut right) = (&body[..start], &body[end..]);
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
    Ok(Placement {
        seed: InitialMemory::from_portable(origin, seed.to_owned())?,
        slot,
    })
}

#[cfg(test)]
pub(crate) fn assert_rejects_invalid_metadata(bytes: &[u8]) {
    let mut files = read_zip(bytes, true).unwrap();
    let original = take(&mut files, MANIFEST).unwrap();
    let files: Vec<_> = files
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_slice()))
        .collect();
    for change in [
        |manifest: &mut Manifest| manifest.format_version = 4,
        |manifest: &mut Manifest| manifest.initial.as_mut().unwrap().slot = usize::MAX,
        |manifest: &mut Manifest| manifest.initial.as_mut().unwrap().start = usize::MAX,
        |manifest: &mut Manifest| manifest.initial.as_mut().unwrap().bytes -= 1,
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
