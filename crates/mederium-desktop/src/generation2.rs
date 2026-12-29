//! Fresh generation-2 product composition. No legacy open/migrate/copy/fallback.
//! The catalog, Memory, turn and resource adapters share exactly one pool.
use crate::{
    catalog::{self, AgentDto, Catalog, PlaceDto, Table, WorldDto},
    process_lock::DatastoreLock,
    resource_ledger::{ResourceLedger, StartupLifecycle},
    storage::SqliteStore,
};
use mederium_domain::Error;
use std::path::Path;
#[cfg(all(windows, feature = "local-evaluation-cli"))]
pub(crate) mod evaluation_settings;
mod local_resident_transfer;
mod management;
#[cfg(test)]
mod memory_position_tests;
#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(crate) mod observation_backup_accept;
#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(crate) mod observation_backup_capture;
pub mod observation_coordinator;
#[cfg(test)]
mod observation_scope_tests;
mod recovery;
mod registration;
mod resident_capture;
mod resident_remembered;
mod resident_transfer;
#[cfg(test)]
mod resident_transfer_tests;
mod scene;
#[cfg(test)]
mod scoped_upgrade_tests;
mod world_deletion;
#[cfg(test)]
mod world_deletion_tests;
#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(crate) mod world_set_storage;

pub(crate) async fn require_memory_pressure_target_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    agent: &str,
) -> Result<(), Error> {
    if !memory_pressure_decision_fits_in(tx, agent, true).await? {
        return Err(Error::MemoryBackgroundExceedsContext);
    }
    Ok(())
}

pub(crate) async fn validate_memory_pressure_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    agent: &str,
) -> Result<(), Error> {
    if !memory_pressure_decision_fits_in(tx, agent, false).await? {
        return Err(Error::GateClosed);
    }
    Ok(())
}

async fn memory_pressure_decision_fits_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    agent: &str,
    without_memory: bool,
) -> Result<bool, Error> {
    use crate::{
        resource_binding::bind_payload,
        resource_ledger::TokenPurpose,
        resource_payload::{minimum_pressure_summary, FrozenResourcePayload},
    };
    let native = scene::load_in(tx).await?;
    let turn = mederium_engine::resource_turn::Turn::new(native.scene)?;
    let context = turn
        .decision_contexts()
        .into_iter()
        .find(|context| context.agent_id == agent)
        .ok_or(Error::GateClosed)?;
    let profile: String = sqlx::query_scalar("SELECT model_profile_id FROM agents WHERE id=?")
        .bind(agent)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let model = crate::resource_model::load_in(tx, &profile).await?;
    let profile = model.profile();
    let mut experiences = context.experiences.as_slice();
    let minimum_summary = without_memory.then(minimum_pressure_summary);
    if without_memory {
        // The scene appends pending publications after the resident's memory.
        // Keep the nonempty summary's minimum wire cost and all publications.
        let first_publication = experiences
            .len()
            .checked_sub(native.publications.len())
            .ok_or(Error::InvariantViolation)?;
        experiences = &experiences[first_publication..];
    }
    let payload = FrozenResourcePayload::context_payload(
        &profile.model_id,
        profile.max_output,
        TokenPurpose::Decision,
        &context,
        minimum_summary.iter().chain(experiences),
    )?;
    bind_payload(&model, payload)?.fits_context(profile.context_limit)
}
#[cfg(test)]
#[path = "../tests/support/g2_schema_contracts.rs"]
mod schema_contracts;
mod turns;
pub use management::DefinitionTarget;
pub(crate) use turns::ObservationRetryEvidence;
pub use turns::{ActiveTurn, TurnPreparation, TurnReceipt, TurnStart};

pub struct Generation2Store {
    resources: ResourceLedger,
    catalog: SqliteStore,
    _lock: Option<DatastoreLock>,
    legacy_data_present: bool,
    #[cfg(test)]
    pub(crate) trial_preparations: std::sync::Mutex<Option<Vec<i64>>>,
    #[cfg(test)]
    pub(crate) test_credential_backend:
        Option<std::sync::Arc<dyn crate::credential_commands::CredentialBackend>>,
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
impl Generation2Store {
    #[cfg(test)]
    pub(crate) fn with_test_settlement_clock(
        mut self,
        clock: impl mederium_engine::Clock + Send + Sync + 'static,
    ) -> Self {
        self.resources = self.resources.with_settlement_clock(clock);
        self
    }

    pub async fn memory() -> Result<Self, Error> {
        Self::compose(
            ResourceLedger::memory().await?,
            None,
            false,
            StartupLifecycle::AlwaysPaused,
        )
        .await
    }
    /// The caller supplies the native app-data directory, never a renderer path.
    /// Only existence of the old root file is observed; its contents and keys
    /// are neither loaded nor used to initialize the new generation.
    pub async fn open(app_data: &Path) -> Result<Self, Error> {
        Self::open_with_startup(app_data, StartupLifecycle::Product).await
    }

    #[cfg(all(windows, feature = "local-evaluation-cli"))]
    pub(crate) async fn open_local_evaluation_catalog(path: &Path) -> Result<Self, Error> {
        Self::compose(
            ResourceLedger::open_fresh_trial(path).await?,
            None,
            false,
            StartupLifecycle::AlwaysPaused,
        )
        .await
    }

    #[cfg(feature = "experiment-dev")]
    pub(crate) async fn open_experiment(app_data: &Path) -> Result<Self, Error> {
        Self::open_with_startup(app_data, StartupLifecycle::AlwaysPaused).await
    }

