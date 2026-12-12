//! Exercises the worker through the same inherited pipes as an external client.
#![cfg(all(windows, feature = "experiment-dev"))]

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};
use uuid::Uuid;

struct Worker {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    experiment: Uuid,
    trial: Uuid,
}

impl Worker {
    fn command(experiment: Uuid, trial: Uuid) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mederium-experiment-dev"));
        command
            .arg(product_contract())
            .args([experiment.to_string(), trial.to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn start() -> Self {
        let experiment = Uuid::new_v4();
        let trial = Uuid::new_v4();
        let child = Self::command(experiment, trial).spawn().unwrap();
        Self::from_child(child, experiment, trial)
    }

    fn reopen(experiment: Uuid, trial: Uuid) -> Self {
        let child = Self::command(experiment, trial)
            .arg("--reopen")
            .spawn()
            .unwrap();
        Self::from_child(child, experiment, trial)
    }

    fn from_child(mut child: Child, experiment: Uuid, trial: Uuid) -> Self {
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input: Some(input),
            output,
            experiment,
            trial,
        }
    }

    fn request(&self, method: &str, params: Value) -> Value {
        json!({
            "protocolVersion": 1, "trialId": self.trial,
            "operationId": Uuid::new_v4(), "method": method, "params": params
        })
    }

    fn send(&mut self, request: Value) -> Value {
        let response = self.send_line(&request.to_string());
        assert_eq!(response["operationId"], request["operationId"]);
        response
    }

    fn send_line(&mut self, line: &str) -> Value {
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
        self.receive()
    }

    fn receive(&mut self) -> Value {
        let mut line = String::new();
        if self.output.read_line(&mut line).unwrap() == 0 {
            let mut error = String::new();
            std::io::Read::read_to_string(self.child.stderr.as_mut().unwrap(), &mut error).unwrap();
            panic!("worker closed the protocol pipe: {error}");
        }
        serde_json::from_str(&line).unwrap()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn worker_negotiates_only_offline_capabilities_and_shuts_down() {
    let mut worker = Worker::start();
    let hello = worker.send(worker.request("hello", json!({})));
    assert_eq!(hello["status"], "completed");
    assert_eq!(hello["result"]["realApi"], false);
    assert_eq!(hello["result"]["protocolVersion"], 1);
    assert_eq!(hello["result"]["definitionContract"], product_contract());
    assert!(hello["result"]["capabilities"]
        .as_array()
        .unwrap()
        .contains(&json!("runFixedSummary")));
    let mut fixed = worker.request(
        "runFixedSummary",
        json!({"id": Uuid::new_v4(), "version": 1}),
    );
    fixed["expectedRevision"] = json!(0);
    let denied = worker.send(fixed);
    assert_eq!(denied["error"]["code"], "ReadinessBlocked");
    let status = worker.send(worker.request("status", json!({})));
    assert_eq!(status["result"]["state"], "Empty");
    let shutdown = worker.send(worker.request("shutdown", json!({})));
    assert_eq!(shutdown["status"], "completed");
    assert!(worker.child.wait().unwrap().success());
}

fn product_fixture() -> &'static Value {
    static FIXTURE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    FIXTURE.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../scripts/experiment_harness/fixtures/product-definitions-v2.json"
        ))
        .unwrap()
    })
}

fn product_contract() -> &'static str {
    product_fixture()["definitions"]["contractVersion"]
        .as_str()
        .unwrap()
}

fn approved_definitions() -> Value {
    let fixture = product_fixture();
    json!({
        "definitions": fixture["definitions"], "definitionsDigest": fixture["digest"],
        "settingsVersion": 1, "approvalRef": Uuid::new_v4()
    })
}

