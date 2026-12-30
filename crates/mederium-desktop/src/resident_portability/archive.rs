use super::{
    invalid, sha256, valid_revision, valid_sha256, valid_uuid, DEFINITION_LIMIT, MEMORY_LIMIT,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};
use zeroize::Zeroizing;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub(crate) mod initial_memory;

const FORMAT: &str = "mederium-resident";
const MANIFEST: &str = "manifest.json";
const SOUL: &str = "SOUL.txt";
const ICON: &str = "icon.png";
const TRAITS: &str = "traits.json";
const INDEX: &str = "memory/index.json";
const SHORT: &str = "memory/short.jsonl";
const H1: &str = "memory/h1.jsonl";
const LONG: &str = "memory/long.txt";
const KIB: usize = 1024;
const MAX_LINE: usize = 256 * KIB;
const MAX_LINES: usize = 16_384;
const DEFINITION_VERSION: u32 = 1;
const MEMORY_VERSION: u32 = 2;

#[derive(PartialEq, Eq, Debug)]
pub struct Definition {
    pub name: String,
    pub soul: String,
    pub icon_png: Option<Vec<u8>>,
}

impl Definition {
    pub fn icon_data_url(&self) -> Option<String> {
        self.icon_png.as_deref().map(icon_data_url)
    }

    pub fn from_agent(agent: &crate::catalog::AgentDto) -> Result<Self, Error> {
        Self::from_data_url(&agent.name, &agent.markdown, agent.icon_data_url.as_deref())
    }

    pub(crate) fn from_data_url(name: &str, soul: &str, icon: Option<&str>) -> Result<Self, Error> {
        let icon_png = icon
            .map(|url| {
                let encoded = url
                    .strip_prefix("data:image/png;base64,")
                    .ok_or(Error::InvalidInput)?;
                STANDARD.decode(encoded).map_err(invalid)
            })
            .transpose()?;
        Ok(Self {
            name: name.into(),
            soul: soul.into(),
            icon_png,
        })
    }
}

fn icon_data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

