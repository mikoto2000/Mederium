//! Fresh generation-2 product composition. No legacy open/migrate/copy/fallback.
//! The catalog, Memory, turn and resource adapters share exactly one pool.
use crate::{
    catalog::{self, AgentDto, Catalog, PlaceDto, Table, WorldDto},
    process_lock::DatastoreLock,
    resource_ledger::ResourceLedger,
    storage::SqliteStore,
};
use mederium_domain::Error;
use std::path::Path;
mod recovery;
mod scene;
mod turns;
pub use turns::{ActiveTurn, TurnPreparation, TurnReceipt, TurnStart};

pub struct Generation2Store {
    resources: ResourceLedger,
    catalog: SqliteStore,
    _lock: Option<DatastoreLock>,
    legacy_data_present: bool,
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
impl Generation2Store {
    pub async fn memory() -> Result<Self, Error> {
        Self::compose(ResourceLedger::memory().await?, None, false).await
    }
    /// The caller supplies the native app-data directory, never a renderer path.
    /// Only existence of the old root file is observed; its contents and keys
    /// are neither loaded nor used to initialize the new generation.
    pub async fn open(app_data: &Path) -> Result<Self, Error> {
        let directory = app_data.join("generation-2");
        std::fs::create_dir_all(&directory).map_err(|_| Error::Storage)?;
        let lock = DatastoreLock::acquire(&directory)?;
        let old = app_data
            .join("mederium.db")
            .try_exists()
            .map_err(|_| Error::Storage)?;
        let resources = ResourceLedger::open(&directory.join("mederium.db")).await?;
        Self::compose(resources, Some(lock), old).await
    }
    async fn compose(
        resources: ResourceLedger,
        lock: Option<DatastoreLock>,
        old: bool,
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
        };
        if let Err(error) = product.recover_runtime().await {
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
        ResourceLedger::register_resident_in(&mut tx, &value.world_id, &value.id, &value.markdown)
            .await?;
        sqlx::query("INSERT INTO memberships VALUES(?,1,1) ON CONFLICT(agent_id) DO NOTHING")
            .bind(&value.id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    /// Native actor-only snapshot of the owner's normal Memory sources. This
    /// prepares finite work; it reserves nothing and never performs HTTP.
    pub async fn begin_resource_memory_job(
        &self,
        id: &str,
        agent: &str,
        token_pressure: bool,
    ) -> Result<Option<crate::memory::MemoryJob>, Error> {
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
            measurement_method: "OpenAIExactInputTokens".into(),
            max_depth: 16,
            max_steps: 128,
        };
        tx.commit().await.map_err(storage)?;
        self.catalog
            .begin_resource_memory_job(id, agent, &options)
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
        let (store, signal, _clock) = crate::resource_binding::tests::assessed_fixture().await;
        let mut catalog = store.catalog().await.unwrap();
        let agent = catalog.agents.remove(0);
        let mut world = catalog.world.unwrap();
        world.memory_turns = 1;
        world.compression_percent = 100;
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
        let job = store
            .begin_resource_memory_job("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaf", &agent.id, false)
            .await
            .unwrap()
            .unwrap();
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
        assert_eq!(draft.payload().version(), "summary-v1");
        let body = String::from_utf8_lossy(draft.payload().generation_body());
        assert!(body.contains("本人の経験1") && body.contains("本人の経験2"));
        assert!(!body.contains("100000") && !body.contains("staminaLevel"));
        draft.validate_source(&store).await.unwrap();
        assert!(draft.validate_dispatch_source(&store).await.is_err());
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
            0
        );
        store.close().await;
    }
}
