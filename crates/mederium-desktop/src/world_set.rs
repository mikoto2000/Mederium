//! Platform-neutral validation for portable world sets.
#[cfg(test)]
pub(crate) mod initial_memory_archive;
#[cfg(test)]
#[path = "world_set/legacy_native.rs"]
pub(crate) mod legacy_native;
pub(crate) mod native;
mod samples;
pub(crate) mod v3;
#[cfg(test)]
#[path = "world_set/v3_tests.rs"]
mod v3_tests;
use crate::memory_trait_contract::{self, Axis, Basis};
use crate::resident_portability::{normalize_definition_icon, validate_definition};
#[cfg(test)]
use mederium_domain::configuration::{Definition, World, WorldId};
use mederium_domain::{
    memory::{MemoryLevel, MEMORY_CAPACITY_TABLE_VERSION},
    resources::energy::StaminaLevel,
    Error,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    io::{Cursor, Read, Write},
};
use uuid::Uuid;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub(crate) const FILE_LIMIT: usize = 128 * 1024 * 1024;
const JSON_LIMIT: usize = 512 * 1024;
pub(crate) const BODY_LIMIT: usize = 1024 * 1024;
const ICON_LIMIT: usize = 128 * 1024;
#[cfg(test)]
const ENTRY_LIMIT: usize = 640;
pub(crate) const PLACE_LIMIT: usize = 64;
pub(crate) const RESIDENT_LIMIT: usize = 256;
pub(crate) const PROVISIONAL_MEMORY_LEVEL: u8 = 3;
const FORMAT: &str = "mederium-world-set";
#[cfg(test)]
const VERSION: u32 = 1;
#[cfg(test)]
const SCOPE: &str = "definitions";
const MANIFEST: &str = "manifest.json";
#[cfg(test)]
const WORLD_METADATA: &str = "world.json";
#[cfg(test)]
const WORLD: &str = "WORLD.txt";
#[cfg(test)]
const LONGEST_PATH: usize = "residents/00000000-0000-0000-0000-000000000000/SOUL.txt".len();

struct ArchiveFormat {
    version: u32,
    scope: &'static str,
    entry_limit: fn(&str) -> Option<usize>,
    max_entries: usize,
    longest_path: usize,
}

#[cfg(test)]
const DEFINITIONS: ArchiveFormat = ArchiveFormat {
    version: VERSION,
    scope: SCOPE,
    entry_limit,
    max_entries: ENTRY_LIMIT,
    longest_path: LONGEST_PATH,
};

