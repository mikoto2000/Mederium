use super::*;
use std::{fs, path::Path};

#[tokio::test(start_paused = true)]
#[ignore = "retains a new local evaluation result for the independent reader"]
async fn local_evaluation_retains_fixed_output_for_independent_reading() {
    let root = PathBuf::from(std::env::var_os("MEDERIUM_LOCAL_EVALUATION_PROOF_ROOT").unwrap());
    assert!(root.is_absolute() && !root.exists());
    assert_eq!(
        root.file_name().and_then(|part| part.to_str()),
        Some("fixed-run")
    );
    let evaluation = LocalEvaluation::new(root);
    evaluation.start().unwrap();
    wait_for_turn(&evaluation).await;
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(wait_for_end(&evaluation).await.state, RunState::Completed);
}

#[test]
#[ignore = "requires a junction and a synthetic sentinel in an isolated test directory"]
fn local_evaluation_refuses_a_preexisting_directory_junction() {
    let scratch =
        PathBuf::from(std::env::var_os("MEDERIUM_LOCAL_EVALUATION_LINK_FIXTURE").unwrap());
    assert!(scratch.is_absolute());
    let directory = scratch.join("evaluation");
    let protected = scratch.join("sentinel-directory");
    let evaluation = LocalEvaluation::new(directory);
    assert_eq!(
        evaluation.start().unwrap_err(),
        "EvaluationStorageUnavailable"
    );
    assert_eq!(
        fs::read(protected.join("sentinel")).unwrap(),
        b"local evaluation link sentinel"
    );
    assert_eq!(protected.read_dir().unwrap().count(), 1);
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("mederium-local-eval-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn wait_for_turn(evaluation: &LocalEvaluation) -> RunView {
    loop {
        let run = evaluation.view().run.unwrap();
        if !run.turns.is_empty() {
            return run;
        }
        tokio::task::yield_now().await;
    }
}

async fn wait_for_end(evaluation: &LocalEvaluation) -> RunView {
    loop {
        let run = evaluation.view().run.unwrap();
        if !matches!(run.state, RunState::Running | RunState::Stopping) {
            return run;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn local_evaluation_refuses_managed_root_overlap_before_first_write() {
    fn names(directory: &Path) -> Vec<std::ffi::OsString> {
        let mut names: Vec<_> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    }

    for location in ["ancestor", "product", "evaluation"] {
        let scratch = Scratch::new();
        let product = scratch.0.join("dev.mederium.desktop");
        let root = product.join("local-evaluation");
        fs::create_dir(&product).unwrap();
        let managed = match location {
            "ancestor" => &scratch.0,
            "product" => &product,
            _ => {
                fs::create_dir(&root).unwrap();
                &root
            }
        };
        let marker = managed.join(".mederium-evaluation-root.json");
        let sentinel = managed.join("synthetic-managed-data");
        fs::write(&marker, b"synthetic root marker").unwrap();
        fs::write(&sentinel, b"untouched synthetic data").unwrap();
        let previous_names = names(managed);
        let previous_product_names = names(&product);

        let evaluation = LocalEvaluation::in_product_data(&product);
        let start = evaluation.start();
        if start.is_ok() {
            evaluation.stop();
            wait_for_end(&evaluation).await;
        }
        assert_eq!(
            start.unwrap_err(),
            "EvaluationStorageUnavailable",
            "{location}"
        );
        assert!(evaluation.view().run.is_none(), "{location}");
        assert_eq!(
            fs::read(&marker).unwrap(),
            b"synthetic root marker",
            "{location}"
        );
        assert_eq!(
            fs::read(&sentinel).unwrap(),
            b"untouched synthetic data",
            "{location}"
        );
        assert_eq!(names(managed), previous_names, "{location}");
        assert_eq!(names(&product), previous_product_names, "{location}");
    }
}

#[tokio::test(start_paused = true)]
async fn local_evaluation_is_inert_until_started_then_saves_confirmed_turns() {
    let scratch = Scratch::new();
    let root = scratch.0.join("evaluation");
    let evaluation = LocalEvaluation::new(root.clone());
    assert!(evaluation.view().run.is_none());
    assert!(!root.exists());
    let started = evaluation.start().unwrap().run.unwrap();
    assert_eq!(started.state, RunState::Running);
    assert_eq!(evaluation.start().unwrap_err(), "EvaluationAlreadyRunning");
    let first = wait_for_turn(&evaluation).await;
    assert_eq!(first.turns[0].speech.as_deref(), Some("芽が出ました。"));
    assert_eq!(first.turns[0].activity, "花壇に水をやる");
    assert!(Path::new(&first.directory).join("started.json").is_file());
    assert!(!Path::new(&first.directory).join("result.json").exists());
    tokio::time::advance(Duration::from_secs(1)).await;
    let complete = wait_for_end(&evaluation).await;
    assert_eq!(complete.state, RunState::Completed);
    let result: serde_json::Value =
        serde_json::from_slice(&fs::read(complete.result_path.unwrap()).unwrap()).unwrap();
    assert_eq!(result["completion"]["reason"], "FixedTurnLimitReached");
    assert_eq!(result["turns"][1]["outcome"], "silent");
    assert!(result["turns"][1]["speech"].is_null());
    assert_eq!(result["turns"][1]["activity"], "花壇のそばで休む");
    assert_eq!(result["turns"].as_array().unwrap().len(), 2);
    assert!(LocalEvaluation::new(root).view().run.is_none());
}

#[tokio::test(start_paused = true)]
async fn local_evaluation_stops_at_the_boundary_and_refuses_a_second_owner() {
    let scratch = Scratch::new();
    let root = scratch.0.join("evaluation");
    let active = LocalEvaluation::new(root.clone());
    active.start().unwrap();
    let other = LocalEvaluation::new(root);
    assert_eq!(other.start().unwrap_err(), "EvaluationAlreadyRunning");
    wait_for_turn(&active).await;
    assert_eq!(active.stop().run.unwrap().state, RunState::Stopping);
    let stopped = wait_for_end(&active).await;
    assert_eq!(stopped.state, RunState::Stopped);
    let bytes = fs::read(stopped.result_path.unwrap()).unwrap();
    let result: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(result["completion"]["reason"], "StoppedAtTurnBoundary");
    assert_eq!(result["turns"].as_array().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn local_evaluation_failed_publication_preserves_earlier_and_existing_files() {
    let scratch = Scratch::new();
    let evaluation = LocalEvaluation::new(scratch.0.join("evaluation"));
    evaluation.start().unwrap();
    wait_for_turn(&evaluation).await;
    evaluation.stop();
    let earlier = wait_for_end(&evaluation).await.result_path.unwrap();
    let kept = fs::read(&earlier).unwrap();
    evaluation.start().unwrap();
    let running = wait_for_turn(&evaluation).await;
    let destination = Path::new(&running.directory).join("result.json");
    fs::write(&destination, b"existing synthetic result").unwrap();
    tokio::time::advance(Duration::from_secs(1)).await;
    let failed = wait_for_end(&evaluation).await;
    assert_eq!(failed.state, RunState::StorageFailed);
    assert!(failed.result_path.is_none());
    assert_eq!(fs::read(destination).unwrap(), b"existing synthetic result");
    assert_eq!(fs::read(earlier).unwrap(), kept);
    assert!(Path::new(&failed.directory)
        .join("result.pending")
        .is_file());
}