    async fn open_with_startup(app_data: &Path, startup: StartupLifecycle) -> Result<Self, Error> {
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-open");
        #[cfg(all(test, feature = "experiment-dev", windows))]
        if crate::experiment::ir06::worker() {
            return Err(Error::GateClosed);
        }
        let directory = app_data.join("generation-2");
        std::fs::create_dir_all(&directory).map_err(|_| Error::Storage)?;
        let lock = DatastoreLock::acquire(&directory)?;
        let old = app_data
            .join("mederium.db")
            .try_exists()
            .map_err(|_| Error::Storage)?;
        let resources =
            ResourceLedger::open_with_startup(&directory.join("mederium.db"), startup).await?;
        Self::compose(resources, Some(lock), old, startup).await
    }
    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn open_fresh_trial(path: &Path) -> Result<Self, Error> {
        let store = Self::compose(
            ResourceLedger::open_fresh_trial(path).await?,
            None,
            false,
            StartupLifecycle::AlwaysPaused,
        )
        .await?;
        if let Err(error) = crate::local_evaluation::selected::intake::install(&store).await {
            store.resources.close().await;
            return Err(error);
        }
        Ok(store)
    }

    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn open_existing_trial(
        path: &Path,
        expected_store: &str,
        expected_window: &TrialWindowIdentity,
        read_only: bool,
    ) -> Result<Self, Error> {
        let resources =
            ResourceLedger::open_existing_trial(path, expected_store, read_only).await?;
        let result = async {
            let marker: (i64, i64) = sqlx::query_as(
                "SELECT generation,logical_version FROM product_generation WHERE singleton=1",
            )
            .fetch_one(&resources.pool)
            .await
            .map_err(storage)?;
            let window: TrialWindowIdentity = sqlx::query_as(
                "SELECT trial_id,plan_sha256,started_sha256,started_at_utc_ms,deadline_at_utc_ms
                 FROM selected_evaluation_initial_window WHERE singleton=1",
            )
            .fetch_one(&resources.pool)
            .await
            .map_err(storage)?;
            if marker != (2, 1) || &window != expected_window {
                return Err(Error::Conflict);
            }
            if !read_only {
                sqlx::query("PRAGMA synchronous=FULL")
                    .execute(&resources.pool)
                    .await
                    .map_err(storage)?;
            }
            Ok(())
        }
        .await;
        if let Err(error) = result {
            resources.close().await;
            return Err(error);
        }
        Ok(Self {
            catalog: SqliteStore {
                pool: resources.pool.clone(),
            },
            resources,
            _lock: None,
            legacy_data_present: false,
            #[cfg(test)]
            trial_preparations: std::sync::Mutex::new(None),
            #[cfg(test)]
            test_credential_backend: None,
        })
    }

    #[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
    pub(crate) async fn recover_trial(&self) -> Result<(), Error> {
        self.recover_runtime(StartupLifecycle::AlwaysPaused).await
    }

    async fn compose(
        resources: ResourceLedger,
        lock: Option<DatastoreLock>,
        old: bool,
        startup: StartupLifecycle,
    ) -> Result<Self, Error> {
        let catalog = SqliteStore {
            pool: resources.pool.clone(),
        };
        let marker: Option<(i64, i64)> = sqlx::query_as(
            "SELECT generation,logical_version FROM product_generation WHERE singleton=1",
        )
        .fetch_optional(&resources.pool)
        .await
        .map_err(storage)?;
        if marker != Some((2, 1)) {
            resources.close().await;
            return Err(Error::Conflict);
        }
        let product = Self {
            resources,
            catalog,
            _lock: lock,
            legacy_data_present: old,
            #[cfg(test)]
            trial_preparations: std::sync::Mutex::new(None),
            #[cfg(test)]
            test_credential_backend: None,
        };
        if let Err(error) = product.recover_runtime(startup).await {
            product.resources.close().await;
            return Err(error);
        }
        Ok(product)
    }
    pub(crate) fn native_catalog(&self) -> &SqliteStore {
        &self.catalog
    }
    pub fn resources(&self) -> &ResourceLedger {
        &self.resources
    }
    pub fn legacy_data_present(&self) -> bool {
        self.legacy_data_present
    }
    pub async fn lifecycle(&self) -> Result<String, Error> {
        sqlx::query_scalar("SELECT lifecycle FROM checkpoint WHERE singleton=1")
            .fetch_one(&self.resources.pool)
            .await
            .map_err(storage)
    }
    pub async fn catalog(&self) -> Result<Catalog, Error> {
        self.catalog.catalog().await
    }
    pub async fn save_connection(&self, value: catalog::ConnectionDto) -> Result<(), Error> {
        self.catalog.save_connection(value).await
    }
    pub async fn save_profile(&self, value: catalog::ProfileDto) -> Result<(), Error> {
        self.catalog.save_profile(value).await
    }
    pub async fn save_world(&self, value: WorldDto) -> Result<(), Error> {
        let value = catalog::normalize_world(value)?;
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        catalog::write_record(&mut tx, Table::World, &value).await?;
        tx.commit().await.map_err(storage)
    }
    pub async fn save_place(&self, value: PlaceDto) -> Result<(), Error> {
        let value = catalog::normalize_place(value)?;
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        catalog::write_record(&mut tx, Table::Place, &value).await?;
        tx.commit().await.map_err(storage)
    }
    /// Registration and Pending resource identity are one durable change. This
    /// never performs the separately authorized one-shot stamina generation.
    pub async fn save_agent(&self, value: AgentDto) -> Result<(), Error> {
        let value = catalog::normalize_agent(value)?;
        let mut tx = self
            .resources
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        catalog::write_record(&mut tx, Table::Agent, &value).await?;
        management::register_agent(&mut tx, &value).await?;
        tx.commit().await.map_err(storage)
    }
    /// Native actor-only snapshot of the owner's normal Memory sources. This
    /// prepares finite work; it reserves nothing and never performs HTTP.
    pub(crate) async fn has_resource_memory_source(&self, agent: &str) -> Result<bool, Error> {
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_heads h LEFT JOIN memory_sources s ON s.id=h.summary_source_id LEFT JOIN resident_remembered_transfers m ON m.agent_id=h.agent_id AND h.summary_source_id IS NULL LEFT JOIN observation_backup_remembered_memory b ON b.agent_id=h.agent_id AND h.summary_source_id IS NULL WHERE h.agent_id=? AND length(COALESCE(s.text,json_extract(m.memory_snapshot,'$.canonical'),json_extract(b.memory_snapshot,'$.canonical')))>0) OR EXISTS(SELECT 1 FROM resident_memory_turns r WHERE r.agent_id=? AND r.outcome IS NOT NULL AND r.position>COALESCE((SELECT compacted_through FROM memory_heads WHERE agent_id=?),0))").bind(agent).bind(agent).bind(agent).fetch_one(&self.resources.pool).await.map_err(storage)
    }
    pub async fn begin_resource_memory_job(
        &self,
        id: &str,
        agent: &str,
        token_pressure: bool,
    ) -> Result<Option<crate::memory::MemoryJob>, Error> {
        self.begin_memory_job_with_compaction(id, agent, token_pressure, None)
            .await
    }
    pub(crate) async fn begin_memory_job_with_compaction(
        &self,
        id: &str,
        agent: &str,
        token_pressure: bool,
        context_compact_through: Option<i64>,
    ) -> Result<Option<crate::memory::MemoryJob>, Error> {
        self.begin_memory_job_for_revision(id, agent, token_pressure, context_compact_through, true)
            .await
    }

