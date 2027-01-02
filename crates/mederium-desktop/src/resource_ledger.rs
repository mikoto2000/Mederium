//! Generation-2 product resource persistence. No legacy schema or runtime fallback.
use mederium_domain::{
    budget::RefillKind,
    configuration::WorldId,
    resources::world::{Cycle, Policy},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteSynchronous},
    Connection as _, Row, SqliteConnection, SqlitePool,
};
use std::{path::Path, time::Duration};

pub(crate) mod alerts;
mod care;
pub use alerts::BudgetAlertNotice;
mod clock;
mod energy;
pub use care::{CareAcceptance, CareReceipt, WorldVigorView};
mod connection_holds;
mod executions;
mod generation_timeout;
pub(crate) use generation_timeout::DEFAULT_GENERATION_TIMEOUT_SECONDS;
#[cfg(all(windows, feature = "local-evaluation-cli"))]
pub(crate) use generation_timeout::GENERATION_TIMEOUT_RANGE;
mod metadata_count;
mod outcomes;
pub mod period_adjustment;
mod result_failure;
mod transport_failure;
pub mod usage_history;
pub mod usage_report;
pub mod world_usage_chart;
pub use connection_holds::{ResourceConnectionHold, ResourceConnectionIssue};
pub use metadata_count::{CountedResourceInput, MetadataCountClaim, ReservedMetadataCount};
mod probe;
mod probe_scope;
pub use probe_scope::{
    ApprovedProbeCountScope, ProbeCountScope, ProbeCountScopeReceipt, ProbeCountScopeReview,
};
mod residents;
mod stamina_scope;
pub use energy::EnergySettlementReceipt;
pub use stamina_scope::{
    ApprovedStaminaRetryScope, StaminaRetryScope, StaminaRetryScopeReceipt, StaminaRetryScopeReview,
};
mod memory_scope;
mod retry;
mod turn_admission;
pub(crate) use probe::ProbeBudget;
pub use probe::{ApprovedTokenProbe, ReservedTokenProbe, TokenProbeReceipt, TokenProbeReview};
pub use residents::{ResidentAssessmentState, ResourceResidentView, StaminaPreparation};
mod usage_review;
pub use clock::{
    ClockApprovalReceipt, ClockGrantPreview, PeriodRenewalReceipt, ResourceClockReview,
    ResourceClockSession,
};
pub use executions::{
    NativeRequestFacts, PreparedResourceRequest, RequestIdentity, ReservedResourceRequest,
    ResourceDispatchClaim, ResourceExecutionView, TokenPurpose,
};
pub use outcomes::{
    AbandonedResource, CommunicationFact, NativeOutcome, ResourceSettlementReceipt, ResourceUsage,
    ResultFact,
};
pub use usage_review::{
    QuantityEvidenceSource, UsageApprovalReceipt, UsageReview, UsageRevisionView,
};
pub(crate) const SCHEMAS: [&str; 83] = [
    include_str!("../schema/resources_0001.sql"),
    include_str!("../schema/resources_0002.sql"),
    include_str!("../schema/resources_0003.sql"),
    include_str!("../schema/resources_0004.sql"),
    include_str!("../schema/resources_0005.sql"),
    include_str!("../schema/resources_0006.sql"),
    include_str!("../schema/resources_0007.sql"),
    include_str!("../schema/resources_0008.sql"),
    include_str!("../schema/resources_0009.sql"),
    include_str!("../schema/resources_0010.sql"),
    include_str!("../schema/resources_0011.sql"),
    include_str!("../schema/resources_0012.sql"),
    include_str!("../schema/resources_0013.sql"),
    include_str!("../schema/resources_0014.sql"),
    include_str!("../schema/resources_0015.sql"),
    include_str!("../schema/resources_0016.sql"),
    include_str!("../schema/resources_0017.sql"),
    include_str!("../schema/resources_0018.sql"),
    include_str!("../schema/resources_0019.sql"),
    include_str!("../schema/resources_0020.sql"),
    include_str!("../schema/resources_0021.sql"),
    include_str!("../schema/resources_0022.sql"),
    include_str!("../schema/resources_0023.sql"),
    include_str!("../schema/resources_0024.sql"),
    include_str!("../schema/resources_0025.sql"),
    include_str!("../schema/resources_0026.sql"),
    include_str!("../schema/resources_0027.sql"),
    include_str!("../schema/resources_0028.sql"),
    include_str!("../schema/resources_0029.sql"),
    include_str!("../schema/resources_0030.sql"),
    include_str!("../schema/resources_0031.sql"),
    include_str!("../schema/resources_0032.sql"),
    include_str!("../schema/resources_0033.sql"),
    include_str!("../schema/resources_0034.sql"),
    include_str!("../schema/resources_0035.sql"),
    include_str!("../schema/resources_0036.sql"),
    include_str!("../schema/resources_0037.sql"),
    include_str!("../schema/resources_0038.sql"),
    include_str!("../schema/resources_0039.sql"),
    include_str!("../schema/resources_0040.sql"),
    include_str!("../schema/resources_0041.sql"),
    include_str!("../schema/resources_0042.sql"),
    include_str!("../schema/resources_0043.sql"),
    include_str!("../schema/resources_0044.sql"),
    include_str!("../schema/resources_0045.sql"),
    include_str!("../schema/resources_0046.sql"),
    include_str!("../schema/resources_0047.sql"),
    include_str!("../schema/resources_0048.sql"),
    include_str!("../schema/resources_0049.sql"),
    include_str!("../schema/resources_0050.sql"),
    include_str!("../schema/resources_0051.sql"),
    include_str!("../schema/resources_0052.sql"),
    include_str!("../schema/resources_0053.sql"),
    include_str!("../schema/resources_0054.sql"),
    include_str!("../schema/resources_0055.sql"),
    include_str!("../schema/resources_0056.sql"),
    include_str!("../schema/resources_0057.sql"),
    include_str!("../schema/resources_0058.sql"),
    include_str!("../schema/resources_0059.sql"),
    include_str!("../schema/resources_0060.sql"),
    include_str!("../schema/resources_0061.sql"),
    include_str!("../schema/resources_0062.sql"),
    include_str!("../schema/resources_0063.sql"),
    include_str!("../schema/resources_0064.sql"),
    include_str!("../schema/resources_0065.sql"),
    include_str!("../schema/resources_0066.sql"),
    include_str!("../schema/resources_0067.sql"),
    include_str!("../schema/resources_0068.sql"),
    include_str!("../schema/resources_0069.sql"),
    include_str!("../schema/resources_0070.sql"),
    include_str!("../schema/resources_0071.sql"),
    include_str!("../schema/resources_0072.sql"),
    include_str!("../schema/resources_0073.sql"),
    include_str!("../schema/resources_0074.sql"),
    include_str!("../schema/resources_0075.sql"),
    include_str!("../schema/resources_0076.sql"),
    include_str!("../schema/resources_0077.sql"),
    include_str!("../schema/resources_0078.sql"),
    include_str!("../schema/resources_0079.sql"),
    include_str!("../schema/resources_0080.sql"),
    include_str!("../schema/resources_0081.sql"),
    include_str!("../schema/resources_0082.sql"),
    include_str!("../schema/resources_0083.sql"),
];
fn storage(error: sqlx::Error) -> Error {
    if error
        .as_database_error()
        .is_some_and(|e| e.is_unique_violation() || e.is_foreign_key_violation())
    {
        Error::Conflict
    } else {
        Error::Storage
    }
}
fn cycle_name(cycle: Cycle) -> &'static str {
    match cycle {
        Cycle::Daily => "Daily",
        Cycle::Monthly => "Monthly",
        Cycle::Manual => "Manual",
    }
}
fn cycle_value(value: &str) -> Result<Cycle, Error> {
    match value {
        "Daily" => Ok(Cycle::Daily),
        "Monthly" => Ok(Cycle::Monthly),
        "Manual" => Ok(Cycle::Manual),
        _ => Err(Error::Storage),
    }
}
fn uuid(value: &str) -> Result<(), Error> {
    if uuid::Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value) {
        Ok(())
    } else {
        Err(Error::InvalidInput)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldConfiguration {
    pub policy: Policy,
    /// Also retained for uncapped accounting, so switching to a finite cap
    /// cannot discard usage accumulated in the same active period.
    pub cycle: Cycle,
    pub timezone: String,
    pub alert_enabled: bool,
    pub alert_threshold: u8,
}
impl WorldConfiguration {
    fn validate(&self) -> Result<(), Error> {
        match self.policy {
            Policy::Unconfirmed => return Err(Error::InvalidInput),
            Policy::Capped { capacity, cycle } if capacity <= 0 || cycle != self.cycle => {
                return Err(Error::InvalidInput);
            }
            _ => {}
        }
        if self.alert_threshold > 100 || self.timezone.len() > 100 {
            return Err(Error::InvalidInput);
        }
        jiff::tz::TimeZone::get(&self.timezone).map_err(|_| Error::InvalidInput)?;
        Ok(())
    }
    fn mode_capacity(&self) -> (&'static str, Option<i64>) {
        match self.policy {
            Policy::Capped { capacity, .. } => ("Capped", Some(capacity)),
            _ => ("Uncapped", None),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigurationReceipt {
    pub world_id: String,
    pub revision: i64,
    pub period_id: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldTokenView {
    pub configuration: WorldConfiguration,
    pub revision: i64,
    pub period_id: String,
    pub starts_ms: i64,
    pub ends_ms: Option<i64>,
    pub effective_cycle: Cycle,
    pub effective_timezone: String,
    pub consumed: i64,
    pub held: i64,
}
pub struct ResourceLedger {
    pub(crate) pool: SqlitePool,
    usage_history_reads: usage_history::HistoryReadGate,
    settlement_clock: Box<dyn mederium_engine::Clock + Send + Sync>,
    instance_id: uuid::Uuid,
    store_id: uuid::Uuid,
    // The product has one active world per store. This orders its native
    // transport start against usage commits without holding a DB transaction.
    pub(super) dispatch_order: tokio::sync::Mutex<()>,
    #[cfg(feature = "diagnostic-dev")]
    diagnostic: std::sync::OnceLock<crate::diagnostic::DiagnosticLink>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartupLifecycle {
    Product,
    AlwaysPaused,
}

impl ResourceLedger {
    #[cfg(feature = "diagnostic-dev")]
    pub(crate) fn attach_diagnostics(&self, link: crate::diagnostic::DiagnosticLink) {
        // Startup-only observation link. It cannot replace a running owner or
        // hold the writer open; logging has no resource/dispatch authority.
        let _ = self.diagnostic.set(link);
    }
    #[cfg(feature = "diagnostic-dev")]
    pub(crate) fn diagnostics_enabled(&self) -> bool {
        self.diagnostic.get().is_some_and(|link| link.enabled())
    }
    #[cfg(feature = "diagnostic-dev")]
    pub(crate) fn trace(&self, observation: impl FnOnce() -> Option<crate::diagnostic::Event>) {
        if let Some(link) = self.diagnostic.get() {
            link.record(observation);
        }
    }
    pub(crate) fn owner_instance(&self) -> uuid::Uuid {
        self.instance_id
    }
    /// The display clock is independent from the budget clock and its approvals.
    pub fn with_settlement_clock(
        mut self,
        clock: impl mederium_engine::Clock + Send + Sync + 'static,
    ) -> Self {
        self.settlement_clock = Box::new(clock);
        self
    }

    fn settlement_utc_ms(&self) -> Option<i64> {
        self.settlement_clock
            .accounting_utc_seconds()
            .ok()?
            .checked_mul(1000)
            .filter(|ms| (0..=8_640_000_000_000_000).contains(ms))
    }

    pub async fn memory() -> Result<Self, Error> {
        Self::connect(
            SqliteConnectOptions::new().in_memory(true),
            None,
            StartupLifecycle::AlwaysPaused,
        )
        .await
    }
    pub async fn open(path: &Path) -> Result<Self, Error> {
        Self::open_with_startup(path, StartupLifecycle::AlwaysPaused).await
    }
    pub(crate) async fn open_with_startup(
        path: &Path,
        startup: StartupLifecycle,
    ) -> Result<Self, Error> {
        Self::connect(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true),
            Some(path),
            startup,
        )
        .await
    }
    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn open_fresh_trial(path: &Path) -> Result<Self, Error> {
        // The isolated caller has already exclusively created and pinned both
        // files. Persistent rollback mode keeps journaling on disk and reuses
        // the same journal pathname for the lifetime of the store.
        Self::connect(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(false)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Persist),
            None,
            StartupLifecycle::AlwaysPaused,
        )
        .await
    }

    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn open_existing_trial(
        path: &Path,
        expected_store: &str,
        read_only: bool,
    ) -> Result<Self, Error> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .read_only(read_only)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        // Both files are pinned by the trial binding. A hot journal must be
        // rolled back in place before the first schema or identity query.
        let options = if read_only {
            options
        } else {
            options
                .locking_mode(sqlx::sqlite::SqliteLockingMode::Exclusive)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Persist)
        };
        let usage_history_reads = usage_history::HistoryReadGate::default();
        let pool = usage_history_reads
            .pool_options()
            .max_connections(1)
            .max_lifetime(None)
            .idle_timeout(None)
            .connect_with(options)
            .await
            .map_err(storage)?;
        let result = async {
            let installed: Vec<(i64, i64, String)> = sqlx::query_as(
                "SELECT generation,version,source FROM resource_schema ORDER BY version LIMIT ?",
            )
            .bind(SCHEMAS.len() as i64 + 1)
            .fetch_all(&pool)
            .await
            .map_err(storage)?;
            let id: String =
                sqlx::query_scalar("SELECT id FROM resource_store_identity WHERE singleton=1")
                    .fetch_one(&pool)
                    .await
                    .map_err(storage)?;
            let id = uuid::Uuid::parse_str(&id).map_err(|_| Error::Conflict)?;
            let integrity: Vec<String> = sqlx::query_scalar("PRAGMA quick_check(1)")
                .fetch_all(&pool)
                .await
                .map_err(storage)?;
            if installed.len() != SCHEMAS.len()
                || installed.iter().zip(SCHEMAS).enumerate().any(
                    |(index, ((generation, version, source), expected))| {
                        *generation != 2 || *version != index as i64 + 1 || source != expected
                    },
                )
                || id.is_nil()
                || id.to_string() != expected_store
                || integrity != ["ok"]
                || sqlx::query("PRAGMA foreign_key_check")
                    .fetch_optional(&pool)
                    .await
                    .map_err(storage)?
                    .is_some()
            {
                return Err(Error::Conflict);
            }
            Ok(id)
        }
        .await;
        let store_id = match result {
            Ok(id) => id,
            Err(error) => {
                pool.close().await;
                return Err(error);
            }
        };
        Ok(Self {
            pool,
            usage_history_reads,
            settlement_clock: Box::new(crate::runtime::SystemClock::default()),
            instance_id: uuid::Uuid::new_v4(),
            store_id,
            dispatch_order: tokio::sync::Mutex::new(()),
            #[cfg(feature = "diagnostic-dev")]
            diagnostic: std::sync::OnceLock::new(),
        })
    }

    async fn connect(
        options: SqliteConnectOptions,
        path: Option<&Path>,
        startup: StartupLifecycle,
    ) -> Result<Self, Error> {
        let usage_history_reads = usage_history::HistoryReadGate::default();
        let pool = usage_history_reads
            .pool_options()
            .max_connections(1)
            .connect_with(
                options
                    .foreign_keys(true)
                    .synchronous(SqliteSynchronous::Full)
                    .busy_timeout(Duration::from_secs(5)),
            )
            .await
            .map_err(storage)?;
        let mut ledger = Self {
            pool,
            usage_history_reads,
            settlement_clock: Box::new(crate::runtime::SystemClock::default()),
            instance_id: uuid::Uuid::new_v4(),
            store_id: uuid::Uuid::nil(),
            dispatch_order: tokio::sync::Mutex::new(()),
            #[cfg(feature = "diagnostic-dev")]
            diagnostic: std::sync::OnceLock::new(),
        };
        ledger.store_id = match ledger.initialize(path, startup).await {
            Ok(id) => id,
            Err(error) => {
                ledger.pool.close().await;
                return Err(error);
            }
        };
        Ok(ledger)
    }
    async fn initialize(
        &self,
        path: Option<&Path>,
        startup: StartupLifecycle,
    ) -> Result<uuid::Uuid, Error> {
        let mut connection = self.pool.acquire().await.map_err(storage)?;
        if let Some(path) = path {
            Self::archive_obsolete_resource_history(&mut connection, path).await?;
        }
        // The SQLite table rebuild must not cascade to immutable child facts.
        // This startup-only connection validates foreign keys before commit.
        sqlx::query("PRAGMA foreign_keys=OFF")
            .execute(&mut *connection)
            .await
            .map_err(storage)?;
        let result = Self::initialize_schema(&mut connection, startup).await;
        sqlx::query("PRAGMA legacy_alter_table=OFF")
            .execute(&mut *connection)
            .await
            .map_err(storage)?;
        sqlx::query("PRAGMA foreign_keys=ON")
            .execute(&mut *connection)
            .await
            .map_err(storage)?;
        result
    }

    async fn archive_obsolete_resource_history(
        connection: &mut SqliteConnection,
        path: &Path,
    ) -> Result<(), Error> {
        let mut has_history = false;
        for (table, history_query) in [
            (
                "resource_overrun_reviews",
                "SELECT EXISTS(SELECT 1 FROM resource_overrun_reviews)",
            ),
            (
                "resource_retry_reviews",
                "SELECT EXISTS(SELECT 1 FROM resource_retry_reviews)",
            ),
            (
                "resource_stamina_retry_metadata",
                "SELECT EXISTS(SELECT 1 FROM resource_stamina_retry_reviews)",
            ),
            (
                "resource_world_holds",
                "SELECT EXISTS(SELECT 1 FROM resource_world_holds)",
            ),
            (
                "resource_energy_holds",
                "SELECT EXISTS(SELECT 1 FROM resource_energy_holds)",
            ),
        ] {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?)",
            )
            .bind(table)
            .fetch_one(&mut *connection)
            .await
            .map_err(storage)?;
            if exists {
                has_history |= sqlx::query_scalar::<_, bool>(history_query)
                    .fetch_one(&mut *connection)
                    .await
                    .map_err(storage)?;
            }
        }
        if has_history {
            let backup =
                path.with_extension(format!("pre-imp048-{}.sqlite3", uuid::Uuid::new_v4()));
            sqlx::query("VACUUM INTO ?")
                .bind(backup.to_str().ok_or(Error::Storage)?)
                .execute(&mut *connection)
                .await
                .map_err(storage)?;
            std::fs::OpenOptions::new()
                .write(true)
                .open(backup)
                .and_then(|file| file.sync_all())
                .map_err(|_| Error::Storage)?;
        }
        Ok(())
    }

    async fn initialize_schema(
        connection: &mut SqliteConnection,
        startup: StartupLifecycle,
    ) -> Result<uuid::Uuid, Error> {
        let mut tx = connection
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='resource_schema')").fetch_one(&mut *tx).await.map_err(storage)?;
        let tables: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !exists && tables != 0 {
            return Err(Error::Conflict);
        }
        sqlx::query("CREATE TABLE IF NOT EXISTS resource_schema(generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT").execute(&mut *tx).await.map_err(storage)?;
        let installed: Vec<(i64, i64, String)> = sqlx::query_as(
            "SELECT generation,version,source FROM resource_schema ORDER BY version",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        // A committed resource store always has a nonempty atomic history.
        // A marker alone cannot authorize installation into an unrelated DB.
        if (exists && installed.is_empty()) || installed.len() > SCHEMAS.len() {
            return Err(Error::Conflict);
        }
        for (index, source) in SCHEMAS.into_iter().enumerate() {
            let version = (index + 1) as i64;
            if let Some(record) = installed.get(index) {
                if record != &(2, version, source.to_owned()) {
                    return Err(Error::Conflict);
                }
            } else {
                sqlx::raw_sql(source)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
                if version == 7 {
                    sqlx::query("INSERT INTO resource_store_identity(singleton,id) VALUES(1,?)")
                        .bind(uuid::Uuid::new_v4().to_string())
                        .execute(&mut *tx)
                        .await
                        .map_err(storage)?;
                }
                sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
                    .bind(version)
                    .bind(source)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        let id: String =
            sqlx::query_scalar("SELECT id FROM resource_store_identity WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let parsed = uuid::Uuid::parse_str(&id).map_err(|_| Error::Storage)?;
        if parsed.to_string() != id || parsed.is_nil() {
            return Err(Error::Storage);
        }
        if installed.len() != SCHEMAS.len()
            && sqlx::query("PRAGMA foreign_key_check")
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .is_some()
        {
            return Err(Error::InvariantViolation);
        }
        if !exists && startup == StartupLifecycle::Product {
            let changed = sqlx::query(
                "UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1",
            )
            .execute(&mut *tx)
            .await
            .map_err(storage)?
            .rows_affected();
            if changed != 1 {
                return Err(Error::InvariantViolation);
            }
        }
        tx.commit().await.map_err(storage)?;
        Ok(parsed)
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
    pub async fn configure(
        &self,
        command: &str,
        world: &str,
        expected_revision: i64,
        configuration: WorldConfiguration,
        utc_ms: i64,
    ) -> Result<ConfigurationReceipt, Error> {
        uuid(command)?;
        WorldId::parse(world)?;
        configuration.validate()?;
        if expected_revision < 0 || utc_ms < 0 {
            return Err(Error::InvalidInput);
        }
        let (mode, capacity) = configuration.mode_capacity();
        let request=serde_json::to_string(&serde_json::json!({"world":world,"expectedRevision":expected_revision,"mode":mode,"capacity":capacity,"cycle":cycle_name(configuration.cycle),"timezone":configuration.timezone,"alertEnabled":configuration.alert_enabled,"alertThreshold":configuration.alert_threshold})).map_err(|_|Error::InvalidInput)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM retired_worlds WHERE id=?)")
            .bind(world)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?
        {
            return Err(Error::Conflict);
        }
        let previous: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(command)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some((operation, previous, receipt)) = previous {
            if operation != "Configure" || previous != request {
                return Err(Error::Conflict);
            }
            return serde_json::from_str(&receipt).map_err(|_| Error::Storage);
        }
        let current: Option<(i64, String)> = sqlx::query_as(
            "SELECT revision,current_period FROM world_token_settings WHERE world_id=?",
        )
        .bind(world)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let (revision, period_id) = if let Some((revision, period_id)) = current {
            if revision != expected_revision {
                return Err(Error::Conflict);
            }
            let next = revision.checked_add(1).ok_or(Error::Overflow)?;
            sqlx::query("UPDATE world_token_settings SET alert_revision=alert_revision+CASE WHEN mode IS ? AND capacity IS ? AND alert_enabled=? AND alert_threshold=? THEN 0 ELSE 1 END,revision=?,mode=?,capacity=?,cycle=?,timezone=?,alert_enabled=?,alert_threshold=? WHERE world_id=? AND revision=?")
                .bind(mode).bind(capacity).bind(configuration.alert_enabled).bind(configuration.alert_threshold as i64).bind(next).bind(mode).bind(capacity).bind(cycle_name(configuration.cycle)).bind(&configuration.timezone).bind(configuration.alert_enabled).bind(configuration.alert_threshold as i64).bind(world).bind(revision).execute(&mut *tx).await.map_err(storage)?;
            sqlx::query("UPDATE world_token_periods SET capacity=?,revision=revision+1 WHERE id=?")
                .bind(capacity)
                .bind(&period_id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            (next, period_id)
        } else {
            if expected_revision != 0 {
                return Err(Error::Conflict);
            }
            sqlx::query("UPDATE resource_clock SET high_water_ms=?,revision=revision+1 WHERE singleton=1 AND high_water_ms IS NULL AND review IS NULL")
                .bind(utc_ms).execute(&mut *tx).await.map_err(storage)?;
            let period_id = uuid::Uuid::new_v4().to_string();
            let (starts, ends) = match configuration.cycle {
                Cycle::Manual => (utc_ms, None),
                cycle => {
                    let kind = if cycle == Cycle::Daily {
                        RefillKind::Daily
                    } else {
                        RefillKind::Monthly
                    };
                    let window = crate::budget_calendar::calendar_window(
                        kind,
                        &configuration.timezone,
                        utc_ms,
                    )?;
                    (window.start_ms(), Some(window.end_ms()))
                }
            };
            sqlx::query("INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period) VALUES(?,1,?,?,?,?,?,?,?)")
                .bind(world)
                .bind(mode)
                .bind(capacity)
                .bind(cycle_name(configuration.cycle))
                .bind(&configuration.timezone)
                .bind(configuration.alert_enabled)
                .bind(configuration.alert_threshold as i64)
                .bind(&period_id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,?,?,?,?,?,0,0,1)")
                .bind(&period_id)
                .bind(world)
                .bind(starts)
                .bind(ends)
                .bind(cycle_name(configuration.cycle))
                .bind(&configuration.timezone)
                .bind(capacity)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            (1, period_id)
        };
        let receipt = ConfigurationReceipt {
            world_id: world.into(),
            revision,
            period_id,
        };
        let encoded = serde_json::to_string(&receipt).map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO resource_commands VALUES(?,'Configure',?,?)")
            .bind(command)
            .bind(request)
            .bind(encoded)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
    pub async fn world(&self, world: &str) -> Result<Option<WorldTokenView>, Error> {
        WorldId::parse(world)?;
        let row=sqlx::query("SELECT s.revision,s.mode,s.capacity,s.cycle,s.timezone,s.alert_enabled,s.alert_threshold,s.current_period,p.starts_ms,p.ends_ms,p.cycle AS effective_cycle,p.timezone AS effective_timezone,p.consumed,p.held FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?")
            .bind(world).fetch_optional(&self.pool).await.map_err(storage)?;
        row.map(|r| {
            let cycle = cycle_value(&r.get::<String, _>("cycle"))?;
            let policy = match r.get::<String, _>("mode").as_str() {
                "Capped" => Policy::capped(
                    r.get::<Option<i64>, _>("capacity").ok_or(Error::Storage)?,
                    cycle,
                )?,
                "Uncapped" => Policy::Uncapped,
                _ => return Err(Error::Storage),
            };
            Ok(WorldTokenView {
                configuration: WorldConfiguration {
                    policy,
                    cycle,
                    timezone: r.get("timezone"),
                    alert_enabled: r.get("alert_enabled"),
                    alert_threshold: u8::try_from(r.get::<i64, _>("alert_threshold"))
                        .map_err(|_| Error::Storage)?,
                },
                revision: r.get("revision"),
                period_id: r.get("current_period"),
                starts_ms: r.get("starts_ms"),
                ends_ms: r.get("ends_ms"),
                effective_cycle: cycle_value(&r.get::<String, _>("effective_cycle"))?,
                effective_timezone: r.get("effective_timezone"),
                consumed: r.get("consumed"),
                held: r.get("held"),
            })
        })
        .transpose()
    }
}

pub(crate) struct RecoveryBudgetSnapshot {
    pub encoded: String,
}

#[cfg(test)]
mod reservation_migration_tests;
impl ResourceLedger {
    pub(crate) async fn recovery_budget_snapshot_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        world: &str,
        session: &ResourceClockSession,
        reading: mederium_domain::budget::ClockReading,
    ) -> Result<RecoveryBudgetSnapshot, Error> {
        session.check_owner(self)?;
        clock::check_clock_in(tx, session, reading.utc_ms).await?;
        let snapshot = retry::snapshot_in(tx, world, None).await?;
        Ok(RecoveryBudgetSnapshot {
            encoded: snapshot.encode()?,
        })
    }
    pub(crate) async fn check_companion_clock_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        session: &ResourceClockSession,
        now: i64,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        clock::check_clock_in(tx, session, now).await
    }

    pub(crate) async fn recovery_clock_epoch_in(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    ) -> Result<i64, Error> {
        clock::approval_epoch_in(tx).await
    }
    pub(crate) async fn check_memory_recovery_budget_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        review: &str,
        session: &ResourceClockSession,
        reading: mederium_domain::budget::ClockReading,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        memory_scope::check_in(tx, review, session, reading, None)
            .await
            .map(|_| ())
    }

    pub(crate) async fn check_memory_recovery_finalization_in(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        review: &str,
        session: &ResourceClockSession,
        reading: mederium_domain::budget::ClockReading,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        memory_scope::check_finalization_in(tx, review, session, reading, None)
            .await
            .map(|_| ())
    }
}