#[test]
fn only_approved_definitions_initialize_once_and_never_start_inference() {
    let mut worker = Worker::start();
    let mut init = worker.request("initialize", approved_definitions());
    init["expectedRevision"] = json!(0);
    let mut bad_digest = init.clone();
    bad_digest["params"]["definitions"]["world"]["name"] = json!("書き換え");
    assert_eq!(worker.send(bad_digest)["error"]["code"], "InvalidInput");
    let mut forbidden = init.clone();
    forbidden["params"]["apiKey"] = json!("not-an-api-key");
    assert_eq!(worker.send(forbidden)["error"]["code"], "InvalidInput");
    let response = worker.send(init.clone());
    assert_eq!(response["status"], "completed", "{response}");
    assert_eq!(response["stateRevision"], 1);
    assert_eq!(response["result"]["state"], "Paused");
    assert_eq!(response["result"]["completedTurns"], 0);
    assert_eq!(response["result"]["runIntent"], false);
    assert_eq!(worker.send(init.clone()), response);
    let mut different = init;
    different["params"]["approvalRef"] = json!(Uuid::new_v4());
    assert_eq!(worker.send(different)["error"]["code"], "IdConflict");
    let unsupported = worker.send(worker.request("advance", json!({"target": 1})));
    assert_eq!(unsupported["error"]["code"], "InvalidInput");

    let concurrent = Worker::command(worker.experiment, worker.trial)
        .output()
        .unwrap();
    assert!(!concurrent.status.success());
    assert!(concurrent.stdout.is_empty());
    assert_eq!(
        String::from_utf8(concurrent.stderr).unwrap().trim(),
        "IdConflict"
    );

    drop(worker.input.take());
    assert!(worker.child.wait().unwrap().success());
    let reuse = Worker::command(worker.experiment, worker.trial)
        .output()
        .unwrap();
    assert!(!reuse.status.success());
    assert!(reuse.stdout.is_empty());
}

#[test]
fn protocol_rejects_invalid_input_without_echoing_it() {
    let mut worker = Worker::start();
    let mut wrong_version = worker.request("hello", json!({}));
    wrong_version["protocolVersion"] = json!(99);
    assert_eq!(
        worker.send(wrong_version)["error"]["code"],
        "VersionMismatch"
    );
    let wrong_params = worker.request("hello", json!({"unexpected": true}));
    assert_eq!(worker.send(wrong_params)["error"]["code"], "InvalidInput");
    let malformed = worker.send_line("{malformed");
    assert!(malformed["operationId"].is_null());
    assert_eq!(malformed["error"]["code"], "InvalidInput");
    let oversized = worker.send_line(&" ".repeat(1024 * 1024));
    assert_eq!(oversized["error"]["code"], "InvalidInput");
    assert!(worker.child.wait().unwrap().success());
}

#[test]
fn worker_rejects_path_components_as_launch_ids() {
    let result = Command::new(env!("CARGO_BIN_EXE_mederium-experiment-dev"))
        .args([product_contract(), "..", "foo"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(
        String::from_utf8(result.stderr).unwrap().trim(),
        "InvalidInput"
    );
}

#[test]
fn restart_after_commit_replays_the_receipt_without_reinitializing() {
    let mut worker = Worker::start();
    let mut init = worker.request("initialize", approved_definitions());
    init["expectedRevision"] = json!(0);
    let receipt = worker.send(init.clone());
    assert_eq!(receipt["status"], "completed");

    let concurrent = Worker::command(worker.experiment, worker.trial)
        .arg("--reopen")
        .output()
        .unwrap();
    assert!(!concurrent.status.success());
    worker.child.kill().unwrap();
    worker.child.wait().unwrap();

    let mut recovered = Worker::reopen(worker.experiment, worker.trial);
    let status = recovered.send(recovered.request("status", json!({})));
    assert_eq!(status["result"]["state"], "Paused");
    assert_eq!(status["result"]["readyStopped"], true);
    assert_eq!(status["result"]["completedTurns"], 0);
    assert!(status["result"]["lastTurnNumber"].is_null());
    assert_eq!(status["result"]["runIntent"], false);
    assert_ne!(
        status["result"]["ownerEpoch"],
        receipt["result"]["ownerEpoch"]
    );
    assert_eq!(recovered.send(init), receipt);
    let end = recovered.send(recovered.request("shutdown", json!({})));
    assert_eq!(end["status"], "completed");
    assert!(recovered.child.wait().unwrap().success());
}

fn initialize_fake(worker: &mut Worker) -> Value {
    let mut params = approved_definitions();
    params["definitions"]["world"]["intervalSeconds"] = json!(1);
    params["definitionsDigest"] = json!(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&params["definitions"]).unwrap())
    ));
    params["fakeSettings"] = json!({
        "connectionId": Uuid::new_v4(),
        "profileId": Uuid::new_v4(),
        "model": "fixture-model-a",
        "worldTokenLimit": 100000,
        "alternateModels":[{
            "connectionId":"66a67755-f49b-4b8d-a0fb-c91bf10bac9d",
            "profileId":"0f4f4bf3-8863-44cf-bd12-618b86ba4234", "model":"fixture-model-b"
        }]
    });
    let mut init = worker.request("initialize", params);
    init["expectedRevision"] = json!(0);
    let initialized = worker.send(init);
    assert_eq!(initialized["status"], "completed", "{initialized}");
    initialized
}

