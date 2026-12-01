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
        // A separate directory per process avoids interleaved writers. The application
        // datastore lock protects this fixed-size ring across ordinary restarts.
        let file = std::fs::File::create(path.join("profile-0.jsonl"))?;
        let (sender, receiver) = mpsc::sync_channel(queue);
        let dropped = Arc::new(AtomicU64::new(0));
        let failed = Arc::new(AtomicBool::new(false));
        let inner = Arc::new(Inner {
            sender,
            start: Instant::now(),
            wall: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            run: uuid::Uuid::new_v4().to_string(),
            next: AtomicU64::new(1),
            dropped: dropped.clone(),
            failed: failed.clone(),
        });
        let root = path.to_owned();
        let worker = std::thread::Builder::new()
            .name("mederium-profile".into())
            .spawn(move || {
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
                        eprintln!("MederiumProfileWriteFailed");
                        break;
                    }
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
        self.profile.emit(
            "runEnd",
            None,
            None,
            Ids::default(),
            None,
            None,
            None,
            Some("complete"),
        );
        self.profile = Profile::default();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
    pub fn from_environment(path: &Path) -> Self {
        let enabled = std::env::var_os("MEDERIUM_PROFILE").is_some_and(|v| v == "1");
        let run = Self::start(path, enabled).unwrap_or_else(|_| {
            eprintln!("MederiumProfileUnavailable");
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
        if self.worker.is_some() {
            self.profile.emit(
                "runEnd",
                None,
                None,
                Ids::default(),
                None,
                None,
                None,
                Some("complete"),
            );
        }
        self.profile = Profile::default();
        // Do not wait for outstanding producer futures or a stalled filesystem.
        // A normal drained writer closes itself; runEnd is the clean boundary.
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
    pub async fn measure<T, E>(
        &self,
        operation: Operation,
        ids: Ids,
        future: impl Future<Output = Result<T, E>>,
    ) -> Result<T, E> {
        let Some(inner) = &self.0 else {
            return future.await;
        };
        if inner.failed.load(Ordering::Relaxed) {
            return future.await;
        }
        let (parent, ids) = CONTEXT
            .try_with(|c| (Some(c.parent), ids.inherit(c.ids)))
            .unwrap_or((None, ids));
        let span = inner.next.fetch_add(1, Ordering::Relaxed);
        let start = inner.start.elapsed().as_micros().min(u64::MAX as u128) as u64;
        let mut guard = Span {
            profile: self.clone(),
            span,
            parent,
            ids,
            operation,
            start,
            outcome: "interrupted",
        };
        self.emit(
            "spanStart",
            Some(span),
            parent,
            ids,
            Some(operation),
            Some(start),
            None,
            None,
        );
        let result = CONTEXT
            .scope(
                Context {
                    profile: self.clone(),
                    parent: span,
                    ids,
                },
                future,
            )
            .await;
        guard.outcome = if result.is_ok() { "ok" } else { "failed" };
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
pub async fn measure<T, E>(
    operation: Operation,
    ids: Ids,
    future: impl Future<Output = Result<T, E>>,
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
    profile.measure(operation, ids, future).await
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
        assert!(ends.iter().any(|r| r["outcome"] == "failed"));
        assert!(ends.iter().any(|r| r["outcome"] == "interrupted"));
        assert_eq!(rows.last().unwrap()["event"], "runEnd");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
