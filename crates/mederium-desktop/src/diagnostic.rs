//! DEV-only closed observations. No payload/error/URL or generic message API.
//! Bounded try_send never authorizes work or propagates failures into the domain.
use crate::local_jsonl::{LogKind, Ring};
use serde::Serialize;
use std::{
    io::{self, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender},
        Arc, Weak,
    },
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Lifecycle {
    Stopped,
    Running,
    Pausing,
    Paused,
    Stopping,
    Dormant,
    Error,
}
impl From<mederium_domain::resources::world::RunState> for Lifecycle {
    fn from(state: mederium_domain::resources::world::RunState) -> Self {
        use mederium_domain::resources::world::RunState;
        match state {
            RunState::Stopped => Self::Stopped,
            RunState::Running => Self::Running,
            RunState::Pausing => Self::Pausing,
            RunState::Paused => Self::Paused,
            RunState::Stopping => Self::Stopping,
            RunState::Dormant => Self::Dormant,
            RunState::Error => Self::Error,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AssessmentState {
    Pending,
    Evaluating,
    Assessed,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ReasonState {
    Fresh,
    SuppressedUnsafe,
    Historical,
    NotAssessed,
}
/// Constructed only from a current, validated Stamina assessment. The actual
/// credential echo check remains upstream in the shared transport, not a regex.
#[derive(Serialize)]
pub(crate) struct StaminaReason(String);
fn reason_is_safe(value: &str) -> bool {
    if value
        .chars()
        .any(|c| c.is_control() || matches!(c, ':' | '/' | '\\' | '@'))
    {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    if lower.contains("bearer") || lower.contains("authorization") {
        return false;
    }
    for token in value.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')))
    {
        if token.len() >= 24 {
            return false;
        }
        if let Some((host, suffix)) = token.rsplit_once('.') {
            if host.chars().any(|c| c.is_ascii_alphabetic())
                && suffix.len() >= 2
                && suffix.chars().all(|c| c.is_ascii_alphabetic())
            {
                return false;
            }
        }
    }
    true
}
pub(crate) fn stamina_observation(
    agent: &str,
    execution: &str,
    view: &crate::resource_ledger::ResourceResidentView,
    current_text: Option<&str>,
) -> Option<Event> {
    use crate::resource_ledger::ResidentAssessmentState;
    let agent_id = uuid::Uuid::parse_str(agent).ok()?;
    let execution_id = uuid::Uuid::parse_str(execution).ok()?;
    if agent_id.is_nil() || execution_id.is_nil() {
        return None;
    }
    let state = match view.state {
        ResidentAssessmentState::Pending => AssessmentState::Pending,
        ResidentAssessmentState::Evaluating => AssessmentState::Evaluating,
        ResidentAssessmentState::Assessed => AssessmentState::Assessed,
    };
    let level = view.energy.map(|e| e.level().value());
    let capacity = view.energy.map(|e| e.capacity());
    let (reason, reason_state) = if view.state != ResidentAssessmentState::Assessed {
        (None, ReasonState::NotAssessed)
    } else if let Some(text) = current_text {
        // The durable result already applied the source-specific empty-SOUL
        // rule. Revalidate this fresh projection and match the actual level.
        let assessment = crate::stamina_contract::parse_for_empty(text, false, &[]).ok()?;
        if level != Some(assessment.level().value()) {
            return None;
        }
        if reason_is_safe(assessment.reason()) {
            (
                Some(StaminaReason(assessment.reason().to_owned())),
                ReasonState::Fresh,
            )
        } else {
            (None, ReasonState::SuppressedUnsafe)
        }
    } else {
        (None, ReasonState::Historical)
    };
    Some(Event::Stamina {
        agent_id,
        execution_id,
        state,
        level,
        capacity,
        reason,
        reason_state,
    })
}
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Event {
    TurnStart {
        turn_id: uuid::Uuid,
        world_id: uuid::Uuid,
        number: i64,
        vigor: observations::VigorTag,
    },
    ResidentStart {
        turn_id: uuid::Uuid,
        agent_id: uuid::Uuid,
        level: u8,
        capacity: i64,
        raw: i64,
        held: i64,
        activity_kind: observations::ActivityTag,
        fatigue: observations::FatigueTag,
        decision_selected: bool,
    },
    Decision {
        turn_id: uuid::Uuid,
        agent_id: uuid::Uuid,
        execution_id: uuid::Uuid,
        wants: bool,
        desire: u8,
        activity_kind: Option<observations::ActivityTag>,
    },
    LotteryCandidate {
        turn_id: uuid::Uuid,
        agent_id: uuid::Uuid,
        weight: String,
    },
    Lottery {
        turn_id: uuid::Uuid,
        total: String,
        draw: Option<String>,
        winner: Option<uuid::Uuid>,
    },
    Recovery {
        turn_id: uuid::Uuid,
        agent_id: uuid::Uuid,
        raw_before: i64,
        raw_after: i64,
        held: i64,
        own_requested: i64,
        own_applied: i64,
        other_requested: i64,
        other_applied: i64,
    },
    ResidentEnd {
        turn_id: uuid::Uuid,
        agent_id: uuid::Uuid,
        raw: i64,
        held: i64,
        activity_kind: observations::ActivityTag,
    },
    TurnEnd {
        turn_id: uuid::Uuid,
        number: i64,
        outcome: observations::TurnOutcome,
    },
    Execution {
        #[serde(flatten)]
        snapshot: Box<observations::ExecutionSnapshot>,
    },
    UserCare {
        command_id: uuid::Uuid,
        agent_id: uuid::Uuid,
        eligible: bool,
        raw_before: Option<i64>,
        raw_after: Option<i64>,
        held: Option<i64>,
        requested: Option<i64>,
        applied: Option<i64>,
    },
    RunReason {
        reason: observations::RunReason,
    },
    Stamina {
        agent_id: uuid::Uuid,
        execution_id: uuid::Uuid,
        state: AssessmentState,
        level: Option<u8>,
        capacity: Option<i64>,
        reason: Option<StaminaReason>,
        reason_state: ReasonState,
    },
    RunStart {
        wall_reference_unix_ms: u128,
    },
    RunEnd {
        complete: bool,
    },
    Lifecycle {
        state: Lifecycle,
        run_intent: bool,
    },
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    schema_version: u8,
    record_sequence: u64,
    run_id: uuid::Uuid,
    dropped_records: u64,
    #[serde(flatten)]
    event: Event,
}
impl crate::local_jsonl::sealed::Sealed for Record {}
impl crate::local_jsonl::Record for Record {}
struct Inner {
    sender: SyncSender<Record>,
    run: uuid::Uuid,
    dropped: Arc<AtomicU64>,
    failed: Arc<AtomicBool>,
}
#[derive(Clone, Default)]
pub(crate) struct Diagnostic(Option<Arc<Inner>>);
/// A store owns only a weak observation link, never the writer lifetime.
/// There is no process-global sink or contended producer lock.
#[derive(Clone, Default)]
pub(crate) struct DiagnosticLink(Weak<Inner>);
#[path = "diagnostic_observations.rs"]
pub(crate) mod observations;
impl DiagnosticLink {
    pub(crate) fn enabled(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|i| !i.failed.load(Ordering::Relaxed))
    }

    pub(crate) fn record(&self, event: impl FnOnce() -> Option<Event>) {
        if let Some(inner) = self.0.upgrade() {
            if let Some(event) = event() {
                Diagnostic(Some(inner)).emit(event);
            } else {
                inner.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}
struct Limits {
    queue: usize,
    bytes: u64,
    files: usize,
    record_bytes: usize,
    #[cfg(test)]
    worker_gate: Option<mpsc::Receiver<()>>,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            queue: 256,
            bytes: 8 * 1024 * 1024,
            files: 4,
            record_bytes: 16 * 1024,
            #[cfg(test)]
            worker_gate: None,
        }
    }
}
pub(crate) struct DiagnosticRun {
    diagnostic: Diagnostic,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl DiagnosticRun {
    pub(crate) fn start(path: &Path, run: uuid::Uuid, enabled: bool) -> io::Result<Self> {
        Self::configured(path, run, enabled, Limits::default())
    }
    #[cfg(test)]
    pub(crate) fn with_write_failure_for_test(path: &Path, run: uuid::Uuid) -> io::Result<Self> {
        Self::configured(
            path,
            run,
            true,
            Limits {
                record_bytes: 1,
                ..Limits::default()
            },
        )
    }
    fn configured(path: &Path, run: uuid::Uuid, enabled: bool, limits: Limits) -> io::Result<Self> {
        if !enabled {
            return Ok(Self {
                diagnostic: Diagnostic::default(),
                worker: None,
            });
        }
        if run.is_nil()
            || limits.queue == 0
            || limits.files == 0
            || limits.bytes == 0
            || limits.record_bytes == 0
        {
            return Err(io::Error::other("DiagnosticConfiguration"));
        }
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| io::Error::other("DiagnosticClockUnavailable"))?
            .as_millis();
        std::fs::create_dir_all(path)?;
        let lock = crate::process_lock::DatastoreLock::acquire(path)
            .map_err(|_| io::Error::other("DiagnosticDirectoryBusy"))?;
        let file = std::fs::File::create(path.join("diagnostic-0.jsonl"))?;
        let (sender, receiver) = mpsc::sync_channel(limits.queue);
        let dropped = Arc::new(AtomicU64::new(0));
        let failed = Arc::new(AtomicBool::new(false));
        let inner = Arc::new(Inner {
            sender,
            run,
            dropped: dropped.clone(),
            failed: failed.clone(),
        });
        let root = path.to_owned();
        let worker = std::thread::Builder::new()
            .name("mederium-diagnostic".into())
            .spawn(move || {
                let _lock = lock;
                let mut writer = Ring {
                    root,
                    file,
                    bytes: 0,
                    slot: 0,
                    limit: limits.bytes,
                    files: limits.files,
                    kind: LogKind::Diagnostic,
                    record_limit: limits.record_bytes,
                };
                #[cfg(test)]
                if let Some(gate) = limits.worker_gate {
                    let _ = gate.recv();
                }
                let mut sequence = 1u64;
                for mut row in receiver {
                    // File order is canonical even if producer threads are
                    // preempted between assembling and enqueueing observations.
                    row.record_sequence = sequence;
                    row.dropped_records = dropped.load(Ordering::Relaxed);
                    sequence = sequence.saturating_add(1);
                    if writer.write(&row).is_err() {
                        failed.store(true, Ordering::Relaxed);
                        let _ = writeln!(io::stderr(), "MederiumDiagnosticWriteFailed");
                        return;
                    }
                }
                let loss = dropped.load(Ordering::Relaxed);
                let end = Record {
                    schema_version: 1,
                    record_sequence: sequence,
                    run_id: run,
                    dropped_records: loss,
                    event: Event::RunEnd {
                        complete: loss == 0 && !failed.load(Ordering::Relaxed),
                    },
                };
                if writer.write(&end).is_err() {
                    failed.store(true, Ordering::Relaxed);
                    let _ = writeln!(io::stderr(), "MederiumDiagnosticWriteFailed");
                }
            })?;
        let diagnostic = Diagnostic(Some(inner));
        diagnostic.emit(Event::RunStart {
            wall_reference_unix_ms: wall,
        });
        Ok(Self {
            diagnostic,
            worker: Some(worker),
        })
    }
    pub(crate) fn link(&self) -> DiagnosticLink {
        DiagnosticLink(
            self.diagnostic
                .0
                .as_ref()
                .map(Arc::downgrade)
                .unwrap_or_default(),
        )
    }
    #[cfg(test)]
    pub(crate) fn handle(&self) -> Diagnostic {
        self.diagnostic.clone()
    }
    /// A drained test/CLI caller must first drop its producer handles.
    #[cfg(test)]
    pub(crate) fn finish(mut self) {
        self.diagnostic = Diagnostic::default();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
    pub(crate) fn from_environment(path: &Path, run: uuid::Uuid) -> Self {
        // Selecting this executable is already a DEV-only opt-in. Normal builds
        // do not compile this variable or writer. Tests may explicitly disable.
        let enabled = std::env::var_os("MEDERIUM_DIAGNOSTIC_TRACE").is_none_or(|v| v != "0");
        Self::start(path, run, enabled).unwrap_or_else(|_| {
            let _ = writeln!(io::stderr(), "MederiumDiagnosticUnavailable");
            Self {
                diagnostic: Diagnostic::default(),
                worker: None,
            }
        })
    }
}
impl Drop for DiagnosticRun {
    fn drop(&mut self) {
        self.diagnostic = Diagnostic::default();
        // Never wait for an outstanding operation or filesystem during close.
        self.worker.take();
    }
}
impl Diagnostic {
    pub(crate) fn emit(&self, event: Event) {
        let Some(inner) = &self.0 else { return };
        if inner.failed.load(Ordering::Relaxed) {
            inner.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let record = Record {
            schema_version: 1,
            record_sequence: 0,
            run_id: inner.run,
            dropped_records: inner.dropped.load(Ordering::Relaxed),
            event,
        };
        if inner.sender.try_send(record).is_err() {
            inner.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writer_assigns_monotonic_sequences_when_producers_arrive_out_of_order() {
        let directory =
            std::env::temp_dir().join(format!("mederium-sequence-{}", uuid::Uuid::new_v4()));
        let run_id = uuid::Uuid::new_v4();
        let run = DiagnosticRun::start(&directory, run_id, true).unwrap();
        let handle = run.handle();
        let inner = handle.0.as_ref().unwrap();
        // A producer can be preempted after allocating a number. Simulate the
        // resulting enqueue order deterministically, without timing/sleeps.
        for allocated in [3, 2] {
            inner
                .sender
                .try_send(Record {
                    schema_version: 1,
                    record_sequence: allocated,
                    run_id,
                    dropped_records: 0,
                    event: Event::Lifecycle {
                        state: Lifecycle::Paused,
                        run_intent: false,
                    },
                })
                .unwrap();
        }
        drop(handle);
        run.finish();
        let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
        let rows: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let observed: Vec<u64> = rows
            .iter()
            .filter(|r| r["kind"] != "runEnd")
            .map(|r| r["recordSequence"].as_u64().unwrap())
            .collect();
        assert_eq!(observed, vec![1, 2, 3]);
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn a_full_queue_never_blocks_a_producer_and_the_end_reports_the_exact_loss() {
        let directory =
            std::env::temp_dir().join(format!("mederium-queue-{}", uuid::Uuid::new_v4()));
        let (resume, gate) = mpsc::channel();
        let limits = Limits {
            queue: 1,
            worker_gate: Some(gate),
            ..Limits::default()
        };
        let run =
            DiagnosticRun::configured(&directory, uuid::Uuid::new_v4(), true, limits).unwrap();
        let link = run.link();
        let (done, completed) = mpsc::channel();
        let producer = std::thread::spawn(move || {
            for _ in 0..3 {
                link.record(|| {
                    Some(Event::Lifecycle {
                        state: Lifecycle::Paused,
                        run_intent: false,
                    })
                });
            }
            let _ = done.send(());
        });
        let nonblocking = completed
            .recv_timeout(std::time::Duration::from_secs(2))
            .is_ok();
        resume.send(()).unwrap();
        producer.join().unwrap();
        assert!(
            nonblocking,
            "a full log queue must not block simulation work"
        );
        run.finish();
        let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
        let rows: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["droppedRecords"], 3);
        assert_eq!(rows[1]["complete"], false);
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn rotations_keep_only_the_fixed_slots_and_records_remain_whole() {
        let directory =
            std::env::temp_dir().join(format!("mederium-rotate-{}", uuid::Uuid::new_v4()));
        let limits = Limits {
            bytes: 512,
            files: 2,
            record_bytes: 512,
            ..Limits::default()
        };
        let run =
            DiagnosticRun::configured(&directory, uuid::Uuid::new_v4(), true, limits).unwrap();
        for _ in 0..100 {
            run.link().record(|| {
                Some(Event::Lifecycle {
                    state: Lifecycle::Paused,
                    run_intent: false,
                })
            });
        }
        run.finish();
        let files: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .map(Result::unwrap)
            .filter(|e| e.file_name().to_string_lossy().starts_with("diagnostic-"))
            .collect();
        assert_eq!(files.len(), 2);
        let mut sequences = Vec::new();
        for file in files {
            assert!(file.metadata().unwrap().len() <= 512);
            let text = std::fs::read_to_string(file.path()).unwrap();
            for line in text.lines() {
                let row: serde_json::Value = serde_json::from_str(line).unwrap();
                sequences.push(row["recordSequence"].as_u64().unwrap());
            }
        }
        assert!(
            sequences.iter().min().unwrap() > &1,
            "rotation must make retained-prefix loss detectable"
        );
        assert_eq!(sequences.iter().max(), Some(&102));
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn record_limit_failure_is_flagged_without_a_false_run_end() {
        let directory =
            std::env::temp_dir().join(format!("mederium-record-limit-{}", uuid::Uuid::new_v4()));
        let limits = Limits {
            record_bytes: 1,
            ..Limits::default()
        };
        let run =
            DiagnosticRun::configured(&directory, uuid::Uuid::new_v4(), true, limits).unwrap();
        let failed = run.diagnostic.0.as_ref().unwrap().failed.clone();
        run.finish();
        assert!(failed.load(Ordering::Relaxed));
        let text = std::fs::read_to_string(directory.join("diagnostic-0.jsonl")).unwrap();
        assert!(text.is_empty());
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn a_startup_filesystem_failure_preserves_the_existing_file() {
        let file = std::env::temp_dir().join(format!("mederium-log-file-{}", uuid::Uuid::new_v4()));
        std::fs::write(&file, b"preserve existing bytes").unwrap();
        assert!(DiagnosticRun::start(&file, uuid::Uuid::new_v4(), true).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"preserve existing bytes");
        std::fs::remove_file(file).unwrap();
    }
}
