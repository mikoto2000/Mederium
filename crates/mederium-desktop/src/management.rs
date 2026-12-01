use crate::{
    budget_management::{ActivityBudgetDto, BudgetGrantDto, GlobalBudgetDto},
    budget_timezone::BudgetTimezoneDto,
    catalog::*,
    storage::SqliteStore,
};
use mederium_domain::{configuration::AgentId, Error};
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
#[serde(
    tag = "kind",
    content = "value",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Change {
    BudgetTimezone(BudgetTimezoneDto),
    ActivityBudget(ActivityBudgetDto),
    ConnectionTestBudget(ActivityBudgetDto),
    BudgetGrant(BudgetGrantDto),
    GlobalBudget(GlobalBudgetDto),
    World(WorldDto),
    Place(PlaceDto),
    Agent(AgentDto),
    Connection(ConnectionDto),
    Profile(ProfileDto),
    Member {
        agent_id: String,
        present: bool,
        revision: i64,
    },
    Theme {
        text: String,
    },
    GrantMock {
        agent_id: String,
        amount: i64,
        revision: i64,
    },
}
impl Change {
    fn validate_registered_definition(&self, registered: Option<&Self>) -> Result<(), Error> {
        let bodies = match (self, registered) {
            (Self::World(value), Some(Self::World(old))) => Some((&old.markdown, &value.markdown)),
            (Self::Agent(value), Some(Self::Agent(old))) => Some((&old.markdown, &value.markdown)),
            _ => None,
        };
        if let Some((old, value)) = bodies {
            mederium_domain::configuration::validate_registered_markdown(Some(old), value)?;
        }
        Ok(())
    }
    fn normalize(self) -> Result<Self, Error> {
        Ok(match self {
            Self::BudgetTimezone(v) => Self::BudgetTimezone(v.normalize()?),
            Self::ActivityBudget(v) => Self::ActivityBudget(v.normalize()?),
            Self::ConnectionTestBudget(v) => {
                Self::ConnectionTestBudget(v.normalize_connection_test()?)
            }
            Self::BudgetGrant(v) => Self::BudgetGrant(v.normalize()?),
            Self::GlobalBudget(v) => Self::GlobalBudget(v.normalize()?),
            Self::World(v) => Self::World(normalize_world(v)?),
            Self::Place(v) => Self::Place(normalize_place(v)?),
            Self::Agent(v) => Self::Agent(normalize_agent(v)?),
            Self::Connection(v) => Self::Connection(normalize_connection(v)?),
            Self::Profile(v) => Self::Profile(normalize_profile(v)?),
            Self::Member {
                agent_id,
                present,
                revision,
            } => {
                AgentId::parse(&agent_id)?;
                if revision < 0 {
                    return Err(Error::InvalidInput);
                }
                Self::Member {
                    agent_id,
                    present,
                    revision,
                }
            }
            Self::Theme { text } => {
                let text = text.trim().to_owned();
                if text.is_empty() || text.chars().count() > 4000 || text.len() > 16384 {
                    return Err(Error::InvalidInput);
                }
                Self::Theme { text }
            }
            Self::GrantMock {
                agent_id,
                amount,
                revision,
            } => {
                AgentId::parse(&agent_id)?;
                if amount <= 0 || revision < 0 {
                    return Err(Error::InvalidInput);
                }
                Self::GrantMock {
                    agent_id,
                    amount,
                    revision,
                }
            }
        })
    }
    fn record(&self) -> Result<Value, Error> {
        match self {
            Self::BudgetTimezone(v) => serde_json::to_value(v),
            Self::ActivityBudget(v) => serde_json::to_value(v),
            Self::ConnectionTestBudget(v) => serde_json::to_value(v),
            Self::BudgetGrant(v) => serde_json::to_value(v),
            Self::GlobalBudget(v) => serde_json::to_value(v),
            Self::World(v) => serde_json::to_value(v),
            Self::Place(v) => serde_json::to_value(v),
            Self::Agent(v) => serde_json::to_value(v),
            Self::Connection(v) => serde_json::to_value(v),
            Self::Profile(v) => serde_json::to_value(v),
            Self::Member {
                agent_id,
                present,
                revision,
            } => Ok(json!({"id":agent_id,"present":present,"revision":revision})),
            Self::Theme { text } => Ok(json!({"id":"append","text":text,"revision":0})),
            Self::GrantMock {
                agent_id,
                amount,
                revision,
            } => Ok(json!({"id":agent_id,"amount":amount,"revision":revision})),
        }
        .map_err(|_| Error::InvalidInput)
    }
    fn table(&self) -> Option<(Table, &'static str)> {
        match self {
            Self::World(_) => Some((Table::World, "world")),
            Self::Place(_) => Some((Table::Place, "place")),
            Self::Agent(_) => Some((Table::Agent, "agent")),
            Self::Connection(_) => Some((Table::Connection, "connection")),
            Self::Profile(_) => Some((Table::Profile, "profile")),
            _ => None,
        }
    }
    fn target(&self, command: &str) -> Result<String, Error> {
        let record = self.record()?;
        let id = record["id"].as_str().ok_or(Error::InvalidInput)?;
        Ok(match self {
            Self::BudgetTimezone(_) => format!("budget-timezone:{id}"),
            Self::ActivityBudget(_) => format!("activity-budget:{id}"),
            Self::ConnectionTestBudget(_) => format!("connection-test-budget:{id}"),
            Self::BudgetGrant(_) => format!("activity-grant:{id}"),
            Self::GlobalBudget(_) => format!("global-budget:{id}"),
            Self::Member { .. } => format!("membership:{id}"),
            Self::Theme { .. } => format!("theme:{command}"),
            Self::GrantMock { .. } => format!("mock-budget:{id}"),
            _ => format!("{}:{id}", self.table().ok_or(Error::InvalidInput)?.1),
        })
    }
    fn with_revision(&self, revision: i64) -> Self {
        let mut copy = self.clone();
        match &mut copy {
            Self::BudgetTimezone(v) => v.revision = revision,
            Self::ActivityBudget(v) => v.revision = revision,
            Self::ConnectionTestBudget(v) => v.revision = revision,
            Self::BudgetGrant(v) => v.revision = revision,
            Self::GlobalBudget(v) => v.revision = revision,
            Self::World(v) => v.revision = revision,
            Self::Place(v) => v.revision = revision,
            Self::Agent(v) => v.revision = revision,
            Self::Connection(v) => v.revision = revision,
            Self::Profile(v) => v.revision = revision,
            Self::Member {
                revision: value, ..
            }
            | Self::GrantMock {
                revision: value, ..
            } => *value = revision,
            Self::Theme { .. } => {}
        };
        copy
    }
    async fn initial(&self, tx: &mut Transaction<'_, Sqlite>) -> Result<(i64, String), Error> {
        match self {
            Self::BudgetTimezone(_) => {
                return match SqliteStore::budget_timezone_in(tx).await? {
                    Some(value) => Ok((value.revision, encode(&Self::BudgetTimezone(value))?)),
                    None => Ok((0, "null".into())),
                };
            }
            Self::ActivityBudget(v) => {
                return match SqliteStore::activity_budget_in(tx, &v.id).await? {
                    Some(current) => {
                        Ok((current.revision, encode(&Self::ActivityBudget(current))?))
                    }
                    None => Ok((0, "null".into())),
                };
            }
            Self::ConnectionTestBudget(v) => {
                return match SqliteStore::connection_test_budget_in(tx, &v.id).await? {
                    Some(current) => Ok((
                        current.revision,
                        encode(&Self::ConnectionTestBudget(current))?,
                    )),
                    None => Ok((0, "null".into())),
                };
            }
            Self::BudgetGrant(v) => {
                let mut initial = v.clone();
                initial.amount = "0".into();
                initial.revision = 0;
                return Ok((0, encode(&Self::BudgetGrant(initial))?));
            }
            Self::GlobalBudget(v) => {
                let current = SqliteStore::global_budget_in(tx, &v.id).await?;
                return match current {
                    Some(current) => Ok((current.revision, encode(&Self::GlobalBudget(current))?)),
                    None => Ok((0, "null".into())),
                };
            }
            Self::Member { agent_id, .. } => {
                let current: Option<(bool, i64)> =
                    sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
                        .bind(agent_id)
                        .fetch_optional(&mut **tx)
                        .await
                        .map_err(storage)?;
                let (present, revision) = current.unwrap_or((false, 0));
                return Ok((
                    revision,
                    encode(&Self::Member {
                        agent_id: agent_id.clone(),
                        present,
                        revision,
                    })?,
                ));
            }
            Self::Theme { .. } => return Ok((0, encode(self)?)),
            Self::GrantMock { agent_id, .. } => {
                return Ok((
                    0,
                    encode(&Self::GrantMock {
                        agent_id: agent_id.clone(),
                        amount: 0,
                        revision: 0,
                    })?,
                ))
            }
            _ => {}
        }
        let record = self.record()?;
        let id = record["id"].as_str().ok_or(Error::InvalidInput)?;
        let query = match self {
            Self::World(_) => "SELECT revision,data FROM worlds WHERE id=?",
            Self::Place(_) => "SELECT revision,data FROM places WHERE id=?",
            Self::Agent(_) => "SELECT revision,data FROM agents WHERE id=?",
            Self::Connection(_) => "SELECT revision,data FROM connections WHERE id=?",
            Self::Profile(_) => "SELECT revision,data FROM model_profiles WHERE id=?",
            _ => return Err(Error::InvalidInput),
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
            None => Ok((0, "null".into())),
        }
    }
    async fn apply(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        command: &str,
        next: i64,
        utc_ms: Option<i64>,
    ) -> Result<(), Error> {
        match self {
            Self::BudgetTimezone(v) => SqliteStore::apply_budget_timezone_in(tx, v, next).await,
            Self::ActivityBudget(v) => {
                SqliteStore::apply_activity_budget_in(tx, v, next, utc_ms).await
            }
            Self::ConnectionTestBudget(v) => {
                SqliteStore::apply_connection_test_budget_in(tx, v, next, utc_ms).await
            }
            Self::BudgetGrant(v) => SqliteStore::apply_activity_grant_in(tx, v).await,
            Self::GlobalBudget(v) => SqliteStore::apply_global_budget_in(tx, v, next, utc_ms).await,
            Self::Member {
                agent_id,
                present,
                revision,
            } => crate::turns::apply_member(tx, command, agent_id, *present, *revision, next).await,
            Self::Theme { text } => crate::turns::apply_theme(tx, command, text).await,
            Self::GrantMock {
                agent_id, amount, ..
            } => {
                let exists: i64 = sqlx::query_scalar("SELECT count(*) FROM agents WHERE id=?")
                    .bind(agent_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
                if exists != 1 {
                    return Err(Error::InvalidInput);
                }
                let account = format!("mock:{agent_id}");
                sqlx::query(
                    "INSERT INTO budget_accounts VALUES(?,100,0,0,0,1) ON CONFLICT(id) DO NOTHING",
                )
                .bind(&account)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
                SqliteStore::grant_budget_in(tx, &account, *amount).await?;
                Ok(())
            }
            _ => {
                write_record_at(
                    tx,
                    self.table().ok_or(Error::InvalidInput)?.0,
                    &self.record()?,
                    next,
                )
                .await
            }
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetView {
    pub target: String,
    pub accepted_revision: i64,
    pub applied_revision: i64,
    pub preview: Option<Change>,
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
        let target = change.target(id)?;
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
        let (accepted, applied, preview): (i64, i64, String) = sqlx::query_as(
            "SELECT accepted_revision,applied_revision,preview FROM management_targets WHERE target=?",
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
        let registered: Option<Change> = if initial > 0 {
            serde_json::from_str(&payload).map_err(|_| Error::Storage)?
        } else if pending > 0 {
            serde_json::from_str(&preview).map_err(|_| Error::Storage)?
        } else {
            None
        };
        change.validate_registered_definition(registered.as_ref())?;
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
        self.apply_management_boundary_at(None).await
    }
    pub async fn apply_management_boundary_at(&self, utc_ms: Option<i64>) -> Result<(), Error> {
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
                match change.apply(&mut tx, &id, next, utc_ms).await {
                    Ok(()) => {
                        sqlx::query("UPDATE management_targets SET applied_revision=?,applied_payload=? WHERE target=?")
                            .bind(next).bind(encode(&change.with_revision(next))?).bind(&target).execute(&mut *tx).await.map_err(storage)?;
                        sqlx::raw_sql("RELEASE apply_command")
                            .execute(&mut *tx)
                            .await
                            .map_err(storage)?;
                        ("Applied", None)
                    }
                    Err(
                        error @ (Error::Conflict
                        | Error::InvalidInput
                        | Error::Overflow
                        | Error::DefinitionImmutable),
                    ) => {
                        sqlx::raw_sql("ROLLBACK TO apply_command; RELEASE apply_command")
                            .execute(&mut *tx)
                            .await
                            .map_err(storage)?;
                        (
                            "Rejected",
                            Some(if error == Error::DefinitionImmutable {
                                "DefinitionImmutable"
                            } else {
                                "Conflict"
                            }),
                        )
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
        let rows=sqlx::query("SELECT target,accepted_revision,applied_revision,preview FROM management_targets WHERE target NOT LIKE 'theme:%' ORDER BY target").fetch_all(&self.pool).await.map_err(storage)?;
        rows.iter()
            .map(|r| {
                Ok(TargetView {
                    target: r.get(0),
                    accepted_revision: r.get(1),
                    applied_revision: r.get(2),
                    preview: serde_json::from_str(&r.get::<String, _>(3))
                        .map_err(|_| Error::Storage)?,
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
