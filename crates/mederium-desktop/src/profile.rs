//! Local, opt-in timing only. No payload/error/string fields are accepted.
use serde::Serialize;
use std::{
    future::Future,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender},
        Arc, Mutex, OnceLock, Weak,
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Turn,
    TurnPoll,
    TurnWait,
    QueueWait,
    MemoryRead,
    MemorySelect,
    MemoryCompression,
    PromptBuild,
    TokenCount,
    LlmRequest,
    HttpHeaders,
    HttpBody,
    Decision,
    ParticipationLottery,
    SpeakerLottery,
    Utterance,
    BudgetReserve,
    BudgetSettle,
    SqliteRead,
    SqliteWrite,
    TurnCommit,
    Snapshot,
}
#[derive(Clone, Copy, Default)]
pub struct Ids {
    turn: Option<uuid::Uuid>,
    agent: Option<uuid::Uuid>,
    execution: Option<uuid::Uuid>,
}
impl Ids {
    pub fn turn(value: &str) -> Self {
        Self {
            turn: uuid::Uuid::parse_str(value).ok(),
            ..Self::default()
        }
    }
    pub fn agent(value: &str) -> Self {
        Self {
            agent: uuid::Uuid::parse_str(value).ok(),
            ..Self::default()
        }
    }
    pub fn execution(value: &str) -> Self {
        Self {
            execution: uuid::Uuid::parse_str(value).ok(),
            ..Self::default()
        }
    }
    fn inherit(self, parent: Self) -> Self {
        Self {
            turn: self.turn.or(parent.turn),
            agent: self.agent.or(parent.agent),
            execution: self.execution.or(parent.execution),
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    schema_version: u8,
    record_sequence: u64,
    run_id: String,
    event: &'static str,
    wall_reference_unix_ms: u128,
    dropped_records: u64,
    span_id: Option<u64>,
    parent_span_id: Option<u64>,
    turn_id: Option<String>,
    agent_id: Option<String>,
    execution_id: Option<String>,
    operation: Option<Operation>,
    start_offset_us: Option<u64>,
    end_offset_us: Option<u64>,
    duration_us: Option<u64>,
    outcome: Option<&'static str>,
}
struct Inner {
    sender: SyncSender<Record>,
    start: Instant,
    wall: u128,
    run: String,
    next: AtomicU64,
    records: Arc<AtomicU64>,
    dropped: Arc<AtomicU64>,
    failed: Arc<AtomicBool>,
}
#[derive(Clone, Default)]
pub struct Profile(Option<Arc<Inner>>);
#[derive(Clone)]
struct Context {
    profile: Profile,
    parent: u64,
    ids: Ids,
}
tokio::task_local! { static CONTEXT: Context; }
static ACTIVE: OnceLock<Mutex<Weak<Inner>>> = OnceLock::new();
pub struct ProfileRun {
    profile: Profile,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl ProfileRun {
    pub fn start(path: &Path, enabled: bool) -> io::Result<Self> {
        Self::configured(path, enabled, 1024, 1024 * 1024, 4)
    }
    fn configured(
        path: &Path,
        enabled: bool,
        queue: usize,
        bytes: u64,
        files: usize,
    ) -> io::Result<Self> {
        if !enabled {
            return Ok(Self {
                profile: Profile::default(),
                worker: None,
            });
        }
        std::fs::create_dir_all(path)?;
        let lock = crate::process_lock::DatastoreLock::acquire(path)
            .map_err(|_| io::Error::other("ProfileDirectoryBusy"))?;
        let file = std::fs::File::create(path.join("profile-0.jsonl"))?;
        let (sender, receiver) = mpsc::sync_channel(queue);
        let dropped = Arc::new(AtomicU64::new(0));
        let failed = Arc::new(AtomicBool::new(false));
        let records = Arc::new(AtomicU64::new(1));
        let inner = Arc::new(Inner {
            sender,
            start: Instant::now(),
            wall: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| io::Error::other("ProfileClockUnavailable"))?
                .as_millis(),
            run: uuid::Uuid::new_v4().to_string(),
            next: AtomicU64::new(1),
            records: records.clone(),
            dropped: dropped.clone(),
            failed: failed.clone(),
        });
        let root = path.to_owned();
        let final_run = inner.run.clone();
        let final_wall = inner.wall;
        let worker = std::thread::Builder::new()
            .name("mederium-profile".into())
            .spawn(move || {
                let _lock = lock;
                let mut writer = Ring {
                    root,
                    file,
                    bytes: 0,
                    slot: 0,
                    limit: bytes,
                    files,
                };
                for row in receiver {
                    if writer.write(&row).is_err() {
                        failed.store(true, Ordering::Relaxed);
                        let _ = writeln!(io::stderr(), "MederiumProfileWriteFailed");
                        return;
                    }
                }
                let summary = Record {
                    schema_version: 1,
                    record_sequence: records.fetch_add(1, Ordering::Relaxed),
                    run_id: final_run,
                    event: "runEnd",
                    wall_reference_unix_ms: final_wall,
                    dropped_records: dropped.load(Ordering::Relaxed),
                    span_id: None,
                    parent_span_id: None,
                    turn_id: None,
                    agent_id: None,
                    execution_id: None,
                    operation: None,
                    start_offset_us: None,
                    end_offset_us: None,
                    duration_us: None,
                    outcome: Some("complete"),
                };
                if writer.write(&summary).is_err() {
                    failed.store(true, Ordering::Relaxed);
                    let _ = writeln!(io::stderr(), "MederiumProfileWriteFailed");
                }
            })?;
        let profile = Profile(Some(inner));
        profile.emit(
            "runStart",
            None,
            None,
            Ids::default(),
            None,
            None,
            None,
            None,
        );
        Ok(Self {
            profile,
            worker: Some(worker),
        })
    }
    pub fn profile(&self) -> Profile {
        self.profile.clone()
    }
    /// For a drained harness after all producer clones have been dropped.
    pub fn finish(mut self) {
        self.profile = Profile::default();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
    pub fn from_environment(path: &Path) -> Self {
        let enabled = std::env::var_os("MEDERIUM_PROFILE").is_some_and(|v| v == "1");
        let run = Self::start(path, enabled).unwrap_or_else(|_| {
            let _ = writeln!(io::stderr(), "MederiumProfileUnavailable");
            Self {
                profile: Profile::default(),
                worker: None,
            }
        });
        if let Some(inner) = &run.profile.0 {
            if let Ok(mut active) = ACTIVE.get_or_init(Default::default).lock() {
                *active = Arc::downgrade(inner);
            }
        }
        run
    }
}
impl Drop for ProfileRun {
    fn drop(&mut self) {
        self.profile = Profile::default();
        // Do not wait for outstanding producer futures or a stalled filesystem.
        // A drained writer emits its final loss count, then closes itself.
        self.worker.take();
    }
}
struct Ring {
    root: PathBuf,
    file: std::fs::File,
    bytes: u64,
    slot: usize,
    limit: u64,
    files: usize,
}
impl Ring {
    fn write(&mut self, row: &Record) -> io::Result<()> {
        let mut line = serde_json::to_vec(row)?;
        line.push(b'\n');
        if self.bytes + line.len() as u64 > self.limit {
            if line.len() as u64 > self.limit {
                return Err(io::Error::other("ProfileRecordLimit"));
            }
            self.slot = (self.slot + 1) % self.files;
            self.file =
                std::fs::File::create(self.root.join(format!("profile-{}.jsonl", self.slot)))?;
            self.bytes = 0;
        }
        self.file.write_all(&line)?;
        self.bytes += line.len() as u64;
        self.file.flush()
    }
}
impl Profile {
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &self,
        event: &'static str,
        span: Option<u64>,
        parent: Option<u64>,
        ids: Ids,
        operation: Option<Operation>,
        start: Option<u64>,
        end: Option<u64>,
        outcome: Option<&'static str>,
    ) {
        let Some(inner) = &self.0 else {
            return;
        };
        let row = Record {
            schema_version: 1,
            record_sequence: inner.records.fetch_add(1, Ordering::Relaxed),
            run_id: inner.run.clone(),
            event,
            wall_reference_unix_ms: inner.wall,
            dropped_records: inner.dropped.load(Ordering::Relaxed),
            span_id: span,
            parent_span_id: parent,
            turn_id: ids.turn.map(|v| v.to_string()),
            agent_id: ids.agent.map(|v| v.to_string()),
            execution_id: ids.execution.map(|v| v.to_string()),
            operation,
            start_offset_us: start,
            end_offset_us: end,
            duration_us: start.zip(end).map(|(a, b)| b.saturating_sub(a)),
            outcome,
        };
        if inner.sender.try_send(row).is_err() {
            inner.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
    pub fn measure<T, E, F: Future<Output = Result<T, E>>>(
        &self,
        operation: Operation,
        ids: Ids,
        future: F,
    ) -> Measured<F> {
        Measured {
            future,
            profile: self.clone(),
            operation,
            ids,
            span: None,
            context: None,
            started: false,
        }
    }
}
pin_project_lite::pin_project! {
    pub struct Measured<F> {
        #[pin]
        future: F,
        profile: Profile,
        operation: Operation,
        ids: Ids,
        span: Option<Span>,
        context: Option<Context>,
        started: bool,
    }
}
impl<T, E, F: Future<Output = Result<T, E>>> Future for Measured<F> {
    type Output = Result<T, E>;
    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let this = self.project();
        if !*this.started {
            *this.started = true;
            if let Some(inner) = &this.profile.0 {
                if !inner.failed.load(Ordering::Relaxed) {
                    let (parent, ids) = CONTEXT
                        .try_with(|c| (Some(c.parent), this.ids.inherit(c.ids)))
                        .unwrap_or((None, *this.ids));
                    let span = inner.next.fetch_add(1, Ordering::Relaxed);
                    let start = inner.start.elapsed().as_micros().min(u64::MAX as u128) as u64;
                    this.profile.emit(
                        "spanStart",
                        Some(span),
                        parent,
                        ids,
                        Some(*this.operation),
                        Some(start),
                        None,
                        None,
                    );
                    *this.span = Some(Span {
                        profile: this.profile.clone(),
                        span,
                        parent,
                        ids,
                        operation: *this.operation,
                        start,
                        outcome: "interrupted",
                    });
                    *this.context = Some(Context {
                        profile: this.profile.clone(),
                        parent: span,
                        ids,
                    });
                }
            }
        }
        let result = if let Some(context) = this.context {
            CONTEXT.sync_scope(context.clone(), || this.future.poll(cx))
        } else {
            this.future.poll(cx)
        };
        if let std::task::Poll::Ready(result) = &result {
            if let Some(mut span) = this.span.take() {
                span.outcome = if result.is_ok() { "ok" } else { "failed" };
            }
        }
        result
    }
}

struct Span {
    profile: Profile,
    span: u64,
    parent: Option<u64>,
    ids: Ids,
    operation: Operation,
    start: u64,
    outcome: &'static str,
}
impl Drop for Span {
    fn drop(&mut self) {
        if let Some(inner) = &self.profile.0 {
            let end = inner.start.elapsed().as_micros().min(u64::MAX as u128) as u64;
            self.profile.emit(
                "spanEnd",
                Some(self.span),
                self.parent,
                self.ids,
                Some(self.operation),
                Some(self.start),
                Some(end),
                Some(self.outcome),
            );
        }
    }
}
pub fn measure<T, E>(
    operation: Operation,
    ids: Ids,
    future: impl Future<Output = Result<T, E>>,
) -> impl Future<Output = Result<T, E>> {
    let profile = CONTEXT
        .try_with(|c| c.profile.clone())
        .ok()
        .or_else(|| {
            ACTIVE
                .get()
                .and_then(|active| active.lock().ok()?.upgrade())
                .map(|v| Profile(Some(v)))
        })
        .unwrap_or_default();
    profile.measure(operation, ids, future)
}
pub fn measure_sync<T, E>(
    operation: Operation,
    ids: Ids,
    work: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let profile = CONTEXT
        .try_with(|c| c.profile.clone())
        .ok()
        .or_else(|| {
            ACTIVE
                .get()
                .and_then(|active| active.lock().ok()?.upgrade())
                .map(|v| Profile(Some(v)))
        })
        .unwrap_or_default();
    let Some(inner) = &profile.0 else {
        return work();
    };
    if inner.failed.load(Ordering::Relaxed) {
        return work();
    }
    let (parent, ids) = CONTEXT
        .try_with(|c| (Some(c.parent), ids.inherit(c.ids)))
        .unwrap_or((None, ids));
    let span = inner.next.fetch_add(1, Ordering::Relaxed);
    let start = inner.start.elapsed().as_micros().min(u64::MAX as u128) as u64;
    let mut guard = Span {
        profile: profile.clone(),
        span,
        parent,
        ids,
        operation,
        start,
        outcome: "interrupted",
    };
    profile.emit(
        "spanStart",
        Some(span),
        parent,
        ids,
        Some(operation),
        Some(start),
        None,
        None,
    );
    let result = CONTEXT.sync_scope(
        Context {
            profile: profile.clone(),
            parent: span,
            ids,
        },
        work,
    );
    guard.outcome = if result.is_ok() { "ok" } else { "failed" };
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn disabled_creates_nothing_and_preserves_the_result() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let run = ProfileRun::start(&dir, false).unwrap();
        assert_eq!(
            run.profile()
                .measure(Operation::Turn, Ids::default(), async { Ok::<_, ()>(17) })
                .await,
            Ok(17)
        );
        drop(run);
        assert!(!dir.exists());
    }
    #[tokio::test]
    async fn records_parent_parallel_failure_and_cancellation_without_bodies() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let run = ProfileRun::start(&dir, true).unwrap();
        let p = run.profile();
        p.measure(Operation::Turn, Ids::default(), async {
            let (a, b) = tokio::join!(
                measure(Operation::Decision, Ids::default(), async {
                    tokio::task::yield_now().await;
                    Ok::<_, ()>("SECRET SOUL")
                }),
                measure(Operation::Utterance, Ids::default(), async {
                    tokio::task::yield_now().await;
                    Err::<(), _>("SECRET KEY")
                })
            );
            assert!(a.is_ok());
            assert!(b.is_err());
            let cancelled = measure(
                Operation::LlmRequest,
                Ids::default(),
                std::future::pending::<Result<(), ()>>(),
            );
            assert!(
                tokio::time::timeout(std::time::Duration::from_millis(1), cancelled)
                    .await
                    .is_err()
            );
            Ok::<_, ()>(())
        })
        .await
        .unwrap();
        drop(p);
        run.finish();
        let text = std::fs::read_to_string(dir.join("profile-0.jsonl")).unwrap();
        assert!(!text.contains("SECRET"));
        let rows: Vec<serde_json::Value> = text
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        let ends: Vec<_> = rows.iter().filter(|r| r["event"] == "spanEnd").collect();
        assert_eq!(ends.len(), 4);
        let root = ends.iter().find(|r| r["operation"] == "turn").unwrap();
        for child in ends.iter().filter(|r| r["operation"] != "turn") {
            assert_eq!(child["parentSpanId"], root["spanId"]);
            assert!(
                child["startOffsetUs"].as_u64().unwrap() <= root["endOffsetUs"].as_u64().unwrap()
            );
        }
        let a = ends.iter().find(|r| r["operation"] == "decision").unwrap();
        let b = ends.iter().find(|r| r["operation"] == "utterance").unwrap();
        assert!(a["startOffsetUs"].as_u64().unwrap() <= b["endOffsetUs"].as_u64().unwrap());
        assert!(b["startOffsetUs"].as_u64().unwrap() <= a["endOffsetUs"].as_u64().unwrap());
        assert!(ends.iter().any(|r| r["outcome"] == "failed"));
        assert!(ends.iter().any(|r| r["outcome"] == "interrupted"));
        assert_eq!(rows.last().unwrap()["event"], "runEnd");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[tokio::test]
    async fn rotation_and_loss_are_bounded_and_explicit() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let run = ProfileRun::configured(&dir, true, 1, 2048, 3).unwrap();
        let profile = run.profile();
        for _ in 0..2000 {
            profile
                .measure(Operation::Snapshot, Ids::default(), async {
                    Ok::<_, ()>(())
                })
                .await
                .unwrap();
        }
        let loss = profile.0.as_ref().unwrap().dropped.load(Ordering::Relaxed);
        drop(profile);
        run.finish();
        let mut ended = false;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|v| v == "jsonl") {
                assert!(std::fs::metadata(&path).unwrap().len() <= 2048);
                for line in std::fs::read_to_string(&path).unwrap().lines() {
                    let row: serde_json::Value = serde_json::from_str(line).unwrap();
                    if row["event"] == "runEnd" {
                        assert!(row["droppedRecords"].as_u64().unwrap() >= loss);
                        ended = true;
                    }
                }
            }
        }
        assert!(ended);
        assert!(std::fs::read_dir(&dir).unwrap().count() <= 4);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[tokio::test]
    async fn writer_failure_does_not_change_application_results() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(dir.join("profile-1.jsonl")).unwrap();
        let run = ProfileRun::configured(&dir, true, 1024, 1024, 2).unwrap();
        let profile = run.profile();
        for _ in 0..100 {
            assert_eq!(
                profile
                    .measure(Operation::Snapshot, Ids::default(), async {
                        Ok::<_, ()>(7)
                    })
                    .await,
                Ok(7)
            );
        }
        let failed = profile.0.as_ref().unwrap().failed.clone();
        drop(profile);
        run.finish();
        assert!(failed.load(Ordering::Relaxed));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn a_second_writer_cannot_truncate_an_active_run() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let run = ProfileRun::start(&dir, true).unwrap();
        assert!(ProfileRun::start(&dir, true).is_err());
        run.finish();
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn environment_opt_in_is_the_same_for_every_build() {
        for enabled in [false, true] {
            let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .args(["--exact", "profile::tests::environment_probe", "--ignored"])
                .env("MEDERIUM_PROFILE_PROOF_DIR", &dir)
                .env_remove("MEDERIUM_PROFILE");
            if enabled {
                child.env("MEDERIUM_PROFILE", "1");
            }
            assert!(child.status().unwrap().success());
            assert_eq!(dir.exists(), enabled);
            if enabled {
                let text = std::fs::read_to_string(dir.join("profile-0.jsonl")).unwrap();
                assert!(text.contains("spanEnd"));
                assert!(text.contains("runEnd"));
                std::fs::remove_dir_all(dir).unwrap();
            }
        }
    }
    #[test]
    #[ignore = "isolated subprocess for environment opt-in test"]
    fn environment_probe() {
        if std::env::var_os("MEDERIUM_PROFILE_PROOF_BARRIER").is_some() {
            let mut ready = [0u8];
            std::io::Read::read_exact(&mut std::io::stdin(), &mut ready).unwrap();
        }
        let dir = std::path::PathBuf::from(std::env::var_os("MEDERIUM_PROFILE_PROOF_DIR").unwrap());
        let run = ProfileRun::from_environment(&dir);
        measure_sync(Operation::Snapshot, Ids::default(), || Ok::<_, ()>(())).unwrap();
        run.finish();
    }
    #[tokio::test]
    async fn a_full_queue_never_waits_for_a_receiver() {
        let (sender, _receiver) = mpsc::sync_channel(1);
        let profile = Profile(Some(Arc::new(Inner {
            sender,
            start: Instant::now(),
            wall: 0,
            run: uuid::Uuid::new_v4().to_string(),
            next: AtomicU64::new(1),
            records: Arc::new(AtomicU64::new(1)),
            dropped: Arc::new(AtomicU64::new(0)),
            failed: Arc::new(AtomicBool::new(false)),
        })));
        assert_eq!(
            profile
                .measure(Operation::Turn, Ids::default(), async { Ok::<_, ()>(8) })
                .await,
            Ok(8)
        );
        assert_eq!(
            profile.0.as_ref().unwrap().dropped.load(Ordering::Relaxed),
            1
        );
    }
    #[test]
    fn rotation_reuses_exactly_the_configured_slots() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).unwrap();
        let file = std::fs::File::create(dir.join("profile-0.jsonl")).unwrap();
        let mut ring = Ring {
            root: dir.clone(),
            file,
            bytes: 0,
            slot: 0,
            limit: 1024,
            files: 3,
        };
        for sequence in 1..=100 {
            ring.write(&Record {
                schema_version: 1,
                record_sequence: sequence,
                run_id: "fixed-run".into(),
                event: "runStart",
                wall_reference_unix_ms: 0,
                dropped_records: 0,
                span_id: None,
                parent_span_id: None,
                turn_id: None,
                agent_id: None,
                execution_id: None,
                operation: None,
                start_offset_us: None,
                end_offset_us: None,
                duration_us: None,
                outcome: None,
            })
            .unwrap();
        }
        drop(ring);
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(files.len(), 3);
        for file in files {
            assert!(file.unwrap().metadata().unwrap().len() <= 1024);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn an_unwritable_warning_stream_does_not_abort_startup() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::write(&path, b"existing file must be preserved").unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "profile::tests::environment_probe",
                "--ignored",
                "--nocapture",
            ])
            .env("MEDERIUM_PROFILE_PROOF_DIR", &path)
            .env("MEDERIUM_PROFILE", "1")
            .env("MEDERIUM_PROFILE_PROOF_BARRIER", "1")
            .stdin(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stderr.take());
        child.stdin.take().unwrap().write_all(b"1").unwrap();
        assert!(child.wait().unwrap().success());
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"existing file must be preserved"
        );
        std::fs::remove_file(path).unwrap();
    }
}