#[test]
fn offline_worker_advances_one_normal_turn_and_stops_without_extra_work() {
    let mut worker = Worker::start();
    let initialized = initialize_fake(&mut worker);
    let mut advance = worker.request("advance", json!({"unit":"completed_turn","target":1}));
    advance["expectedRevision"] = initialized["stateRevision"].clone();
    let accepted = worker.send(advance.clone());
    assert_eq!(accepted["status"], "accepted", "{accepted}");
    let finished = worker.receive();
    assert_eq!(finished["operationId"], advance["operationId"]);
    assert_eq!(finished["result"]["completedTurns"], 1, "{finished}");
    assert_eq!(finished["result"]["lastTurnNumber"], 1);
    assert_eq!(finished["result"]["readyStopped"], true);
    let replay = worker.send(advance);
    assert_eq!(replay["result"]["completedTurns"], 1);
    assert_eq!(
        worker.send(worker.request("shutdown", json!({})))["status"],
        "completed"
    );
}

#[test]
fn running_worker_drains_and_resumes_only_after_an_explicit_pause() {
    let mut worker = Worker::start();
    let initialized = initialize_fake(&mut worker);
    let mut advance = worker.request("advance", json!({"unit":"completed_turn","target":100}));
    advance["expectedRevision"] = initialized["stateRevision"].clone();
    let accepted = worker.send(advance);
    assert_eq!(accepted["status"], "accepted", "{accepted}");
    let mut pause = worker.request("pause", json!({"reason":"capture boundary"}));
    pause["expectedRevision"] = accepted["stateRevision"].clone();
    let pause_accepted = worker.send(pause.clone());
    assert_eq!(pause_accepted["status"], "accepted");
    let ended = worker.receive();
    assert_eq!(ended["result"]["readyStopped"], true);
    assert!(ended["result"]["completedTurns"].as_i64().unwrap() < 100);
    assert_eq!(worker.send(pause)["result"]["readyStopped"], true);

    let mut resume = worker.request("resume", json!({"unit":"completed_turn","target":100}));
    resume["expectedRevision"] = pause_accepted["stateRevision"].clone();
    let resumed = worker.send(resume);
    assert_eq!(resumed["status"], "accepted", "{resumed}");
    let mut stop = worker.request("stop", json!({"reason":"end trial"}));
    stop["expectedRevision"] = resumed["stateRevision"].clone();
    let stop_accepted = worker.send(stop.clone());
    assert_eq!(stop_accepted["status"], "accepted", "{stop_accepted}");
    assert_eq!(worker.receive()["result"]["readyStopped"], true);
    assert_eq!(worker.send(stop)["result"]["readyStopped"], true);
    let mut resume = worker.request("resume", json!({"unit":"completed_turn","target":100}));
    resume["expectedRevision"] = stop_accepted["stateRevision"].clone();
    assert_eq!(worker.send(resume)["error"]["code"], "ReadinessBlocked");
}