    #[cfg(test)]
    pub(crate) async fn begin_legacy_memory_job_fixture(
        &self,
        id: &str,
        agent: &str,
        pressure: bool,
    ) -> Result<Option<crate::memory::MemoryJob>, Error> {
        self.begin_memory_job_for_revision(id, agent, pressure, None, false)
            .await
    }

    pub(crate) async fn begin_memory_job_for_revision(
        &self,
        id: &str,
        agent: &str,
        token_pressure: bool,
        context_compact_through: Option<i64>,
        h1: bool,
    ) -> Result<Option<crate::memory::MemoryJob>, Error> {
        if token_pressure && !self.has_resource_memory_source(agent).await? {
            return Ok(None);
        }
        let mut tx = self.resources.pool.begin().await.map_err(storage)?;
        let profile: String = sqlx::query_scalar(
            "SELECT model_profile_id FROM agents WHERE id=? AND model_profile_id IS NOT NULL",
        )
        .bind(agent)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(Error::ModelContractMissing)?;
        let model = crate::resource_model::load_in(&mut tx, &profile).await?;
        let options = crate::memory::MemoryJobOptions {
            token_pressure,
            mode: "Native".into(),
            context_limit: model.profile().context_limit,
            target_tokens: model.profile().max_output.min(512),
            output_limit: model.profile().max_output,
            measurement_method: model.memory_measurement_method().into(),
            max_depth: 16,
            max_steps: 128,
        };
        tx.commit().await.map_err(storage)?;
        self.catalog
            .begin_resource_memory_job(id, agent, &options, context_compact_through, h1)
            .await
    }
    pub async fn close(self) {
        self.resources.close().await;
    }
}

#[cfg(test)]
mod memory_tests {
    #[tokio::test]
    async fn resource_memory_snapshot_uses_the_current_token_contract_and_preserves_private_coverage(
    ) {
        verify_summary_bindings(false).await;
    }

    #[tokio::test]
    async fn retired_summary_job_cannot_prepare_a_count() {
        verify_summary_bindings(true).await;
    }

