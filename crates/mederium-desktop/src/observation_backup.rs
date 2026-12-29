//! Issue #258 第2段階: 観察状態バックアップの論理コンテナ。
//!
//! 閉じた manifest を持つ版付きの論理 ZIP を書き出し・検証する。
//! 利用者判断により、エクスポート時の暗号化は行わない。
//! 確定観察の捕捉・受入・表示は別の責務とし、ここではファイル形式と検証だけを扱う。
//!
//! 設計は
//! [docs/design/OBSERVATION_BACKUP.md](../../../docs/design/OBSERVATION_BACKUP.md)
//! を参照する。

use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use uuid::Uuid;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

/// バックアップファイルの拡張子。
pub const BACKUP_EXTENSION: &str = ".mederium-observation-backup.zip";
/// 内側 manifest の形式名。
pub const FORMAT: &str = "mederium-observation-backup";
/// 初版の形式版。
pub const FORMAT_VERSION: u32 = 1;
/// 確定観察だけを扱うことを示す範囲。
pub const SCOPE: &str = "committed-observation";

/// バックアップファイル全体の上限（初版候補。合成負荷で確定する）。
pub const MAX_BACKUP_BYTES: usize = 96 * 1024 * 1024;
/// 型付きレコードの上限（初版候補）。
pub const MAX_RECORDS: u32 = 1_000_000;

const MANIFEST: &str = "manifest.json";
const MAX_ENTRIES: usize = 4096;
const MAX_PATH: usize = 128;
const MAX_SHA: usize = 64;
/// 形式ヒントで読む manifest の上限。
const HINT_MANIFEST_LIMIT: usize = 512 * 1024;

#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(crate) mod native;

/// 内側レコードの種別。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupKind {
    Definition,
    Observation,
    ResidentMemory,
    ReferenceAccounting,
}

/// manifest に載せる一つの論理ファイル。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupFileEntry {
    pub kind: BackupKind,
    pub path: String,
    pub records: u32,
    pub bytes: u64,
    pub sha256: String,
}

/// 閉じた manifest。内容と件数と照合値を互いに拘束する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupManifest {
    pub format: String,
    pub format_version: u32,
    pub scope: String,
    pub package_id: String,
    pub source: String,
    pub committed_at: String,
    pub files: Vec<BackupFileEntry>,
}

/// 論理レコードから manifest を組み立てて検証する。
pub fn manifest_for(
    package_id: &str,
    source: &str,
    committed_at: &str,
    files: &[(BackupKind, &str, &[u8])],
) -> Result<BackupManifest, Error> {
    let mut entries = Vec::with_capacity(files.len());
    for (kind, path, body) in files {
        entries.push(BackupFileEntry {
            kind: *kind,
            path: (*path).to_owned(),
            records: count_records(body)?,
            bytes: u64::try_from(body.len()).map_err(|_| Error::InvalidInput)?,
            sha256: hex(&Sha256::digest(body)),
        });
    }
    let manifest = BackupManifest {
        format: FORMAT.to_owned(),
        format_version: FORMAT_VERSION,
        scope: SCOPE.to_owned(),
        package_id: package_id.to_owned(),
        source: source.to_owned(),
        committed_at: committed_at.to_owned(),
        files: entries,
    };
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// manifest と各論理ファイルを一つの論理 ZIP にまとめる。
pub fn build_backup(
    manifest: &BackupManifest,
    payloads: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>, Error> {
    validate_manifest(manifest)?;
    if manifest.files.len() != payloads.len() {
        return Err(Error::InvalidInput);
    }
    for entry in &manifest.files {
        let body = payloads.get(&entry.path).ok_or(Error::InvalidInput)?;
        if body.len() as u64 != entry.bytes
            || hex(&Sha256::digest(body)) != entry.sha256
            || count_records(body)? != entry.records
        {
            return Err(Error::InvalidInput);
        }
    }
    let manifest_bytes = serde_json::to_vec(manifest).map_err(|_| Error::InvalidInput)?;
    let mut bytes = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut bytes));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o600);
        writer
            .start_file(MANIFEST, options)
            .map_err(|_| Error::InvalidInput)?;
        writer
            .write_all(&manifest_bytes)
            .map_err(|_| Error::InvalidInput)?;
        for entry in &manifest.files {
            let body = payloads.get(&entry.path).ok_or(Error::InvalidInput)?;
            writer
                .start_file(entry.path.as_str(), options)
                .map_err(|_| Error::InvalidInput)?;
            writer.write_all(body).map_err(|_| Error::InvalidInput)?;
        }
        writer.finish().map_err(|_| Error::InvalidInput)?;
    }
    if bytes.is_empty() || bytes.len() > MAX_BACKUP_BYTES {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

/// 論理 ZIP を検証し、manifest と各論理ファイルを返す。
pub fn read_backup(bytes: &[u8]) -> Result<(BackupManifest, BTreeMap<String, Vec<u8>>), Error> {
    if bytes.is_empty() || bytes.len() > MAX_BACKUP_BYTES {
        return Err(Error::InvalidInput);
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::InvalidInput)?;
    if archive.len() == 0 || archive.len() > MAX_ENTRIES + 1 {
        return Err(Error::InvalidInput);
    }
    let mut raw: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|_| Error::InvalidInput)?;
        if entry.is_dir() {
            return Err(Error::InvalidInput);
        }
        if entry.compression() != CompressionMethod::Stored {
            return Err(Error::InvalidInput);
        }
        if let Some(mode) = entry.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                return Err(Error::InvalidInput);
            }
        }
        let name = std::str::from_utf8(entry.name_raw())
            .map_err(|_| Error::InvalidInput)?
            .to_owned();
        if name != MANIFEST && !is_canonical_path(&name) {
            return Err(Error::InvalidInput);
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(Error::InvalidInput);
        }
        if entry.size() > MAX_BACKUP_BYTES as u64 {
            return Err(Error::InvalidInput);
        }
        let mut body = Vec::new();
        entry
            .read_to_end(&mut body)
            .map_err(|_| Error::InvalidInput)?;
        raw.insert(name, body);
    }
    let manifest_bytes = raw.remove(MANIFEST).ok_or(Error::InvalidInput)?;
    let manifest: BackupManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|_| Error::InvalidInput)?;
    validate_manifest(&manifest)?;
    if raw.len() != manifest.files.len() {
        return Err(Error::InvalidInput);
    }
    let mut payloads = BTreeMap::new();
    for entry in &manifest.files {
        let body = raw.remove(&entry.path).ok_or(Error::InvalidInput)?;
        if body.len() as u64 != entry.bytes {
            return Err(Error::InvalidInput);
        }
        if hex(&Sha256::digest(&body)) != entry.sha256 {
            return Err(Error::InvalidInput);
        }
        if count_records(&body)? != entry.records {
            return Err(Error::InvalidInput);
        }
        payloads.insert(entry.path.clone(), body);
    }
    if !raw.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok((manifest, payloads))
}

