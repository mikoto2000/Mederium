//! Internal ownership records for explicitly scoped SQLite databases.
use super::isolation;
use mederium_domain::Error;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteConnection},
    Connection, SqlitePool,
};
use std::{fs::File, path::Path};
use uuid::Uuid;

#[derive(Clone)]
pub(super) struct TrialBinding {
    pub(super) root_id: Uuid,
    pub(super) experiment_id: Uuid,
    pub(super) trial_id: Uuid,
    pub(super) plan_digest: String,
}

impl TrialBinding {
    pub(super) async fn install(&self, db: &mut SqliteConnection) -> Result<(), Error> {
        sqlx::query(
            "CREATE TABLE experiment_storage_binding (
                singleton INTEGER PRIMARY KEY CHECK(singleton=1), version INTEGER NOT NULL CHECK(version=1),
                root_id TEXT NOT NULL, experiment_id TEXT NOT NULL, trial_id TEXT NOT NULL,
                plan_digest TEXT NOT NULL
            ) STRICT",
        )
        .execute(&mut *db)
        .await
        .map_err(storage)?;
        sqlx::query("INSERT INTO experiment_storage_binding VALUES(1,1,?,?,?,?)")
            .bind(self.root_id.to_string())
            .bind(self.experiment_id.to_string())
            .bind(self.trial_id.to_string())
            .bind(&self.plan_digest)
            .execute(db)
            .await
            .map_err(storage)?;
        Ok(())
    }

    pub(super) async fn bind_fork(&self, db: &mut SqliteConnection) -> Result<(), Error> {
        let changed = sqlx::query(
            "UPDATE experiment_storage_binding SET trial_id=?, plan_digest=?
             WHERE singleton=1 AND version=1 AND root_id=? AND experiment_id=?",
        )
        .bind(self.trial_id.to_string())
        .bind(&self.plan_digest)
        .bind(self.root_id.to_string())
        .bind(self.experiment_id.to_string())
        .execute(db)
        .await
        .map_err(storage)?;
        if changed.rows_affected() != 1 {
            return Err(Error::GateClosed);
        }
        Ok(())
    }

    pub(super) async fn verify(&self, path: &Path) -> Result<File, Error> {
        let pin = isolation::pin_database(path)?;
        let mut db = immutable(path).await?;
        let record: Option<(i64, String, String, String, String)> = sqlx::query_as(
            "SELECT version,root_id,experiment_id,trial_id,plan_digest
             FROM experiment_storage_binding WHERE singleton=1",
        )
        .fetch_optional(&mut db)
        .await
        .map_err(|_| Error::GateClosed)?;
        db.close().await.map_err(storage)?;
        if record
            != Some((
                1,
                self.root_id.to_string(),
                self.experiment_id.to_string(),
                self.trial_id.to_string(),
                self.plan_digest.clone(),
            ))
        {
            return Err(Error::GateClosed);
        }
        Ok(pin)
    }
}

pub(super) async fn install_admission(db: &mut SqliteConnection, root: Uuid) -> Result<(), Error> {
    sqlx::query(
        "CREATE TABLE experiment_admission_storage (
            singleton INTEGER PRIMARY KEY CHECK(singleton=1),
            version INTEGER NOT NULL CHECK(version=1), root_id TEXT NOT NULL
        ) STRICT",
    )
    .execute(&mut *db)
    .await
    .map_err(storage)?;
    sqlx::query("INSERT INTO experiment_admission_storage VALUES(1,1,?)")
        .bind(root.to_string())
        .execute(db)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(super) async fn verify_admission(path: &Path, root: Uuid) -> Result<File, Error> {
    let pin = isolation::pin_database(path)?;
    let mut db = immutable(path).await?;
    let record: Option<(i64, String)> = sqlx::query_as(
        "SELECT version,root_id FROM experiment_admission_storage WHERE singleton=1",
    )
    .fetch_optional(&mut db)
    .await
    .map_err(|_| Error::GateClosed)?;
    db.close().await.map_err(storage)?;
    if record != Some((1, root.to_string())) {
        return Err(Error::GateClosed);
    }
    Ok(pin)
}

pub(super) async fn immutable(path: &Path) -> Result<SqliteConnection, Error> {
    // Read only the durable binding in the main file. SQLite must not
    // open a recovery journal or create a WAL index during this check.
    SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .immutable(true)
            .pragma("trusted_schema", "OFF"),
    )
    .await
    .map_err(storage)
}

pub(super) async fn persist(pool: &SqlitePool) -> Result<(), Error> {
    let (busy, _, _): (i64, i64, i64) = sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
        .fetch_one(pool)
        .await
        .map_err(storage)?;
    if busy != 0 {
        return Err(Error::Storage);
    }
    Ok(())
}

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