#[test]
fn a_reviewed_model_switch_keeps_the_confirmed_turn_cursor_and_stays_stopped() {
    let mut worker = Worker::start();
    let initialized = initialize_fake(&mut worker);
    let mut advance = worker.request("advance", json!({"unit":"completed_turn","target":1}));
    advance["expectedRevision"] = initialized["stateRevision"].clone();
    assert_eq!(worker.send(advance)["status"], "accepted");
    let after_first = worker.receive();
    assert_eq!(after_first["result"]["completedTurns"], 1);
    let change = json!({
        "agentIds":["33333333-3333-4333-8333-333333333333"],
        "profileId":"0f4f4bf3-8863-44cf-bd12-618b86ba4234"
    });
    let preview = worker.send(worker.request("previewChange", change.clone()));
    assert_eq!(preview["status"], "completed", "{preview}");
    let mut apply = worker.request(
        "applyChange",
        json!({
            "change": change, "previewDigest":preview["result"]["previewDigest"],
            "approvalRef":Uuid::new_v4()
        }),
    );
    apply["expectedRevision"] = preview["stateRevision"].clone();
    let switched = worker.send(apply.clone());
    assert_eq!(switched["status"], "completed", "{switched}");
    assert_eq!(worker.send(apply), switched);
    let stopped = worker.send(worker.request("status", json!({})));
    assert_eq!(stopped["result"]["completedTurns"], 1);
    assert_eq!(stopped["result"]["runIntent"], false);
    assert_eq!(stopped["result"]["readyStopped"], true);
    let mut advance = worker.request("advance", json!({"unit":"completed_turn","target":2}));
    advance["expectedRevision"] = stopped["stateRevision"].clone();
    assert_eq!(worker.send(advance)["status"], "accepted");
    let finished = worker.receive();
    assert_eq!(finished["result"]["completedTurns"], 2, "{finished}");
}

#[test]
fn published_checkpoint_restores_into_a_new_stopped_trial() {
    let mut source = Worker::start();
    let initialized = initialize_fake(&mut source);
    let mut advance = source.request("advance", json!({"unit":"completed_turn","target":1}));
    advance["expectedRevision"] = initialized["stateRevision"].clone();
    assert_eq!(source.send(advance)["status"], "accepted");
    let finished = source.receive();
    assert_eq!(finished["result"]["completedTurns"], 1);
    let events = source.send(source.request("events", json!({"afterSeq":0,"limit":32})));
    assert_eq!(events["status"], "completed", "{events}");
    assert!(events["result"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["kind"] == "mederium.turnCommitted"));
    let observed = source.send(source.request("observe", json!({"completedTurns":1})));
    assert_eq!(observed["status"], "completed", "{observed}");
    assert_eq!(observed["result"]["kind"], "observation");
    let capture = source.request(
        "capturePage",
        json!({
            "completedTurns":1,"approvalRef":Uuid::new_v4(),"after":0,"limit":128
        }),
    );
    let page = source.send(capture.clone());
    assert_eq!(page["status"], "completed", "{page}");
    assert_eq!(page["result"]["complete"], true);
    assert!(page["result"].get("entries").is_none());
    assert_eq!(source.send(capture)["result"], page["result"]);
    let mut checkpoint = source.request("checkpoint", json!({"completedTurns":1}));
    checkpoint["expectedRevision"] = finished["stateRevision"].clone();
    let checkpoint = source.send(checkpoint);
    assert_eq!(checkpoint["status"], "completed", "{checkpoint}");

    assert_eq!(
        source.send(source.request("shutdown", json!({})))["status"],
        "completed"
    );
    assert!(source.child.wait().unwrap().success());
    let target_trial = Uuid::new_v4();
    let child = Worker::command(source.experiment, target_trial)
        .spawn()
        .unwrap();
    let mut trial = Worker::from_child(child, source.experiment, target_trial);
    let mut non_checkpoint = trial.request(
        "restore",
        json!({
            "sourceTrialId": source.trial,
            "checkpointId": observed["result"]["artifactId"]
        }),
    );
    non_checkpoint["expectedRevision"] = json!(0);
    assert_eq!(
        trial.send(non_checkpoint)["error"]["code"],
        "IncompatibleSnapshot"
    );
    let mut restore = trial.request(
        "restore",
        json!({
            "sourceTrialId": source.trial,
            "checkpointId": checkpoint["result"]["artifactId"]
        }),
    );
    restore["expectedRevision"] = json!(0);
    let restored = trial.send(restore);
    assert_eq!(restored["status"], "completed", "{restored}");
    assert_eq!(restored["result"]["completedTurns"], 1);
    assert_eq!(restored["result"]["runIntent"], false);
    assert_eq!(restored["result"]["state"], "Paused");
    let fork_events = trial.send(trial.request("events", json!({"afterSeq":0,"limit":128})));
    let inherited = events["result"]["events"].as_array().unwrap();
    let actual = fork_events["result"]["events"].as_array().unwrap();
    assert_eq!(&actual[..inherited.len()], inherited);
    assert!(actual
        .iter()
        .any(|event| event["kind"] == "mederium.trialRestored"
            && event["trialId"] == target_trial.to_string()
            && event["refs"]["sourceTrialId"] == source.trial.to_string()
            && event["refs"]["checkpointId"] == checkpoint["result"]["artifactId"]));
    assert!(inherited
        .iter()
        .any(|event| event["kind"] == "mederium.executionDispatched"
            && event["occurredUtcMs"].is_i64()
            && event["refs"]["executionId"].is_string()));
    assert!(inherited
        .iter()
        .any(|event| event["kind"] == "mederium.turnCommitted"
            && event["occurredUtcMs"].is_null()
            && event["sourceOrder"]["physicalTurn"] == 1));
}

