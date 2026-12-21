//! A research trial is a closed, offline state store, independent of G2.
use super::{
    isolation::{open_artifact, Trial},
    research_format as format,
    research_seed::{canonical, hash, Envelope, CAPABILITY, LIMIT, SCHEMA},
    Error,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
};
use uuid::Uuid;
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, MOVEFILE_WRITE_THROUGH,
};
const OBSERVATION: &str = "mederium-research-initial-observation-v1";

pub(super) struct Store {
    owner: Trial,
    trial_id: Uuid,
    root: PathBuf,
    _pin: std::fs::File,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Intent {
    experiment_id: Uuid,
    trial_id: Uuid,
    operation_id: Uuid,
    fingerprint: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Committed {
    format: String,
    intent: Intent,
    envelope: Envelope,
    artifact_raw: String,
    receipt: Value,
}

fn present(path: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(Error::Storage),
    }
}

fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    let file = open_artifact(path)?;
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Storage)?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

fn create(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|_| Error::Storage)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| Error::Storage)
}

fn publish(staged: &Path, destination: &Path) -> Result<(), Error> {
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let source = wide(staged);
    let target = wide(destination);
    // SAFETY: both buffers are live, NUL-terminated paths in one pinned directory.
    // No replacement or inter-volume copy is allowed, including on retry.
    if unsafe { MoveFileExW(source.as_ptr(), target.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(Error::Storage);
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum InstallBoundary {
    InputVerified,
    IntentSynced,
    StagingSynced,
    Published,
}

impl Store {
    pub(super) fn new(owner: Trial, trial_id: Uuid, fresh: bool) -> Result<Self, Error> {
        let (root, pin) = owner.artifact_root("research-state", fresh)?;
        Ok(Self {
            owner,
            trial_id,
            root,
            _pin: pin,
        })
    }

    fn has_pending_install(&self) -> Result<bool, Error> {
        Ok(present(&self.root.join("install.intent"))?
            || present(&self.root.join("state.pending"))?)
    }

    pub(super) fn prepare(&self) -> Result<Value, Error> {
        if self.has_pending_install()? || present(&self.root.join("state.seed"))? {
            return Err(Error::Conflict);
        }
        let (inbox, _) = self.owner.artifact_root("research-input", true)?;
        Ok(json!({"inputDirectory":inbox, "filePattern":"<artifact.id>.json"}))
    }

    fn intent(&self, operation: Uuid, envelope: &Envelope) -> Result<Intent, Error> {
        if operation.is_nil() {
            return Err(Error::InvalidInput);
        }
        Ok(Intent {
            experiment_id: self.owner.experiment_id,
            trial_id: self.trial_id,
            operation_id: operation,
            fingerprint: hash(&canonical(&(
                self.owner.experiment_id,
                self.trial_id,
                operation,
                envelope,
            ))?),
        })
    }

    pub(super) fn install(&self, operation: Uuid, envelope: Envelope) -> Result<Value, Error> {
        self.install_at(operation, envelope, |_| Ok(()))
    }

    fn install_at(
        &self,
        operation: Uuid,
        envelope: Envelope,
        boundary: impl Fn(InstallBoundary) -> Result<(), Error>,
    ) -> Result<Value, Error> {
        envelope.validate()?;
        let intent = self.intent(operation, &envelope)?;
        if let Some(record) = self.load()? {
            return if record.intent == intent {
                Ok(record.receipt)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.has_pending_install()? {
            return Err(Error::Conflict);
        }
        let (inbox, _pin) = self.owner.artifact_root("research-input", false)?;
        let path = inbox.join(format!("{}.json", envelope.artifact.id));
        let raw = bounded(&path, LIMIT)?;
        let state = envelope.verify(&raw)?;
        boundary(InstallBoundary::InputVerified)?;
        let receipt = Self::receipt(&intent, &envelope, &state)?;
        let record = Committed {
            format: format::VERSION.into(),
            intent,
            envelope,
            artifact_raw: String::from_utf8(raw).map_err(|_| Error::InvalidInput)?,
            receipt: receipt.clone(),
        };
        let bytes = format::encode(&canonical(&record)?).map_err(|_| Error::InvalidInput)?;
        create(
            &self.root.join("install.intent"),
            &canonical(&record.intent)?,
        )?;
        boundary(InstallBoundary::IntentSynced)?;
        let staged = self.root.join("state.pending");
        create(&staged, &bytes)?;
        boundary(InstallBoundary::StagingSynced)?;
        publish(&staged, &self.root.join("state.seed"))?;
        boundary(InstallBoundary::Published)?;
        Ok(receipt)
    }

    #[cfg(test)]
    pub(super) fn prototype_read(&self) -> Result<(super::research_seed::State, Value), Error> {
        let record = self.load()?.ok_or(Error::GateClosed)?;
        let state = record.envelope.verified_state(record.artifact_raw.as_bytes())?;
        Ok((state, record.receipt))
    }

    fn load(&self) -> Result<Option<Committed>, Error> {
        let path = self.root.join("state.seed");
        if !present(&path)? {
            return Ok(None);
        }
        let raw = format::decode(&bounded(&path, format::MAX_CONTAINER)?)
            .map_err(|_| Error::GateClosed)?;
        let record: Committed = serde_json::from_slice(&raw).map_err(|_| Error::GateClosed)?;
        let expected = self.intent(record.intent.operation_id, &record.envelope)?;
        let state = record.envelope.verify(record.artifact_raw.as_bytes())?;
        if record.format != format::VERSION
            || record.intent != expected
            || bounded(&self.root.join("install.intent"), 1024)? != canonical(&expected)?
            || record.receipt != Self::receipt(&expected, &record.envelope, &state)?
            || canonical(&record)? != raw
            || present(&self.root.join("state.pending"))?
        {
            return Err(Error::GateClosed);
        }
        Ok(Some(record))
    }

    pub(super) fn status(&self) -> Result<Value, Error> {
        if let Some(record) = self.load()? {
            return Ok(
                json!({"state":"ReadyStopped", "canAdvance":false, "receipt":record.receipt}),
            );
        }
        let partial = self.has_pending_install()?;
        Ok(json!({"state":if partial {"Quarantined"} else {"Uninitialized"}, "canAdvance":false}))
    }

    fn receipt(intent: &Intent, envelope: &Envelope, state: &Value) -> Result<Value, Error> {
        let residents = state["residents"].as_array().ok_or(Error::InvalidInput)?;
        let values: Vec<_> = residents
            .iter()
            .map(|r| {
                json!({
                    "agentId":r["agentId"], "origin":"researchAssigned",
                    "stamina":r["stamina"],"shortCapacity":r["shortCapacity"],
                    "longCapacity":r["longCapacity"],"vigor":r["vigor"],
                    "frontier":r["frontier"],"memoryRevision":r["memoryRevision"],
                    "assessed":null,"productEquivalence":"unverified"
                })
            })
            .collect();
        Ok(json!({
            "state":"ReadyStopped","executable":false,
            "experimentId":intent.experiment_id,"trialId":intent.trial_id,
            "operationId":intent.operation_id,"fingerprint":intent.fingerprint,
            "capability":CAPABILITY,"schema":SCHEMA,"format":format::VERSION,
            "artifactId":envelope.artifact.id,"artifactSha256":envelope.artifact.sha256,
            "effectiveStateSha256":hash(&canonical(state)?),
            "observation":{
                "contract":OBSERVATION, "source":"ResearchSeed",
                "startCoordinate":state["coordinate"],"residents":values,
                "completedTurns":0,"physicalTurns":0,"executions":0,"compactions":0,
                "reportedUsage":null,"accountingEntries":0
            }
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const SEED: &str =
        include_str!("../../../../scripts/experiment_harness/fixtures/research-seed-v1.json");
    fn envelope() -> Envelope {
        serde_json::from_str(include_str!(
            "../../../../scripts/experiment_harness/fixtures/research-envelope-v1.json"
        ))
        .unwrap()
    }
    #[test]
    fn prototype_read_returns_the_typed_verified_b1_state() {
        let id = Uuid::new_v4();
        let trial = Uuid::new_v4();
        let operation = Uuid::new_v4();
        let owner = Trial::claim_research(id, trial, false).unwrap();
        let store = Store::new(owner, trial, true).unwrap();
        let inbox = store.prepare().unwrap()["inputDirectory"]
            .as_str()
            .unwrap()
            .to_owned();
        fs::write(
            Path::new(&inbox).join(format!("{}.json", envelope().artifact.id)),
            SEED,
        )
        .unwrap();
        store.install(operation, envelope()).unwrap();
        let (state, receipt) = store.prototype_read().unwrap();
        assert_eq!(state.coordinate, 386);
        assert_eq!(state.residents.len(), 1);
        assert_eq!(state.residents[0].ability_origin, "researchAssigned");
        assert_eq!(receipt["observation"]["completedTurns"], 0);
        assert_eq!(receipt["executable"], false);
    }

    #[test]
    fn write_failure_at_each_install_boundary_cannot_publish_partial_state() {
        use InstallBoundary::*;
        for (interrupted, expected) in [
            (InputVerified, "Uninitialized"),
            (IntentSynced, "Quarantined"),
            (StagingSynced, "Quarantined"),
            (Published, "ReadyStopped"),
        ] {
            let id = Uuid::new_v4();
            let trial = Uuid::new_v4();
            let operation = Uuid::new_v4();
            let owner = Trial::claim_research(id, trial, false).unwrap();
            let store = Store::new(owner, trial, true).unwrap();
            let inbox = store.prepare().unwrap()["inputDirectory"]
                .as_str()
                .unwrap()
                .to_owned();
            let artifact = Path::new(&inbox).join(format!("{}.json", envelope().artifact.id));
            fs::write(&artifact, SEED).unwrap();
            assert!(matches!(
                store.install_at(operation, envelope(), |step| {
                    if step == interrupted {
                        Err(Error::Storage)
                    } else {
                        Ok(())
                    }
                }),
                Err(Error::Storage)
            ));
            assert!(matches!(
                Trial::claim_research(id, trial, true),
                Err(Error::Conflict)
            ));
            drop(store);
            let owner = Trial::claim_research(id, trial, true).unwrap();
            let store = Store::new(owner, trial, false).unwrap();
            let status = store.status().unwrap();
            assert_eq!(status["state"], expected, "{interrupted:?}");
            match interrupted {
                InputVerified => assert!(store.install(operation, envelope()).is_ok()),
                IntentSynced | StagingSynced => {
                    assert!(matches!(
                        store.install(operation, envelope()),
                        Err(Error::Conflict)
                    ));
                }
                Published => {
                    let mut changed = envelope();
                    changed.artifact.sha256 = "0".repeat(64);
                    assert!(matches!(
                        store.install(operation, changed),
                        Err(Error::Conflict)
                    ));
                    fs::write(&artifact, b"replacement inbox input").unwrap();
                    assert_eq!(
                        store.install(operation, envelope()).unwrap(),
                        status["receipt"]
                    );
                }
            }
        }
    }

    #[test]
    fn root_claim_and_staging_write_failure_leave_no_accepted_state() {
        let id = Uuid::new_v4();
        let trial = Uuid::new_v4();
        drop(Trial::claim_research(id, trial, false).unwrap());
        let owner = Trial::claim_research(id, trial, true).unwrap();
        assert!(Store::new(owner, trial, false).is_err());

        let trial = Uuid::new_v4();
        let owner = Trial::claim_research(id, trial, false).unwrap();
        let store = Store::new(owner, trial, true).unwrap();
        let inbox = store.prepare().unwrap()["inputDirectory"]
            .as_str()
            .unwrap()
            .to_owned();
        fs::write(
            Path::new(&inbox).join(format!("{}.json", envelope().artifact.id)),
            SEED,
        )
        .unwrap();
        let operation = Uuid::new_v4();
        assert!(matches!(
            store.install_at(operation, envelope(), |step| {
                if step == InstallBoundary::IntentSynced {
                    fs::create_dir(store.root.join("state.pending")).unwrap();
                }
                Ok(())
            }),
            Err(Error::Storage)
        ));
        assert!(!store.root.join("state.seed").exists());
        assert_eq!(store.status().unwrap()["state"], "Quarantined");
    }

    #[test]
    fn research_quarantine_rejects_prepare_and_install_after_reopen() {
        for files in [
            vec![("state.pending", "")],
            vec![("state.pending", "interrupted")],
            vec![("install.intent", "")],
            vec![
                ("install.intent", "broken"),
                ("state.pending", "interrupted"),
            ],
        ] {
            let id = Uuid::new_v4();
            let trial = Uuid::new_v4();
            let op = Uuid::new_v4();
            let owner = Trial::claim_research(id, trial, false).unwrap();
            let mut store = Store::new(owner, trial, true).unwrap();
            let inbox = store.root.parent().unwrap().join("research-input");
            for (name, body) in &files {
                fs::write(store.root.join(name), body).unwrap();
            }
            for _ in 0..2 {
                assert_eq!(
                    store.status().unwrap(),
                    json!({"state":"Quarantined","canAdvance":false})
                );
                assert!(matches!(store.prepare(), Err(Error::Conflict)), "{files:?}");
                assert!(matches!(
                    store.install(op, envelope()),
                    Err(Error::Conflict)
                ));
                assert!(!inbox.exists());
                assert_eq!(fs::read_dir(&store.root).unwrap().count(), files.len());
                for (name, body) in &files {
                    assert_eq!(fs::read_to_string(store.root.join(name)).unwrap(), *body);
                }
                drop(store);
                store = Store::new(
                    Trial::claim_research(id, trial, true).unwrap(),
                    trial,
                    false,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn research_store_reopens_and_rejects_pending() {
        let id = Uuid::new_v4();
        let trial = Uuid::new_v4();
        let operation = Uuid::new_v4();
        let owner = Trial::claim_research(id, trial, false).unwrap();
        let (inbox, _pin) = owner.artifact_root("research-input", true).unwrap();
        let artifact = inbox.join(format!("{}.json", envelope().artifact.id));
        std::fs::write(&artifact, SEED).unwrap();
        let store = Store::new(owner, trial, true).unwrap();
        let first = store.install(operation, envelope()).unwrap();
        assert_eq!(first["observation"]["completedTurns"], 0);
        assert_eq!(first["observation"]["startCoordinate"], 386);
        assert_eq!(first["executable"], false);
        assert_eq!(first, store.install(operation, envelope()).unwrap());
        assert!(store.install(Uuid::new_v4(), envelope()).is_err());
        drop(store);
        let owner = Trial::claim_research(id, trial, true).unwrap();
        let reopened = Store::new(owner, trial, false).unwrap();
        assert_eq!(first, reopened.status().unwrap()["receipt"]);
        assert_eq!(std::fs::read_to_string(artifact).unwrap(), SEED);
        assert!(matches!(reopened.prepare(), Err(Error::Conflict)));
        assert_eq!(reopened.install(operation, envelope()).unwrap(), first);
        let sealed = fs::read(reopened.root.join("state.seed")).unwrap();
        fs::write(reopened.root.join("state.pending"), "").unwrap();
        assert!(reopened.status().is_err());
        assert!(reopened.prepare().is_err());
        assert!(reopened.install(operation, envelope()).is_err());
        assert_eq!(fs::read(reopened.root.join("state.seed")).unwrap(), sealed);

        let trial = Uuid::new_v4();
        let owner = Trial::claim_research(id, trial, false).unwrap();
        let (dir, _pin) = owner.artifact_root("research-state", true).unwrap();
        std::fs::write(dir.join("install.intent"), b"broken").unwrap();
        let pending = Store::new(owner, trial, false).unwrap();
        assert_eq!(pending.status().unwrap()["state"], "Quarantined");
        assert!(pending.install(operation, envelope()).is_err());
    }
}
