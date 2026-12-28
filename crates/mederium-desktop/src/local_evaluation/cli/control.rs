use super::super::storage::{evaluation_id, file_identity};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;
use windows_sys::Win32::{
    Foundation::GENERIC_WRITE,
    Storage::FileSystem::{
        DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ,
    },
};

const STATUS_LIMIT: u64 = 64 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Status {
    format_version: u8,
    pub run_id: String,
    pub generation: String,
    pub kind: String,
    pub state: String,
    pub progress: Value,
}

impl Status {
    fn active(&self) -> bool {
        matches!(self.state.as_str(), "running" | "stopping")
    }
}

pub(super) struct Worker {
    control: PathBuf,
    status: Status,
    _lease: File,
}

fn lease(control: &Path, generation: &str) -> PathBuf {
    control.join(format!("{generation}.live"))
}

fn stop_file(control: &Path, generation: &str) -> PathBuf {
    control.join(format!("{generation}.stop"))
}

fn snapshot(control: &Path, id: &str) -> PathBuf {
    control.join(format!("{id}.json"))
}

fn already_stopping(control: &Path, generation: &str) -> bool {
    fs::symlink_metadata(stop_file(control, generation)).is_ok()
}

fn live(control: &Path, generation: &str) -> bool {
    // The Windows file is created delete-on-close and opened without sharing.
    // File metadata by path is sufficient because it carries no authority.
    match fs::symlink_metadata(lease(control, generation)) {
        Ok(_) => true,
        // Opening metadata can be denied by the owner's Windows sharing mode
        // or the delete-on-close disposition while the handle is still open.
        Err(error) => matches!(error.raw_os_error(), Some(5 | 32 | 303)),
    }
}

pub(super) fn read(control: &Path, id: &str) -> Result<Status, &'static str> {
    if !evaluation_id(id) {
        return Err("InvalidEvaluationId");
    }
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(snapshot(control, id))
        .map_err(|_| "EvaluationStatusUnavailable")?;
    file_identity(&file, STATUS_LIMIT).map_err(|_| "EvaluationStatusUnavailable")?;
    let mut status: Status = serde_json::from_reader(io::BufReader::new(file))
        .map_err(|_| "EvaluationStatusUnavailable")?;
    if status.format_version != 1 || status.run_id != id || !evaluation_id(&status.generation) {
        return Err("EvaluationStatusUnavailable");
    }
    if status.active() && !live(control, &status.generation) {
        status.state = "unconfirmed".into();
    }
    Ok(status)
}

pub(super) fn stop(control: &Path, id: &str) -> Result<Status, &'static str> {
    let mut status = read(control, id)?;
    if !status.active() {
        return Err("EvaluationNotRunning");
    }
    // create_new prevents opening any existing link. A request published
    // during a process handoff can target only the captured generation.
    let result = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stop_file(control, &status.generation));
    match result {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err("EvaluationStopUnavailable"),
    }
    status.state = "stopping".into();
    Ok(status)
}

impl Worker {
    pub(super) fn new(control: PathBuf, id: String, kind: &str) -> io::Result<Self> {
        if !evaluation_id(&id) {
            return Err(io::Error::other("invalid run identity"));
        }
        let generation = Uuid::new_v4().to_string();
        let owner = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(GENERIC_WRITE | DELETE)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_DELETE_ON_CLOSE)
            .open(lease(&control, &generation))?;
        Ok(Self {
            control,
            status: Status {
                format_version: 1,
                run_id: id,
                generation,
                kind: kind.into(),
                state: "running".into(),
                progress: Value::Null,
            },
            _lease: owner,
        })
    }

    pub(super) fn requested(&self) -> bool {
        already_stopping(&self.control, &self.status.generation)
    }

    pub(super) async fn publish(&mut self, progress: Value) -> io::Result<&Status> {
        let state = progress["state"]
            .as_str()
            .ok_or_else(|| io::Error::other("missing state"))?;
        let state = state.to_owned();
        if self.status.state == state && self.status.progress == progress {
            return Ok(&self.status);
        }
        let mut candidate = self.status.clone();
        candidate.state = state;
        candidate.progress = progress;
        let value = serde_json::to_vec(&candidate)?;
        if value.len() as u64 > STATUS_LIMIT {
            return Err(io::Error::other("progress exceeds limit"));
        }
        let mut file = tempfile::NamedTempFile::new_in(&self.control)?;
        file.write_all(&value)?;
        file.as_file().sync_all()?;
        let target = snapshot(&self.control, &candidate.run_id);
        let mut retries = 5;
        loop {
            match file.persist(&target) {
                Ok(_) => break,
                Err(error) if retries > 0 && matches!(error.error.raw_os_error(), Some(5 | 32)) => {
                    retries -= 1;
                    file = error.file;
                    // A status reader on Windows can briefly hold the old name.
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                Err(error) => return Err(error.error),
            }
        }
        self.status = candidate;
        Ok(&self.status)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = fs::remove_file(stop_file(&self.control, &self.status.generation));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn a_stop_for_an_earlier_generation_never_stops_the_restart() {
        let directory = tempfile::tempdir().unwrap();
        let control = directory.path().to_owned();
        let id = Uuid::new_v4().to_string();
        let mut first = Worker::new(control.clone(), id.clone(), "comparison").unwrap();
        first.publish(json!({"state":"running"})).await.unwrap();
        let requested = stop(&control, &id).unwrap();
        assert!(first.requested());
        drop(first);
        assert_eq!(read(&control, &id).unwrap().state, "unconfirmed");
        let mut second = Worker::new(control.clone(), id.clone(), "comparison").unwrap();
        second.publish(json!({"state":"running"})).await.unwrap();
        File::create_new(stop_file(&control, &requested.generation)).unwrap();
        assert!(!second.requested());
        assert_ne!(
            read(&control, &id).unwrap().generation,
            requested.generation
        );
    }
}