#[test]
fn checkpoint_validation_rejects_staging_corruption_and_foreign_builds() {
    let mut source = Worker::start();
    let initialized = initialize_fake(&mut source);
    let mut request = source.request("checkpoint", json!({"completedTurns":0}));
    request["expectedRevision"] = initialized["stateRevision"].clone();
    let published = source.send(request.clone());
    assert_eq!(published["status"], "completed", "{published}");
    assert_eq!(source.send(request), published);

    let directory = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("dev.mederium.experiment")
        .join("experiments")
        .join(source.experiment.to_string())
        .join("trials")
        .join(source.trial.to_string())
        .join("checkpoints");
    let id = published["result"]["artifactId"].as_str().unwrap();
    let checkpoint = directory.join(id);
    let mut failed_write = source.request("checkpoint", json!({"completedTurns":0}));
    let failed_id = failed_write["operationId"].as_str().unwrap().to_owned();
    failed_write["expectedRevision"] = initialized["stateRevision"].clone();
    std::fs::create_dir(directory.join(format!("{failed_id}.staging"))).unwrap();
    assert_eq!(
        source.send(failed_write)["error"]["code"],
        "ArtifactIncomplete"
    );
    assert!(!directory.join(failed_id).exists());
    assert_eq!(
        source.send(source.request("shutdown", json!({})))["status"],
        "completed"
    );
    assert!(source.child.wait().unwrap().success());

    let target_trial = Uuid::new_v4();
    let child = Worker::command(source.experiment, target_trial)
        .spawn()
        .unwrap();
    let mut target = Worker::from_child(child, source.experiment, target_trial);
    let mut restore = target.request(
        "restore",
        json!({"sourceTrialId":source.trial,"checkpointId":id}),
    );
    restore["expectedRevision"] = json!(0);

    let manifest = checkpoint.join("manifest.json");
    let source_body = std::fs::read(&manifest).unwrap();
    let mut bad_build: Value = serde_json::from_slice(&source_body).unwrap();
    bad_build["compatibleBuild"] = json!("different-build");
    std::fs::write(&manifest, serde_json::to_vec(&bad_build).unwrap()).unwrap();
    assert_eq!(
        target.send(restore.clone())["error"]["code"],
        "IncompatibleSnapshot"
    );
    std::fs::write(&manifest, source_body).unwrap();

    let state = checkpoint.join("state.sqlite");
    let original = std::fs::read(&state).unwrap();
    let mut corrupt = original.clone();
    corrupt.push(0);
    std::fs::write(&state, corrupt).unwrap();
    assert_eq!(
        target.send(restore.clone())["error"]["code"],
        "IncompatibleSnapshot"
    );
    std::fs::write(&state, original).unwrap();

    let extra = checkpoint.join("unexpected.txt");
    std::fs::write(&extra, b"fixture").unwrap();
    assert_eq!(
        target.send(restore.clone())["error"]["code"],
        "IncompatibleSnapshot"
    );
    std::fs::remove_file(extra).unwrap();

    let staged_only = directory.join(format!("{id}.staging"));
    std::fs::rename(&checkpoint, &staged_only).unwrap();
    assert_eq!(
        target.send(restore.clone())["error"]["code"],
        "IncompatibleSnapshot"
    );
    std::fs::rename(staged_only, checkpoint).unwrap();
    let restored = target.send(restore.clone());
    assert_eq!(restored["status"], "completed", "{restored}");
    assert_eq!(target.send(restore), restored);
}

