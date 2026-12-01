//! Atomic resource catalog/Pending identity and safe-boundary management.
use super::*;
use crate::{catalog::*, resource_management::ResourceChange};
use mederium_domain::configuration::AgentId;
use serde_json::json;
use sqlx::{Row, Sqlite, Transaction};
impl Generation2Store {
    pub async fn register_samples(&self, draft: SampleDraft) -> Result<(), Error> {
        let world = normalize_world(WorldDto {
            id: "11111111-1111-4111-8111-111111111111".into(),
            name: draft.world.name,
            markdown: draft.world.markdown,
            revision: 0,
            interval_seconds: 180,
            memory_turns: 100,
            compression_percent: 20,
        })?;
        let place = normalize_place(PlaceDto {
            id: "22222222-2222-4222-8222-222222222222".into(),
            world_id: world.id.clone(),
            name: draft.place.name,
            markdown: draft.place.markdown,
            revision: 0,
        })?;
        let agents = draft
            .agents
            .into_iter()
            .zip([
                "33333333-3333-4333-8333-333333333333",
                "44444444-4444-4444-8444-444444444444",
                "55555555-5555-4555-8555-555555555555",
            ])
            .map(|(d, id)| {
                normalize_agent(AgentDto {
                    id: id.into(),
                    world_id: world.id.clone(),
                    name: d.name,
                    markdown: d.markdown,
                    revision: 0,
                    icon_data_url: None,
                    model_profile_id: None,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM worlds")
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if count != 0 {
            return Err(Error::Conflict);
        }
        write_record(&mut tx, Table::World, &world).await?;
        write_record(&mut tx, Table::Place, &place).await?;
        for agent in agents {
            write_record(&mut tx, Table::Agent, &agent).await?;
            register_agent(&mut tx, &agent).await?;
        }
        tx.commit().await.map_err(storage)
    }
    pub async fn accept_resource_change(
        &self,
        command: &str,
        change: ResourceChange,
        accepted: i64,
        applied: i64,
    ) -> Result<(), Error> {
        self.native_catalog()
            .accept_management(command, change.into(), accepted, applied)
            .await
    }
    pub async fn apply_resource_management_boundary(&self) -> Result<(), Error> {
        let mut tx = self
            .resources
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
                let change: ResourceChange =
                    serde_json::from_str(&payload).map_err(|_| Error::Storage)?;
                match apply(&mut tx, &change, &id, next).await {
                    Ok(()) => {
                        sqlx::query("UPDATE management_targets SET applied_revision=?,applied_payload=? WHERE target=?")
                            .bind(next).bind(with_revision(&change,next)?).bind(&target).execute(&mut *tx).await.map_err(storage)?;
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
}
pub(super) async fn register_agent(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &AgentDto,
) -> Result<(), Error> {
    ResourceLedger::register_resident_in(tx, &agent.world_id, &agent.id, &agent.markdown).await?;
    sqlx::query("INSERT INTO memberships VALUES(?,1,1) ON CONFLICT(agent_id) DO NOTHING")
        .bind(&agent.id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
fn with_revision(change: &ResourceChange, next: i64) -> Result<String, Error> {
    let mut value = serde_json::to_value(change).map_err(|_| Error::Storage)?;
    if !matches!(change, ResourceChange::Theme { .. }) {
        value["value"]["revision"] = next.into();
    }
    serde_json::to_string(&value).map_err(|_| Error::Storage)
}
async fn apply(
    tx: &mut Transaction<'_, Sqlite>,
    change: &ResourceChange,
    id: &str,
    next: i64,
) -> Result<(), Error> {
    match change {
        ResourceChange::Theme { text } => crate::turns::apply_theme(tx, id, text).await,
        ResourceChange::Member {
            agent_id,
            present,
            revision,
        } => apply_member(tx, id, agent_id, *present, *revision, next).await,
        ResourceChange::World(v) => write_record_at(tx, Table::World, v, next).await,
        ResourceChange::Place(v) => write_record_at(tx, Table::Place, v, next).await,
        ResourceChange::Connection(v) => write_record_at(tx, Table::Connection, v, next).await,
        ResourceChange::Profile(v) => write_record_at(tx, Table::Profile, v, next).await,
        ResourceChange::Agent(v) => {
            write_record_at(tx, Table::Agent, v, next).await?;
            register_agent(tx, v).await
        }
    }
}
async fn apply_member(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    agent: &str,
    present: bool,
    revision: i64,
    next: i64,
) -> Result<(), Error> {
    AgentId::parse(agent)?;
    if revision < 0 || command.is_empty() {
        return Err(Error::InvalidInput);
    }
    let fingerprint = serde_json::to_string(
        &json!({"agent":agent,"present":present,"revision":revision,"next":next}),
    )
    .map_err(|_| Error::Storage)?;
    if crate::turns::receipt_exists(tx, command, &fingerprint).await? {
        return Ok(());
    }

    let row: Option<(bool, i64)> =
        sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if row.map(|r| r.1).unwrap_or(0) != revision {
        return Err(Error::Conflict);
    }
    let name: String =
        sqlx::query_scalar("SELECT json_extract(data,'$.name') FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
    if next <= revision {
        return Err(Error::Conflict);
    }
    sqlx::query("INSERT INTO memberships VALUES(?,?,?) ON CONFLICT(agent_id) DO UPDATE SET present=excluded.present,revision=excluded.revision")
            .bind(agent).bind(present).bind(next).execute(&mut **tx).await.map_err(storage)?;
    crate::turns::save_receipt(tx, command, &fingerprint).await?;
    if row.map(|r| r.0).unwrap_or(false) != present {
        sqlx::query("INSERT INTO publication_pending(command_id,kind,text,subject_agent_id) VALUES(?,?,?,?)")
                .bind(command).bind(if present {"AgentJoined"} else {"AgentLeft"}).bind(name).bind(agent).execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}