    async fn verify_summary_bindings(legacy: bool) {
        let (store, signal, mut clock) = crate::resource_binding::tests::assessed_fixture().await;
        let mut catalog = store.catalog().await.unwrap();
        let agent = catalog.agents.remove(0);
        let world = catalog.world.unwrap();
        store.save_world(world).await.unwrap();
        for (number, suffix) in [(1, "1"), (2, "2")] {
            let turn = format!("44444444-4444-4444-8444-44444444444{suffix}");
            sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,?,'{}','[]','silent')").bind(&turn).bind(number).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
                .bind(&agent.id)
                .bind(&turn)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,'Self','SpeakingIntentDeclared',?)").bind(format!("event-{suffix}")).bind(&turn).bind(&agent.id).bind(serde_json::json!({"reason":format!("本人の経験{suffix}"),"wantsToSpeak":false}).to_string()).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(&agent.id)
                .bind(format!("event-{suffix}"))
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        crate::resource_binding::tests::set_test_short_capacity(&store, &agent.id, 1).await;
        let job = store
            .begin_legacy_memory_job_fixture(
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaf",
                &agent.id,
                false,
            )
            .await
            .unwrap()
            .unwrap();
        if legacy {
            sqlx::query("UPDATE memory_jobs SET context_json=json_set(context_json,'$.prompt_revision','resource-summary-v1') WHERE id=?")
                .bind(&job.id)
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        let job = store.native_catalog().memory_job(&job.id).await.unwrap();
        assert_eq!(job.source_turn_count, 2);
        assert_eq!(job.sources.len(), 2);
        assert!(job.sources[0].text.contains("本人の経験1"));
        assert!(job.sources.iter().all(|s| !s.text.contains("100000")));
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agent.id)
                .await
                .unwrap()
                .revision,
            0
        );
        assert!(store
            .native_catalog()
            .memory_frontier(&job.id)
            .await
            .is_ok());
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let meter = store
            .prepare_resource_memory_meter(&job.id, &job.sources[0].text, signal.permit())
            .await;
        if legacy {
            use crate::memory::MemoryRecoveryChoice;
            use mederium_domain::{budget::ClockReading, Error};

            assert!(matches!(meter, Err(Error::GateClosed)));
            sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let now = ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            };
            assert!(matches!(
                store
                    .prepare_resource_memory_recovery(
                        &job.id,
                        MemoryRecoveryChoice::Continue { max_steps: 8 },
                        signal.permit(),
                        &clock,
                        now
                    )
                    .await,
                Err(Error::GateClosed)
            ));
            assert!(store
                .prepare_resource_memory_recovery(
                    &job.id,
                    MemoryRecoveryChoice::Reevaluate,
                    signal.permit(),
                    &clock,
                    now
                )
                .await
                .is_ok());
            return;
        }
        let meter = meter.unwrap();
        let meter = match meter {
            crate::memory::resource_count::MemoryCountPreparation::Ready(draft) => draft,
            _ => panic!("expected fresh count"),
        };
        assert_eq!(meter.payload().version(), "summary-capacity-v1");
        assert_eq!(
            meter.identity().facts().prompt_version,
            "summary-capacity-v1"
        );
        assert!(meter.validate_dispatch_source(&store).await.is_err());
        let meter_count = store
            .resources()
            .prepare_metadata_count(
                "99999999-9999-4999-8999-999999999999",
                meter.generation_id(),
                meter.payload(),
                meter.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let meter_claim = store
            .resources()
            .claim_metadata_count(&meter_count, meter.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_metadata_headers(&meter_claim, 200)
            .await
            .unwrap();
        let evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":55}"#,
        )
        .unwrap();
        let counted = store
            .resources()
            .complete_metadata_count(&meter_claim, &evidence)
            .await
            .unwrap();
        // Recover a completed metadata fact even if the process had not yet
        // copied the progress metric into the Memory cache. No second count.
        let recovered = store
            .prepare_resource_memory_meter(&job.id, &job.sources[0].text, signal.permit())
            .await
            .unwrap();
        assert!(
            matches!(recovered,crate::memory::resource_count::MemoryCountPreparation::Cached(value) if value.tokens()==55)
        );
        let measured = store
            .complete_resource_memory_count(meter, counted)
            .await
            .unwrap();
        assert_eq!(measured.tokens(), 55);
        let cached = store
            .prepare_resource_memory_meter(&job.id, &job.sources[0].text, signal.permit())
            .await
            .unwrap();
        assert!(
            matches!(cached,crate::memory::resource_count::MemoryCountPreparation::Cached(value) if value.tokens()==55)
        );
        let fit_request=mederium_engine::inference::Request{execution_id:uuid::Uuid::new_v4().to_string(),purpose:mederium_engine::inference::Purpose::Summary,input:serde_json::json!({"ownMemory":job.sources.iter().map(|s|s.text.as_str()).collect::<Vec<_>>()}).to_string(),max_output:512};
        let fit = match store
            .prepare_resource_memory_fit(&job.id, &fit_request, signal.permit())
            .await
            .unwrap()
        {
            crate::memory::MemoryCountPreparation::Ready(draft) => draft,
            _ => panic!("fresh fit count"),
        };
        assert!(fit.validate_dispatch_source(&store).await.is_err());
        let fit_count = store
            .resources()
            .prepare_metadata_count(
                "99999999-9999-4999-8999-999999999998",
                fit.generation_id(),
                fit.payload(),
                fit.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let fit_claim = store
            .resources()
            .claim_metadata_count(&fit_count, fit.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_metadata_headers(&fit_claim, 200)
            .await
            .unwrap();
        let fit_evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":5500}"#,
        )
        .unwrap();
        let counted = store
            .resources()
            .complete_metadata_count(&fit_claim, &fit_evidence)
            .await
            .unwrap();
        assert!(fit.summary_request(counted).is_err());
        let counted = store
            .resources()
            .complete_metadata_count(&fit_claim, &fit_evidence)
            .await
            .unwrap();
        let measured = store
            .complete_resource_memory_count(fit, counted)
            .await
            .unwrap();
        assert_eq!(measured.tokens(), 5500); // Can measure oversized source for refinement, never send it.
        assert!(
            matches!(store.prepare_resource_memory_fit(&job.id,&fit_request,signal.permit()).await.unwrap(),crate::memory::MemoryCountPreparation::Cached(value) if value.tokens()==5500)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        ); // Assessment fixture only.
        let frontier = store
            .native_catalog()
            .memory_frontier(&job.id)
            .await
            .unwrap();
        let step = store
            .native_catalog()
            .plan_frontier_step(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbe",
                &job.id,
                job.generation,
                frontier.revision,
                0,
                frontier.nodes.len(),
                512,
            )
            .await
            .unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let execution = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
        store
            .native_catalog()
            .start_memory_attempt(
                "ffffffff-ffff-4fff-8fff-ffffffffffff",
                &step.id,
                0,
                execution,
                None,
            )
            .await
            .unwrap();
        let draft = store
            .prepare_resource_summary_draft(&job.id, execution, signal.permit())
            .await
            .unwrap();
        assert_eq!(draft.payload().version(), "summary-capacity-v1");
        assert_eq!(
            draft.identity().facts().prompt_version,
            "summary-capacity-v1"
        );
        assert_eq!(
            draft.identity().facts().payload_sha256,
            draft.payload().payload_sha256()
        );
        let body = String::from_utf8_lossy(draft.payload().generation_body());
        assert!(body.contains("本人の経験1") && body.contains("本人の経験2"));
        assert!(!body.contains("100000") && !body.contains("staminaLevel"));
        draft.validate_source(&store).await.unwrap();
        assert!(draft.validate_dispatch_source(&store).await.is_err());
        let count = store
            .resources()
            .prepare_metadata_count(
                "cccccccc-cccc-4ccc-8ccc-cccccccccccf",
                execution,
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let count_claim = store
            .resources()
            .claim_metadata_count(&count, draft.identity(), &clock, 1000)
            .await
            .unwrap();
        store
            .resources()
            .record_metadata_headers(&count_claim, 200)
            .await
            .unwrap();
        let evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":37}"#,
        )
        .unwrap();
        let counted = store
            .resources()
            .complete_metadata_count(&count_claim, &evidence)
            .await
            .unwrap();
        for elapsed in [50_000, 100_000, 150_000] {
            store
                .resources()
                .observe_clock(
                    &mut clock,
                    mederium_domain::budget::ClockReading {
                        utc_ms: 1000 + elapsed,
                        monotonic_ms: elapsed as u64,
                    },
                )
                .await
                .unwrap();
        }
        let utc = 151_000;
        sqlx::query("CREATE TRIGGER fail_wave_last BEFORE INSERT ON resource_memory_wave_executions BEGIN SELECT RAISE(ABORT,'injected'); END").execute(&store.resources().pool).await.unwrap();
        assert!(store
            .reserve_resource_memory_wave(vec![(draft, counted)], &clock, utc)
            .await
            .is_err());
        let balance = store
            .resources()
            .world(&agent.world_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!((balance.consumed, balance.held), (0, 0));
        assert!(store
            .resources()
            .execution(execution)
            .await
            .unwrap()
            .is_none());
        sqlx::query("DROP TRIGGER fail_wave_last")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let draft = store
            .prepare_resource_summary_draft(&job.id, execution, signal.permit())
            .await
            .unwrap();
        let counted = store
            .resources()
            .complete_metadata_count(&count_claim, &evidence)
            .await
            .unwrap();
        let wave = store
            .reserve_resource_memory_wave(vec![(draft, counted)], &clock, utc)
            .await
            .unwrap();
        assert_eq!(wave.attempts.len(), 1);
        assert!(wave.skipped.is_empty());
        let attempt = &wave.attempts[0];
        attempt
            .draft
            .validate_dispatch_source(&store)
            .await
            .unwrap();
        let balance = store
            .resources()
            .world(&agent.world_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!((balance.consumed, balance.held), (0, 0));
        assert_eq!(
            store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .held(),
            0
        );
        let draft = &attempt.draft;
        store
            .resources()
            .record_send_intent(&attempt.reservation, &clock, utc)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&attempt.reservation, draft.identity(), &clock, utc)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        let usage = crate::resource_ledger::ResourceUsage::Normalized(
            mederium_domain::resources::usage::NormalizedUsage::resolve(
                mederium_domain::resources::usage::Report::Valid(
                    mederium_domain::resources::usage::ReportedUsage::new(
                        Some(37),
                        Some(3),
                        None,
                        None,
                        Some(40),
                    )
                    .unwrap(),
                ),
                None,
                None,
            )
            .unwrap(),
        );
        store
            .resources()
            .record_outcome(
                &claim,
                crate::resource_ledger::NativeOutcome {
                    communication: crate::resource_ledger::CommunicationFact::Response,
                    result: crate::resource_ledger::ResultFact::Valid,
                    usage,
                },
            )
            .await
            .unwrap();
        let text = "私は庭で静かに過ごした。";
        draft.record_summary_candidate(&store, text).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_candidates")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        let candidate = store
            .native_catalog()
            .resume_memory_candidate(&step.id)
            .await
            .unwrap()
            .unwrap();
        let before = crate::memory::resource::fixture_measurement(&job, &step.input, 100);
        let after = crate::memory::resource::fixture_measurement(&job, text, 3);
        assert!(store
            .native_catalog()
            .accept_memory_result(&candidate.attempt, text, before, after)
            .await
            .is_err());
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agent.id)
                .await
                .unwrap()
                .revision,
            0
        );
        store.resources().settle_world(execution).await.unwrap();
        store.resources().settle_energy(execution).await.unwrap();
        let before = crate::memory::resource::fixture_measurement(&job, &step.input, 100);
        let after = crate::memory::resource::fixture_measurement(&job, text, 3);
        store
            .native_catalog()
            .accept_memory_result(&candidate.attempt, text, before, after)
            .await
            .unwrap();
        store
            .native_catalog()
            .commit_memory_head(&job.id, job.generation, &step.id)
            .await
            .unwrap();
        let head = store.native_catalog().memory_head(&agent.id).await.unwrap();
        assert_eq!(
            (head.revision, head.compacted_through, head.summary),
            (1, 2, text.into())
        );
        let balance = store
            .resources()
            .world(&agent.world_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!((balance.consumed, balance.held), (40, 0));
        sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        // A prepared memory job cannot silently adopt a changed model contract.
        let mut profile = store.catalog().await.unwrap().profiles.remove(0);
        profile.max_output = 256;
        store.save_profile(profile).await.unwrap();
        assert!(draft.validate_source(&store).await.is_err());
        let frontier = store
            .native_catalog()
            .memory_frontier(&job.id)
            .await
            .unwrap();
        assert!(store
            .native_catalog()
            .plan_frontier_step(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbf",
                &job.id,
                job.generation,
                frontier.revision,
                0,
                frontier.nodes.len(),
                256
            )
            .await
            .is_err());
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&agent.id)
                .await
                .unwrap()
                .revision,
            1
        );
        store.close().await;
    }
    #[tokio::test]
    async fn memory_wave_obeys_the_world_cap_and_includes_zero_energy() {
        use crate::{
            dispatch_permit::PermitSignal, memory::ResourceMemoryWaveFailure, resource_ledger::*,
        };
        use mederium_domain::resources::world::{Cycle, Policy};
        use std::sync::Arc;
        let (store, signal, clock) = crate::resource_binding::tests::assessed_fixture().await;
        let mut catalog = store.catalog().await.unwrap();
        let first = catalog.agents.remove(0);
        let mut second = first.clone();
        second.id = "33333333-3333-4333-8333-333333333334".into();
        second.name = "other".into();
        second.markdown = "other private SOUL".into();
        second.revision = 0;
        store.save_agent(second.clone()).await.unwrap();
        crate::resource_binding::tests::assess_registered_fixture(
            &store, &second.id, &signal, &clock,
        )
        .await;
        let world = catalog.world.unwrap();
        let world_id = world.id.clone();
        store.save_world(world).await.unwrap();
        store
            .resources()
            .configure(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbc",
                &world_id,
                1,
                WorldConfiguration {
                    policy: Policy::capped(800, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('past',1,'{}','[]','silent')").execute(&store.resources().pool).await.unwrap();
        let jobs = [
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa1",
            "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa2",
        ];
        let executions = [
            "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee1",
            "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeee2",
        ];
        let evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":37}"#,
        )
        .unwrap();
        let mut claims = Vec::new();
        for (i, agent) in [first.clone(), second.clone()].iter().enumerate() {
            sqlx::query("INSERT INTO experienced_turns VALUES(?,'past')")
                .bind(&agent.id)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            let event = format!("event-{i}");
            sqlx::query("INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,'past',?,'Self','SpeakingIntentDeclared',?)").bind(&event).bind(&agent.id).bind(serde_json::json!({"reason":format!("own private {i}"),"wantsToSpeak":false}).to_string()).execute(&store.resources().pool).await.unwrap();
            sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
                .bind(&agent.id)
                .bind(&event)
                .execute(&store.resources().pool)
                .await
                .unwrap();
            crate::resource_binding::tests::set_test_short_capacity(&store, &agent.id, 1).await;
            let job = store
                .begin_legacy_memory_job_fixture(jobs[i], &agent.id, false)
                .await
                .unwrap()
                .unwrap();
            let frontier = store
                .native_catalog()
                .memory_frontier(&job.id)
                .await
                .unwrap();
            let step = store
                .native_catalog()
                .plan_frontier_step(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.id,
                    job.generation,
                    frontier.revision,
                    0,
                    frontier.nodes.len(),
                    512,
                )
                .await
                .unwrap();
            store
                .native_catalog()
                .start_memory_attempt(
                    &uuid::Uuid::new_v4().to_string(),
                    &step.id,
                    0,
                    executions[i],
                    None,
                )
                .await
                .unwrap();
        }
        sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        for i in 0..2 {
            let draft = store
                .prepare_resource_summary_draft(jobs[i], executions[i], signal.permit())
                .await
                .unwrap();
            let body = String::from_utf8_lossy(draft.payload().generation_body());
            assert!(body.contains(&format!("own private {i}")));
            assert!(!body.contains(&format!("own private {}", 1 - i)));
            let count = store
                .resources()
                .prepare_metadata_count(
                    &uuid::Uuid::new_v4().to_string(),
                    executions[i],
                    draft.payload(),
                    draft.identity(),
                    &clock,
                    1000,
                )
                .await
                .unwrap();
            let claim = store
                .resources()
                .claim_metadata_count(&count, draft.identity(), &clock, 1000)
                .await
                .unwrap();
            store
                .resources()
                .record_metadata_headers(&claim, 200)
                .await
                .unwrap();
            store
                .resources()
                .complete_metadata_count(&claim, &evidence)
                .await
                .unwrap();
            claims.push(claim);
        }
        async fn inputs(
            store: &super::Generation2Store,
            signal: &Arc<PermitSignal>,
            jobs: &[&str; 2],
            executions: &[&str; 2],
            claims: &[MetadataCountClaim],
        ) -> Vec<(
            crate::resource_binding::NativeResourceDraft,
            CountedResourceInput,
        )> {
            let evidence = crate::input_token_count::parse_input_count(
                br#"{"object":"response.input_tokens","input_tokens":37}"#,
            )
            .unwrap();
            let mut result = Vec::new();
            for i in 0..2 {
                result.push((
                    store
                        .prepare_resource_summary_draft(jobs[i], executions[i], signal.permit())
                        .await
                        .unwrap(),
                    store
                        .resources()
                        .complete_metadata_count(&claims[i], &evidence)
                        .await
                        .unwrap(),
                ));
            }
            result
        }
        let mut partial = inputs(&store, &signal, &jobs, &executions, &claims).await;
        assert!(matches!(
            store
                .reserve_resource_memory_wave(vec![partial.remove(0)], &clock, 1000)
                .await,
            Err(ResourceMemoryWaveFailure::Native(
                mederium_domain::Error::StaleBudgetSnapshot
            ))
        ));
        sqlx::query("UPDATE world_token_periods SET consumed=capacity WHERE world_id=?")
            .bind(&world_id)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        assert!(matches!(
            store
                .reserve_resource_memory_wave(
                    inputs(&store, &signal, &jobs, &executions, &claims).await,
                    &clock,
                    1000
                )
                .await,
            Err(ResourceMemoryWaveFailure::Native(
                mederium_domain::Error::BudgetInsufficient
            ))
        ));
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (800, 0));
        for execution in executions {
            assert!(store
                .resources()
                .execution(execution)
                .await
                .unwrap()
                .is_none());
        }
        sqlx::query("UPDATE world_token_periods SET consumed=0 WHERE world_id=?")
            .bind(&world_id)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        sqlx::query("UPDATE resident_energy SET raw=0,revision=revision+1 WHERE agent_id=?")
            .bind(&second.id)
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let wave = store
            .reserve_resource_memory_wave(
                inputs(&store, &signal, &jobs, &executions, &claims).await,
                &clock,
                1000,
            )
            .await
            .unwrap();
        assert_eq!(wave.attempts.len(), 2);
        assert_eq!(wave.attempts[0].reservation.execution_id(), executions[0]);
        assert!(wave.skipped.is_empty());
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (0, 0));
        assert!(store
            .resources()
            .execution(executions[1])
            .await
            .unwrap()
            .is_some());
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&first.id)
                .await
                .unwrap()
                .revision,
            0
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&second.id)
                .await
                .unwrap()
                .revision,
            0
        );
        // A successful earlier wave remains committed when the next wave has
        // a valid body but incomplete usage. Unknown never promotes that body.
        let attempt = &wave.attempts[0];
        store
            .resources()
            .record_send_intent(&attempt.reservation, &clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&attempt.reservation, attempt.draft.identity(), &clock, 1000)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        let normalized = |unknown| {
            crate::resource_ledger::ResourceUsage::Normalized(
                mederium_domain::resources::usage::NormalizedUsage::resolve(
                    mederium_domain::resources::usage::Report::Valid(
                        mederium_domain::resources::usage::ReportedUsage::new(
                            Some(37),
                            if unknown { None } else { Some(3) },
                            None,
                            None,
                            if unknown { None } else { Some(40) },
                        )
                        .unwrap(),
                    ),
                    None,
                    None,
                )
                .unwrap(),
            )
        };
        store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: ResultFact::Valid,
                    usage: normalized(false),
                },
            )
            .await
            .unwrap();
        let text = "私は静かに過ごした。";
        attempt
            .draft
            .record_summary_candidate(&store, text)
            .await
            .unwrap();
        store.resources().settle_world(executions[0]).await.unwrap();
        store
            .resources()
            .settle_energy(executions[0])
            .await
            .unwrap();
        let step_id: String =
            sqlx::query_scalar("SELECT step_id FROM memory_attempts WHERE execution_id=?")
                .bind(executions[0])
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        let step = store.native_catalog().memory_step(&step_id).await.unwrap();
        let job = store.native_catalog().memory_job(jobs[0]).await.unwrap();
        let candidate = store
            .native_catalog()
            .resume_memory_candidate(&step_id)
            .await
            .unwrap()
            .unwrap();
        store
            .native_catalog()
            .accept_memory_result(
                &candidate.attempt,
                text,
                crate::memory::resource::fixture_measurement(&job, &step.input, 100),
                crate::memory::resource::fixture_measurement(&job, text, 3),
            )
            .await
            .unwrap();
        store
            .native_catalog()
            .commit_memory_head(&job.id, job.generation, &step_id)
            .await
            .unwrap();
        let attempt = &wave.attempts[1];
        store
            .resources()
            .record_send_intent(&attempt.reservation, &clock, 1000)
            .await
            .unwrap();
        let claim = store
            .resources()
            .claim_dispatch(&attempt.reservation, attempt.draft.identity(), &clock, 1000)
            .await
            .unwrap();
        store.resources().record_headers(&claim, 200).await.unwrap();
        store
            .resources()
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Response,
                    result: ResultFact::Valid,
                    usage: normalized(true),
                },
            )
            .await
            .unwrap();
        attempt
            .draft
            .record_summary_candidate(&store, text)
            .await
            .unwrap();
        assert!(store.resources().settle_world(executions[1]).await.is_err());
        assert!(store
            .resources()
            .settle_energy(executions[1])
            .await
            .is_err());
        let step_id: String =
            sqlx::query_scalar("SELECT step_id FROM memory_attempts WHERE execution_id=?")
                .bind(executions[1])
                .fetch_one(&store.resources().pool)
                .await
                .unwrap();
        let step = store.native_catalog().memory_step(&step_id).await.unwrap();
        let job = store.native_catalog().memory_job(jobs[1]).await.unwrap();
        let candidate = store
            .native_catalog()
            .resume_memory_candidate(&step_id)
            .await
            .unwrap()
            .unwrap();
        assert!(store
            .native_catalog()
            .accept_memory_result(
                &candidate.attempt,
                text,
                crate::memory::resource::fixture_measurement(&job, &step.input, 100),
                crate::memory::resource::fixture_measurement(&job, text, 3)
            )
            .await
            .is_err());
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&first.id)
                .await
                .unwrap()
                .revision,
            1
        );
        assert_eq!(
            store
                .native_catalog()
                .memory_head(&second.id)
                .await
                .unwrap()
                .revision,
            0
        );
        let balance = store.resources().world(&world_id).await.unwrap().unwrap();
        assert_eq!((balance.consumed, balance.held), (40, 0));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM memory_candidates")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            2
        );
        assert_eq!(
            store
                .resources()
                .resource_resident(&second.id)
                .await
                .unwrap()
                .unwrap()
                .energy
                .unwrap()
                .held(),
            0
        );
        store.close().await;
    }
}

