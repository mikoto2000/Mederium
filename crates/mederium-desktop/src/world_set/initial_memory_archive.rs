//! Isolated proposal for the world-set archive with initial long-term memory.
//! A decoded archive has its own type. The definitions-only acceptance path
//! cannot receive it or accidentally discard the memory bodies.
use super::*;
use mederium_domain::memory::MemoryUnits;

const INITIAL_MEMORY: ArchiveFormat = ArchiveFormat {
    version: 2,
    scope: "definitions-with-initial-memory",
    entry_limit: initial_memory_entry_limit,
    max_entries: 3 + PLACE_LIMIT + 3 * RESIDENT_LIMIT,
    longest_path: "residents/00000000-0000-0000-0000-000000000000/MEMORY.txt".len(),
};
const MEMORY_DIRECTORY: &str = "residents/";
const MEMORY_FILE: &str = "/MEMORY.txt";

pub(crate) struct Decoded {
    package: Package,
    bodies: BTreeMap<String, String>,
    fingerprint: String,
}

impl Decoded {
    pub(crate) fn package(&self) -> &Package {
        &self.package
    }

    pub(crate) fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub(crate) fn body(&self, resident_key: &str) -> Option<&str> {
        self.bodies.get(resident_key).map(String::as_str)
    }
}

fn initial_memory_entry_limit(path: &str) -> Option<usize> {
    if path
        .strip_prefix(MEMORY_DIRECTORY)
        .and_then(|path| path.strip_suffix(MEMORY_FILE))
        .is_some_and(canonical_key)
    {
        return Some(BODY_LIMIT);
    }
    entry_limit(path)
}

fn memory_path(key: &str) -> String {
    format!("{MEMORY_DIRECTORY}{key}{MEMORY_FILE}")
}

fn validate_bodies(package: &Package, bodies: &BTreeMap<String, String>) -> Result<(), Error> {
    if bodies.is_empty() || bodies.len() > package.metadata.residents.len() {
        return Err(Error::InvalidInput);
    }
    let residents: BTreeMap<_, _> = package
        .metadata
        .residents
        .iter()
        .map(|resident| (&resident.resident_key, &resident.initial_profile.memory))
        .collect();
    for (key, body) in bodies {
        let profile = residents.get(key).ok_or(Error::InvalidInput)?;
        let level = match profile {
            MemoryCapacity::Provisional => MemoryLevel::try_from(PROVISIONAL_MEMORY_LEVEL)?,
            MemoryCapacity::Assessed { long, .. } => long.valid_level()?,
        };
        if body.trim().is_empty() {
            return Err(Error::InvalidInput);
        }
        if !MemoryUnits::from_text(body).fits_within(level.long_capacity()) {
            return Err(Error::MemoryCapacityExceeded);
        }
    }
    Ok(())
}

pub(crate) fn encode(
    package: &Package,
    bodies: &BTreeMap<String, String>,
) -> Result<Vec<u8>, Error> {
    let mut files = definition_entries(package)?;
    validate_bodies(package, bodies)?;
    files.extend(
        bodies
            .iter()
            .map(|(key, text)| (memory_path(key), text.as_bytes().to_vec())),
    );
    encode_archive(&package.id, files, &INITIAL_MEMORY)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, Error> {
    let (id, digests, mut files) = checked_entries(bytes, &INITIAL_MEMORY)?;
    let package = take_definitions(id, &mut files)?;
    let mut bodies = BTreeMap::new();
    for resident in &package.metadata.residents {
        let key = &resident.resident_key;
        if let Some(bytes) = files.remove(&memory_path(key)) {
            bodies.insert(key.clone(), String::from_utf8(bytes).map_err(invalid)?);
        }
    }
    if !files.is_empty() {
        return Err(Error::InvalidInput);
    }
    validate_bodies(&package, &bodies)?;
    let fingerprint = sha256(
        &serde_json::to_vec(&(
            FORMAT,
            INITIAL_MEMORY.version,
            INITIAL_MEMORY.scope,
            digests,
        ))
        .map_err(invalid)?,
    );
    Ok(Decoded {
        package,
        bodies,
        fingerprint,
    })
}

#[test]
fn checked_archive_rejects_invalid_body_bytes_references_capacity_and_version() {
    let package = super::tests::fixture();
    let memory = memory_path(&package.metadata.residents[0].resident_key);
    let unknown = memory_path(&super::tests::fixture_id(46).to_string());
    for (path, bytes, error) in [
        (
            unknown,
            b"synthetic orphan body".to_vec(),
            Error::InvalidInput,
        ),
        (memory.clone(), vec![0xff], Error::InvalidInput),
        (memory.clone(), vec![b' '; 1], Error::InvalidInput),
        (
            memory.clone(),
            vec![b'x'; 24_001],
            Error::MemoryCapacityExceeded,
        ),
    ] {
        // Rebuild the manifest so that the test reaches semantic checks.
        let mut files = definition_entries(&package).unwrap();
        files.insert(path, bytes);
        let zip = encode_archive(&package.id, files, &INITIAL_MEMORY).unwrap();
        assert!(matches!(decode(&zip), Err(actual) if actual == error));
    }

    let mut files = definition_entries(&package).unwrap();
    files.insert(memory.clone(), b"synthetic original".to_vec());
    let bytes = encode_archive(&package.id, files, &INITIAL_MEMORY).unwrap();
    let first = decode(&bytes).unwrap();
    let original = read_zip(&bytes, &INITIAL_MEMORY).unwrap();
    let mut modified = original.clone();
    modified.get_mut(&memory).unwrap()[0] = b'S';
    let zip = write_zip(&modified, &INITIAL_MEMORY).unwrap();
    assert!(decode(&zip).is_err());

    modified.remove(MANIFEST);
    let updated = encode_archive(&package.id, modified, &INITIAL_MEMORY).unwrap();
    let updated = decode(&updated).unwrap();
    assert_eq!(first.package.id, updated.package.id);
    assert_ne!(first.fingerprint, updated.fingerprint);

    for (version, scope) in [
        (1, INITIAL_MEMORY.scope),
        (2, SCOPE),
        (99, INITIAL_MEMORY.scope),
    ] {
        let mut modified = original.clone();
        let mut manifest: Manifest = serde_json::from_slice(&modified[MANIFEST]).unwrap();
        manifest.format_version = version;
        manifest.scope = scope.into();
        modified.insert(MANIFEST.into(), serde_json::to_vec(&manifest).unwrap());
        let zip = write_zip(&modified, &INITIAL_MEMORY).unwrap();
        assert!(decode(&zip).is_err());
    }
}
