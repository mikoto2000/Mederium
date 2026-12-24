//! Storage contract for canonical Windows offline evaluations.
use super::{
    fork_contract::{Lineage, ScopedFork},
    isolation::{self, artifact_directory, open_artifact, Trial},
    storage_binding::{self, TrialBinding},
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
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
    #[serde(default)]
    lineage_digest: Option<String>,
}

pub(super) struct ScopedJournal {
    pub(super) db: SqliteConnection,
    pub(super) plan: Value,
    pub(super) plan_digest: String,
    pub(super) snapshot: Value,
    pub(super) command: Option<String>,
    lineage: Option<Lineage>,
    bytes: Vec<u8>,
    pins: Vec<File>,
}

pub(super) struct BoundPlan {
    pub(super) scope: Scope,
    bytes: Vec<u8>,
    launch_record: PathBuf,
    binding: TrialBinding,
    frozen: FrozenFake,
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

const PROTECTED_APPS: [&str; 5] = [
    isolation::ROOT,
    "dev.mederium.desktop",
    "dev.mederium.development",
    "dev.mederium.simulation",
    "dev.mederium.memory-inspector",
];

fn overlaps(path: &Path, protected: &Path) -> bool {
    let folded = |path: &Path| PathBuf::from(path.to_string_lossy().to_uppercase());
    let path = folded(path);
    let protected = folded(protected);
    path.starts_with(&protected) || protected.starts_with(&path)
}

fn check_protected_at(path: &Path, base: &Path) -> Result<(), Error> {
    for app in PROTECTED_APPS {
        let protected = base.join(app);
        if overlaps(path, &protected) {
            return Err(Error::GateClosed);
        }
        match fs::symlink_metadata(&protected) {
            Ok(_) if overlaps(path, &canonical_dos(&protected)?) => return Err(Error::GateClosed),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(Error::GateClosed),
        }
    }
    Ok(())
}

fn check_protected(path: &Path) -> Result<(), Error> {
    for base in [isolation::local_app_data()?, isolation::roaming_app_data()?] {
        check_protected_at(path, &canonical_dos(&base)?)?;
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
        Ok(_) => return PinnedRoot::open(path).await.map(|_| ()),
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
        version: 2,
        root_id: Uuid::new_v4(),
        path: path.to_owned(),
        directory_id: directory_id(root)?,
    };
    for namespace in NAMESPACES {
        pins.push(artifact_directory(&path.join(namespace), true)?);
    }
    let ledger_path = path.join("admission").join("budget-v1.sqlite");
    let ledger = super::admission::Ledger::create_scoped(&ledger_path, record.root_id)
        .await
        .map_err(|_| Error::Storage)?;
    ledger.close().await;
    write_new(&ledger_path.with_extension("initialized"), b"")?;
    let bytes = serde_json::to_vec(&record).map_err(|_| Error::InvariantViolation)?;
    write_new(&path.join(ROOT_RECORD), &bytes)
}

impl PinnedRoot {
    async fn open(path: &Path) -> Result<Self, Error> {
        let _parents = root_parent(path)?;
        let mut pins = isolation::pin_fixed_path(path)?;
        if canonical_dos(path)?.as_os_str() != path.as_os_str() {
            return Err(Error::GateClosed);
        }
        let marker = open_artifact(&path.join(ROOT_RECORD))?;
        let record: RootRecord =
            serde_json::from_slice(&read_small(&marker)?).map_err(|_| Error::GateClosed)?;
        let root = pins.last().ok_or(Error::InvariantViolation)?;
        if record.version != 2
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
        let admission = path.join("admission");
        isolation::verify_scoped_admission(&admission)?;
        pins.push(
            storage_binding::verify_admission(&admission.join("budget-v1.sqlite"), record.root_id)
                .await?,
        );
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

pub(super) fn valid_digest(digest: &str) -> bool {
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
        let PinnedRoot { scope, mut pins } = PinnedRoot::open(path).await?;
        let directory = scope.path.join("journals");
        let launch_record = directory.join(format!("{journal}.native"));
        let ScopedJournal {
            db,
            plan,
            plan_digest,
            lineage,
            bytes,
            pins: journal_pins,
            ..
        } = read_journal(&scope, journal, digest, experiment, trial, false).await?;
        db.close().await.map_err(|_| Error::Storage)?;
        let frozen = FrozenFake::read(plan, lineage)?;
        let binding = TrialBinding {
            root_id: scope.id,
            experiment_id: experiment,
            trial_id: trial,
            plan_digest,
        };
        pins.extend(journal_pins);
        Ok(Self {
            scope,
            bytes,
            launch_record,
            binding,
            frozen,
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
        owner.binding = Some(self.binding.clone());
        owner.frozen = Some(self.frozen.clone());
        if reopen {
            self.verify_trial(&owner.binding_path())?;
        } else {
            write_new(&owner.binding_path(), &self.bytes)?;
        }
        Ok(owner)
    }

    pub(super) async fn verify_database(&self, path: &Path) -> Result<File, Error> {
        self.binding.verify(path).await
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

async fn read_journal(
    scope: &Scope,
    name: &str,
    digest: &str,
    experiment: Uuid,
    trial: Uuid,
    source: bool,
) -> Result<ScopedJournal, Error> {
    if !valid_journal(name) || !valid_digest(digest) {
        return Err(Error::InvalidInput);
    }
    let directory = scope.path.join("journals");
    let record = open_artifact(&directory.join(format!("{name}.plan.json")))?;
    let bytes = read_small(&record)?;
    let plan: PlanRecord = serde_json::from_slice(&bytes).map_err(|_| Error::GateClosed)?;
    if plan.version != 2
        || plan.kind != "managedEvaluationPlan"
        || plan.root_id != scope.id
        || plan.experiment_id != experiment
        || plan.trial_id != trial
        || plan.journal != name
        || !valid_digest(&plan.definition_digest)
        || format!("{:x}", Sha256::digest(&bytes)) != digest
    {
        return Err(Error::GateClosed);
    }
    let journal_path = directory.join(name);
    let mut journal = if source {
        // A fork source must be settled. A read-only file pin protects
        // both the immutable inspection and the later copy from a new writer.
        let pin = open_artifact(&journal_path)?;
        require_settled(&journal_path)?;
        pin
    } else {
        isolation::pin_database(&journal_path)?
    };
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
    let options = SqliteConnectOptions::new()
        .filename(&journal_path)
        .read_only(true)
        .immutable(source)
        .busy_timeout(Duration::from_secs(1))
        .pragma("trusted_schema", "OFF");
    let mut db = SqliteConnection::connect_with(&options)
        .await
        .map_err(|_| Error::Storage)?;
    let (definition, plan_digest, frozen_trial, snapshot, command) =
        sqlx::query_as::<_, (Vec<u8>, String, String, Vec<u8>, Option<String>)>(
            "SELECT definition,digest,trial,snapshot,command FROM run WHERE id=1
             AND (SELECT count(*) FROM storage_binding)=1
             AND (SELECT digest FROM storage_binding)=?",
        )
        .bind(digest)
        .fetch_one(&mut db)
        .await
        .map_err(|_| Error::GateClosed)?;
    let frozen: Value = serde_json::from_slice(&definition).map_err(|_| Error::GateClosed)?;
    if frozen_trial != trial.to_string()
        || plan_digest != plan.definition_digest
        || format!("{:x}", Sha256::digest(&definition)) != plan_digest
        || frozen["experimentId"] != experiment.to_string()
        || frozen["mode"] != "fake"
    {
        return Err(Error::GateClosed);
    }
    let snapshot: Value = serde_json::from_slice(&snapshot).map_err(|_| Error::GateClosed)?;
    let lineage = snapshot.get("lineage").ok_or(Error::GateClosed)?;
    let lineage = if lineage.is_null() {
        if plan.lineage_digest.is_some() {
            return Err(Error::GateClosed);
        }
        None
    } else {
        let encoded = serde_json::to_vec(lineage).map_err(|_| Error::GateClosed)?;
        if plan.lineage_digest != Some(format!("{:x}", Sha256::digest(&encoded))) {
            return Err(Error::GateClosed);
        }
        Some(serde_json::from_value(lineage.clone()).map_err(|_| Error::GateClosed)?)
    };
    Ok(ScopedJournal {
        db,
        plan: frozen,
        plan_digest,
        snapshot,
        command,
        lineage,
        bytes,
        pins: vec![record, journal],
    })
}

pub(super) fn require_settled(path: &Path) -> Result<(), Error> {
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        match fs::symlink_metadata(sidecar) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(Error::GateClosed),
        }
    }
    Ok(())
}

impl Scope {
    pub(super) async fn claim_source(
        &self,
        experiment: Uuid,
        fork: &ScopedFork<'_>,
    ) -> Result<(Trial, Vec<File>), Error> {
        let source = fork.lineage.source_trial_id;
        let mut trial = Trial::claim_scoped(experiment, source, true, self)?;
        let trial_record = open_artifact(&trial.binding_path())?;
        let bytes = read_small(&trial_record)?;
        let plan: PlanRecord = serde_json::from_slice(&bytes).map_err(|_| Error::GateClosed)?;
        let mut journal = read_journal(
            self,
            &plan.journal,
            &format!("{:x}", Sha256::digest(&bytes)),
            experiment,
            source,
            true,
        )
        .await?;
        let launch = open_artifact(
            &self
                .path
                .join("journals")
                .join(format!("{}.native", plan.journal)),
        )?;
        if journal.bytes != bytes || read_small(&launch)? != bytes {
            return Err(Error::GateClosed);
        }
        fork.verify_journal(&mut journal).await?;
        journal.db.close().await.map_err(|_| Error::Storage)?;
        trial.binding = Some(TrialBinding {
            root_id: self.id,
            experiment_id: experiment,
            trial_id: source,
            plan_digest: journal.plan_digest,
        });
        journal.pins.extend([trial_record, launch]);
        Ok((trial, journal.pins))
    }
}

#[derive(Clone)]
pub(super) struct FrozenFake {
    initialize: Value,
    capture: Vec<Value>,
    plan: Value,
    lineage: Option<Lineage>,
    baseline: bool,
}

impl FrozenFake {
    fn read(plan: Value, lineage: Option<Lineage>) -> Result<Self, Error> {
        let mut settings = plan["setup"]
            .as_object()
            .cloned()
            .ok_or(Error::GateClosed)?;
        if !settings
            .get("definitionsDigest")
            .and_then(Value::as_str)
            .is_some_and(valid_digest)
        {
            return Err(Error::GateClosed);
        }
        let baseline = match settings.remove("baselineEvidence") {
            None => false,
            Some(value) if value == 1 => true,
            _ => return Err(Error::GateClosed),
        };
        settings.insert("settingsVersion".into(), json!(1));
        let mut prior = 0;
        let mut capture = Vec::new();
        let phases = plan["phases"].as_array().ok_or(Error::GateClosed)?;
        for phase in phases {
            let Some(policy) = phase["options"].get("capture") else {
                continue;
            };
            let target = phase["target"]
                .as_i64()
                .filter(|target| *target > prior)
                .ok_or(Error::GateClosed)?;
            let public = policy["public"].as_bool().ok_or(Error::GateClosed)?;
            let memory = policy["memory"].as_bool().ok_or(Error::GateClosed)?;
            let approval = policy["approvalRef"].as_str().ok_or(Error::GateClosed)?;
            if (!public && !memory) || Uuid::parse_str(approval).is_err() {
                return Err(Error::GateClosed);
            }
            capture.push(
                json!({"boundary": target, "from": prior, "approvalRef": approval,
                                "public": public, "memory": memory}),
            );
            if public {
                prior = target;
            }
        }
        if baseline {
            settings.insert("capturePolicy".into(), json!(capture));
        }
        Ok(Self {
            initialize: Value::Object(settings),
            capture,
            plan,
            lineage,
            baseline,
        })
    }

    pub(super) fn fork<'a>(
        &'a self,
        scope: &'a Scope,
        params: &super::Restore,
    ) -> Result<ScopedFork<'a>, &'static str> {
        let lineage = self
            .lineage
            .as_ref()
            .filter(|lineage| lineage.admits(params))
            .ok_or("ForkLineageMismatch")?;
        Ok(ScopedFork {
            scope,
            lineage,
            child_plan: &self.plan,
        })
    }

    fn phases(&self) -> &[Value] {
        self.plan["phases"].as_array().expect("validated phases")
    }

    pub(super) fn verify_initialize(&self, input: &Value) -> Result<(), &'static str> {
        if self.lineage.is_some() {
            return Err("ForkLineageMismatch");
        }
        if input["definitionsDigest"] != self.initialize["definitionsDigest"] {
            return Err("StorageDefinitionMismatch");
        }
        if input != &self.initialize {
            return Err("StorageInitializationMismatch");
        }
        Ok(())
    }

    pub(super) fn verify_fake_grant(
        &self,
        request: &Value,
        experiment: Uuid,
        trial: Uuid,
    ) -> Result<(), &'static str> {
        let phase = request["phase"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .filter(|i| *i < self.phases().len())
            .ok_or("StorageApprovalMismatch")?;
        let mut grant = self.phases()[phase]["options"]["fakeGrant"]
            .as_object()
            .cloned()
            .ok_or("StorageApprovalMismatch")?;
        let settings = &self.initialize["fakeSettings"];
        let selected = self.phases()[..=phase]
            .iter()
            .rev()
            .find_map(|p| p["change"].get("profileId"));
        let model = match selected {
            Some(profile) if profile != &settings["profileId"] => settings["alternateModels"]
                .as_array()
                .and_then(|models| models.iter().find(|model| &model["profileId"] == profile))
                .ok_or("StorageApprovalMismatch")?,
            _ => settings,
        };
        let connection = model["connectionId"]
            .as_str()
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or("StorageApprovalMismatch")?;
        grant
            .entry("resource")
            .or_insert_with(|| json!({"mode": "unrestricted"}));
        let fields = json!({
            "experiment": experiment, "trial": trial, "phase": phase,
            "route": format!("https://{}.invalid/v1", connection.simple()),
            "model": model["model"], "connectionId": connection, "profileId": model["profileId"],
            "connectionRevision": 1, "routeRevision": 1, "profileRevision": 1, "contractRevision": 1,
        });
        grant.extend(fields.as_object().expect("binding object").clone());
        if request != &Value::Object(grant) {
            return Err("StorageApprovalMismatch");
        }
        Ok(())
    }

    pub(super) fn permits_budget(
        &self,
        target: i64,
        id: Option<Uuid>,
        version: Option<u32>,
    ) -> bool {
        let Some(phase) = self.phases().iter().find(|phase| phase["target"] == target) else {
            return false;
        };
        match phase["options"].get("fakeGrant") {
            Some(grant) => {
                id.is_some_and(|id| grant["id"] == id.to_string())
                    && version.is_some_and(|version| grant["version"] == version)
            }
            None => id.is_none() && version.is_none(),
        }
    }

    pub(super) fn permits_capture(
        &self,
        completed: i64,
        approval: Uuid,
        boundary: Option<i64>,
        target: Option<i64>,
        memory: bool,
    ) -> bool {
        if self.baseline {
            // The installed, frozen baseline policy performs the bounded range check.
            return boundary.is_some();
        }
        let approval = approval.to_string();
        boundary.is_none()
            && self.capture.iter().any(|policy| {
                policy["boundary"] == completed
                    && policy["approvalRef"] == approval
                    && (if memory {
                        policy["memory"] == true && target.is_none()
                    } else {
                        policy["public"] == true && target == Some(completed)
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_product_and_default_paths_and_either_overlap_direction() {
        let folder = Path::new(r"C:\synthetic\AppData");
        for app in PROTECTED_APPS {
            let path = folder.join(app.to_ascii_uppercase());
            assert!(overlaps(&path, &folder.join(app)));
            assert!(overlaps(
                &path.join("worktrees").join("synthetic"),
                &folder.join(app)
            ));
            assert!(overlaps(folder, &path));
            assert!(overlaps(folder.parent().unwrap(), &path));
        }
        assert!(check_protected_at(&folder.join("dev.mederium.desktop-synthetic"), folder).is_ok());
        assert!(check_protected_at(&folder.join("separate").join("run"), folder).is_ok());
    }

    #[test]
    fn rejects_the_real_destination_of_a_synthetic_protected_alias() {
        let scratch = std::env::temp_dir().join(format!("protected-alias-{}", Uuid::new_v4()));
        let folder = scratch.join("AppData");
        let destination = scratch.join("protected");
        let nested = destination.join("nested");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir(&folder).unwrap();
        let alias = folder.join("dev.mederium.desktop");
        let sentinel = destination.join("sentinel");
        fs::write(&sentinel, b"unchanged").unwrap();
        isolation::tests::make_test_junction(&alias, &destination);
        let result = check_protected_at(
            &canonical_dos(&nested).unwrap(),
            &canonical_dos(&folder).unwrap(),
        );
        fs::remove_dir(alias).unwrap();
        assert_eq!(result, Err(Error::GateClosed));
        assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged");
        fs::remove_file(sentinel).unwrap();
        fs::remove_dir(nested).unwrap();
        fs::remove_dir(destination).unwrap();
        fs::remove_dir(folder).unwrap();
        fs::remove_dir(scratch).unwrap();
    }
}