#[tokio::test]
async fn checkpoint_replay_reconciles_publication_and_rejects_staging() {
    use sqlx::{
        sqlite::{SqliteConnectOptions, SqliteConnection},
        Connection,
    };
    let mut worker = Worker::start();
    let initialized = initialize_fake(&mut worker);
    let mut request = worker.request("checkpoint", json!({"completedTurns":0}));
    request["expectedRevision"] = initialized["stateRevision"].clone();
    let published = worker.send(request.clone());
    assert_eq!(published["status"], "completed");
    let mut next = worker.request("stop", json!({"reason":"later revision"}));
    next["expectedRevision"] = initialized["stateRevision"].clone();
    assert_eq!(worker.send(next)["status"], "completed");
    worker.child.kill().unwrap();
    worker.child.wait().unwrap();
    let trial = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("dev.mederium.experiment")
        .join("experiments")
        .join(worker.experiment.to_string())
        .join("trials")
        .join(worker.trial.to_string());
    let mut db = SqliteConnection::connect_with(
        &SqliteConnectOptions::new().filename(trial.join("generation-2/mederium.db")),
    )
    .await
    .unwrap();
    // Fault injection: the durable intent survives, but the receipt write does not.
    sqlx::query("UPDATE experiment_checkpoints SET receipt='null' WHERE operation_id=?")
        .bind(request["operationId"].as_str().unwrap())
        .execute(&mut db)
        .await
        .unwrap();
    let mut pending = Vec::new();
    for phase in 1..=4 {
        let mut other = worker.request("checkpoint", json!({"completedTurns":0}));
        other["expectedRevision"] = json!(2);
        let id = other["operationId"].as_str().unwrap();
        sqlx::query("INSERT INTO experiment_checkpoints VALUES(?,2,0,'null')")
            .bind(id)
            .execute(&mut db)
            .await
            .unwrap();
        if phase > 1 {
            let stage = trial.join("checkpoints").join(format!("{id}.staging"));
            std::fs::create_dir(&stage).unwrap();
            let valid = trial
                .join("checkpoints")
                .join(request["operationId"].as_str().unwrap());
            if phase > 2 {
                std::fs::copy(valid.join("state.sqlite"), stage.join("state.sqlite")).unwrap();
            }
            if phase > 3 {
                std::fs::copy(valid.join("manifest.json"), stage.join("manifest.json")).unwrap();
            }
        }
        pending.push(other);
    }
    db.close().await.unwrap();
    let mut reopened = Worker::reopen(worker.experiment, worker.trial);
    assert_eq!(reopened.send(request.clone()), published);
    assert_eq!(reopened.send(request.clone()), published);
    request["params"]["completedTurns"] = json!(1);
    assert_eq!(reopened.send(request)["error"]["code"], "IdConflict");
    assert_eq!(reopened.send(pending.remove(0))["status"], "completed");
    for staged in pending {
        assert_eq!(
            reopened.send(staged.clone())["error"]["code"],
            "ArtifactIncomplete"
        );
        assert!(!trial
            .join("checkpoints")
            .join(staged["operationId"].as_str().unwrap())
            .exists());
    }
}

