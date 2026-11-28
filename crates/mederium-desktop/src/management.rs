use crate::{catalog::*, storage::SqliteStore};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn encode(v: &impl Serialize) -> Result<String, Error> {
    serde_json::to_string(v).map_err(|_| Error::InvalidInput)
}
fn decode(v: &str) -> Result<Change, Error> {
    serde_json::from_str(v).map_err(|_| Error::Storage)
}

/// Secret registration is deliberately outside this durable command format.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", deny_unknown_fields)]
pub enum Change {
    World(WorldDto),
    Place(PlaceDto),
    Agent(AgentDto),
    Connection(ConnectionDto),
    Profile(ProfileDto),
}
impl Change {
    fn normalize(self) -> Result<Self, Error> {
        Ok(match self {
            Self::World(v) => Self::World(normalize_world(v)?),
            Self::Place(v) => Self::Place(normalize_place(v)?),
            Self::Agent(v) => Self::Agent(normalize_agent(v)?),
            Self::Connection(v) => Self::Connection(normalize_connection(v)?),
            Self::Profile(v) => Self::Profile(normalize_profile(v)?),
        })
    }
    fn record(&self) -> Result<Value, Error> {
        match self {
            Self::World(v) => serde_json::to_value(v),
            Self::Place(v) => serde_json::to_value(v),
            Self::Agent(v) => serde_json::to_value(v),
            Self::Connection(v) => serde_json::to_value(v),
            Self::Profile(v) => serde_json::to_value(v),
        }
        .map_err(|_| Error::InvalidInput)
    }
    fn table(&self) -> (Table, &'static str, &'static str) {
        match self {
            Self::World(_) => (Table::World, "worlds", "world"),
            Self::Place(_) => (Table::Place, "places", "place"),
            Self::Agent(_) => (Table::Agent, "agents", "agent"),
            Self::Connection(_) => (Table::Connection, "connections", "connection"),
            Self::Profile(_) => (Table::Profile, "model_profiles", "profile"),
        }
    }
    fn with_revision(&self, revision: i64) -> Self {
        let mut copy = self.clone();
        match &mut copy {
            Self::World(v) => v.revision = revision,
            Self::Place(v) => v.revision = revision,
            Self::Agent(v) => v.revision = revision,
            Self::Connection(v) => v.revision = revision,
            Self::Profile(v) => v.revision = revision,
        };
        copy
    }
    async fn initial(&self, tx: &mut Transaction<'_, Sqlite>) -> Result<(i64, String), Error> {
        let record = self.record()?;
        let id = record["id"].as_str().ok_or(Error::InvalidInput)?;
        let query = match self {
            Self::World(_) => "SELECT revision,data FROM worlds WHERE id=?",
            Self::Place(_) => "SELECT revision,data FROM places WHERE id=?",
            Self::Agent(_) => "SELECT revision,data FROM agents WHERE id=?",
            Self::Connection(_) => "SELECT revision,data FROM connections WHERE id=?",
            Self::Profile(_) => "SELECT revision,data FROM model_profiles WHERE id=?",
        };
        let existing: Option<(i64, String)> = sqlx::query_as(query)
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
        match existing {
            Some((revision, data)) => {
                let value = serde_json::from_str::<Value>(&data).map_err(|_| Error::Storage)?;
                // Preserve the enum tag spelling, never deserialize arbitrary names.
                let mut tagged = serde_json::to_value(self).map_err(|_| Error::InvalidInput)?;
                tagged["value"] = value;
                Ok((revision, encode(&tagged)?))
            }
            None => Ok((0, encode(&self.with_revision(0))?)),
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetView {
    pub target: String,
    pub accepted_revision: i64,
    pub applied_revision: i64,
    pub preview: Change,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    pub id: String,
    pub target: String,
    pub status: String,
    pub safe_code: Option<String>,
}

impl SqliteStore {
    pub async fn accept_management(
        &self,
        id: &str,
        change: Change,
        expected_accepted: i64,
        expected_applied: i64,
    ) -> Result<(), Error> {
        if id.is_empty() || id.len() > 100 {
            return Err(Error::InvalidInput);
        }
        let fingerprint = encode(
            &json!({"change":change,"accepted":expected_accepted,"applied":expected_applied}),
        )?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let existing: Option<String> =
            sqlx::query_scalar("SELECT fingerprint FROM pending_commands WHERE id=?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(old) = existing {
            return if old == fingerprint {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let change = change.normalize()?;
        let record = change.record()?;
        let target = format!(
            "{}:{}",
            change.table().2,
            record["id"].as_str().ok_or(Error::InvalidInput)?
        );
        let (initial, payload) = change.initial(&mut tx).await?;
        sqlx::query(
            "INSERT INTO management_targets VALUES(?,?,?,?,?) ON CONFLICT(target) DO NOTHING",
        )
        .bind(&target)
        .bind(initial)
        .bind(initial)
        .bind(&payload)
        .bind(&payload)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let (accepted, applied): (i64, i64) = sqlx::query_as(
            "SELECT accepted_revision,applied_revision FROM management_targets WHERE target=?",
        )
        .bind(&target)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let pending: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pending_commands WHERE target=? AND status='Accepted'",
        )
        .bind(&target)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let (next, before) = mederium_engine::management::accept_revision(
            accepted,
            applied,
            pending > 0,
            expected_accepted,
            expected_applied,
        )?;
        if record["revision"].as_i64() != Some(before) {
            return Err(Error::Conflict);
        }
        let payload = encode(&change)?;
        sqlx::query("INSERT INTO pending_commands(id,fingerprint,target,before_revision,after_revision,payload,status) VALUES(?,?,?,?,?,?,'Accepted')")
            .bind(id).bind(fingerprint).bind(&target).bind(before).bind(next).bind(&payload).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE management_targets SET accepted_revision=?,preview=? WHERE target=?")
            .bind(next)
            .bind(encode(&change.with_revision(next))?)
            .bind(target)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn apply_management_boundary(&self) -> Result<(), Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let active: i64 =
            sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if active != 0 {
            return Err(Error::Conflict);
        }
        let rows=sqlx::query("SELECT id,target,before_revision,after_revision,payload FROM pending_commands WHERE status='Accepted' ORDER BY accept_sequence").fetch_all(&mut *tx).await.map_err(storage)?;
        for row in rows {
            let id: String = row.get(0);
            let target: String = row.get(1);
            let before: i64 = row.get(2);
            let next: i64 = row.get(3);
            let payload: String = row.get(4);
            let applied: i64 = sqlx::query_scalar(
                "SELECT applied_revision FROM management_targets WHERE target=?",
            )
            .bind(&target)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            let (status, code) = if applied != before {
                ("DependencyFailed", Some("Conflict"))
            } else {
                sqlx::raw_sql("SAVEPOINT apply_command")
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
                let change = decode(&payload)?;
                match write_record_at(&mut tx, change.table().0, &change.record()?, next).await {
                    Ok(()) => {
                        sqlx::query("UPDATE management_targets SET applied_revision=?,applied_payload=? WHERE target=?")
                            .bind(next).bind(encode(&change.with_revision(next))?).bind(&target).execute(&mut *tx).await.map_err(storage)?;
                        sqlx::raw_sql("RELEASE apply_command")
                            .execute(&mut *tx)
                            .await
                            .map_err(storage)?;
                        ("Applied", None)
                    }
                    Err(Error::Conflict | Error::InvalidInput) => {
                        sqlx::raw_sql("ROLLBACK TO apply_command; RELEASE apply_command")
                            .execute(&mut *tx)
                            .await
                            .map_err(storage)?;
                        ("Rejected", Some("Conflict"))
                    }
                    Err(error) => return Err(error),
                }
            };
            sqlx::query("UPDATE pending_commands SET status=?,safe_code=? WHERE id=?")
                .bind(status)
                .bind(code)
                .bind(&id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        // Completed failed chains retain their accepted history, but preview rebases
        // to the effective applied value. A new command must name both revisions.
        sqlx::query("UPDATE management_targets SET preview=applied_payload WHERE NOT EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=management_targets.target AND p.status='Accepted')")
            .execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn management_targets(&self) -> Result<Vec<TargetView>, Error> {
        let rows=sqlx::query("SELECT target,accepted_revision,applied_revision,preview FROM management_targets ORDER BY target").fetch_all(&self.pool).await.map_err(storage)?;
        rows.iter()
            .map(|r| {
                Ok(TargetView {
                    target: r.get(0),
                    accepted_revision: r.get(1),
                    applied_revision: r.get(2),
                    preview: decode(&r.get::<String, _>(3))?,
                })
            })
            .collect()
    }
    pub async fn management_status(&self, id: &str) -> Result<String, Error> {
        sqlx::query_scalar("SELECT status FROM pending_commands WHERE id=?")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .map_err(storage)
    }
    pub async fn pending_management(&self) -> Result<Vec<PendingView>, Error> {
        let rows=sqlx::query("SELECT id,target,status,safe_code FROM pending_commands ORDER BY accept_sequence DESC LIMIT 100").fetch_all(&self.pool).await.map_err(storage)?;
        Ok(rows
            .iter()
            .map(|r| PendingView {
                id: r.get(0),
                target: r.get(1),
                status: r.get(2),
                safe_code: r.get(3),
            })
            .collect())
    }
}