#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Package {
    pub id: String,
    pub metadata: Metadata,
    pub world: String,
    pub places: Vec<String>,
    pub residents: Vec<ResidentBody>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ResidentBody {
    pub soul: String,
    pub icon: Option<Vec<u8>>,
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Metadata {
    pub name: String,
    pub interval_seconds: u32,
    pub initial_place_key: String,
    pub places: Vec<Place>,
    pub residents: Vec<Resident>,
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Place {
    pub place_key: String,
    pub name: String,
}

#[cfg(test)]
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Resident {
    pub resident_key: String,
    pub name: String,
    pub place_key: String,
    pub has_icon: bool,
    pub initial_profile: InitialProfile,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct InitialProfile {
    pub stamina: Stamina,
    pub memory: MemoryCapacity,
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum Stamina {
    Unassessed,
    Assessed {
        level: u8,
        capacity: String,
        evaluation_version: String,
        policy_version: u32,
        soul_sha256: String,
    },
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum MemoryCapacity {
    Provisional,
    Assessed {
        short: TraitAxis,
        long: TraitAxis,
        evaluation_version: String,
        table_version: String,
        soul_sha256: String,
    },
}

#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TraitAxis {
    pub level: u8,
    pub basis: Basis,
    pub capacity: String,
}

impl InitialProfile {
    pub(crate) fn validate(&self, soul: &str) -> Result<(), Error> {
        let soul_hash = sha256(soul.as_bytes());
        if let Stamina::Assessed {
            level,
            capacity,
            evaluation_version,
            policy_version,
            soul_sha256,
        } = &self.stamina
        {
            if *soul_sha256 != soul_hash
                || evaluation_version != crate::stamina_contract::VERSION
                || *policy_version != 1
                || *capacity != StaminaLevel::new(*level)?.capacity().to_string()
                || (soul.trim().is_empty() && *level != 3)
            {
                return Err(Error::InvalidInput);
            }
        }
        if let MemoryCapacity::Assessed {
            short,
            long,
            evaluation_version,
            table_version,
            soul_sha256,
        } = &self.memory
        {
            let short_level = short.valid_level()?;
            let long_level = long.valid_level()?;
            if *soul_sha256 != soul_hash
                || !matches!(
                    evaluation_version.as_str(),
                    memory_trait_contract::VERSION | memory_trait_contract::RESPONSE_SCHEMA_VERSION
                )
                || table_version != MEMORY_CAPACITY_TABLE_VERSION
                || short.capacity != short_level.short_capacity().get().to_string()
                || long.capacity != long_level.long_capacity().get().to_string()
            {
                return Err(Error::InvalidInput);
            }
        }
        Ok(())
    }
}

impl TraitAxis {
    fn valid_level(&self) -> Result<MemoryLevel, Error> {
        let level = MemoryLevel::try_from(self.level)?;
        Axis {
            level,
            basis: self.basis,
        }
        .validate()?;
        Ok(level)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    format: String,
    format_version: u32,
    scope: String,
    package_id: String,
    files: Vec<Entry>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    path: String,
    bytes: usize,
    sha256: String,
    record_count: NullCount,
}

#[derive(Deserialize, Serialize)]
struct NullCount(());

#[cfg(test)]
#[derive(Debug)]
pub(crate) struct CheckedPackage {
    pub package: Package,
    pub fingerprint: String,
}

#[cfg(test)]
impl Package {
    fn validate(&self) -> Result<(), Error> {
        if !canonical_key(&self.id)
            || self.metadata.places.len() != self.places.len()
            || self.metadata.residents.len() != self.residents.len()
        {
            return Err(Error::InvalidInput);
        }
        self.metadata.validate()?;
        World {
            // The domain validator requires a local v4 ID. Archive keys are
            // canonical UUID references and are replaced during acceptance.
            id: WorldId::parse("00000000-0000-4000-8000-000000000001")?,
            definition: Definition {
                name: self.metadata.name.clone(),
                markdown: String::new(),
                revision: 0,
            },
            interval_seconds: self.metadata.interval_seconds,
        }
        .validate()?;
        for place in &self.metadata.places {
            Definition {
                name: place.name.clone(),
                markdown: String::new(),
                revision: 0,
            }
            .validate()?;
        }
        for (resident, body) in self.metadata.residents.iter().zip(&self.residents) {
            validate_definition(&resident.name, &body.soul)?;
            if resident.has_icon != body.icon.is_some() {
                return Err(Error::InvalidInput);
            }
            resident.initial_profile.validate(&body.soul)?;
        }
        Ok(())
    }
}

#[cfg(test)]
impl Metadata {
    fn validate(&self) -> Result<(), Error> {
        if !(1..=PLACE_LIMIT).contains(&self.places.len()) || self.residents.len() > RESIDENT_LIMIT
        {
            return Err(Error::InvalidInput);
        }
        let mut places = HashSet::new();
        for place in &self.places {
            if !canonical_key(&place.place_key) || !places.insert(place.place_key.as_str()) {
                return Err(Error::InvalidInput);
            }
        }
        if !places.contains(self.initial_place_key.as_str()) {
            return Err(Error::InvalidInput);
        }
        let mut residents = HashSet::new();
        for resident in &self.residents {
            if !canonical_key(&resident.resident_key)
                || places.contains(resident.resident_key.as_str())
                || !residents.insert(resident.resident_key.as_str())
                || !places.contains(resident.place_key.as_str())
            {
                return Err(Error::InvalidInput);
            }
        }
        Ok(())
    }
}

fn canonical_key(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|key| key.to_string() == value)
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invalid(_: impl std::fmt::Display) -> Error {
    Error::InvalidInput
}

#[cfg(test)]
fn entry_limit(path: &str) -> Option<usize> {
    match path {
        MANIFEST | WORLD_METADATA => Some(JSON_LIMIT),
        WORLD => Some(BODY_LIMIT),
        _ => {
            let (dir, rest) = path.split_once('/')?;
            let (key, name) = rest.split_once('/')?;
            if !canonical_key(key) {
                return None;
            }
            match (dir, name) {
                ("places", "PLACE.txt") | ("residents", "SOUL.txt") => Some(BODY_LIMIT),
                ("residents", "icon.png") => Some(ICON_LIMIT),
                _ => None,
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn encode(package: &Package) -> Result<Vec<u8>, Error> {
    encode_archive(&package.id, definition_entries(package)?, &DEFINITIONS)
}

#[cfg(test)]
fn definition_entries(package: &Package) -> Result<Files, Error> {
    package.validate()?;
    let metadata = serde_json::to_vec(&package.metadata).map_err(invalid)?;
    let mut files = BTreeMap::from([
        (WORLD_METADATA.to_string(), metadata),
        (WORLD.to_string(), package.world.as_bytes().to_vec()),
    ]);
    for (place, text) in package.metadata.places.iter().zip(&package.places) {
        files.insert(
            format!("places/{}/PLACE.txt", place.place_key),
            text.as_bytes().to_vec(),
        );
    }
    for (resident, body) in package.metadata.residents.iter().zip(&package.residents) {
        let prefix = format!("residents/{}", resident.resident_key);
        files.insert(format!("{prefix}/SOUL.txt"), body.soul.as_bytes().to_vec());
        if let Some(icon) = &body.icon {
            files.insert(
                format!("{prefix}/icon.png"),
                normalize_definition_icon(icon)?,
            );
        }
    }
    Ok(files)
}

fn encode_archive(id: &str, mut files: Files, format: &ArchiveFormat) -> Result<Vec<u8>, Error> {
    let manifest = Manifest {
        format: FORMAT.into(),
        format_version: format.version,
        scope: format.scope.into(),
        package_id: id.to_owned(),
        files: files
            .iter()
            .map(|(path, contents)| Entry {
                path: path.clone(),
                bytes: contents.len(),
                sha256: sha256(contents),
                record_count: NullCount(()),
            })
            .collect(),
    };
    files.insert(
        MANIFEST.into(),
        serde_json::to_vec(&manifest).map_err(invalid)?,
    );
    write_zip(&files, format)
}

fn write_zip(files: &Files, format: &ArchiveFormat) -> Result<Vec<u8>, Error> {
    let size = files.iter().try_fold(22, |size, (path, data)| {
        if data.len() > (format.entry_limit)(path).ok_or(Error::InvalidInput)? {
            return Err(Error::InvalidInput);
        }
        Ok(size + 76 + 2 * path.len() + data.len())
    })?;
    if files.len() > format.max_entries || size > FILE_LIMIT {
        return Err(Error::InvalidInput);
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::with_capacity(size)));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o600);
    for (path, data) in files {
        zip.start_file(path, options).map_err(invalid)?;
        zip.write_all(data).map_err(invalid)?;
    }
    let bytes = zip.finish().map_err(invalid)?.into_inner();
    if bytes.len() > FILE_LIMIT {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

#[cfg(test)]
pub(crate) fn decode(bytes: &[u8]) -> Result<CheckedPackage, Error> {
    let (id, fingerprint, mut files) = checked_entries(bytes, &DEFINITIONS)?;
    let package = take_definitions(id, &mut files)?;
    if !files.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok(CheckedPackage {
        package,
        fingerprint,
    })
}

fn checked_entries(bytes: &[u8], format: &ArchiveFormat) -> Result<(String, String, Files), Error> {
    let mut files = read_zip(bytes, format)?;
    let manifest: Manifest =
        serde_json::from_slice(&take(&mut files, MANIFEST)?).map_err(invalid)?;
    if manifest.format != FORMAT
        || manifest.format_version != format.version
        || manifest.scope != format.scope
        || !canonical_key(&manifest.package_id)
        || manifest.files.len() != files.len()
    {
        return Err(Error::InvalidInput);
    }
    let mut declarations = BTreeMap::new();
    for entry in manifest.files {
        let data = files.get(&entry.path).ok_or(Error::InvalidInput)?;
        if data.len() != entry.bytes
            || sha256(data) != entry.sha256
            || declarations.insert(entry.path, entry.sha256).is_some()
        {
            return Err(Error::InvalidInput);
        }
    }
    let fingerprint = sha256(&serde_json::to_vec(&declarations).map_err(invalid)?);
    Ok((manifest.package_id, fingerprint, files))
}

#[cfg(test)]
fn take_definitions(id: String, files: &mut Files) -> Result<Package, Error> {
    let metadata: Metadata =
        serde_json::from_slice(&take(files, WORLD_METADATA)?).map_err(invalid)?;
    metadata.validate()?;
    let world = take_text(files, WORLD)?;
    let mut places = Vec::with_capacity(metadata.places.len());
    for place in &metadata.places {
        places.push(take_text(
            files,
            &format!("places/{}/PLACE.txt", place.place_key),
        )?);
    }
    let mut residents = Vec::with_capacity(metadata.residents.len());
    for resident in &metadata.residents {
        let prefix = format!("residents/{}", resident.resident_key);
        let soul = take_text(files, &format!("{prefix}/SOUL.txt"))?;
        let icon = if resident.has_icon {
            let original = take(files, &format!("{prefix}/icon.png"))?;
            Some(normalize_definition_icon(&original)?)
        } else {
            None
        };
        residents.push(ResidentBody { soul, icon });
    }
    let package = Package {
        id,
        metadata,
        world,
        places,
        residents,
    };
    package.validate()?;
    Ok(package)
}

type Files = BTreeMap<String, Vec<u8>>;

fn take(files: &mut Files, path: &str) -> Result<Vec<u8>, Error> {
    files.remove(path).ok_or(Error::InvalidInput)
}

fn take_text(files: &mut Files, path: &str) -> Result<String, Error> {
    String::from_utf8(take(files, path)?).map_err(invalid)
}

fn read_zip(bytes: &[u8], format: &ArchiveFormat) -> Result<Files, Error> {
    if !(22..=FILE_LIMIT).contains(&bytes.len()) {
        return Err(Error::InvalidInput);
    }
    let end = &bytes[bytes.len() - 22..];
    let count = usize::from(u16::from_le_bytes([end[10], end[11]]));
    let central_size = u32::from_le_bytes(end[12..16].try_into().map_err(invalid)?) as usize;
    let central_offset = u32::from_le_bytes(end[16..20].try_into().map_err(invalid)?) as usize;
    if &end[..8] != b"PK\x05\x06\0\0\0\0"
        || end[8..10] != end[10..12]
        || end[20..] != [0, 0]
        || !(3..=format.max_entries).contains(&count)
        || central_size > count * (46 + format.longest_path)
        || central_offset.checked_add(central_size + 22) != Some(bytes.len())
    {
        return Err(Error::InvalidInput);
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    if zip.len() != count
        || zip.offset() != 0
        || zip.central_directory_start() != central_offset as u64
    {
        return Err(Error::InvalidInput);
    }
    zip.validate_header_consistency().map_err(invalid)?;

    let mut files = Files::new();
    let mut ranges = Vec::with_capacity(count);
    let mut directory_size = 0;
    let mut total = 0;
    for index in 0..count {
        let entry = zip.by_index(index).map_err(invalid)?;
        let path = std::str::from_utf8(entry.name_raw())
            .map_err(invalid)?
            .to_owned();
        let start = entry.header_start();
        let data = entry.data_start().ok_or(Error::InvalidInput)?;
        let size = entry.size();
        let entry_end = data.checked_add(size).ok_or(Error::InvalidInput)?;
        let flags = bytes.get(start as usize + 6..start as usize + 8);
        if !matches!(flags, Some([0, 0] | [0, 8]))
            || entry.compression() != CompressionMethod::Stored
            || entry.encrypted()
            || entry.compressed_size() != size
            || !entry.is_file()
            || entry.is_symlink()
            || entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 != 0o100000)
            || size > (format.entry_limit)(&path).ok_or(Error::InvalidInput)? as u64
            || start.checked_add(30 + path.len() as u64) != Some(data)
            || entry_end > central_offset as u64
        {
            return Err(Error::InvalidInput);
        }
        total += size;
        if total > FILE_LIMIT as u64 {
            return Err(Error::InvalidInput);
        }
        let mut contents = Vec::with_capacity(size as usize);
        entry
            .take(size + 1)
            .read_to_end(&mut contents)
            .map_err(invalid)?;
        if contents.len() as u64 != size || files.insert(path.clone(), contents).is_some() {
            return Err(Error::InvalidInput);
        }
        ranges.push((start, entry_end));
        directory_size += 46 + path.len();
    }
    ranges.sort_unstable();
    let mut cursor = 0;
    for (start, end) in ranges {
        if start != cursor {
            return Err(Error::InvalidInput);
        }
        cursor = end;
    }
    if cursor != central_offset as u64 || directory_size != central_size {
        return Err(Error::InvalidInput);
    }
    Ok(files)
}

#[cfg(test)]
#[path = "world_set_tests.rs"]
mod tests;

pub(crate) fn format_hint(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"age-encryption.org/v1\n-> scrypt ") {
        return Some("UnsupportedResidentFile");
    }
    let header = read_header(bytes)?;
    match (
        header.format.as_str(),
        header.format_version,
        header.scope.as_str(),
    ) {
        ("mederium-resident", 1, "definition") if bytes.len() <= 2 * 1024 * 1024 => {
            Some("LegacyResidentZip")
        }
        ("mederium-resident", 2, "memory")
        | (
            "mederium-resident",
            3,
            "memory-with-initial-memory" | "memory-with-world-set-assessment",
        ) if bytes.len() <= 12 * 1024 * 1024 => Some("LegacyResidentZip"),
        ("mederium-resident", _, _) => Some("UnsupportedResidentFile"),
        (FORMAT, version, scope)
            if version == v3::CURRENT.version && scope == v3::CURRENT.scope =>
        {
            None
        }
        _ => Some("UnsupportedWorldSet"),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    format: String,
    format_version: u32,
    scope: String,
}

#[cfg(test)]
impl Header {
    fn is_initial_memory(&self) -> bool {
        let version = &initial_memory_archive::INITIAL_MEMORY;
        self.format == FORMAT
            && self.format_version == version.version
            && self.scope == version.scope
    }
}

fn read_header(bytes: &[u8]) -> Option<Header> {
    // Inspect only the bounded manifest. No schema or contents from another
    // file kind are accepted by this entry point.
    let end = bytes.get(bytes.len().checked_sub(22)?..)?;
    let count = usize::from(u16::from_le_bytes(end[10..12].try_into().ok()?));
    let central_size = u32::from_le_bytes(end[12..16].try_into().ok()?) as usize;
    let central_offset = u32::from_le_bytes(end[16..20].try_into().ok()?) as usize;
    if bytes.len() > FILE_LIMIT
        || &end[..8] != b"PK\x05\x06\0\0\0\0"
        || !(1..=v3::CURRENT.max_entries).contains(&count)
        || central_size > count * (46 + v3::CURRENT.longest_path)
        || central_offset.checked_add(central_size + 22) != Some(bytes.len())
    {
        return None;
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut manifest = zip.by_name(MANIFEST).ok()?;
    if manifest.size() > JSON_LIMIT as u64
        || manifest.compression() != CompressionMethod::Stored
        || manifest.encrypted()
    {
        return None;
    }
    let mut contents = Vec::new();
    manifest
        .by_ref()
        .take(JSON_LIMIT as u64 + 1)
        .read_to_end(&mut contents)
        .ok()?;
    serde_json::from_slice(&contents).ok()
}
#[cfg(test)]
#[path = "world_set_native_tests.rs"]
mod native_tests;
