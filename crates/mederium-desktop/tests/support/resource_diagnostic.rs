//! Offline typed log tests; no model, key access or simulation authority.
use crate::diagnostic::{DiagnosticRun, Event, Lifecycle};
use std::path::PathBuf;
fn directory() -> PathBuf {
    std::env::temp_dir().join(format!("mederium-diagnostic-{}", uuid::Uuid::new_v4()))
}
#[test]
fn disabled_diagnostics_do_not_create_files() {
    let directory = directory();
    let run = DiagnosticRun::start(&directory, uuid::Uuid::new_v4(), false).unwrap();
    let handle = run.handle();
    handle.emit(Event::Lifecycle {
        state: Lifecycle::Paused,
        run_intent: false,
    });
    drop(handle);
    run.finish();
    assert!(!directory.exists());
}
#[test]
fn typed_records_have_one_run_sequence_and_a_drained_end_without_private_fields() {
    let directory = directory();
    let id = uuid::Uuid::new_v4();
    let run = DiagnosticRun::start(&directory, id, true).unwrap();
    run.handle().emit(Event::Lifecycle {
        state: Lifecycle::Paused,
        run_intent: false,
    });
    run.finish();
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row["schemaVersion"], 1);
        assert_eq!(row["runId"], id.to_string());
        assert_eq!(row["recordSequence"], index + 1);
        assert_eq!(row["droppedRecords"], 0);
        for forbidden in [
            "prompt",
            "response",
            "memory",
            "reason",
            "url",
            "error",
            "credential",
            "decisionReason",
        ] {
            assert!(row.get(forbidden).is_none());
        }
    }
    assert_eq!(rows[0]["kind"], "runStart");
    assert_eq!(rows[1]["kind"], "lifecycle");
    assert_eq!(rows[1]["state"], "paused");
    assert_eq!(rows[1]["runIntent"], false);
    assert_eq!(rows[2]["kind"], "runEnd");
    assert_eq!(rows[2]["complete"], true);
    std::fs::remove_dir_all(directory).unwrap();
}
#[test]
fn a_second_diagnostic_writer_cannot_truncate_the_active_run() {
    let directory = directory();
    let run = DiagnosticRun::start(&directory, uuid::Uuid::new_v4(), true).unwrap();
    assert!(DiagnosticRun::start(&directory, uuid::Uuid::new_v4(), true).is_err());
    run.finish();
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    assert!(text.contains("runStart") && text.contains("runEnd"));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn missing_observation_is_counted_as_loss_and_never_claims_a_complete_run() {
    let directory = directory();
    let run = DiagnosticRun::start(&directory, uuid::Uuid::new_v4(), true).unwrap();
    run.link().record(|| None);
    run.finish();
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    let end: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(end["droppedRecords"], 1);
    assert_eq!(end["complete"], false);
    std::fs::remove_dir_all(directory).unwrap();
}
#[test]
fn an_expired_store_link_does_not_build_an_observation_or_keep_the_writer_alive() {
    let directory = directory();
    let run = DiagnosticRun::start(&directory, uuid::Uuid::new_v4(), true).unwrap();
    let link = run.link();
    run.finish();
    link.record(|| panic!("an expired link must not evaluate private fields"));
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    assert!(text.contains("runEnd"));
    std::fs::remove_dir_all(directory).unwrap();
}

#[tokio::test]
async fn only_the_attached_store_builds_observations_and_weak_links_do_not_delay_finish() {
    let directory = directory();
    let run = DiagnosticRun::start(&directory, uuid::Uuid::new_v4(), true).unwrap();
    let owned = crate::generation2::Generation2Store::memory()
        .await
        .unwrap();
    let unrelated = crate::generation2::Generation2Store::memory()
        .await
        .unwrap();
    owned.resources().attach_diagnostics(run.link());
    owned.resources().trace(|| {
        Some(Event::Lifecycle {
            state: Lifecycle::Paused,
            run_intent: false,
        })
    });
    unrelated
        .resources()
        .trace(|| panic!("an unrelated store must not build private observations"));
    run.finish();
    owned
        .resources()
        .trace(|| panic!("a closed run must not build private observations"));
    let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert_eq!(text.matches("lifecycle").count(), 1);
    owned.close().await;
    unrelated.close().await;
    std::fs::remove_dir_all(directory).unwrap();
}
