//! Storage contract for canonical Windows offline evaluations.
use super::isolation::{self, artifact_directory, open_artifact, Trial};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteConnection},
    Connection,
};
use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::ffi::OsStrExt,
    path::{Component, Path, PathBuf, Prefix},
    time::Duration,
};
use uuid::Uuid;

const ROOT_RECORD: &str = ".mederium-evaluation-root.json";
// The worker and Python use the ordinary Win32 SQLite VFS.
const CHECKPOINT_SUFFIX: &str = concat!(
    "/experiments/00000000-0000-0000-0000-000000000000",
    "/trials/00000000-0000-0000-0000-000000000000",
    "/checkpoints/00000000-0000-0000-0000-000000000000.staging/state.sqlite-journal",
);
const NAMESPACES: [&str; 5] = [
    "journals",
    "experiments",
    "admission",
    "exports",
    r"exports\outbox",
];

#[derive(Clone)]
pub(super) struct Scope {
    pub(super) path: PathBuf,
    pub(super) id: Uuid,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RootRecord {
    version: u8,
    root_id: Uuid,
    path: PathBuf,
    directory_id: String,
}

struct PinnedRoot {
    scope: Scope,
    pins: Vec<File>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlanRecord {
    version: u8,
    kind: String,
    root_id: Uuid,
    experiment_id: Uuid,
    trial_id: Uuid,
    definition_digest: String,
    journal: String,
}

pub(super) struct BoundPlan {
    pub(super) scope: Scope,
    bytes: Vec<u8>,
    launch_record: PathBuf,
    definitions_digest: String,
    _pins: Vec<File>,
}

fn invalid_component(value: &OsStr) -> bool {
    let Some(value) = value.to_str() else {
        return true;
    };
    let reserved = value
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    value.ends_with(['.', ' '])
        || value.contains(':')
        || matches!(
            reserved.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || reserved
            .strip_prefix("COM")
            .or_else(|| reserved.strip_prefix("LPT"))
            .is_some_and(|suffix| {
                matches!(
                    suffix,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}

fn canonical_dos(path: &Path) -> Result<PathBuf, Error> {
    let canonical = path.canonicalize().map_err(|_| Error::GateClosed)?;
    let normalized = canonical.to_str().ok_or(Error::GateClosed)?;
    let normalized = normalized.strip_prefix(r"\\?\").unwrap_or(normalized);
    Ok(PathBuf::from(normalized))
}

fn overlaps_protected(path: &Path, base: &Path) -> bool {
    let folded = |path: &Path| PathBuf::from(path.to_string_lossy().to_uppercase());
    let path = folded(path);
    [
        isolation::ROOT,
        "dev.mederium.desktop",
        "dev.mederium.development",
        "dev.mederium.simulation",
        "dev.mederium.memory-inspector",
    ]
    .iter()
    .any(|app| {
        let protected = folded(&base.join(app));
        path.starts_with(&protected) || protected.starts_with(&path)
    })
}

fn check_protected(path: &Path) -> Result<(), Error> {
    for base in [isolation::local_app_data()?, isolation::roaming_app_data()?] {
        if overlaps_protected(path, &canonical_dos(&base)?) {
            return Err(Error::GateClosed);
        }
    }
    Ok(())
}

fn root_parent(path: &Path) -> Result<Vec<File>, Error> {
    if path.as_os_str().encode_wide().count() + CHECKPOINT_SUFFIX.len() > 259 {
        return Err(Error::InvalidInput);
    }
    let mut components = path.components();
    let prefix = components.next();
    if !matches!(prefix, Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        || components.next() != Some(Component::RootDir)
        || components.as_path().as_os_str().is_empty()
        || components.any(|p| !matches!(p, Component::Normal(name) if !invalid_component(name)))
    {
        return Err(Error::InvalidInput);
    }
    let parent = path.parent().ok_or(Error::InvalidInput)?;
    let pins = isolation::pin_fixed_path(parent)?;
    let canonical = canonical_dos(parent)?.join(path.file_name().ok_or(Error::InvalidInput)?);
    if canonical.as_os_str() != path.as_os_str() {
        return Err(Error::GateClosed);
    }
    check_protected(&canonical)?;
    for ancestor in path.ancestors().skip(1) {
        match fs::symlink_metadata(ancestor.join(ROOT_RECORD)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(Error::GateClosed),
        }
    }
    Ok(pins)
}

fn directory_id(file: &File) -> Result<String, Error> {
    let info = isolation::file_information(file)?;
    Ok(format!(
        "{:08x}:{:08x}{:08x}",
        info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
    ))
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| Error::Storage)?;
    file.write_all(bytes).map_err(|_| Error::Storage)?;
    file.sync_all().map_err(|_| Error::Storage)
}

fn read_small(file: &File) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    file.take(4097)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.len() > 4096 {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

pub(super) async fn prepare(path: &Path) -> Result<(), Error> {
    let _parents = root_parent(path)?;
    match fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // Only the leaf may be new. The private subdirectories below are
            // created under a pinned, verified root.
            fs::create_dir(path).map_err(|_| Error::Storage)?;
        }
        Err(_) => return Err(Error::Storage),
    }
    let mut pins = isolation::pin_fixed_path(path)?;
    if canonical_dos(path)?.as_os_str() != path.as_os_str() {
        return Err(Error::GateClosed);
    }
    match fs::symlink_metadata(path.join(ROOT_RECORD)) {
        Ok(_) => return PinnedRoot::open(path).map(|_| ()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(Error::Storage),
    }
    if fs::read_dir(path)
        .map_err(|_| Error::Storage)?
        .next()
        .is_some()
    {
        return Err(Error::GateClosed);
    }
    let root = pins.last().ok_or(Error::InvariantViolation)?;
    let record = RootRecord {
        version: 1,
        root_id: Uuid::new_v4(),
        path: path.to_owned(),
        directory_id: directory_id(root)?,
    };
    for namespace in NAMESPACES {
        pins.push(artifact_directory(&path.join(namespace), true)?);
    }
    let ledger_path = path.join("admission").join("budget-v1.sqlite");
    let ledger = super::admission::Ledger::create_empty(&ledger_path)
        .await
        .map_err(|_| Error::Storage)?;
    ledger.close().await;
    write_new(&ledger_path.with_extension("initialized"), b"")?;
    let bytes = serde_json::to_vec(&record).map_err(|_| Error::InvariantViolation)?;
    write_new(&path.join(ROOT_RECORD), &bytes)
}

impl PinnedRoot {
    fn open(path: &Path) -> Result<Self, Error> {
        let _parents = root_parent(path)?;
        let mut pins = isolation::pin_fixed_path(path)?;
        if canonical_dos(path)?.as_os_str() != path.as_os_str() {
            return Err(Error::GateClosed);
        }
        let marker = open_artifact(&path.join(ROOT_RECORD))?;
        let record: RootRecord =
            serde_json::from_slice(&read_small(&marker)?).map_err(|_| Error::GateClosed)?;
        let root = pins.last().ok_or(Error::InvariantViolation)?;
        if record.version != 1
            || record.root_id.is_nil()
            || record.path.as_os_str() != path.as_os_str()
            || record.directory_id != directory_id(root)?
        {
            return Err(Error::GateClosed);
        }
        pins.push(marker);
        for namespace in NAMESPACES {
            pins.push(artifact_directory(&path.join(namespace), false)?);
        }
        isolation::verify_scoped_admission(&path.join("admission"))?;
        Ok(Self {
            scope: Scope {
                path: path.to_owned(),
                id: record.root_id,
            },
            pins,
        })
    }
}

fn valid_journal(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".sqlite") else {
        return false;
    };
    let mut parts = stem.split('.');
    let first = parts.next().unwrap_or_default();
    name.len() <= 96
        && !invalid_component(OsStr::new(name))
        && (1..=64).contains(&first.len())
        && first.as_bytes()[0].is_ascii_alphanumeric()
        && first
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && parts.all(|part| {
            (1..=16).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
        })
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl BoundPlan {
    pub(super) async fn open(
        path: &Path,
        journal: &str,
        digest: &str,
        experiment: Uuid,
        trial: Uuid,
    ) -> Result<Self, Error> {
        if !valid_journal(journal) || !valid_digest(digest) {
            return Err(Error::InvalidInput);
        }
        let PinnedRoot { scope, mut pins } = PinnedRoot::open(path)?;
        let directory = scope.path.join("journals");
        let record = open_artifact(&directory.join(format!("{journal}.plan.json")))?;
        let bytes = read_small(&record)?;
        let plan: PlanRecord = serde_json::from_slice(&bytes).map_err(|_| Error::GateClosed)?;
        if plan.version != 2
            || plan.kind != "managedEvaluationPlan"
            || plan.root_id != scope.id
            || plan.experiment_id != experiment
            || plan.trial_id != trial
            || plan.journal != journal
            || !valid_digest(&plan.definition_digest)
            || format!("{:x}", Sha256::digest(&bytes)) != digest
        {
            return Err(Error::GateClosed);
        }
        let launch_record = directory.join(format!("{journal}.native"));
        let journal_path = directory.join(journal);
        let mut journal = isolation::pin_journal(&journal_path)?;
        let mut header = [0; 100];
        journal
            .read_exact(&mut header)
            .map_err(|_| Error::Storage)?;
        if &header[..16] != b"SQLite format 3\0"
            || header[18..20] != [1, 1]
            || u32::from_be_bytes(header[60..64].try_into().unwrap()) != 3
            || u32::from_be_bytes(header[68..72].try_into().unwrap()) != 1296386098
        {
            return Err(Error::GateClosed);
        }
        // Use a read-only transaction on the pinned v3 database. Its digest
        // and frozen Fake definition must also agree with the separate record.
        let options = SqliteConnectOptions::new()
            .filename(&journal_path)
            .read_only(true)
            .busy_timeout(Duration::from_secs(1))
            .pragma("trusted_schema", "OFF");
        let mut db = SqliteConnection::connect_with(&options)
            .await
            .map_err(|_| Error::Storage)?;
        let (definition, frozen_digest, frozen_trial): (Vec<u8>, String, String) = sqlx::query_as(
            "SELECT definition,digest,trial FROM run WHERE id=1
             AND (SELECT count(*) FROM storage_binding)=1
             AND (SELECT digest FROM storage_binding)=?",
        )
        .bind(digest)
        .fetch_one(&mut db)
        .await
        .map_err(|_| Error::GateClosed)?;
        db.close().await.map_err(|_| Error::Storage)?;
        let frozen: serde_json::Value =
            serde_json::from_slice(&definition).map_err(|_| Error::GateClosed)?;
        if frozen_trial != trial.to_string()
            || frozen_digest != plan.definition_digest
            || format!("{:x}", Sha256::digest(&definition)) != frozen_digest
            || frozen["experimentId"] != experiment.to_string()
            || frozen["mode"] != "fake"
        {
            return Err(Error::GateClosed);
        }
        let definitions_digest = frozen["setup"]["definitionsDigest"]
            .as_str()
            .filter(|digest| valid_digest(digest))
            .ok_or(Error::GateClosed)?;
        pins.extend([record, journal]);
        Ok(Self {
            scope,
            bytes,
            launch_record,
            definitions_digest: definitions_digest.to_owned(),
            _pins: pins,
        })
    }

    pub(super) fn claim(
        &self,
        experiment: Uuid,
        trial: Uuid,
        reopen: bool,
    ) -> Result<Trial, Error> {
        if reopen {
            self.verify_launch()?;
        } else {
            // Keep proof of the first native claim outside the trial tree.
            // An unavailable or lost trial can never be recreated as Fresh.
            write_new(&self.launch_record, &self.bytes)?;
        }
        let mut owner = Trial::claim_scoped(experiment, trial, reopen, &self.scope)?;
        owner.expected_definitions_digest = Some(self.definitions_digest.clone());
        if reopen {
            self.verify_trial(&owner.binding_path())?;
        } else {
            write_new(&owner.binding_path(), &self.bytes)?;
        }
        Ok(owner)
    }

    pub(super) fn verify_launch(&self) -> Result<(), Error> {
        self.verify_trial(&self.launch_record)
    }

    pub(super) fn verify_trial(&self, path: &Path) -> Result<(), Error> {
        if read_small(&open_artifact(path)?)? != self.bytes {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}

impl Scope {
    pub(super) fn claim_source(&self, experiment: Uuid, source: Uuid) -> Result<Trial, Error> {
        let trial = Trial::claim_scoped(experiment, source, true, self)?;
        let bytes = read_small(&open_artifact(&trial.binding_path())?)?;
        let plan: PlanRecord = serde_json::from_slice(&bytes).map_err(|_| Error::GateClosed)?;
        if plan.version != 2
            || plan.kind != "managedEvaluationPlan"
            || plan.root_id != self.id
            || plan.trial_id != source
            || plan.experiment_id != experiment
        {
            return Err(Error::GateClosed);
        }
        Ok(trial)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_product_and_default_paths_and_either_overlap_direction() {
        let folder = Path::new(r"C:\synthetic\AppData");
        for app in [
            isolation::ROOT,
            "dev.mederium.desktop",
            "dev.mederium.development",
            "dev.mederium.simulation",
            "dev.mederium.memory-inspector",
        ] {
            let path = folder.join(app.to_ascii_uppercase());
            assert!(overlaps_protected(&path, folder));
            assert!(overlaps_protected(
                &path.join("worktrees").join("synthetic"),
                folder
            ));
        }
        assert!(overlaps_protected(folder, folder));
        assert!(overlaps_protected(folder.parent().unwrap(), folder));
        assert!(!overlaps_protected(
            &folder.join("dev.mederium.desktop-synthetic"),
            folder
        ));
        assert!(!overlaps_protected(
            &folder.join("separate").join("run"),
            folder
        ));
    }
}
