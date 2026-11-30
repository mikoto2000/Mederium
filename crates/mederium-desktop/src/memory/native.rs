//! Native-only count intents. These never authorize a generated response.
use super::*;
use crate::storage::SqliteStore;
use mederium_engine::gateway::{Purpose, Request};
use sqlx::{Sqlite, Transaction};

pub(crate) fn meter_request(text: &str) -> Request {
    Request {
        execution_id: uuid::Uuid::new_v4().to_string(),
        purpose: Purpose::Summary,
        input: serde_json::json!({"memoryMeter":"memory-meter-v1","text":text}).to_string(),
        max_output: 1,
    }
}

pub(crate) async fn modeled_measure(
    store: &SqliteStore,
    job: &MemoryJob,
    request: &Request,
    text: &str,
    now: i64,
) -> Result<MemoryMeasured, MemoryWorkError> {
    let mut tx = store.pool.begin().await.map_err(storage)?;
    steps::context_current(&mut tx, job).await?;
    tx.commit().await.map_err(storage)?;
    let loaded = store
        .load_validated_model_contract(
            job.context.profile_id.as_deref().ok_or(Error::GateClosed)?,
            now,
        )
        .await?;
    if loaded.contract.requires_input_count() {
        return Err(Error::GateClosed.into());
    }
    let body = crate::inference_binding::payload(request, &loaded.contract).map_err(|e| {
        if e == Error::InvalidInput {
            MemoryWorkError::InputTooLarge
        } else {
            e.into()
        }
    })?;
    let tokens = loaded.contract.modeled_input_tokens(body.len())?;
    Ok(MemoryMeasured {
        key: job.measurement_key(),
        content_hash: hash(text),
        tokens: u64::try_from(tokens).map_err(|_| Error::Storage)?,
    })
}