pub(crate) fn normalize_icon(png: &[u8]) -> Result<Vec<u8>, Error> {
    if png.len() > 128 * KIB {
        return Err(Error::InvalidInput);
    }
    let decoder = png::Decoder::new_with_limits(Cursor::new(png), png::Limits { bytes: 256 * KIB });
    let reader = decoder.read_info().map_err(invalid)?;
    if (reader.info().width, reader.info().height) != (128, 128) {
        return Err(Error::InvalidInput);
    }
    let url = crate::avatar::normalize(Some(icon_data_url(png)))?.ok_or(Error::InvalidInput)?;
    let encoded = url
        .strip_prefix("data:image/png;base64,")
        .ok_or(Error::InvalidInput)?;
    STANDARD.decode(encoded).map_err(invalid)
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum MemoryIntent {
    Copy,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub source_store_id: String,
    pub source_world_id: String,
    pub source_place_id: String,
    pub source_resident_id: String,
    pub source_snapshot_revision: String,
    pub snapshot_version: u32,
}

impl Source {
    pub(super) fn validate(&self) -> Result<(), Error> {
        if ![
            &self.source_store_id,
            &self.source_world_id,
            &self.source_place_id,
            &self.source_resident_id,
        ]
        .into_iter()
        .all(|id| valid_uuid(id))
            || !valid_revision(&self.source_snapshot_revision)
            || self.snapshot_version != 1
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

/// Wire buffers only. A caller must decode these through the shared snapshot
/// validator before previewing or accepting memory. This type cannot be serialized
/// or formatted, and it clears the transport buffers when dropped.
pub struct MemoryEntries {
    pub traits: Zeroizing<Vec<u8>>,
    pub index: Zeroizing<Vec<u8>>,
    pub short: Zeroizing<Vec<u8>>,
    pub h1: Zeroizing<Vec<u8>>,
    pub long: Option<Zeroizing<Vec<u8>>>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DefinitionOrigin {
    pub source_store_id: String,
    pub source_world_id: String,
    pub source_place_id: Option<String>,
    pub source_resident_id: String,
}

impl DefinitionOrigin {
    fn validate(&self) -> Result<(), Error> {
        if [
            &self.source_store_id,
            &self.source_world_id,
            &self.source_resident_id,
        ]
        .into_iter()
        .all(|id| valid_uuid(id))
            && self.source_place_id.as_deref().is_none_or(valid_uuid)
        {
            Ok(())
        } else {
            Err(Error::InvalidInput)
        }
    }
}

pub struct DefinitionPackage {
    id: String,
    manifest_digest: String,
    origin: DefinitionOrigin,
    definition: Definition,
}

impl DefinitionPackage {
    pub fn into_shared(self) -> Result<crate::resident_transfer::DefinitionPackage, Error> {
        use crate::resident_transfer::{DefinitionPackage, ResidentDefinition, ResidentOrigin};
        use uuid::Uuid;

        let fingerprint = super::parse_sha256(&self.manifest_digest)?;
        let parse = |id: &str| Uuid::parse_str(id).map_err(invalid);
        let icon_data_url = self.definition.icon_data_url();
        Ok(DefinitionPackage {
            package_id: parse(&self.id)?,
            fingerprint,
            origin: ResidentOrigin {
                store_id: parse(&self.origin.source_store_id)?,
                world_id: parse(&self.origin.source_world_id)?,
                place_id: self
                    .origin
                    .source_place_id
                    .as_deref()
                    .map(parse)
                    .transpose()?,
                resident_id: parse(&self.origin.source_resident_id)?,
            },
            definition: ResidentDefinition {
                name: self.definition.name,
                soul: self.definition.soul,
                icon_data_url,
            },
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn manifest_digest(&self) -> &str {
        &self.manifest_digest
    }
    pub fn origin(&self) -> &DefinitionOrigin {
        &self.origin
    }
    pub fn definition(&self) -> &Definition {
        &self.definition
    }
}

pub struct MemoryPackage {
    pub package: DefinitionPackage,
    pub source: Source,
    pub memory: MemoryEntries,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DefinitionManifest {
    format: String,
    format_version: u32,
    scope: DefinitionScope,
    package_id: String,
    origin: DefinitionOrigin,
    name: String,
    files: Vec<Entry>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum DefinitionScope {
    Definition,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum MemoryScope {
    Memory,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MemoryManifest {
    format: String,
    format_version: u32,
    scope: MemoryScope,
    package_id: String,
    name: String,
    files: Vec<Entry>,
    intent: MemoryIntent,
    source_store_id: String,
    source_world_id: String,
    source_place_id: String,
    source_resident_id: String,
    source_snapshot_revision: String,
    snapshot_version: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    path: String,
    bytes: usize,
    sha256: String,
    #[serde(deserialize_with = "read_record_count")]
    record_count: RecordCount,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
struct RecordCount(Option<usize>);

fn read_record_count<'de, D: serde::Deserializer<'de>>(input: D) -> Result<RecordCount, D::Error> {
    RecordCount::deserialize(input)
}

type ArchiveFiles = BTreeMap<&'static str, Zeroizing<Vec<u8>>>;

fn file_limit(path: &str, memory: bool) -> Option<(&'static str, usize)> {
    Some(match path {
        MANIFEST => (MANIFEST, if memory { 16 } else { 8 } * KIB),
        SOUL => (SOUL, 1024 * KIB),
        ICON => (ICON, 128 * KIB),
        TRAITS if memory => (TRAITS, 16 * KIB),
        INDEX if memory => (INDEX, 256 * KIB),
        SHORT if memory => (SHORT, 8 * 1024 * KIB),
        H1 if memory => (H1, 1024 * KIB),
        LONG if memory => (LONG, 1024 * KIB),
        _ => return None,
    })
}

fn record_count(path: &str, bytes: &[u8]) -> Result<RecordCount, Error> {
    if !matches!(path, SHORT | H1) {
        return Ok(RecordCount(None));
    }
    let text = std::str::from_utf8(bytes).map_err(invalid)?;
    let mut count = 0;
    for line in text.lines() {
        if line.is_empty() || line.len() > MAX_LINE || count == MAX_LINES {
            return Err(Error::InvalidInput);
        }
        let raw = serde_json::from_str::<&serde_json::value::RawValue>(line).map_err(invalid)?;
        if !raw.get().starts_with('{') {
            return Err(Error::InvalidInput);
        }
        count += 1;
    }
    Ok(RecordCount(Some(count)))
}

fn manifest_entries(files: &[(&str, &[u8])]) -> Result<Vec<Entry>, Error> {
    files
        .iter()
        .map(|(path, data)| {
            Ok(Entry {
                path: (*path).into(),
                bytes: data.len(),
                sha256: sha256(data),
                record_count: record_count(path, data)?,
            })
        })
        .collect()
}

fn definition_files<'a>(
    definition: &'a Definition,
    icon: &'a Option<Vec<u8>>,
) -> Vec<(&'static str, &'a [u8])> {
    let mut files = vec![(SOUL, definition.soul.as_bytes())];
    if let Some(icon) = icon {
        files.push((ICON, icon));
    }
    files
}

pub(crate) fn validate_definition(name: &str, soul: &str) -> Result<(), Error> {
    if name.trim().is_empty() || name.chars().count() > 100 || soul.len() > 1024 * KIB {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn write_zip(
    manifest: &[u8],
    files: &[(&str, &[u8])],
    memory: bool,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let mut bytes = Zeroizing::new(Vec::new());
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut *bytes));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o600);
        for (path, payload) in std::iter::once((MANIFEST, manifest)).chain(files.iter().copied()) {
            let (_, limit) = file_limit(path, memory).ok_or(Error::InvalidInput)?;
            if payload.len() > limit {
                return Err(Error::InvalidInput);
            }
            writer.start_file(path, options).map_err(invalid)?;
            writer.write_all(payload).map_err(invalid)?;
        }
        writer.finish().map_err(invalid)?;
    }
    if bytes.len()
        > if memory {
            MEMORY_LIMIT
        } else {
            DEFINITION_LIMIT
        }
    {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

fn read_zip(bytes: &[u8], memory: bool) -> Result<ArchiveFiles, Error> {
    let (limit, max_entries) = if memory {
        (MEMORY_LIMIT, 8)
    } else {
        (DEFINITION_LIMIT, 3)
    };
    if bytes.len() > limit || bytes.len() < 22 {
        return Err(Error::InvalidInput);
    }
    // Only single-volume ZIP32 with an unadorned end record is emitted by v1.
    // Check the count before passing the central directory to the archive library.
    let end = &bytes[bytes.len() - 22..];
    let count = u16::from_le_bytes([end[10], end[11]]) as usize;
    if &end[..8] != b"PK\x05\x06\0\0\0\0"
        || end[8..10] != end[10..12]
        || end[20..] != [0, 0]
        || !(2..=max_entries).contains(&count)
    {
        return Err(Error::InvalidInput);
    }
    let central_size = u32::from_le_bytes(end[12..16].try_into().map_err(invalid)?) as usize;
    let central_offset = u32::from_le_bytes(end[16..20].try_into().map_err(invalid)?) as usize;
    if central_size > count * (46 + SHORT.len())
        || central_offset.checked_add(central_size + 22) != Some(bytes.len())
    {
        return Err(Error::InvalidInput);
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    if archive.len() != count || archive.offset() != 0 {
        return Err(Error::InvalidInput);
    }
    archive.validate_header_consistency().map_err(invalid)?;
    let mut ranges = Vec::with_capacity(count);
    let mut files = BTreeMap::new();
    let mut directory_size = 0_u64;
    for index in 0..count {
        let entry = archive.by_index(index).map_err(invalid)?;
        let raw_name = std::str::from_utf8(entry.name_raw()).map_err(invalid)?;
        let (path, entry_limit) = file_limit(raw_name, memory).ok_or(Error::InvalidInput)?;
        let size = entry.size();
        let start = entry.header_start();
        let data = entry.data_start().ok_or(Error::InvalidInput)?;
        if entry.compression() != CompressionMethod::Stored
            || entry.encrypted()
            || entry.compressed_size() != size
            || size > entry_limit as u64
            || !entry.is_file()
            || entry.is_symlink()
            || entry
                .unix_mode()
                .is_some_and(|mode| mode & 0o170000 != 0o100000)
            || start.checked_add(30 + path.len() as u64) != Some(data)
        {
            return Err(Error::InvalidInput);
        }
        let mut contents = Zeroizing::new(Vec::with_capacity(size as usize));
        entry
            .take(size + 1)
            .read_to_end(&mut contents)
            .map_err(invalid)?;
        if contents.len() as u64 != size || files.insert(path, contents).is_some() {
            return Err(Error::InvalidInput);
        }
        ranges.push((start, data.checked_add(size).ok_or(Error::InvalidInput)?));
        directory_size += 46 + path.len() as u64;
    }
    ranges.sort_unstable();
    let mut end_of_entries = 0;
    for (start, end) in ranges {
        if start != end_of_entries {
            return Err(Error::InvalidInput);
        }
        end_of_entries = end;
    }
    if end_of_entries != archive.central_directory_start()
        || end_of_entries.checked_add(directory_size + 22) != Some(bytes.len() as u64)
    {
        return Err(Error::InvalidInput);
    }
    Ok(files)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestHeader {
    format: String,
    format_version: u32,
    scope: String,
}

pub(super) enum FormatPair {
    DefinitionV1,
    MemoryV2,
    MemoryV3,
    Unsupported,
}

/// Bound the structural read to the largest supported resident file, then
/// dispatch on the manifest pair. A known resident format with another pair is
/// unsupported; unknown or malformed content is invalid.
pub(super) fn format_pair(bytes: &[u8]) -> Result<FormatPair, Error> {
    let files = read_zip(bytes, true)?;
    let manifest = files.get(MANIFEST).ok_or(Error::InvalidInput)?;
    let header: ManifestHeader = serde_json::from_slice(manifest).map_err(invalid)?;
    if header.format != FORMAT {
        return Err(Error::InvalidInput);
    }
    Ok(match (header.scope.as_str(), header.format_version) {
        ("definition", DEFINITION_VERSION) => FormatPair::DefinitionV1,
        ("memory", MEMORY_VERSION) => FormatPair::MemoryV2,
        (scope, version) if initial_memory::matches_manifest(scope, version) => {
            FormatPair::MemoryV3
        }
        (_, _) => FormatPair::Unsupported,
    })
}

fn checked_entries(
    files: &ArchiveFiles,
    entries: &[Entry],
    id: &str,
    format: &str,
    version: u32,
    expected_version: u32,
) -> Result<(), Error> {
    if version != expected_version
        || format != FORMAT
        || !valid_uuid(id)
        || files.len() != entries.len()
    {
        return Err(Error::InvalidInput);
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut lines = 0;
    for entry in entries {
        let bytes = files.get(entry.path.as_str()).ok_or(Error::InvalidInput)?;
        if !seen.insert(entry.path.as_str())
            || entry.bytes != bytes.len()
            || !valid_sha256(&entry.sha256)
            || sha256(bytes) != entry.sha256
            || record_count(&entry.path, bytes)? != entry.record_count
        {
            return Err(Error::InvalidInput);
        }
        lines += entry.record_count.0.unwrap_or(0);
    }
    if lines > MAX_LINES {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn take(files: &mut ArchiveFiles, path: &'static str) -> Result<Zeroizing<Vec<u8>>, Error> {
    files.remove(path).ok_or(Error::InvalidInput)
}

fn take_definition(files: &mut ArchiveFiles, name: String) -> Result<Definition, Error> {
    let raw_soul = take(files, SOUL)?;
    let soul = std::str::from_utf8(&raw_soul).map_err(invalid)?;
    validate_definition(&name, soul)?;
    let icon_png = files
        .remove(ICON)
        .map(|icon| normalize_icon(&icon))
        .transpose()?;
    Ok(Definition {
        name,
        soul: soul.into(),
        icon_png,
    })
}

pub fn encode_definition(
    id: &str,
    definition: &Definition,
    origin: &DefinitionOrigin,
) -> Result<Vec<u8>, Error> {
    origin.validate()?;
    validate_definition(&definition.name, &definition.soul)?;
    if !valid_uuid(id) {
        return Err(Error::InvalidInput);
    }
    let icon = definition
        .icon_png
        .as_deref()
        .map(normalize_icon)
        .transpose()?;
    let files = definition_files(definition, &icon);
    let manifest = DefinitionManifest {
        format: FORMAT.into(),
        format_version: DEFINITION_VERSION,
        scope: DefinitionScope::Definition,
        package_id: id.into(),
        origin: origin.clone(),
        name: definition.name.clone(),
        files: manifest_entries(&files)?,
    };
    let bytes = write_zip(
        &serde_json::to_vec(&manifest).map_err(invalid)?,
        &files,
        false,
    )?;
    Ok(bytes.to_vec())
}

pub fn decode_definition(bytes: &[u8]) -> Result<DefinitionPackage, Error> {
    let mut files = read_zip(bytes, false)?;
    let manifest = take(&mut files, MANIFEST)?;
    let meta: DefinitionManifest = serde_json::from_slice(&manifest).map_err(invalid)?;
    checked_entries(
        &files,
        &meta.files,
        &meta.package_id,
        &meta.format,
        meta.format_version,
        DEFINITION_VERSION,
    )?;
    meta.origin.validate()?;
    let definition = take_definition(&mut files, meta.name)?;
    Ok(DefinitionPackage {
        id: meta.package_id,
        manifest_digest: sha256(&manifest),
        origin: meta.origin,
        definition,
    })
}

pub(super) fn encode_memory_zip(
    id: &str,
    definition: &Definition,
    source: &Source,
    memory: &MemoryEntries,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    source.validate()?;
    validate_definition(&definition.name, &definition.soul)?;
    if !valid_uuid(id) {
        return Err(Error::InvalidInput);
    }
    let icon = definition
        .icon_png
        .as_deref()
        .map(normalize_icon)
        .transpose()?;
    let mut files = memory_files(definition, &icon, memory);
    if let Some(long) = &memory.long {
        files.push((LONG, long));
    }
    let meta = MemoryManifest {
        format: FORMAT.into(),
        format_version: MEMORY_VERSION,
        scope: MemoryScope::Memory,
        package_id: id.into(),
        name: definition.name.clone(),
        files: manifest_entries(&files)?,
        intent: MemoryIntent::Copy,
        source_store_id: source.source_store_id.clone(),
        source_world_id: source.source_world_id.clone(),
        source_place_id: source.source_place_id.clone(),
        source_resident_id: source.source_resident_id.clone(),
        source_snapshot_revision: source.source_snapshot_revision.clone(),
        snapshot_version: source.snapshot_version,
    };
    let manifest = Zeroizing::new(serde_json::to_vec(&meta).map_err(invalid)?);
    let result = write_zip(&manifest, &files, true)?;
    // Keep the exporter and importer on exactly the same structural contract.
    decode_memory_zip(&result)?;
    Ok(result)
}

fn memory_files<'a>(
    definition: &'a Definition,
    icon: &'a Option<Vec<u8>>,
    memory: &'a MemoryEntries,
) -> Vec<(&'static str, &'a [u8])> {
    let mut files = definition_files(definition, icon);
    files.extend([
        (TRAITS, &memory.traits[..]),
        (INDEX, &memory.index[..]),
        (SHORT, &memory.short[..]),
        (H1, &memory.h1[..]),
    ]);
    files
}

pub(super) fn decode_memory_zip(bytes: &[u8]) -> Result<MemoryPackage, Error> {
    let mut files = read_zip(bytes, true)?;
    let manifest = take(&mut files, MANIFEST)?;
    let meta: MemoryManifest = serde_json::from_slice(&manifest).map_err(invalid)?;
    checked_entries(
        &files,
        &meta.files,
        &meta.package_id,
        &meta.format,
        meta.format_version,
        MEMORY_VERSION,
    )?;
    let source = Source {
        source_store_id: meta.source_store_id,
        source_world_id: meta.source_world_id,
        source_place_id: meta.source_place_id,
        source_resident_id: meta.source_resident_id,
        source_snapshot_revision: meta.source_snapshot_revision,
        snapshot_version: meta.snapshot_version,
    };
    source.validate()?;
    let definition = take_definition(&mut files, meta.name)?;
    let memory = take_memory(&mut files)?;
    for document in [&memory.traits, &memory.index] {
        let raw =
            serde_json::from_slice::<&serde_json::value::RawValue>(document).map_err(invalid)?;
        if !raw.get().starts_with('{') {
            return Err(Error::InvalidInput);
        }
    }
    if let Some(body) = &memory.long {
        std::str::from_utf8(body).map_err(invalid)?;
    } else if !memory.h1.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok(MemoryPackage {
        package: DefinitionPackage {
            id: meta.package_id,
            manifest_digest: sha256(&manifest),
            origin: DefinitionOrigin {
                source_store_id: source.source_store_id.clone(),
                source_world_id: source.source_world_id.clone(),
                source_place_id: Some(source.source_place_id.clone()),
                source_resident_id: source.source_resident_id.clone(),
            },
            definition,
        },
        source,
        memory,
    })
}

fn take_memory(files: &mut ArchiveFiles) -> Result<MemoryEntries, Error> {
    Ok(MemoryEntries {
        traits: take(files, TRAITS)?,
        index: take(files, INDEX)?,
        short: take(files, SHORT)?,
        h1: take(files, H1)?,
        long: files.remove(LONG),
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "d45a215c-22ef-430d-8f40-b8722a1edced";

    fn archive_with_manifest(
        change_manifest: impl FnOnce(&mut serde_json::Value),
        soul: &[u8],
    ) -> Zeroizing<Vec<u8>> {
        let files = [(SOUL, soul)];
        let mut manifest = serde_json::json!({
            "format": FORMAT, "formatVersion": 1, "scope": "definition", "packageId": ID,
            "origin": {"sourceStoreId": ID, "sourceWorldId": ID, "sourcePlaceId": null, "sourceResidentId": ID},
            "name": "庭", "files": manifest_entries(&files).unwrap(),
        });
        change_manifest(&mut manifest);
        write_zip(&serde_json::to_vec(&manifest).unwrap(), &files, false).unwrap()
    }

    #[test]
    fn remembered_manifest_v2_uses_the_plain_zip_pair_and_only_the_copy_intent() {
        let source = Source {
            source_store_id: ID.into(),
            source_world_id: ID.into(),
            source_place_id: ID.into(),
            source_resident_id: ID.into(),
            source_snapshot_revision: "state-stamp".into(),
            snapshot_version: 1,
        };
        let definition = Definition {
            name: "庭".into(),
            soul: "定義".into(),
            icon_png: None,
        };
        let entries = MemoryEntries {
            traits: b"{}".to_vec().into(),
            index: b"{}".to_vec().into(),
            short: Vec::new().into(),
            h1: Vec::new().into(),
            long: None,
        };
        let encoded = encode_memory_zip(ID, &definition, &source, &entries).unwrap();
        let mut files = read_zip(&encoded, true).unwrap();
        let manifest = take(&mut files, MANIFEST).unwrap();
        let mut manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        assert_eq!(manifest["format"], FORMAT);
        assert_eq!(manifest["formatVersion"], 2);
        assert_eq!(manifest["scope"], "memory");
        assert_eq!(manifest["intent"], "copy");
        let entries: Vec<_> = files
            .iter()
            .map(|(name, data)| (*name, &data[..]))
            .collect();
        for intent in ["relocation", "unknown"] {
            manifest["intent"] = intent.into();
            let encoded =
                write_zip(&serde_json::to_vec(&manifest).unwrap(), &entries, true).unwrap();
            assert!(matches!(
                decode_memory_zip(&encoded),
                Err(Error::InvalidInput)
            ));
        }
        let mut old_version = manifest.clone();
        old_version["intent"] = "copy".into();
        old_version["formatVersion"] = 1.into();
        let old_encoded =
            write_zip(&serde_json::to_vec(&old_version).unwrap(), &entries, true).unwrap();
        assert!(matches!(
            decode_memory_zip(&old_encoded),
            Err(Error::InvalidInput)
        ));
    }

    #[test]
    fn format_pair_dispatches_supported_pairs_and_rejects_other_pairs_without_fallback() {
        let definition = archive_with_manifest(|_| {}, b"text");
        assert!(matches!(
            format_pair(&definition),
            Ok(FormatPair::DefinitionV1)
        ));
        let soul = "庭".as_bytes();
        let definition_files = [(SOUL, soul)];
        let mut memory_manifest = serde_json::json!({
            "format": FORMAT, "formatVersion": 2, "scope": "memory", "packageId": ID,
            "name": "庭", "files": manifest_entries(&definition_files).unwrap(),
            "intent": "copy",
            "sourceStoreId": ID, "sourceWorldId": ID, "sourcePlaceId": ID,
            "sourceResidentId": ID, "sourceSnapshotRevision": "state-stamp", "snapshotVersion": 1,
        });
        let memory = |manifest: &serde_json::Value| {
            write_zip(
                &serde_json::to_vec(manifest).unwrap(),
                &definition_files,
                true,
            )
            .unwrap()
        };
        assert!(matches!(
            format_pair(&memory(&memory_manifest)),
            Ok(FormatPair::MemoryV2)
        ));
        for (scope, version) in [
            ("memory", 1),
            ("memory", 3),
            ("definition", 2),
            ("world", 2),
        ] {
            memory_manifest["scope"] = scope.into();
            memory_manifest["formatVersion"] = version.into();
            assert!(matches!(
                format_pair(&memory(&memory_manifest)),
                Ok(FormatPair::Unsupported)
            ));
        }
        memory_manifest["format"] = "mederium-world".into();
        assert!(format_pair(&memory(&memory_manifest)).is_err());
        assert!(format_pair(&write_zip(b"{}", &[], true).unwrap()).is_err());
        assert!(format_pair(b"not a zip").is_err());
    }

    #[test]
    fn wrong_version_scope_counts_fields_and_soul_text_fail_closed() {
        for altered in [
            archive_with_manifest(|m| m["formatVersion"] = 2.into(), b"text"),
            archive_with_manifest(|m| m["scope"] = "memory".into(), b"text"),
            archive_with_manifest(|m| m["files"][0]["recordCount"] = 1.into(), b"text"),
            archive_with_manifest(
                |m| {
                    m["files"][0].as_object_mut().unwrap().remove("recordCount");
                },
                b"text",
            ),
            archive_with_manifest(|m| m["files"][0]["sha256"] = "0".repeat(64).into(), b"text"),
            archive_with_manifest(|m| m["payment"] = "unexpected".into(), b"text"),
            archive_with_manifest(|_| {}, &[0xff]),
        ] {
            assert!(decode_definition(&altered).is_err());
        }
        let duplicated = br#"{"format":"mederium-resident","format":"mederium-resident"}"#;
        assert!(
            decode_definition(&write_zip(duplicated, &[(SOUL, b"text")], false).unwrap()).is_err()
        );
    }

    #[test]
    fn packages_preserve_pixels_and_strip_png_metadata() {
        let mut source = Vec::new();
        let pixels = vec![113; 128 * 128 * 4];
        {
            let mut png = png::Encoder::new(&mut source, 128, 128);
            png.set_color(png::ColorType::Rgba);
            png.add_text_chunk("Location".into(), "PRIVATE-PNG-LOCATION".into())
                .unwrap();
            let mut writer = png.write_header().unwrap();
            writer.write_image_data(&pixels).unwrap();
            writer.finish().unwrap();
        }
        let definition = Definition {
            name: "夜".into(),
            soul: "".into(),
            icon_png: Some(source),
        };
        let origin = DefinitionOrigin {
            source_store_id: ID.into(),
            source_world_id: ID.into(),
            source_place_id: Some(ID.into()),
            source_resident_id: ID.into(),
        };
        let zip = encode_definition(ID, &definition, &origin).unwrap();
        assert!(!zip
            .windows(b"PRIVATE-PNG-LOCATION".len())
            .any(|part| part == b"PRIVATE-PNG-LOCATION"));
        let restored = decode_definition(&zip).unwrap();
        let mut png = png::Decoder::new(Cursor::new(
            restored.definition().icon_png.as_deref().unwrap(),
        ))
        .read_info()
        .unwrap();
        let mut result = vec![0; png.output_buffer_size().unwrap()];
        png.next_frame(&mut result).unwrap();
        assert_eq!(result, pixels);
    }
}