/// 別種別の ZIP を選んだときの案内コード。観察バックアップ v1 として
/// 読める形なら None を返し、それ以外は先頭の manifest だけで種別を判定する。
/// EOCD の件数・中央ディレクトリ長・オフセット整合と容量上限は world-set と
/// 同じく読む前に確認する。
pub fn format_hint(bytes: &[u8]) -> Option<&'static str> {
    let end = bytes.get(bytes.len().checked_sub(22)?..)?;
    if bytes.len() > MAX_BACKUP_BYTES || &end[..8] != b"PK\x05\x06\0\0\0\0" || end[20..] != [0, 0] {
        return None;
    }
    let count = usize::from(u16::from_le_bytes(end[10..12].try_into().ok()?));
    let central_size = u32::from_le_bytes(end[12..16].try_into().ok()?) as usize;
    let central_offset = u32::from_le_bytes(end[16..20].try_into().ok()?) as usize;
    if !(1..=MAX_ENTRIES + 1).contains(&count)
        || central_size > count * (46 + MAX_PATH)
        || central_offset.checked_add(central_size + 22) != Some(bytes.len())
    {
        return None;
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut manifest = archive.by_name(MANIFEST).ok()?;
    if manifest.size() > HINT_MANIFEST_LIMIT as u64
        || manifest.compression() != CompressionMethod::Stored
        || manifest.encrypted()
    {
        return None;
    }
    let mut contents = Vec::new();
    manifest
        .by_ref()
        .take(HINT_MANIFEST_LIMIT as u64 + 1)
        .read_to_end(&mut contents)
        .ok()?;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Header {
        format: String,
        format_version: u32,
        scope: String,
    }
    let header: Header = serde_json::from_slice(&contents).ok()?;
    match (
        header.format.as_str(),
        header.format_version,
        header.scope.as_str(),
    ) {
        (FORMAT, FORMAT_VERSION, SCOPE) => None,
        ("mederium-world-set", _, _) => Some("ObservationBackupWorldSetFile"),
        ("mederium-resident", _, _) => Some("ObservationBackupResidentFile"),
        _ => Some("UnsupportedObservationBackup"),
    }
}

