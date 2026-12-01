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
    pub async fn close(self) {
        self.resources.close().await;
    }
}
