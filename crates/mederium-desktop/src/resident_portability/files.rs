//! Selected paths stay in Native. No destination can be overwritten.
use mederium_domain::Error;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

#[cfg(test)]
#[derive(Clone, Copy)]
pub enum FileKind {
    Definition,
    Memory,
}

#[cfg(test)]
impl FileKind {
    fn limit(self) -> usize {
        match self {
            Self::Definition => super::DEFINITION_LIMIT,
            Self::Memory => super::MEMORY_LIMIT,
        }
    }
}

#[cfg(test)]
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

#[cfg(test)]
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
        .prefix(".mederium-resident-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|_| Error::Storage)?;
    staging
        .write_all(bytes)
        .and_then(|_| staging.as_file().sync_all())
        .map_err(|_| Error::Storage)?;
    Ok(staging)
}

#[cfg(all(test, windows))]
#[path = "../../tests/support/resident_file_interruption.rs"]
mod windows_interruption;