fn validate_manifest(manifest: &BackupManifest) -> Result<(), Error> {
    if manifest.format != FORMAT
        || manifest.format_version != FORMAT_VERSION
        || manifest.scope != SCOPE
    {
        return Err(Error::InvalidInput);
    }
    if Uuid::parse_str(&manifest.package_id).is_err() {
        return Err(Error::InvalidInput);
    }
    if manifest.source.trim().is_empty() || manifest.source.len() > 1024 {
        return Err(Error::InvalidInput);
    }
    if manifest.committed_at.trim().is_empty() || manifest.committed_at.len() > 64 {
        return Err(Error::InvalidInput);
    }
    if manifest.files.is_empty() || manifest.files.len() > MAX_ENTRIES {
        return Err(Error::InvalidInput);
    }
    let mut paths = BTreeSet::new();
    let mut records: u64 = 0;
    let mut bytes: u64 = 0;
    for entry in &manifest.files {
        if entry.path == MANIFEST || !is_canonical_path(&entry.path) {
            return Err(Error::InvalidInput);
        }
        if !paths.insert(entry.path.to_ascii_lowercase()) {
            return Err(Error::InvalidInput);
        }
        if entry.records > MAX_RECORDS {
            return Err(Error::InvalidInput);
        }
        if entry.sha256.len() != MAX_SHA
            || !entry
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::InvalidInput);
        }
        records = records
            .checked_add(entry.records as u64)
            .ok_or(Error::InvalidInput)?;
        bytes = bytes.checked_add(entry.bytes).ok_or(Error::InvalidInput)?;
    }
    if records > MAX_RECORDS as u64 || bytes > MAX_BACKUP_BYTES as u64 {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn is_canonical_path(path: &str) -> bool {
    if path.is_empty() || path.len() > MAX_PATH {
        return false;
    }
    if path.starts_with('/') || path.ends_with('/') {
        return false;
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return false;
        }
        if !segment.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-' || b == b'.'
        }) {
            return false;
        }
    }
    true
}

