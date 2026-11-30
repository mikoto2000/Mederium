//! Native-only input-count to generation binding. No raw body is persisted.
use super::*;
use crate::{input_token_count::InputCountEvidence, response_contract::UsageEvidence};

/// Frozen native payload pair. Not cloneable, serializable or reconstructable
/// from a renderer-supplied token number. Only the count is currently reserved.
pub struct PreparedInputCount {
    prepared: PreparedInference,
}
impl PreparedInputCount {
    pub fn prepared(&self) -> &PreparedInference {
        &self.prepared
    }
}
pub struct CountedResponsesDraft {
    snapshot: BindingSnapshot,
    body: zeroize::Zeroizing<Vec<u8>>,
    route: RouteSnapshot,
    evidence: InputCountEvidence,
}
impl CountedResponsesDraft {
    /// Read-only count evidence for a native memory intent. This grants no
    /// right to reserve a generated response or to change its immutable body.
    pub(crate) fn memory_count(&self, request: &Request) -> Result<i64, Error> {
        let body: serde_json::Value =
            serde_json::from_slice(&self.body).map_err(|_| Error::Storage)?;
        if self.snapshot.purpose != "Summary"
            || self.snapshot.execution_id != request.execution_id
            || self.snapshot.count_for.is_some()
            || self.snapshot.count_execution.is_none()
            || body["input"][1]["content"].as_str() != Some(request.input.as_str())
            || body["model"].as_str() != Some(self.snapshot.profile.model_id.as_str())
        {
            return Err(Error::GateClosed);
        }
        Ok(self.evidence.input_tokens())
    }
}
pub(super) async fn record_intent_in(
    tx: &mut Transaction<'_, Sqlite>,
    frozen: &BindingSnapshot,
) -> Result<(), Error> {
    if let Some(generation) = &frozen.count_for {
        sqlx::query("INSERT INTO native_input_count_intents VALUES(?,?)")
            .bind(&frozen.execution_id)
            .bind(generation)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    Ok(())
}
pub(super) async fn check_count_binding_in(
    tx: &mut Transaction<'_, Sqlite>,
    frozen: &BindingSnapshot,
    now_ms: i64,
) -> Result<(), Error> {
    if frozen.count_for.is_some() && frozen.count_execution.is_some() {
        return Err(Error::Storage);
    }
    if frozen.count_for.is_none() && frozen.count_execution.is_none() {
        return Ok(());
    }
    let contract = ValidatedModelContract::new(&frozen.profile, &frozen.spec, now_ms)?;
    if !contract.supports_exact_count_at(&frozen.connection.url) {
        return Err(Error::GateClosed);
    }
    if frozen.count_scope_periods.len()
        != if frozen
            .money_policy
            .as_ref()
            .is_some_and(|p| p.mode == "Uncapped")
        {
            1
        } else {
            5
        }
    {
        return Err(Error::GateClosed);
    }
    let owner = resolve_owner_in(tx, &frozen.owner, &frozen.purpose).await?;
    let accounts =
        SqliteStore::owned_scopes_in(tx, &owner.world_id, owner.agent_id.as_deref()).await?;
    let current: Vec<_> = accounts.into_iter().map(|a| (a.id, a.period)).collect();
    if current != frozen.count_scope_periods {
        return Err(Error::StaleBudgetSnapshot);
    }
    if let Some(generation) = &frozen.count_for {
        ConnectionId::parse(generation)?;
        if generation == &frozen.execution_id {
            return Err(Error::GateClosed);
        }
        let prior:Option<String>=sqlx::query_scalar("SELECT count_execution_id FROM native_input_count_intents WHERE generation_execution_id=?")
            .bind(generation).fetch_optional(&mut **tx).await.map_err(storage)?;
        if prior.is_some_and(|id| id != frozen.execution_id) {
            return Err(Error::AlreadySent);
        }
    }
    if let Some(count) = &frozen.count_execution {
        let row:Option<(String,i64)> = sqlx::query_as("SELECT generation_execution_id,completed_at_ms FROM native_input_count_receipts WHERE count_execution_id=?")
            .bind(count).fetch_optional(&mut **tx).await.map_err(storage)?;
        let (generation, completed) = row.ok_or(Error::GateClosed)?;
        if generation != frozen.execution_id
            || now_ms
                .checked_sub(completed)
                .is_none_or(|age| !(0..120_000).contains(&age))
        {
            return Err(Error::StaleBudgetSnapshot);
        }
    }
    Ok(())
}
impl PreparedInference {
    pub(crate) fn endpoint(&self) -> crate::transport::ModelEndpoint {
        if self.snapshot.count_for.is_some() {
            crate::transport::ModelEndpoint::ResponseInputTokens
        } else if self.snapshot.spec.adapter == "OpenAIResponses" {
            crate::transport::ModelEndpoint::Responses
        } else if self.snapshot.spec.adapter == "OpenRouterChatCompletions" {
            crate::transport::ModelEndpoint::OpenRouterChatCompletions
        } else {
            crate::transport::ModelEndpoint::ChatCompletions
        }
    }
}
impl SqliteStore {
    /// Pure native replan before the lottery; retains the original payload and
    /// verified count. Never performs HTTP or silently replaces an execution.
    pub async fn refresh_prepared_inference(
        &self,
        prepared: &mut PreparedInference,
        now_ms: i64,
    ) -> Result<(), Error> {
        if prepared.snapshot.count_for.is_some() {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let resolved = check_frozen_facts_in(&mut tx, &prepared.snapshot, now_ms).await?;
        let contract = ValidatedModelContract::new(
            &prepared.snapshot.profile,
            &prepared.snapshot.spec,
            now_ms,
        )?;
        let estimate = match &prepared.counted_estimate {
            Some(estimate) if prepared.snapshot.count_execution.is_some() => estimate.clone(),
            None if prepared.snapshot.count_execution.is_none() => {
                contract.estimate(prepared.body.len(), prepared.snapshot.max_output)?
            }
            _ => return Err(Error::GateClosed),
        };
        let accounts =
            Self::owned_scopes_in(&mut tx, &resolved.world_id, resolved.agent_id.as_deref())
                .await?;
        for account in &accounts {
            if Self::current_period_in(&mut tx, &account.id)
                .await?
                .window
                .is_some_and(|w| !w.contains(now_ms))
            {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        let plan = plan_inference(&accounts, &estimate, false)?;
        tx.commit().await.map_err(storage)?;
        prepared.plan = plan;
        Ok(())
    }
    pub(crate) async fn record_count_bound_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
        response: &ParsedResponse,
    ) -> Result<bool, Error> {
        let UsageEvidence::Complete(usage) = response.usage else {
            return Ok(false);
        };
        let row:Option<(i64,i64)>=sqlx::query_as("SELECT c.input_tokens,CAST(json_extract(b.snapshot_json,'$.max_output') AS INTEGER) FROM native_execution_bindings b JOIN native_input_count_receipts c ON c.count_execution_id=json_extract(b.snapshot_json,'$.count_execution') AND c.generation_execution_id=b.execution_id WHERE b.execution_id=?")
            .bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
        let Some((input, output)) = row else {
            return Ok(false);
        };
        if usage.input_tokens() <= input && usage.output_tokens() <= output {
            return Ok(false);
        }
        sqlx::query("INSERT OR IGNORE INTO native_token_bound_failures VALUES(?,?,?,?,?)")
            .bind(execution)
            .bind(input)
            .bind(output)
            .bind(usage.input_tokens())
            .bind(usage.output_tokens())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(true)
    }
    pub async fn prepare_input_count(
        &self,
        request: &Request,
        owner: &InferenceOwner,
        route: &RouteSnapshot,
        now_ms: i64,
    ) -> Result<PreparedInputCount, Error> {
        self.prepare_input_count_inner(request, owner, route, now_ms, None)
            .await
    }
    pub(super) async fn prepare_input_count_inner(
        &self,
        request: &Request,
        owner: &InferenceOwner,
        route: &RouteSnapshot,
        now_ms: i64,
        review_hold: Option<i64>,
    ) -> Result<PreparedInputCount, Error> {
        let prior:i64=sqlx::query_scalar("SELECT (SELECT count(*) FROM executions WHERE id=?)+(SELECT count(*) FROM native_input_count_intents WHERE generation_execution_id=?)")
            .bind(&request.execution_id).bind(&request.execution_id).fetch_one(&self.pool).await.map_err(storage)?;
        if prior != 0 {
            return Err(Error::AlreadySent);
        }
        let mut prepared = PreparedInputCount {
            prepared: self
                .prepare_inference_inner(request, owner, route, now_ms, review_hold, true)
                .await?,
        };
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let resolved = resolve_owner_in(
            &mut tx,
            &prepared.prepared.snapshot.owner,
            &prepared.prepared.snapshot.purpose,
        )
        .await?;
        let logical_accounts =
            Self::owned_scopes_in(&mut tx, &resolved.world_id, resolved.agent_id.as_deref())
                .await?;
        prepared.prepared.snapshot.count_scope_periods = logical_accounts
            .iter()
            .map(|a| (a.id.clone(), a.period))
            .collect();
        check_frozen_facts_in(&mut tx, &prepared.prepared.snapshot, now_ms).await?;
        let accounts =
            Self::owned_scopes_in(&mut tx, &resolved.world_id, resolved.agent_id.as_deref())
                .await?;
        for account in &accounts {
            if Self::current_period_in(&mut tx, &account.id)
                .await?
                .window
                .is_some_and(|w| !w.contains(now_ms))
            {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        let contract = ValidatedModelContract::new(
            &prepared.prepared.snapshot.profile,
            &prepared.prepared.snapshot.spec,
            now_ms,
        )?;
        let meter_only = prepared.prepared.snapshot.purpose == "Summary"
            && crate::memory::native::validate_summary_in(
                &mut tx,
                &request.execution_id,
                resolved.agent_id.as_deref().ok_or(Error::GateClosed)?,
                true,
                Some(request),
            )
            .await?;
        if meter_only {
            // No generated response is planned. Even the last activity slot
            // may have been spent on the candidate being measured; all scope
            // debt/period/guard checks and the actual auxiliary plan still apply.
            for account in &accounts {
                if account.unabsorbed_debt > 0 {
                    return Err(Error::AccountingReviewRequired);
                }
                if account.balance.available()? < 0 {
                    return Err(Error::BudgetInsufficient);
                }
            }
        } else {
            mederium_domain::budget::counted_request_may_fit(
                &accounts,
                i64::from(request.max_output),
                contract.pricing(),
                false,
            )?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(prepared)
    }
    pub(crate) async fn is_input_count_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
    ) -> Result<bool, Error> {
        let json: String = sqlx::query_scalar(
            "SELECT snapshot_json FROM native_execution_bindings WHERE execution_id=?",
        )
        .bind(execution)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        let snapshot: BindingSnapshot = serde_json::from_str(&json).map_err(|_| Error::Storage)?;
        Ok(snapshot.count_for.is_some())
    }
    /// Persist a successful native count and its zero-fee settlement together.
    /// The coordinator must obtain `evidence` from this claim's bounded HTTP
    /// response. No public command accepts evidence or constructs this draft.
    pub async fn complete_input_count(
        &self,
        mut prepared: PreparedInputCount,
        claim: DispatchClaim,
        status: u16,
        evidence: InputCountEvidence,
        now_ms: i64,
    ) -> Result<CountedResponsesDraft, Error> {
        if !(200..300).contains(&status) || claim.execution_id() != prepared.prepared.execution_id()
        {
            return Err(Error::GateClosed);
        }
        jiff::Timestamp::from_millisecond(now_ms).map_err(|_| Error::InvalidInput)?;
        let original = &prepared.prepared.snapshot;
        let generation = original.count_for.as_ref().ok_or(Error::GateClosed)?;
        let body = prepared
            .prepared
            .generation_body
            .take()
            .ok_or(Error::GateClosed)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let archived: String = sqlx::query_scalar(
            "SELECT snapshot_json FROM native_execution_bindings WHERE execution_id=?",
        )
        .bind(claim.execution_id())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let mut archived: BindingSnapshot =
            serde_json::from_str(&archived).map_err(|_| Error::Storage)?;
        archived.validated_at_ms = original.validated_at_ms;
        if !same_json(&archived, original)? {
            return Err(Error::Conflict);
        }
        // Metadata counting has no generated model tokens. This acceptance
        // marker never leaves native composition as a generated utterance.
        let facts = ParsedResponse {
            reported_fee_nano_usd: None,
            result: Ok(String::new()),
            usage: UsageEvidence::Missing,
            unsupported_billing: false,
            billing_rejection: Default::default(),
        };
        Self::record_native_response_in(&mut tx, &claim, status, &facts).await?;
        let old:Option<(String,i64,i64)>=sqlx::query_as("SELECT generation_execution_id,input_tokens,completed_at_ms FROM native_input_count_receipts WHERE count_execution_id=?")
            .bind(claim.execution_id()).fetch_optional(&mut *tx).await.map_err(storage)?;
        match old {
            Some((id, tokens, _)) if id == *generation && tokens == evidence.input_tokens() => {}
            Some(_) => return Err(Error::Conflict),
            None => {
                sqlx::query("INSERT INTO native_input_count_receipts VALUES(?,?,?,?)")
                    .bind(claim.execution_id())
                    .bind(generation)
                    .bind(evidence.input_tokens())
                    .bind(now_ms)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage)?;
            }
        }
        tx.commit().await.map_err(storage)?;
        let mut snapshot = original.clone();
        snapshot.execution_id = generation.clone();
        snapshot.count_for = None;
        snapshot.count_execution = Some(claim.execution_id().into());
        Ok(CountedResponsesDraft {
            snapshot,
            body,
            route: prepared.prepared.route,
            evidence,
        })
    }
    /// Replan only after count settlement, using current account revisions.
    pub async fn prepare_counted_inference(
        &self,
        draft: CountedResponsesDraft,
        now_ms: i64,
    ) -> Result<PreparedInference, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        // A counted recovery sample may be quoted before generation approval.
        // reserve/intent/claim still use the strict approval check.
        let resolved = check_frozen_facts_inner(&mut tx, &draft.snapshot, now_ms, true).await?;
        let count_tokens:i64=sqlx::query_scalar("SELECT input_tokens FROM native_input_count_receipts WHERE count_execution_id=? AND generation_execution_id=?")
            .bind(&draft.snapshot.count_execution).bind(&draft.snapshot.execution_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if count_tokens != draft.evidence.input_tokens() {
            return Err(Error::Conflict);
        }
        let contract =
            ValidatedModelContract::new(&draft.snapshot.profile, &draft.snapshot.spec, now_ms)?;
        let estimate = contract.estimate_from_count(&draft.evidence, draft.snapshot.max_output)?;
        let accounts =
            Self::owned_scopes_in(&mut tx, &resolved.world_id, resolved.agent_id.as_deref())
                .await?;
        for account in &accounts {
            if Self::current_period_in(&mut tx, &account.id)
                .await?
                .window
                .is_some_and(|w| !w.contains(now_ms))
            {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        let plan = plan_inference(&accounts, &estimate, false)?;
        tx.commit().await.map_err(storage)?;
        let approval = self
            .connection_route_approval(
                &draft.snapshot.connection.id,
                draft.snapshot.connection.revision,
                draft.snapshot.consent_revision,
                &draft.route,
            )
            .await?;
        Ok(PreparedInference {
            snapshot: draft.snapshot,
            plan,
            body: draft.body,
            route: draft.route,
            approval,
            generation_body: None,
            counted_estimate: Some(estimate),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate as mederium_desktop;
    include!("../../tests/support/inference_fixture.rs");

    pub(crate) async fn exact_fixture() -> (SqliteStore, InferenceOwner, RouteSnapshot, String) {
        let (store, world, profile_id, mut profile, mut setting, _, activity) =
            binding_fixture().await;
        profile.model_id = "fixture-2026-03-17".into();
        store.save_profile(profile.clone()).await.unwrap();
        setting.profile_revision = 2;
        let mut connection = store
            .catalog()
            .await
            .unwrap()
            .connections
            .into_iter()
            .find(|c| c.id == profile.connection_id)
            .unwrap();
        connection.url = "https://api.openai.com/v1".into();
        store.save_connection(connection.clone()).await.unwrap();
        setting.connection_revision = 2;
        setting.spec.adapter = "OpenAIResponses".into();
        setting.spec.output_parameter = "max_output_tokens".into();
        setting.spec.estimation.policy = "OpenAIExactInputTokens".into();
        setting.spec.estimation.bytes_per_token = 0;
        setting.spec.estimation.fixed_overhead_tokens = 0;
        setting.spec.estimation.safety_margin_tokens = 0;
        setting.spec.capabilities.expires_at_ms = 1_000_000_000;
        setting.spec.estimation.evidence.expires_at_ms = 1_000_000_000;
        if let PricingDto::FixedRequest { evidence, .. } = &mut setting.spec.pricing {
            evidence.expires_at_ms = 1_000_000_000;
        }
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            &connection.url,
            &["8.8.8.8:443".parse().unwrap()],
            "fixture",
            Some(1),
        )
        .unwrap();
        let consent = RouteConsentService::new();
        let review = consent
            .review(&store, &connection.id, 2, &route, 0)
            .await
            .unwrap();
        consent
            .approve(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        (
            store,
            InferenceOwner::ConnectionTest {
                world_id: world,
                profile_id,
            },
            route,
            activity,
        )
    }
    #[tokio::test]
    async fn counted_sample_requires_new_approval_and_preserves_the_old_unknown() {
        let (store, owner, route, activity) = exact_fixture().await;
        let InferenceOwner::ConnectionTest {
            world_id,
            profile_id,
        } = &owner
        else {
            unreachable!()
        };
        let (old, claim) = claimed(&store, &owner, &route).await;
        let old_id = old.prepared().execution_id().to_owned();
        store
            .record_native_failure(
                &claim,
                &crate::transport::TransportError {
                    kind: crate::transport::TransportFailure::Connect,
                    evidence: crate::transport::RequestEvidence::Unknown,
                },
            )
            .await
            .unwrap();
        let generation_id = uuid::Uuid::new_v4().to_string();
        let count = store
            .prepare_connection_test_count(&generation_id, world_id, profile_id, 100)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(count.prepared().body()).unwrap()["input"]
                [1]["content"],
            recovery::FICTIONAL_SAMPLE
        );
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
        let draft = store
            .complete_input_count(count, claim, 200, evidence(37), 100)
            .await
            .unwrap();
        let prepared = store.prepare_counted_inference(draft, 100).await.unwrap();
        assert!(store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .is_err());
        let quote = store
            .review_counted_connection_test(prepared, 100)
            .await
            .unwrap();
        assert_eq!(quote.view().counted_input_tokens.as_deref(), Some("37"));
        assert!(quote.view().hold_revision.is_some());
        let approved = store
            .approve_connection_test(&uuid::Uuid::new_v4().to_string(), quote, 100)
            .await
            .unwrap();
        let prepared = approved.into_prepared();
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&generation_id, &route, 100)
            .await
            .unwrap();
        let parsed = crate::response_contract::parse_responses_response(br#"{"object":"response","status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"fictional"}]}],"usage":{"input_tokens":37,"output_tokens":3,"total_tokens":40}}"#);
        assert!(parsed.result.is_ok());
        store
            .record_native_response(&claim, 200, &parsed)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 2, 1));
        let old_status: String =
            sqlx::query_scalar("SELECT transport_status FROM executions WHERE id=?")
                .bind(&old_id)
                .fetch_one(&store.pool)
                .await
                .unwrap();
        assert_eq!(old_status, "Interrupted");
        let unknown: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM reservations WHERE execution_id=? AND state='Unknown'",
        )
        .bind(&old_id)
        .fetch_one(&store.pool)
        .await
        .unwrap();
        assert_eq!(unknown, 1);
        let active: bool = sqlx::query_scalar("SELECT active FROM native_connection_holds")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert!(!active);
        assert!(matches!(
            store
                .prepare_connection_test_count(&generation_id, world_id, profile_id, 100)
                .await,
            Err(Error::AlreadySent)
        ));
    }
    #[tokio::test]
    async fn count_claim_and_numeric_receipt_bind_the_same_payload_to_one_generation() {
        let (store, owner, route, activity) = exact_fixture().await;
        let request = test_request();
        let before = freeze(&store).await;
        let count = store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
        assert_eq!(freeze(&store).await, before);
        let count_body: serde_json::Value =
            serde_json::from_slice(count.prepared().body()).unwrap();
        let count_id = count.prepared().execution_id().to_owned();
        assert_ne!(count_id, request.execution_id);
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
            br#"{"object":"response.input_tokens","input_tokens":37}"#,
        )
        .unwrap();
        let counted = store
            .complete_input_count(count, claim, 200, evidence, 100)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        assert_eq!(
            store.execution_money_total(&count_id).await.unwrap(),
            Some(0)
        );
        let view = store
            .accounting_execution(&count_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(view.purpose, "InputTokenCount");
        assert_eq!(view.counted_input_tokens.as_deref(), Some("37"));
        assert!(view.reported_usage.is_none());
        let generation = store.prepare_counted_inference(counted, 100).await.unwrap();
        assert_eq!(generation.execution_id(), request.execution_id);
        let body: serde_json::Value = serde_json::from_slice(generation.body()).unwrap();
        assert_eq!(body["input"], count_body["input"]);
        assert_eq!(body["model"], count_body["model"]);
        assert_eq!(body["input"][1]["content"], request.input);
        assert_eq!(body["max_output_tokens"], 16);
        store
            .reserve_prepared_inference(&generation, 100)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 1));
        assert_eq!(
            store
                .claim_bound_dispatch(&count_id, &route, 100)
                .await
                .err(),
            Some(Error::AlreadySent)
        );
    }

    async fn claimed(
        store: &SqliteStore,
        owner: &InferenceOwner,
        route: &RouteSnapshot,
    ) -> (PreparedInputCount, DispatchClaim) {
        let count = store
            .prepare_input_count(&test_request(), owner, route, 100)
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
        let claim = store
            .claim_bound_dispatch(count.prepared().execution_id(), route, 100)
            .await
            .unwrap();
        (count, claim)
    }
    fn evidence(tokens: i64) -> InputCountEvidence {
        crate::input_token_count::parse_input_count(
            format!(r#"{{"object":"response.input_tokens","input_tokens":{tokens}}}"#).as_bytes(),
        )
        .unwrap()
    }
    #[tokio::test]
    async fn failed_count_receipt_rolls_back_all_new_facts_and_keeps_prior_headers() {
        let (store, owner, route, activity) = exact_fixture().await;
        let (count, claim) = claimed(&store, &owner, &route).await;
        let id = claim.execution_id().to_owned();
        store.record_native_headers(&claim, 200).await.unwrap();
        let before = freeze(&store).await;
        sqlx::raw_sql("CREATE TRIGGER fail_count BEFORE INSERT ON native_input_count_receipts BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&store.pool).await.unwrap();
        assert!(matches!(
            store
                .complete_input_count(count, claim, 200, evidence(37), 100)
                .await,
            Err(Error::Storage)
        ));
        assert_eq!(freeze(&store).await, before);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        let receipts:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM native_input_count_receipts),(SELECT count(*) FROM native_final_receipts),(SELECT count(*) FROM inference_evidence)").fetch_one(&store.pool).await.unwrap();
        assert_eq!(receipts, (0, 0, 0));
        assert_eq!(store.execution_money_total(&id).await.unwrap(), None);
    }
    #[tokio::test]
    async fn expired_changed_or_context_overflow_counts_never_reserve_generation() {
        for scenario in 0..3 {
            let (store, owner, route, activity) = exact_fixture().await;
            let (count, claim) = claimed(&store, &owner, &route).await;
            let counted = store
                .complete_input_count(
                    count,
                    claim,
                    200,
                    evidence(if scenario == 2 { 8192 } else { 37 }),
                    100,
                )
                .await
                .unwrap();
            let before = freeze(&store).await;
            if scenario == 1 {
                let mut connection = store
                    .catalog()
                    .await
                    .unwrap()
                    .connections
                    .into_iter()
                    .find(|c| c.url == route.base_url())
                    .unwrap();
                connection.name = "changed".into();
                store.save_connection(connection).await.unwrap();
            }
            let result = store
                .prepare_counted_inference(counted, if scenario == 0 { 120_100 } else { 100 })
                .await;
            assert!(matches!(
                result,
                Err(Error::StaleBudgetSnapshot | Error::InvalidInput)
            ));
            assert_eq!(freeze(&store).await, before);
            assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
            let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM executions")
                .fetch_one(&store.pool)
                .await
                .unwrap();
            assert_eq!(executions, 1);
        }
    }
    #[tokio::test]
    async fn final_candidate_refresh_keeps_the_counted_body_and_uses_latest_scope_revisions() {
        let (store, owner, route, activity) = exact_fixture().await;
        let (count, claim) = claimed(&store, &owner, &route).await;
        let counted = store
            .complete_input_count(count, claim, 200, evidence(37), 100)
            .await
            .unwrap();
        let mut generation = store.prepare_counted_inference(counted, 100).await.unwrap();
        let body = generation.body().to_vec();
        let (other, claim) = claimed(&store, &owner, &route).await;
        let _unused = store
            .complete_input_count(other, claim, 200, evidence(41), 100)
            .await
            .unwrap();
        assert_eq!(
            store.reserve_prepared_inference(&generation, 100).await,
            Err(Error::StaleBudgetSnapshot)
        );
        store
            .refresh_prepared_inference(&mut generation, 100)
            .await
            .unwrap();
        assert_eq!(generation.body(), body);
        store
            .reserve_prepared_inference(&generation, 100)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 2, 1));
    }
    #[tokio::test]
    async fn counted_payload_cannot_move_into_a_new_budget_period_during_refresh() {
        let (store, owner, route, _) = exact_fixture().await;
        let now = 86_399_990;
        let count = store
            .prepare_input_count(&test_request(), &owner, &route, now)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(count.prepared(), now)
            .await
            .unwrap();
        store
            .record_bound_send_intent(count.prepared(), now)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(count.prepared().execution_id(), &route, now)
            .await
            .unwrap();
        let counted = store
            .complete_input_count(count, claim, 200, evidence(37), now)
            .await
            .unwrap();
        let mut generation = store.prepare_counted_inference(counted, now).await.unwrap();
        for account in [IDS[1], IDS[3]] {
            let period = store.current_budget_period(account).await.unwrap();
            store
                .advance_budget_period(
                    &uuid::Uuid::new_v4().to_string(),
                    account,
                    period.revision,
                    mederium_domain::budget::PeriodWindow::new(86_400_000, 172_800_000).unwrap(),
                )
                .await
                .unwrap();
        }
        assert_eq!(
            store
                .refresh_prepared_inference(&mut generation, 86_400_010)
                .await,
            Err(Error::StaleBudgetSnapshot)
        );
    }
    struct NoIo;
    impl crate::network_observation::AddressResolver for NoIo {
        async fn resolve(
            &self,
            _: &str,
            _: u16,
        ) -> Result<Vec<std::net::SocketAddr>, crate::network_observation::ObservationFailure>
        {
            panic!("no DNS expected");
        }
    }
    impl crate::network_observation::NetworkSource for NoIo {
        async fn epoch(&self) -> Result<String, crate::network_observation::ObservationFailure> {
            panic!("no observation expected");
        }
        async fn observe(
            &self,
            _: &[std::net::SocketAddr],
            _: Option<u32>,
        ) -> Result<
            crate::network_observation::ObservedNetwork,
            crate::network_observation::ObservationFailure,
        > {
            panic!("no observation expected");
        }
    }
    struct Closed;
    impl crate::dispatch_permit::DispatchPermit for Closed {
        fn is_current(&self) -> bool {
            false
        }
        fn register_waker(&self, _: &std::task::Waker) {}
    }
    #[tokio::test]
    async fn counted_gateway_closed_admission_never_observes_dns_or_creates_generation() {
        use crate::{
            native_gateway::{GatewayFailure, NativeGateway},
            transport::TransportLimits,
        };
        let (store, owner, _, activity) = exact_fixture().await;
        let clock = || Ok(100);
        let gateway = NativeGateway::new(
            &store,
            &NoIo,
            &NoIo,
            &clock,
            TransportLimits {
                connect: std::time::Duration::from_secs(1),
                body_idle: std::time::Duration::from_secs(1),
                total: std::time::Duration::from_secs(3),
                max_body: 2048,
            },
        );
        let (_keepalive, cancel) = tokio::sync::watch::channel(false);
        let request = test_request();
        assert!(matches!(
            gateway
                .prepare_with_count(&request, &owner, &Closed, &Closed, cancel)
                .await,
            Err(GatewayFailure::Invalidated)
        ));
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_input_count_receipts")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        let generation: i64 = sqlx::query_scalar("SELECT count(*) FROM executions WHERE id=?")
            .bind(&request.execution_id)
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(generation, 0);
    }
    #[tokio::test]
    async fn auxiliary_count_budget_failure_is_distinct_from_an_unaffordable_generation() {
        use crate::{
            native_gateway::{GatewayFailure, NativeGateway},
            transport::TransportLimits,
        };
        let (store, owner, route, activity) = exact_fixture().await;
        for _ in 0..9 {
            let (count, claim) = claimed(&store, &owner, &route).await;
            let _unused = store
                .complete_input_count(count, claim, 200, evidence(37), 100)
                .await
                .unwrap();
        }
        let clock = || Ok(100);
        let gateway = NativeGateway::new(
            &store,
            &NoIo,
            &NoIo,
            &clock,
            TransportLimits {
                connect: std::time::Duration::from_secs(1),
                body_idle: std::time::Duration::from_secs(1),
                total: std::time::Duration::from_secs(3),
                max_body: 2048,
            },
        );
        let (_keepalive, cancel) = tokio::sync::watch::channel(false);
        assert!(matches!(
            gateway
                .prepare_with_count(&test_request(), &owner, &Closed, &Closed, cancel)
                .await,
            Err(GatewayFailure::InputCountUnavailable)
        ));
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 9, 0));
    }
    #[tokio::test]
    async fn cancelled_count_cannot_silently_create_another_attempt_for_the_same_generation() {
        let (store, owner, route, _) = exact_fixture().await;
        let request = test_request();
        let first = store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
        let second = store
            .prepare_input_count(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(first.prepared(), 100)
            .await
            .unwrap();
        store
            .cancel_bound_before_claim(first.prepared())
            .await
            .unwrap();
        let before = freeze(&store).await;
        assert_eq!(
            store
                .reserve_prepared_inference(second.prepared(), 100)
                .await,
            Err(Error::AlreadySent)
        );
        assert!(matches!(
            store
                .prepare_input_count(&request, &owner, &route, 100)
                .await,
            Err(Error::AlreadySent)
        ));
        assert_eq!(freeze(&store).await, before);
    }
    #[tokio::test]
    async fn usage_exceeding_the_counted_bound_keeps_known_fees_and_quarantines_the_contract() {
        let (store, owner, route, activity) = exact_fixture().await;
        let (count, claim) = claimed(&store, &owner, &route).await;
        let counted = store
            .complete_input_count(count, claim, 200, evidence(37), 100)
            .await
            .unwrap();
        let generation = store.prepare_counted_inference(counted, 100).await.unwrap();
        let profile = generation.snapshot.profile.id.clone();
        let connection = generation.snapshot.connection.id.clone();
        store
            .reserve_prepared_inference(&generation, 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(&generation, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(generation.execution_id(), &route, 100)
            .await
            .unwrap();
        let response=crate::response_contract::parse_responses_response(br#"{"status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":"fictional result"}]}],"usage":{"input_tokens":38,"output_tokens":3,"total_tokens":41}}"#);
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 2, 0));
        assert_eq!(
            store
                .execution_money_total(generation.execution_id())
                .await
                .unwrap(),
            Some(3)
        );
        assert!(store
            .connection_hold(&connection)
            .await
            .unwrap()
            .is_some_and(|hold| hold.active));
        assert!(matches!(
            store.load_validated_model_contract(&profile, 100).await,
            Err(Error::ModelTariffRejected)
        ));
    }

    #[tokio::test]
    async fn observed_method_matrix_requires_valid_output_usage_and_a_proven_bound() {
        use crate::response_contract::{ParsedResponse, ResultFailure, UsageEvidence};
        use mederium_domain::budget::TokenUsage;
        for (valid, has_usage, expected_tokens) in [
            (true, true, true),
            (true, false, false),
            (false, true, false),
        ] {
            let (store, owner, route, _) = exact_fixture().await;
            let (count, claim) = claimed(&store, &owner, &route).await;
            let counted = store
                .complete_input_count(count, claim, 200, evidence(37), 100)
                .await
                .unwrap();
            let generation = store.prepare_counted_inference(counted, 100).await.unwrap();
            store
                .reserve_prepared_inference(&generation, 100)
                .await
                .unwrap();
            store
                .record_bound_send_intent(&generation, 100)
                .await
                .unwrap();
            let claim = store
                .claim_bound_dispatch(generation.execution_id(), &route, 100)
                .await
                .unwrap();
            let response = ParsedResponse {
                reported_fee_nano_usd: None,
                result: if valid {
                    Ok(r#"{"wantsToSpeak":true,"speakingDesire":10,"reason":"bird","currentActivity":null}"#.into())
                } else {
                    Err(ResultFailure::PurposeContract)
                },
                usage: if has_usage {
                    UsageEvidence::Complete(TokenUsage::new(37, 3, None, None).unwrap())
                } else {
                    UsageEvidence::Missing
                },
                unsupported_billing: false,
                billing_rejection: Default::default(),
            };
            store
                .record_native_response(&claim, 200, &response)
                .await
                .unwrap();
            let methods = store.connection_methods().await.unwrap();
            assert_eq!(methods.len(), 1);
            assert_eq!(methods[0].requests, valid);
            assert_eq!(methods[0].tokens, expected_tokens);
        }
    }
}
