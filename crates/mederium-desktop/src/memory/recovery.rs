//! Confirmation capabilities for finite, explicit memory recovery. No HTTP.
use super::*;
use crate::storage::SqliteStore;
use mederium_domain::budget::{BudgetScope, BudgetUnit, MoneyBound};
use sqlx::{Row, Sqlite, Transaction};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum MemoryRecoveryChoice {
    Continue { max_steps: u16 },
    Reevaluate,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRecoveryHold {
    pub execution_id: String,
    pub account_id: String,
    pub amount: String,
    pub state: String,
    pub unit: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRecoveryReview {
    pub review_id: String,
    pub job_id: String,
    pub agent_id: String,
    pub action: String,
    pub generation: i64,
    pub max_steps: u16,
    pub max_depth: u8,
    pub max_measurements: u16,
    pub max_auxiliary_requests: u16,
    pub worst_money_nano_usd: Option<String>,
    pub activity_unit: String,
    pub activity_bound: String,
    pub kept_stages: i64,
    pub old_holds: Vec<MemoryRecoveryHold>,
    pub expires_at_ms: i64,
    pub recipient: Option<String>,
    pub model: Option<String>,
    pub source_turn_count: i64,
    pub from_through: i64,
    pub target_through: i64,
}
pub struct MemoryRecoveryQuote {
    view: MemoryRecoveryReview,
    fingerprint: String,
    per_step_money: Option<i64>,
}
impl MemoryRecoveryQuote {
    pub fn view(&self) -> &MemoryRecoveryReview {
        &self.view
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryRecoveryReceipt {
    pub review_id: String,
    pub job_id: String,
    pub action: String,
    pub generation: i64,
    pub replayed: bool,
}

async fn fingerprint(tx: &mut Transaction<'_, Sqlite>, job: &MemoryJob) -> Result<String, Error> {
    let job_row: (i64, String, i64, Option<String>) = sqlx::query_as(
        "SELECT generation,status,started_steps,failure FROM memory_jobs WHERE id=?",
    )
    .bind(&job.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    let head = snapshot::head_in(tx, &job.agent_id).await?;
    let frontier: Option<i64> =
        sqlx::query_scalar("SELECT revision FROM memory_frontiers WHERE job_id=?")
            .bind(&job.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    let balances: Vec<(String, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT id,revision,grant_total,consumed,held FROM budget_accounts ORDER BY id",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let revisions:Vec<(String,String,i64)>=sqlx::query_as("SELECT 'world',id,revision FROM worlds UNION ALL SELECT 'place',id,revision FROM places UNION ALL SELECT 'agent',id,revision FROM agents UNION ALL SELECT 'profile',id,revision FROM model_profiles UNION ALL SELECT 'connection',id,revision FROM connections UNION ALL SELECT 'contract',profile_id,max(revision) FROM model_contract_versions GROUP BY profile_id ORDER BY 1,2").fetch_all(&mut **tx).await.map_err(storage)?;
    let mode: (String, i64) =
        sqlx::query_as("SELECT mode,revision FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let steps:Vec<(String,i64,String,Option<String>)>=sqlx::query_as("SELECT id,generation,status,selected_execution_id FROM memory_steps WHERE job_id=? ORDER BY ordinal").bind(&job.id).fetch_all(&mut **tx).await.map_err(storage)?;
    let consents:Vec<(String,i64)>=sqlx::query_as("SELECT connection_id,max(revision) FROM connection_route_approvals GROUP BY connection_id ORDER BY connection_id").fetch_all(&mut **tx).await.map_err(storage)?;
    let credentials: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT connection_id,revision,state FROM credential_states ORDER BY connection_id",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(hash(&serde_json::json!({"job":job_row,"head":[head.revision,head.compacted_through],"frontier":frontier,"balances":balances,"revisions":revisions,"mode":mode,"steps":steps,"consents":consents,"credentials":credentials}).to_string()))
}
pub(super) fn money_bound(
    contract: &crate::model_contract::ValidatedModelContract,
) -> Result<i64, Error> {
    match contract.pricing().reservation_bound(
        i64::from(contract.profile().context_limit),
        i64::from(contract.profile().max_output),
        true,
    )? {
        Some(MoneyBound::Tokens(value) | MoneyBound::FixedRequest(value)) => Ok(value),
        None if contract.pricing() == mederium_domain::budget::Pricing::VerifiedNoCharge => Ok(0),
        _ => Err(Error::GateClosed),
    }
}
impl SqliteStore {
    pub async fn memory_recovery_receipt(
        &self,
        command: &str,
    ) -> Result<Option<MemoryRecoveryReceipt>, Error> {
        let row:Option<(String,String,String,i64)>=sqlx::query_as("SELECT review_id,job_id,action,generation FROM memory_recovery_receipts WHERE command_id=?").bind(command).fetch_optional(&self.pool).await.map_err(storage)?;
        Ok(row.map(
            |(review_id, job_id, action, generation)| MemoryRecoveryReceipt {
                review_id,
                job_id,
                action,
                generation,
                replayed: true,
            },
        ))
    }
    pub async fn review_memory_recovery(
        &self,
        id: &str,
        choice: MemoryRecoveryChoice,
        now: i64,
    ) -> Result<MemoryRecoveryQuote, Error> {
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let job = snapshot::load_job_in(
            &mut tx,
            id,
            !matches!(choice, MemoryRecoveryChoice::Reevaluate),
        )
        .await?;
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if matches!(status.as_str(), "Committed" | "Superseded") {
            return Err(Error::Conflict);
        }
        let (action, max_steps) = match choice {
            MemoryRecoveryChoice::Continue { max_steps } if (1..=128).contains(&max_steps) => {
                Self::check_guard(&mut tx).await?;
                steps::context_current(&mut tx, &job).await?;
                ("Continue", max_steps)
            }
            MemoryRecoveryChoice::Reevaluate => ("Reevaluate", 0),
            _ => return Err(Error::InvalidInput),
        };
        let mut view = MemoryRecoveryReview {
            review_id: uuid::Uuid::new_v4().to_string(),
            job_id: id.into(),
            agent_id: job.agent_id.clone(),
            action: action.into(),
            generation: job.generation,
            max_steps,
            max_depth: if max_steps == 0 {
                0
            } else {
                job.options().max_depth
            },
            max_measurements: if max_steps == 0 { 0 } else { 1024 },
            max_auxiliary_requests: 0,
            worst_money_nano_usd: None,
            activity_unit: "requests".into(),
            activity_bound: max_steps.to_string(),
            kept_stages: 0,
            old_holds: vec![],
            expires_at_ms: now.checked_add(300_000).ok_or(Error::Overflow)?,
            recipient: None,
            model: None,
            source_turn_count: job.source_turn_count,
            from_through: snapshot::head_in(&mut tx, &job.agent_id)
                .await?
                .compacted_through,
            target_through: job.compacted_through,
        };
        let mut per_step_money = None;
        if action == "Continue" {
            let frontier = frontier::read_in(&mut tx, &job).await?;
            view.kept_stages = i64::try_from(
                frontier
                    .nodes
                    .iter()
                    .filter_map(|node| {
                        job.sources
                            .iter()
                            .find(|source| {
                                source.id == node.range.source_id && source.kind == "Staging"
                            })
                            .map(|source| &source.id)
                    })
                    .collect::<std::collections::BTreeSet<_>>()
                    .len(),
            )
            .map_err(|_| Error::Overflow)?;
            if job.options().mode == "Native" {
                let loaded = Self::load_validated_model_contract_in(
                    &mut tx,
                    job.context.profile_id.as_deref().ok_or(Error::GateClosed)?,
                    now,
                )
                .await?;
                let world_for_policy: String =
                    sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
                        .bind(&job.agent_id)
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(storage)?;
                let policy = Self::check_money_policy_in(
                    &mut tx,
                    &world_for_policy,
                    &loaded.contract.profile().id,
                )
                .await?;
                let bound = if policy.mode == "Protected" {
                    Some(money_bound(&loaded.contract)?)
                } else {
                    None
                };
                per_step_money = bound;
                view.recipient = Some(
                    sqlx::query_scalar(
                        "SELECT json_extract(data,'$.url') FROM connections WHERE id=?",
                    )
                    .bind(&loaded.contract.profile().connection_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?,
                );
                view.model = Some(loaded.contract.profile().model_id.clone());
                view.worst_money_nano_usd = bound
                    .map(|v| v.checked_mul(i64::from(max_steps)).ok_or(Error::Overflow))
                    .transpose()?
                    .map(|v| v.to_string());
                view.max_auxiliary_requests = if loaded.contract.requires_input_count() {
                    1024 + max_steps
                } else {
                    0
                };
                let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
                    .bind(&job.agent_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
                let accounts = Self::owned_scopes_in(&mut tx, &world, Some(&job.agent_id)).await?;
                let activity = accounts
                    .iter()
                    .find(|a| a.scope == BudgetScope::Activity)
                    .ok_or(Error::GateClosed)?;
                match activity.unit {
                    BudgetUnit::Requests => {}
                    BudgetUnit::Tokens if loaded.contract.requires_input_count() => {
                        view.activity_unit = "tokens".into();
                        view.activity_bound = (i64::from(loaded.contract.profile().context_limit)
                            * i64::from(max_steps))
                        .to_string();
                    }
                    _ => return Err(Error::GateClosed),
                }
            }
        }
        let rows=sqlx::query("SELECT r.execution_id,r.account_id,r.held_remaining,r.state,COALESCE(d.unit,'requests') FROM reservations r LEFT JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.held_remaining>0 AND (r.execution_id IN (SELECT execution_id FROM memory_attempts WHERE step_id IN (SELECT id FROM memory_steps WHERE job_id=?)) OR r.execution_id IN (SELECT i.count_execution_id FROM native_input_count_intents i WHERE i.generation_execution_id IN (SELECT execution_id FROM memory_measurements WHERE job_id=?) OR i.generation_execution_id IN (SELECT a.execution_id FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id WHERE s.job_id=?))) ORDER BY r.execution_id,r.account_id")
            .bind(id).bind(id).bind(id).fetch_all(&mut *tx).await.map_err(storage)?;
        view.old_holds = rows
            .into_iter()
            .map(|r| MemoryRecoveryHold {
                execution_id: r.get(0),
                account_id: r.get(1),
                amount: r.get::<i64, _>(2).to_string(),
                state: r.get(3),
                unit: r.get(4),
            })
            .collect();
        let fingerprint = fingerprint(&mut tx, &job).await?;
        tx.commit().await.map_err(storage)?;
        Ok(MemoryRecoveryQuote {
            view,
            fingerprint,
            per_step_money,
        })
    }
    pub async fn approve_memory_recovery(
        &self,
        command: &str,
        quote: MemoryRecoveryQuote,
        now: i64,
    ) -> Result<MemoryRecoveryReceipt, Error> {
        self.approve_memory_recovery_checked(command, quote, now, || true)
            .await
    }
    pub(crate) async fn approve_memory_recovery_checked(
        &self,
        command: &str,
        quote: MemoryRecoveryQuote,
        now: i64,
        current: impl FnOnce() -> bool,
    ) -> Result<MemoryRecoveryReceipt, Error> {
        if command.is_empty() || command.len() > 128 {
            return Err(Error::InvalidInput);
        }
        if let Some(receipt) = self.memory_recovery_receipt(command).await? {
            if receipt.review_id != quote.view.review_id {
                return Err(Error::Conflict);
            }
            return Ok(receipt);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if !current()
            || !(quote.view.expires_at_ms - 300_000..quote.view.expires_at_ms).contains(&now)
        {
            return Err(Error::GateClosed);
        }
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let job = snapshot::load_job_in(
            &mut tx,
            &quote.view.job_id,
            quote.view.action != "Reevaluate",
        )
        .await?;
        if fingerprint(&mut tx, &job).await? != quote.fingerprint {
            return Err(Error::Conflict);
        }
        let generation = if quote.view.action == "Reevaluate" {
            sqlx::query("UPDATE memory_jobs SET status='Superseded' WHERE id=? AND generation=?")
                .bind(&job.id)
                .bind(job.generation)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            job.generation
        } else {
            Self::check_guard(&mut tx).await?;
            steps::context_current(&mut tx, &job).await?;
            if job.options().mode == "Native" {
                Self::load_validated_model_contract_in(
                    &mut tx,
                    job.context.profile_id.as_deref().ok_or(Error::GateClosed)?,
                    now,
                )
                .await?;
            }
            let next = job.generation.checked_add(1).ok_or(Error::Overflow)?;
            let mut frontier = frontier::read_in(&mut tx, &job).await?;
            let old_frontier =
                serde_json::to_string(&frontier.nodes).map_err(|_| Error::Storage)?;
            let postprocess:Option<String>=sqlx::query_scalar("SELECT s.id FROM memory_steps s JOIN memory_candidates c ON c.execution_id=s.selected_execution_id WHERE s.job_id=? AND s.status='Prepared' ORDER BY s.ordinal LIMIT 1").bind(&job.id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let started: i64 =
                sqlx::query_scalar("SELECT started_steps FROM memory_jobs WHERE id=?")
                    .bind(&job.id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            let measured: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM memory_measurements WHERE job_id=? AND job_generation=?",
            )
            .bind(&job.id)
            .bind(job.generation)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            sqlx::query("INSERT INTO memory_generation_receipts VALUES(?,?,?,?,?,?,?,?,?,?,?)")
                .bind(command)
                .bind(&job.id)
                .bind(job.generation)
                .bind(next)
                .bind(started)
                .bind(measured)
                .bind(i64::from(quote.view.max_steps))
                .bind(quote.per_step_money)
                .bind(&postprocess)
                .bind(&old_frontier)
                .bind(&quote.fingerprint)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            for node in &mut frontier.nodes {
                node.depth = 0;
            }
            frontier::write_in(&mut tx, &job.id, frontier.revision, &frontier.nodes).await?;
            if let Some(step) = &postprocess {
                sqlx::query("UPDATE memory_steps SET frontier_revision=? WHERE id=? AND frontier_revision IS NOT NULL").bind(frontier.revision.checked_add(1).ok_or(Error::Overflow)?).bind(step).execute(&mut *tx).await.map_err(storage)?;
            }
            sqlx::query("UPDATE memory_attempts SET state='ResultMissing',failure='MemoryResultMissing' WHERE state='Prepared' AND step_id IN (SELECT id FROM memory_steps WHERE job_id=? AND id IS NOT ?)").bind(&job.id).bind(&postprocess).execute(&mut *tx).await.map_err(storage)?;
            sqlx::query("UPDATE memory_steps SET status='ResultMissing' WHERE status='Prepared' AND job_id=? AND id IS NOT ?").bind(&job.id).bind(&postprocess).execute(&mut *tx).await.map_err(storage)?;
            sqlx::query("UPDATE memory_jobs SET generation=?,started_steps=0,status='Running',failure=NULL WHERE id=? AND generation=?").bind(next).bind(&job.id).bind(job.generation).execute(&mut *tx).await.map_err(storage)?;
            next
        };
        sqlx::query("INSERT INTO memory_recovery_receipts VALUES(?,?,?,?,?)")
            .bind(command)
            .bind(&quote.view.review_id)
            .bind(&job.id)
            .bind(&quote.view.action)
            .bind(generation)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(MemoryRecoveryReceipt {
            review_id: quote.view.review_id,
            job_id: job.id,
            action: quote.view.action,
            generation,
            replayed: false,
        })
    }
}