fn count_records(body: &[u8]) -> Result<u32, Error> {
    let text = std::str::from_utf8(body).map_err(|_| Error::InvalidInput)?;
    let count = text.lines().filter(|line| !line.trim().is_empty()).count();
    u32::try_from(count).map_err(|_| Error::InvalidInput)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{:02x}", byte);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFINITION: &[u8] = b"{\"world\":\"synthetic\"}\n";
    const EVENTS: &[u8] = b"{\"seq\":1}\n{\"seq\":2}\n";
    const MEMORY: &[u8] = b"{\"text\":\"marker\"}\n";
    const ACCOUNTING: &[u8] = b"{\"amount\":250}\n{\"amount\":750}\n";

    fn entries() -> Vec<(BackupKind, &'static str, &'static [u8])> {
        vec![
            (BackupKind::Definition, "definition/world.json", DEFINITION),
            (BackupKind::Observation, "observation/events.jsonl", EVENTS),
            (BackupKind::ResidentMemory, "memory/resident.jsonl", MEMORY),
            (
                BackupKind::ReferenceAccounting,
                "accounting/periods.jsonl",
                ACCOUNTING,
            ),
        ]
    }

    fn package() -> (BackupManifest, BTreeMap<String, Vec<u8>>) {
        let entries = entries();
        let manifest = manifest_for(
            &Uuid::new_v4().to_string(),
            "synthetic-source",
            "2026-12-25T17:00:00Z",
            &entries,
        )
        .expect("manifest");
        let payloads = entries
            .iter()
            .map(|(_, path, body)| ((*path).to_owned(), body.to_vec()))
            .collect();
        (manifest, payloads)
    }

    fn zip_with_manifest(
        manifest: &BackupManifest,
        payloads: &BTreeMap<String, Vec<u8>>,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut writer = ZipWriter::new(Cursor::new(&mut bytes));
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .unix_permissions(0o600);
            writer
                .start_file(MANIFEST, options)
                .expect("manifest entry");
            writer
                .write_all(&serde_json::to_vec(manifest).expect("manifest json"))
                .expect("manifest body");
            for (path, body) in payloads {
                writer.start_file(path.as_str(), options).expect("entry");
                writer.write_all(body).expect("body");
            }
            writer.finish().expect("finish");
        }
        bytes
    }

    #[test]
    fn round_trip_keeps_manifest_and_payloads() {
        let (manifest, payloads) = package();
        let bytes = build_backup(&manifest, &payloads).expect("build");
        let (read_manifest, read_payloads) = read_backup(&bytes).expect("read");
        assert_eq!(read_manifest, manifest);
        assert_eq!(read_payloads, payloads);
    }

    #[test]
    fn unknown_version_is_rejected() {
        let (mut manifest, payloads) = package();
        manifest.format_version = 2;
        assert!(build_backup(&manifest, &payloads).is_err());
    }

    #[test]
    fn traversal_and_non_canonical_paths_are_rejected() {
        for path in [
            "../escape.json",
            "/absolute.json",
            "A/B.json",
            "a//b.json",
            "a/./b.json",
            "a/b/",
        ] {
            assert!(!is_canonical_path(path), "{path}");
        }
        assert!(is_canonical_path("observation/places.jsonl"));
        let body: &[u8] = b"{}\n";
        assert!(manifest_for(
            &Uuid::new_v4().to_string(),
            "source",
            "2026-12-25T17:00:00Z",
            &[(BackupKind::Observation, "../escape.jsonl", body)],
        )
        .is_err());
    }

    #[test]
    fn declared_path_cannot_shadow_the_manifest() {
        let body: &[u8] = b"{}\n";
        assert!(manifest_for(
            &Uuid::new_v4().to_string(),
            "source",
            "2026-12-25T17:00:00Z",
            &[(BackupKind::Observation, MANIFEST, body)],
        )
        .is_err());
    }

    #[test]
    fn undeclared_entries_are_rejected() {
        let (manifest, mut payloads) = package();
        payloads.insert("extra/undeclared.jsonl".to_owned(), b"{}\n".to_vec());
        let bytes = zip_with_manifest(&manifest, &payloads);
        assert!(read_backup(&bytes).is_err());
    }

    #[test]
    fn hash_mismatch_is_rejected() {
        let (mut manifest, payloads) = package();
        manifest.files[0].sha256 = "0".repeat(64);
        let bytes = zip_with_manifest(&manifest, &payloads);
        assert!(read_backup(&bytes).is_err());
    }

    #[test]
    fn record_count_mismatch_is_rejected() {
        let (mut manifest, payloads) = package();
        manifest.files[1].records += 1;
        let bytes = zip_with_manifest(&manifest, &payloads);
        assert!(read_backup(&bytes).is_err());
    }

    #[test]
    fn missing_declared_file_is_rejected() {
        let (manifest, mut payloads) = package();
        payloads.remove("memory/resident.jsonl");
        let bytes = zip_with_manifest(&manifest, &payloads);
        assert!(read_backup(&bytes).is_err());
    }

    #[test]
    fn truncated_archive_is_rejected() {
        let (manifest, payloads) = package();
        let bytes = build_backup(&manifest, &payloads).expect("build");
        assert!(read_backup(&bytes[..bytes.len() - 8]).is_err());
    }

    fn hint_zip(header: &serde_json::Value) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut writer = ZipWriter::new(Cursor::new(&mut bytes));
            let options = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .unix_permissions(0o600);
            writer
                .start_file(MANIFEST, options)
                .expect("manifest entry");
            writer
                .write_all(&serde_json::to_vec(header).expect("header json"))
                .expect("header body");
            writer.finish().expect("finish");
        }
        bytes
    }

    #[test]
    fn format_hint_checks_end_records_and_classifies_other_kinds() {
        let (manifest, payloads) = package();
        let bytes = build_backup(&manifest, &payloads).expect("build");
        assert_eq!(format_hint(&bytes), None);

        // EOCD の件数・中央ディレクトリ長・オフセットの整合が崩れた ZIP は
        // 案内コードを返さず None にする（world-set の format_hint と同じ厳密さ）。
        let end = bytes.len() - 22;
        let mut zero_count = bytes.clone();
        zero_count[end + 10..end + 12].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(format_hint(&zero_count), None);
        let mut bad_size = bytes.clone();
        bad_size[end + 12..end + 16].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(format_hint(&bad_size), None);
        let mut bad_offset = bytes.clone();
        bad_offset[end + 16..end + 20].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(format_hint(&bad_offset), None);
        assert_eq!(format_hint(&bytes[..bytes.len() - 1]), None);
        assert_eq!(format_hint(&vec![0u8; MAX_BACKUP_BYTES + 1]), None);

        // 別種別の manifest は案内コードを返し、未知の形式も区別する。
        assert_eq!(
            format_hint(&hint_zip(&serde_json::json!({
                "format": "mederium-world-set",
                "formatVersion": 1,
                "scope": "definitions"
            }))),
            Some("ObservationBackupWorldSetFile")
        );
        assert_eq!(
            format_hint(&hint_zip(&serde_json::json!({
                "format": "mederium-resident",
                "formatVersion": 1,
                "scope": "resident"
            }))),
            Some("ObservationBackupResidentFile")
        );
        assert_eq!(
            format_hint(&hint_zip(&serde_json::json!({
                "format": "something-else",
                "formatVersion": 1,
                "scope": "x"
            }))),
            Some("UnsupportedObservationBackup")
        );
    }
}