#[test]
fn scheduled_observations_survive_delayed_external_reads() {
    let mut trial = Worker::start();
    let initialized = initialize_fake(&mut trial);
    let mut request = trial.request(
        "advance",
        json!({
            "unit":"completed_turn","target":50,
            "observeAt":[{"completedTurns":25},{"completedTurns":50}]
        }),
    );
    request["expectedRevision"] = initialized["stateRevision"].clone();
    assert_eq!(trial.send(request.clone())["status"], "accepted");
    // Wait for completion at 50 before reading either boundary.
    assert_eq!(trial.receive()["result"]["completedTurns"], 50);
    assert_eq!(trial.send(request)["result"]["completedTurns"], 50);
    for target in [25, 50] {
        let first = trial.send(trial.request("observe", json!({"completedTurns":target})));
        assert_eq!(first["status"], "completed", "{first}");
        assert_eq!(first["result"]["completedTurns"], target);
        assert!(first["result"]["captureElapsedMs"].is_number());
        let repeat = trial.send(trial.request("observe", json!({"completedTurns":target})));
        assert_eq!(first["result"], repeat["result"]);
    }
    let missed = trial.send(trial.request("observe", json!({"completedTurns":24})));
    assert_eq!(missed["error"]["code"], "ArtifactIncomplete");
}

#[test]
fn stopped_observation_reconciles_the_same_operation_after_reopen() {
    let mut worker = Worker::start();
    let initialized = initialize_fake(&mut worker);
    let mut observe = worker.request("observeCurrent", json!({"completedTurns":0}));
    observe["expectedRevision"] = initialized["stateRevision"].clone();
    let first = worker.send(observe.clone());
    assert_eq!(first["status"], "completed", "{first}");
    assert_eq!(first["result"]["artifactId"], observe["operationId"]);
    worker.child.kill().unwrap();
    worker.child.wait().unwrap();
    let mut recovered = Worker::reopen(worker.experiment, worker.trial);
    assert_eq!(recovered.send(observe.clone()), first);
    observe["params"]["completedTurns"] = json!(1);
    assert_eq!(recovered.send(observe)["error"]["code"], "IdConflict");
}

#[test]
fn an_empty_private_trial_can_be_reopened_without_starting_work() {
    let mut worker = Worker::start();
    let status = worker.send(worker.request("status", json!({})));
    assert_eq!(status["result"]["state"], "Empty");
    worker.child.kill().unwrap();
    worker.child.wait().unwrap();
    let mut recovered = Worker::reopen(worker.experiment, worker.trial);
    let status = recovered.send(recovered.request("status", json!({})));
    assert_eq!(status["result"]["state"], "Empty");
    assert_eq!(status["result"]["runIntent"], false);
    assert_eq!(initialize_fake(&mut recovered)["stateRevision"], 1);
}

