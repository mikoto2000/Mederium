use mederium_domain::Error;
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

/// OS-owned lock survives no process. Never infer ownership from a PID file.
pub struct DatastoreLock {
    _file: File,
}
impl DatastoreLock {
    pub fn acquire(directory: &Path) -> Result<Self, Error> {
        let directory = directory.canonicalize().map_err(|_| Error::Storage)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(directory.join("mederium.lock"))
            .map_err(|_| Error::Storage)?;
        file.try_lock().map_err(|_| Error::Conflict)?;
        Ok(Self { _file: file })
    }
}
