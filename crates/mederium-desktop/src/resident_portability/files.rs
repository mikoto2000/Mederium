//! Selected paths stay in Native. No destination can be overwritten.
use mederium_domain::Error;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    time::{Duration, SystemTime},
};

/// 強制終了で残った一時ファイルを、同じディレクトリへの次の保存時に掃除するまでの時間。
pub(crate) const STALE_STAGING_SECS: u64 = 60 * 60;
const STAGING_PREFIX: &str = ".mederium-resident-";
const STAGING_SUFFIX: &str = ".tmp";

#[derive(Clone, Copy)]
pub enum FileKind {
    Definition,
    Memory,
}

impl FileKind {
    fn limit(self) -> usize {
        match self {
            Self::Definition => super::DEFINITION_LIMIT,
            Self::Memory => super::MEMORY_LIMIT,
        }
    }
}

pub fn read_selected(path: &Path, kind: FileKind) -> Result<Vec<u8>, Error> {
    read_selected_with_limit(path, kind.limit())
}

pub(crate) fn read_selected_with_limit(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    let file = File::open(path).map_err(|_| Error::Storage)?;
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_file() || metadata.len() > limit as u64 {
        return Err(Error::InvalidInput);
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.len() > limit {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

pub fn publish(path: Option<&Path>, bytes: &[u8]) -> Result<bool, Error> {
    publish_checked(path, bytes, || Ok(()))
}

pub(crate) fn publish_checked(
    path: Option<&Path>,
    bytes: &[u8],
    authorize: impl FnOnce() -> Result<(), Error>,
) -> Result<bool, Error> {
    let Some(path) = path else { return Ok(false) };
    let parent = path
        .parent()
        .filter(|p| p.is_absolute())
        .ok_or(Error::InvalidInput)?;
    // 強制終了で残った一時ファイルは、保存のたびに片付ける。
    cleanup_stale_staging(parent, SystemTime::now());
    let staging = stage(parent, bytes)?;
    authorize()?;
    staging.persist_noclobber(path).map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            Error::Conflict
        } else {
            Error::Storage
        }
    })?;
    Ok(true)
}

fn stage(parent: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, Error> {
    let mut staging = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .suffix(STAGING_SUFFIX)
        .tempfile_in(parent)
        .map_err(|_| Error::Storage)?;
    staging
        .write_all(bytes)
        .and_then(|_| staging.as_file().sync_all())
        .map_err(|_| Error::Storage)?;
    Ok(staging)
}

/// 同じディレクトリに残った古い一時ファイルを削除する。
///
/// 通常の完了・失敗では `NamedTempFile` が削除するため、ここで対象になるのは
/// プロセスの強制終了で残った分だけである。書き込み中の別の操作を巻き込まないよう、
/// 一定時間より古いものだけを削除し、失敗は無視する。
pub(crate) fn cleanup_stale_staging(parent: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(STAGING_PREFIX) || !name.ends_with(STAGING_SUFFIX) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let Ok(modified) = metadata.modified() else {
            continue;
        };
        let Ok(age) = now.duration_since(modified) else {
            continue;
        };
        if age >= Duration::from_secs(STALE_STAGING_SECS) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(all(test, windows))]
#[path = "../../tests/support/resident_file_interruption.rs"]
mod windows_interruption;