#[cfg(test)]
mod management_tests {
    use super::*;
    use crate::resource_ledger::ResidentAssessmentState;
    #[tokio::test]
    async fn long_definitions_round_trip() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let store = Generation2Store::open(&root).await.unwrap();
        let mut draft = crate::catalog::sample_draft();
        let body = "A日本語🌿".repeat(18000);
        draft.world.markdown = body.clone();
        draft.place.markdown = body.clone();
        for agent in &mut draft.agents {
            agent.markdown = body.clone();
        }
        store.register_samples(draft).await.unwrap();
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap();
        let mut place = catalog.place.unwrap();
        let agent = &catalog.agents[0];
        assert!(world.markdown == body && place.markdown == body && agent.markdown == body);
        sqlx::query("UPDATE checkpoint SET lifecycle='Stopped',run_intent=0 WHERE singleton=1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let changed = format!("{body}末尾");
        store
            .correct_definition(DefinitionTarget::World, &world.id, world.revision, &changed)
            .await
            .unwrap();
        store
            .correct_definition(DefinitionTarget::Soul, &agent.id, agent.revision, &changed)
            .await
            .unwrap();
        place.markdown = changed.clone();
        store.save_place(place).await.unwrap();
        store.close().await;
        let store = Generation2Store::open(&root).await.unwrap();
        let saved = store.catalog().await.unwrap();
        assert!(saved.world.unwrap().markdown == changed);
        assert!(saved.place.unwrap().markdown == changed);
        assert!(saved
            .agents
            .iter()
            .any(|a| a.id == agent.id && a.markdown == changed));
        store.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn sample_registration_is_atomic_pending_immutable_and_has_no_old_accounts() {
        let store = Generation2Store::memory().await.unwrap();
        let mut invalid = crate::catalog::sample_draft();
        invalid.agents[2].name = String::new();
        assert!(store.register_samples(invalid).await.is_err());
        assert!(store.catalog().await.unwrap().world.is_none());
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let catalog = store.catalog().await.unwrap();
        assert_eq!(catalog.agents.len(), 3);
        for agent in &catalog.agents {
            let resident = store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(resident.state, ResidentAssessmentState::Pending);
            assert!(resident.energy.is_none());
        }
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM sqlite_schema WHERE name IN ('executions','budget_accounts')"
            )
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        let mut world = catalog.world.unwrap();
        world.markdown.push_str("changed");
        store.save_world(world).await.unwrap();
        assert_eq!(
            store.register_samples(crate::catalog::sample_draft()).await,
            Err(Error::Conflict)
        );
    }
    #[tokio::test]
    async fn queued_registration_applies_pending_atomically_and_member_theme_need_no_old_budget() {
        let store = Generation2Store::memory().await.unwrap();
        store
            .register_samples(crate::catalog::sample_draft())
            .await
            .unwrap();
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.id = uuid::Uuid::new_v4().to_string();
        agent.revision = 0;
        store
            .accept_resource_change(
                "new-agent",
                crate::resource_management::ResourceChange::Agent(agent.clone()),
                0,
                0,
            )
            .await
            .unwrap();
        let mut changed = agent.clone();
        changed.markdown.push_str("changed");
        changed.revision = 1;
        assert_eq!(
            store
                .accept_resource_change(
                    "replace-pending",
                    crate::resource_management::ResourceChange::Agent(changed),
                    1,
                    0
                )
                .await,
            Err(Error::Conflict)
        );
        store.apply_resource_management_boundary().await.unwrap();
        assert_eq!(
            store
                .resources()
                .resource_resident(&agent.id)
                .await
                .unwrap()
                .unwrap()
                .state,
            ResidentAssessmentState::Pending
        );
        store
            .accept_resource_change(
                "invite",
                crate::resource_management::ResourceChange::Member {
                    agent_id: agent.id.clone(),
                    present: true,
                    revision: 1,
                },
                1,
                1,
            )
            .await
            .unwrap();
        store
            .accept_resource_change(
                "theme",
                crate::resource_management::ResourceChange::Theme {
                    text: "季節の手紙".into(),
                },
                0,
                0,
            )
            .await
            .unwrap();
        store.apply_resource_management_boundary().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM publication_pending")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            2
        );
        store
            .accept_resource_change(
                "leave",
                crate::resource_management::ResourceChange::Member {
                    agent_id: agent.id.clone(),
                    present: false,
                    revision: 2,
                },
                2,
                2,
            )
            .await
            .unwrap();
        store.apply_resource_management_boundary().await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
    }
}

#[cfg(all(windows, any(feature = "local-evaluation-cli", test)))]
pub(crate) type TrialWindowIdentity = (String, String, String, i64, i64);