#[test]
fn budgeted_fake_reserves_before_stamina_and_decision_and_preserves_caps() {
    for (request_limit, expected_turns, model, unknown) in [
        (1, 0, "fixture-budget", false),
        (2, 0, "fixture-budget", false),
        (3, 1, "fixture-budget", false),
        (3, 0, "offline-unknown-failure", true),
    ] {
        let mut worker = Worker::start();
        let mut params = approved_definitions();
        params["definitions"]["world"]["intervalSeconds"] = json!(1);
        params["definitionsDigest"] = json!(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&params["definitions"]).unwrap())
        ));
        let connection = Uuid::new_v4();
        let profile = Uuid::new_v4();
        params["fakeSettings"] = json!({
            "connectionId":connection,"profileId":profile,"model":model,
            "worldTokenLimit":100000
        });
        let mut init = worker.request("initialize", params);
        init["expectedRevision"] = json!(0);
        assert_eq!(worker.send(init)["status"], "completed");
        let grant_id = Uuid::new_v4();
        let limit = json!({"cost":10 * request_limit,"tokens":5120 * request_limit,"requests":request_limit});
        let approval = worker.send(worker.request("authorizeFake", json!({"grant":{
            "id":grant_id,"version":1,"experiment":worker.experiment,"trial":worker.trial,
            "phase":0,"route":format!("https://{}.invalid/v1", connection.simple()),
            "model":model,"connectionId":connection,"profileId":profile,
            "connectionRevision":1,"routeRevision":1,"profileRevision":1,"contractRevision":1,
            "purposes":["Stamina","MemoryTraits","Decision"],"data":["system","soul","name","world","place",
                "currentActivity","participants","experiences","ownDecision"],
            "notBeforeMs":0,"expiresMs":4102444800000_i64,"experimentLimit":limit,"trialLimit":limit,
            "maxWireBytes":65536,"maxOutputTokens":512,"ceiling":{"cost":10,"tokens":5120,"requests":1},
            "resource":{"mode":"unrestricted"}
        }})));
        assert_eq!(approval["status"], "completed", "{approval}");
        let mut advance = worker.request(
            "advance",
            json!({
                "unit":"completed_turn","target":1,"fakeBudget":{"id":grant_id,"version":1}
            }),
        );
        advance["expectedRevision"] = json!(1);
        assert_eq!(worker.send(advance)["status"], "accepted");
        let finished = worker.receive();
        assert_eq!(
            finished["result"]["completedTurns"], expected_turns,
            "{finished}"
        );
        let totals = worker.send(worker.request("budgetStatus", json!({})));
        assert_eq!(
            totals["result"]["totals"]["spent"]["requests"],
            request_limit - i64::from(unknown),
            "{totals}"
        );
        assert_eq!(
            totals["result"]["totals"]["held"]["requests"],
            i64::from(unknown),
            "{totals}"
        );
        if unknown {
            worker.child.kill().unwrap();
            worker.child.wait().unwrap();
            let mut reopened = Worker::reopen(worker.experiment, worker.trial);
            let totals = reopened.send(reopened.request("budgetStatus", json!({})));
            assert_eq!(
                totals["result"]["totals"]["held"]["requests"], 1,
                "{totals}"
            );
        }
        if expected_turns == 1 {
            let mut checkpoint = worker.request("checkpoint", json!({"completedTurns":1}));
            checkpoint["expectedRevision"] = finished["stateRevision"].clone();
            let published = worker.send(checkpoint)["result"].clone();
            assert_eq!(published["kind"], "checkpoint", "{published}");
            let _ = worker.send(worker.request("shutdown", json!({})));
            assert!(worker.child.wait().unwrap().success());

            let destination = Uuid::new_v4();
            let child = Worker::command(worker.experiment, destination)
                .spawn()
                .unwrap();
            let mut fork = Worker::from_child(child, worker.experiment, destination);
            let mut restore = fork.request(
                "restore",
                json!({
                    "sourceTrialId":worker.trial,
                    "checkpointId":published["artifactId"],"manifestDigest":published["digest"]
                }),
            );
            restore["expectedRevision"] = json!(0);
            let restored = fork.send(restore);
            assert_eq!(restored["status"], "completed", "{restored}");
            let mut omitted = fork.request("advance", json!({"unit":"completed_turn","target":2}));
            omitted["expectedRevision"] = restored["stateRevision"].clone();
            assert_eq!(
                fork.send(omitted.clone())["error"]["code"],
                "ReadinessBlocked"
            );
            omitted["params"]["fakeBudget"] = json!({"id":grant_id,"version":1});
            assert_eq!(fork.send(omitted)["error"]["code"], "ReadinessBlocked");
            let totals = fork.send(fork.request("budgetStatus", json!({})));
            assert_eq!(
                totals["result"]["totals"]["spent"]["requests"], 0,
                "{totals}"
            );
            let mut reopened = Worker::reopen(worker.experiment, worker.trial);
            let totals = reopened.send(reopened.request("budgetStatus", json!({})));
            assert_eq!(
                totals["result"]["totals"]["spent"]["requests"], request_limit,
                "{totals}"
            );
        }
    }
}