pub(crate) async fn validate_summary_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
    agent: &str,
    counting: bool,
    request: Option<&Request>,
) -> Result<bool, Error> {
    let intent: Option<(String, i64, String)> = sqlx::query_as(
        "SELECT job_id,job_generation,request_hash FROM memory_measurements WHERE execution_id=?",
    )
    .bind(execution)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some((id, generation, expected_hash)) = intent {
        if !counting {
            return Err(Error::GateClosed);
        }
        let job = snapshot::job_in(tx, &id).await?;
        steps::context_current(tx, &job).await?;
        let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
            .bind(&id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        if job.agent_id != agent
            || job.generation != generation
            || !matches!(status.as_str(), "Preparing" | "Running" | "BudgetWaiting")
            || request.is_some_and(|r| r.max_output != 1 || hash(&r.input) != expected_hash)
        {
            return Err(Error::GateClosed);
        }
        return Ok(true);
    }
    let selected: Option<(String,String)> = sqlx::query_as("SELECT s.job_id,s.id FROM memory_steps s JOIN memory_attempts a ON a.step_id=s.id JOIN memory_jobs j ON j.id=s.job_id WHERE a.execution_id=? AND s.selected_execution_id=a.execution_id AND s.generation=a.generation AND s.job_generation=a.job_generation AND s.job_generation=j.generation AND s.status='Prepared' AND a.state='Prepared'")
        .bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
    let (id, step_id) = selected.ok_or(Error::GateClosed)?;
    let job = snapshot::job_in(tx, &id).await?;
    steps::context_current(tx, &job).await?;
    let status: String = sqlx::query_scalar("SELECT status FROM memory_jobs WHERE id=?")
        .bind(&id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if job.agent_id != agent || status != "Running" {
        return Err(Error::GateClosed);
    }
    let step = steps::step_in(tx, &step_id).await?;
    if let Some(request) = request {
        let expected = runner::summary_request(
            &job,
            &step.ranges,
            execution,
            step.output_limit,
            step.source_tokens,
        )?;
        if expected.input != request.input || expected.max_output != request.max_output {
            return Err(Error::GateClosed);
        }
    }
    frontier::validate_step_in(tx, &job, &step).await?;
    Ok(false)
}

pub(crate) async fn check_generation_price_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
    contract: &crate::model_contract::ValidatedModelContract,
) -> Result<(), Error> {
    let job_id:Option<String>=sqlx::query_scalar("SELECT job_id FROM memory_measurements WHERE execution_id=? UNION ALL SELECT s.job_id FROM memory_attempts a JOIN memory_steps s ON s.id=a.step_id WHERE a.execution_id=? LIMIT 1").bind(execution).bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
    let job_id = job_id.ok_or(Error::GateClosed)?;
    let job = snapshot::job_in(tx, &job_id).await?;
    if job.generation > 1 {
        let bound:Option<i64>=sqlx::query_scalar("SELECT max_money_per_step FROM memory_generation_receipts WHERE job_id=? AND new_generation=?").bind(&job.id).bind(job.generation).fetch_optional(&mut **tx).await.map_err(storage)?.flatten();
        if let Some(bound) = bound {
            if recovery::money_bound(contract)? > bound {
                return Err(Error::GateClosed);
            }
        } else {
            let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
                .bind(&job.agent_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
            if SqliteStore::check_money_policy_in(tx, &world, &contract.profile().id)
                .await?
                .mode
                != "Uncapped"
            {
                return Err(Error::GateClosed);
            }
        }
    }
    Ok(())
}

impl SqliteStore {
    pub(crate) async fn begin_memory_measurement(
        &self,
        job_id: &str,
        request: &mut Request,
        text: &str,
    ) -> Result<Option<MemoryMeasured>, Error> {
        if request.purpose != Purpose::Summary
            || request.max_output != 1
            || request.input.len() > 1024 * 1024
        {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::check_guard(&mut tx).await?;
        let job = snapshot::job_in(&mut tx, job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        if job.options().mode != "Native" {
            return Err(Error::GateClosed);
        }
        let key = job.measurement_key();
        let request_hash = hash(&request.input);
        let content_hash = hash(text);
        let prior: Option<(String,String,String,Option<i64>)>=sqlx::query_as("SELECT execution_id,content_hash,state,tokens FROM memory_measurements WHERE job_id=? AND job_generation=? AND measurement_key=? AND request_hash=?")
            .bind(job_id).bind(job.generation).bind(&key).bind(&request_hash).fetch_optional(&mut *tx).await.map_err(storage)?;
        if let Some((execution, expected, state, tokens)) = prior {
            if expected != content_hash {
                return Err(Error::Conflict);
            }
            let tokens = if state == "Complete" {
                tokens
            } else if state == "Pending" {
                sqlx::query_scalar("SELECT input_tokens FROM native_input_count_receipts WHERE generation_execution_id=?").bind(&execution).fetch_optional(&mut *tx).await.map_err(storage)?
            } else {
                None
            };
            if tokens.is_none() && state == "Pending" {
                let sent:i64=sqlx::query_scalar("SELECT (SELECT count(*) FROM executions WHERE id=?)+(SELECT count(*) FROM native_input_count_intents WHERE generation_execution_id=?)")
                    .bind(&execution).bind(&execution).fetch_one(&mut *tx).await.map_err(storage)?;
                if sent == 0 {
                    request.execution_id = execution;
                    return Ok(None);
                }
            }
            return match tokens {
                Some(tokens) => Ok(Some(MemoryMeasured {
                    key,
                    content_hash,
                    tokens: u64::try_from(tokens).map_err(|_| Error::Storage)?,
                })),
                None => Err(Error::AlreadySent),
            };
        }
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM memory_measurements WHERE job_id=? AND job_generation=?",
        )
        .bind(job_id)
        .bind(job.generation)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if count >= 1024 {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO memory_measurements(execution_id,job_id,job_generation,measurement_key,content_hash,request_hash) VALUES(?,?,?,?,?,?)")
            .bind(&request.execution_id).bind(job_id).bind(job.generation).bind(key).bind(content_hash).bind(request_hash).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(None)
    }
    pub(crate) async fn complete_memory_measurement(
        &self,
        job_id: &str,
        request: &Request,
        text: &str,
        draft: crate::inference_binding::CountedResponsesDraft,
    ) -> Result<MemoryMeasured, Error> {
        let tokens = draft.memory_count(request)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let job = snapshot::job_in(&mut tx, job_id).await?;
        steps::context_current(&mut tx, &job).await?;
        let changed=sqlx::query("UPDATE memory_measurements SET state='Complete',tokens=? WHERE execution_id=? AND job_id=? AND job_generation=? AND content_hash=? AND request_hash=? AND state='Pending'")
            .bind(tokens).bind(&request.execution_id).bind(job_id).bind(job.generation).bind(hash(text)).bind(hash(&request.input)).execute(&mut *tx).await.map_err(storage)?.rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        tx.commit().await.map_err(storage)?;
        Ok(MemoryMeasured {
            key: job.measurement_key(),
            content_hash: hash(text),
            tokens: u64::try_from(tokens).map_err(|_| Error::Storage)?,
        })
    }
}

#[cfg(test)]
pub(crate) use tests::prepare_job as prepare_test_job;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference_binding::{exact_fixture, InferenceOwner};
    use crate::storage::SqliteStore;
    use mederium_domain::turn::Lifecycle;
    use mederium_engine::{
        gateway::Request,
        turn::{AgentInput, TurnMachine, TurnSnapshot},
    };

    pub(crate) async fn prepare_job(store: &SqliteStore, agent: &str) -> (MemoryJob, Request) {
        prepare_job_with_goal(store, agent, None).await
    }
    async fn prepare_job_with_goal(
        store: &SqliteStore,
        agent: &str,
        goal_source: Option<u64>,
    ) -> (MemoryJob, Request) {
        store
            .set_member("memory-test-join", agent, true, 0)
            .await
            .unwrap();
        store
            .save_lifecycle(Lifecycle::Running, true)
            .await
            .unwrap();
        for n in 0..100 {
            let snapshot = TurnSnapshot {
                world: "架空の庭".into(),
                place: "花壇".into(),
                agents: vec![AgentInput {
                    current_activity: None,
                    id: agent.into(),
                    name: "本人".into(),
                    soul: "人格".into(),
                    energy: 0,
                    can_decide: false,
                    can_speak: false,
                    experiences: vec![],
                }],
            };
            let turn_id = format!("memory-test-turn-{n}");
            store
                .begin_simulation_turn(&turn_id, &snapshot)
                .await
                .unwrap();
            let mut turn = TurnMachine::new(snapshot, &[99]).unwrap();
            turn.arbitrate(0).unwrap();
            store.commit_simulation_turn(&turn_id, &turn).await.unwrap();
        }
        store
            .save_lifecycle(Lifecycle::Stopped, false)
            .await
            .unwrap();
        sqlx::query("UPDATE inference_mode SET mode='Native'")
            .execute(&store.pool)
            .await
            .unwrap();
        let profile_id: String =
            sqlx::query_scalar("SELECT model_profile_id FROM agents WHERE id=?")
                .bind(agent)
                .fetch_one(&store.pool)
                .await
                .unwrap();
        let profile = store
            .catalog()
            .await
            .unwrap()
            .profiles
            .into_iter()
            .find(|p| p.id == profile_id)
            .unwrap();
        let mut options = MemoryJobOptions::mock(false);
        options.mode = "Native".into();
        options.measurement_method = store
            .model_contract_setting(&profile_id)
            .await
            .unwrap()
            .unwrap()
            .spec
            .estimation
            .policy;
        options.context_limit = profile.context_limit;
        options.output_limit = profile.max_output;
        options.target_tokens = profile.max_output.min(16);
        let job = store
            .begin_memory_job(&uuid::Uuid::new_v4().to_string(), agent, &options)
            .await
            .unwrap()
            .unwrap();
        let ranges: Vec<_> = job
            .sources
            .iter()
            .map(|s| MemoryRange {
                source_id: s.id.clone(),
                start: 0,
                end: s.text.len(),
            })
            .collect();
        let mut step = store
            .plan_memory_step(
                &uuid::Uuid::new_v4().to_string(),
                &job.id,
                job.generation,
                &ranges,
                1,
            )
            .await
            .unwrap();
        if let Some(tokens) = goal_source {
            let before = MemoryMeasured {
                key: job.measurement_key(),
                content_hash: hash(&step.input),
                tokens,
            };
            store.freeze_memory_goal(&step.id, &before).await.unwrap();
            step = store.memory_step(&step.id).await.unwrap();
        }
        let execution = uuid::Uuid::new_v4().to_string();
        store
            .start_memory_attempt(
                &uuid::Uuid::new_v4().to_string(),
                &step.id,
                0,
                &execution,
                None,
            )
            .await
            .unwrap();
        let request = crate::memory::runner::summary_request(
            &job,
            &ranges,
            &execution,
            step.output_limit,
            step.source_tokens,
        )
        .unwrap();
        (job, request)
    }

    #[tokio::test]
    async fn advisory_goal_is_bound_to_the_native_request_and_prepared_goals_do_not_change() {
        let (store, owner, route, _) = exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        let id = agent.id.clone();
        store.save_agent_dto(agent).await.unwrap();
        let (job, request) = prepare_job_with_goal(&store, &id, Some(1414)).await;
        let input: serde_json::Value = serde_json::from_str(&request.input).unwrap();
        assert_eq!(input["sizeGoal"]["targetTokens"], 707);
        let owner = InferenceOwner::Agent {
            agent_id: id,
            turn_id: None,
        };
        store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
        let mut changed = request.clone();
        let mut input = input;
        input["sizeGoal"]["targetTokens"] = serde_json::json!(1);
        changed.input = input.to_string();
        assert!(matches!(
            store
                .prepare_input_count(&changed, &owner, &route, 100)
                .await,
            Err(Error::GateClosed)
        ));
        let step_id: String = sqlx::query_scalar("SELECT id FROM memory_steps WHERE job_id=?")
            .bind(&job.id)
            .fetch_one(&store.pool)
            .await
            .unwrap();
        let wrong = MemoryMeasured {
            key: job.measurement_key(),
            content_hash: "NOT-THE-SOURCE".into(),
            tokens: 999,
        };
        assert_eq!(
            store.freeze_memory_goal(&step_id, &wrong).await.unwrap(),
            Some(1414)
        );
        store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
    }
    #[tokio::test]
    async fn metadata_count_can_measure_after_last_agent_slot_but_cannot_generate() {
        let (store, owner, route, _) = exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        let agent_id = agent.id.clone();
        store.save_agent_dto(agent).await.unwrap();
        let (job, generation_request) = prepare_job(&store, &agent_id).await;
        let mut request = meter_request("私の経験");
        store
            .begin_memory_measurement(&job.id, &mut request, "私の経験")
            .await
            .unwrap();
        // Native meter-only requests consume the world auxiliary request scope.
        sqlx::query("UPDATE budget_accounts SET consumed=grant_total,revision=revision+1 WHERE id IN (SELECT account_id FROM budget_account_definitions WHERE owner_kind='agent' AND agent_id=? AND active=1)")
            .bind(&agent_id).execute(&store.pool).await.unwrap();
        let owner = InferenceOwner::Agent {
            agent_id,
            turn_id: None,
        };
        assert!(matches!(
            store
                .prepare_input_count(&generation_request, &owner, &route, 100)
                .await,
            Err(Error::BudgetInsufficient)
        ));
        let count = store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
        let count_id = count.prepared().execution_id().to_owned();
        store
            .reserve_prepared_inference(count.prepared(), 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(count.prepared(), 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&count_id, &route, 100)
            .await
            .unwrap();
        let evidence = crate::input_token_count::parse_input_count(
            br#"{"object":"response.input_tokens","input_tokens":20}"#,
        )
        .unwrap();
        let draft = store
            .complete_input_count(count, claim, 200, evidence, 100)
            .await
            .unwrap();
        assert_eq!(draft.memory_count(&request).unwrap(), 20);
        let mut replay = meter_request("私の経験");
        let cached = store
            .begin_memory_measurement(&job.id, &mut replay, "私の経験")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cached.tokens(), 20);
        assert!(matches!(
            store.prepare_counted_inference(draft, 100).await,
            Err(mederium_domain::Error::GateClosed)
        ));
    }

    #[tokio::test]
    async fn summary_body_and_count_intent_cannot_escape_their_selected_job() {
        let (store, owner, route, _) = exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        let id = agent.id.clone();
        store.save_agent_dto(agent).await.unwrap();
        let (job, mut request) = prepare_job(&store, &id).await;
        let owner = InferenceOwner::Agent {
            agent_id: id,
            turn_id: None,
        };
        request.input.push_str("unbound text");
        assert!(matches!(
            store
                .prepare_input_count(&request, &owner, &route, 100)
                .await,
            Err(Error::GateClosed)
        ));
        let mut meter = meter_request("保存済みの経験");
        store
            .begin_memory_measurement(&job.id, &mut meter, "保存済みの経験")
            .await
            .unwrap();
        let unused = meter.execution_id.clone();
        let mut retry = meter_request("保存済みの経験");
        store
            .begin_memory_measurement(&job.id, &mut retry, "保存済みの経験")
            .await
            .unwrap();
        assert_eq!(retry.execution_id, unused);
        let count = store
            .prepare_input_count(&retry, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(count.prepared(), 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(count.prepared(), 100)
            .await
            .unwrap();
        let mut forbidden_retry = meter_request("保存済みの経験");
        assert!(matches!(
            store
                .begin_memory_measurement(&job.id, &mut forbidden_retry, "保存済みの経験")
                .await,
            Err(Error::AlreadySent)
        ));
        assert!(store
            .accounting_executions()
            .await
            .unwrap()
            .iter()
            .all(|e| e.execution_id != request.execution_id));
    }

    #[tokio::test]
    async fn price_only_refresh_preserves_memory_work_but_measurement_change_fences_it() {
        let (store, owner, _, _) = exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id.clone());
        let id = agent.id.clone();
        store.save_agent_dto(agent).await.unwrap();
        let (job, _) = prepare_job(&store, &id).await;
        let mut setting = store
            .model_contract_setting(&profile_id)
            .await
            .unwrap()
            .unwrap();
        if let crate::model_contract::PricingDto::FixedRequest {
            money_per_request, ..
        } = &mut setting.spec.pricing
        {
            *money_per_request = "0.000000004".into();
        } else {
            unreachable!()
        };
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let mut request = meter_request("価格だけ更新した後の本人の経験");
        assert!(store
            .begin_memory_measurement(&job.id, &mut request, "価格だけ更新した後の本人の経験")
            .await
            .unwrap()
            .is_none());
        setting = store
            .model_contract_setting(&profile_id)
            .await
            .unwrap()
            .unwrap();
        setting
            .spec
            .estimation
            .evidence
            .source
            .push_str(" changed measurement contract");
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let mut changed = meter_request("計測条件が変わった後の本人の経験");
        assert!(matches!(
            store
                .begin_memory_measurement(&job.id, &mut changed, "計測条件が変わった後の本人の経験")
                .await,
            Err(Error::Conflict)
        ));
    }

    #[tokio::test]
    async fn finite_recovery_approval_never_raises_its_quoted_fee_after_a_price_increase() {
        let (store, owner, route, _) = exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id.clone());
        let id = agent.id.clone();
        store.save_agent_dto(agent).await.unwrap();
        let (job, _) = prepare_job(&store, &id).await;
        let quote = store
            .review_memory_recovery(
                &job.id,
                MemoryRecoveryChoice::Continue { max_steps: 1 },
                100,
            )
            .await
            .unwrap();
        let old_bound = quote.view().worst_money_nano_usd.clone().unwrap();
        store
            .approve_memory_recovery("native-fee-cap", quote, 100)
            .await
            .unwrap();
        let frontier = store.memory_frontier(&job.id).await.unwrap();
        let step = store
            .plan_frontier_step(
                "native-fee-cap-step",
                &job.id,
                2,
                frontier.revision,
                0,
                frontier.nodes.len(),
                16,
            )
            .await
            .unwrap();
        let execution = uuid::Uuid::new_v4().to_string();
        store
            .start_memory_attempt("native-fee-cap-attempt", &step.id, 0, &execution, None)
            .await
            .unwrap();
        let current = store.memory_job(&job.id).await.unwrap();
        let request = super::super::runner::summary_request(
            &current,
            &step.ranges,
            &execution,
            step.output_limit,
            step.source_tokens,
        )
        .unwrap();
        let mut setting = store
            .model_contract_setting(&profile_id)
            .await
            .unwrap()
            .unwrap();
        let crate::model_contract::PricingDto::FixedRequest {
            money_per_request, ..
        } = &mut setting.spec.pricing
        else {
            unreachable!()
        };
        *money_per_request = "0.000000004".into();
        assert_eq!(old_bound, "3");
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let owner = InferenceOwner::Agent {
            agent_id: id,
            turn_id: None,
        };
        assert!(matches!(
            store
                .prepare_input_count(&request, &owner, &route, 100)
                .await,
            Err(Error::GateClosed)
        ));
        assert!(store.accounting_executions().await.unwrap().is_empty());
    }
}
