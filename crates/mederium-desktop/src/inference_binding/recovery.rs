//! A recovery quote cannot dispatch. Explicit approval atomically creates a
//! fresh reservation and a capability for that new execution only.
use super::*;
use crate::{
    budget_amounts::format_budget_amount,
    budget_definitions::{scope_name, unit_value},
};
use mederium_domain::budget::{BudgetScope, BudgetUnit};
pub(super) const FICTIONAL_SAMPLE: &str =
    "架空の接続確認です。青い鳥が庭を歩いています。短い一文で答えてください。";
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReservationView {
    pub scope: String,
    pub unit: String,
    pub amount: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryQuoteView {
    pub review_id: String,
    pub new_execution_id: String,
    pub previous_execution_id: Option<String>,
    pub connection_id: String,
    pub hold_revision: Option<i64>,
    pub profile_id: String,
    pub world_id: String,
    pub model_id: String,
    pub url: String,
    pub max_output: u32,
    pub sample: String,
    pub expires_at_ms: i64,
    pub additional_money: String,
    pub counted_input_tokens: Option<String>,
    pub reservations: Vec<RecoveryReservationView>,
}
pub struct RecoveryQuote {
    prepared: PreparedInference,
    view: RecoveryQuoteView,
    created_at_ms: i64,
}
impl RecoveryQuote {
    pub fn view(&self) -> &RecoveryQuoteView {
        &self.view
    }
}
pub struct ApprovedRecovery {
    prepared: PreparedInference,
}
impl ApprovedRecovery {
    pub fn execution_id(&self) -> &str {
        self.prepared.execution_id()
    }
    pub(crate) fn into_prepared(self) -> PreparedInference {
        self.prepared
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryReceipt {
    pub execution_id: String,
    pub replayed: bool,
}
pub(super) async fn held_revision_in(
    tx: &mut Transaction<'_, Sqlite>,
    connection: &str,
    expected: i64,
) -> Result<i64, Error> {
    let row: Option<(i64, bool)> =
        sqlx::query_as("SELECT revision,active FROM native_connection_holds WHERE connection_id=?")
            .bind(connection)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    if row != Some((expected, true)) {
        return Err(Error::Conflict);
    }
    Ok(expected)
}
pub(super) async fn check_approval_in(
    tx: &mut Transaction<'_, Sqlite>,
    frozen: &BindingSnapshot,
    now_ms: i64,
) -> Result<i64, Error> {
    if frozen.purpose != "ConnectionTest"
        || !matches!(frozen.owner, InferenceOwner::ConnectionTest { .. })
    {
        return Err(Error::GateClosed);
    }
    let expected = frozen.recovery_hold_revision.ok_or(Error::GateClosed)?;
    held_revision_in(tx, &frozen.connection.id, expected).await?;
    let row = sqlx::query("SELECT hold_revision,snapshot_json,expires_at_ms FROM native_connection_recoveries WHERE execution_id=? AND connection_id=?")
        .bind(&frozen.execution_id).bind(&frozen.connection.id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    if row.get::<i64, _>(0) != expected || now_ms >= row.get::<i64, _>(2) {
        return Err(Error::GateClosed);
    }
    let mut approved: BindingSnapshot =
        serde_json::from_str(&row.get::<String, _>(1)).map_err(|_| Error::Storage)?;
    approved.validated_at_ms = frozen.validated_at_ms;
    if !same_json(&approved, frozen)? {
        return Err(Error::Conflict);
    }
    Ok(expected)
}
async fn current_connection_facts_in(
    tx: &mut Transaction<'_, Sqlite>,
    frozen: &BindingSnapshot,
) -> Result<bool, Error> {
    let profile = profile_in(tx, &frozen.profile.id).await?;
    let connection = connection_in(tx, &frozen.connection.id).await?;
    let contract = sqlx::query("SELECT revision,spec_json FROM model_contract_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1")
        .bind(&profile.id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::Storage)?;
    let spec: ModelContractDto =
        serde_json::from_str(&contract.get::<String, _>(1)).map_err(|_| Error::Storage)?;
    let credential = match credential_revision_in(tx, &connection).await {
        Ok(revision) => revision,
        Err(Error::CredentialUnavailable | Error::GateClosed) => return Ok(false),
        Err(error) => return Err(error),
    };
    Ok(same_json(&profile, &frozen.profile)?
        && same_json(&connection, &frozen.connection)?
        && contract.get::<i64, _>(0) == frozen.contract_revision
        && same_json(&spec, &frozen.spec)?
        && consent_revision_in(tx, &connection.id).await? == frozen.consent_revision
        && credential == frozen.credential_revision)
}
impl SqliteStore {
    /// Fixed fictional sample only. This returns no dispatch capability.
    pub async fn review_connection_recovery(
        &self,
        world_id: &str,
        profile_id: &str,
        now_ms: i64,
    ) -> Result<RecoveryQuote, Error> {
        let quote = self
            .review_connection_test(world_id, profile_id, now_ms)
            .await?;
        if quote.prepared.snapshot.recovery_hold_revision.is_none() {
            return Err(Error::GateClosed);
        }
        Ok(quote)
    }
    pub async fn review_connection_test(
        &self,
        world_id: &str,
        profile_id: &str,
        now_ms: i64,
    ) -> Result<RecoveryQuote, Error> {
        WorldId::parse(world_id)?;
        ModelProfileId::parse(profile_id)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        clock_guard_in(&mut tx, now_ms).await?;
        Self::ensure_budget_stopped_in(&mut tx).await?;
        let loaded = Self::load_validated_model_contract_in(&mut tx, profile_id, now_ms).await?;
        let connection = connection_in(&mut tx, &loaded.contract.profile().connection_id).await?;
        let hold = sqlx::query("SELECT revision,execution_id FROM native_connection_holds WHERE connection_id=? AND active=1")
            .bind(&connection.id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let revision: Option<i64> = hold.as_ref().map(|row| row.get(0));
        let route = Self::approved_route_in(&mut tx, &connection.id, connection.revision).await?;
        let max_output = loaded.contract.profile().max_output.min(1024);
        tx.commit().await.map_err(storage)?;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world_id.into(),
            profile_id: profile_id.into(),
        };
        let request = Request {
            execution_id: uuid::Uuid::new_v4().to_string(),
            purpose: Purpose::ConnectionTest,
            input: FICTIONAL_SAMPLE.into(),
            max_output,
        };
        let prepared = self
            .prepare_inference_inner(&request, &owner, &route, now_ms, revision, false)
            .await?;
        self.connection_test_quote(prepared, now_ms).await
    }
    pub async fn prepare_connection_test_count(
        &self,
        generation_id: &str,
        world_id: &str,
        profile_id: &str,
        now_ms: i64,
    ) -> Result<PreparedInputCount, Error> {
        ConnectionId::parse(generation_id)?;
        WorldId::parse(world_id)?;
        ModelProfileId::parse(profile_id)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        clock_guard_in(&mut tx, now_ms).await?;
        Self::ensure_budget_stopped_in(&mut tx).await?;
        let loaded = Self::load_validated_model_contract_in(&mut tx, profile_id, now_ms).await?;
        let connection = connection_in(&mut tx, &loaded.contract.profile().connection_id).await?;
        let hold: Option<i64> = sqlx::query_scalar(
            "SELECT revision FROM native_connection_holds WHERE connection_id=? AND active=1",
        )
        .bind(&connection.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let route = Self::approved_route_in(&mut tx, &connection.id, connection.revision).await?;
        let max_output = loaded.contract.profile().max_output.min(1024);
        tx.commit().await.map_err(storage)?;
        self.prepare_input_count_inner(
            &Request {
                execution_id: generation_id.into(),
                purpose: Purpose::ConnectionTest,
                input: FICTIONAL_SAMPLE.into(),
                max_output,
            },
            &InferenceOwner::ConnectionTest {
                world_id: world_id.into(),
                profile_id: profile_id.into(),
            },
            &route,
            now_ms,
            hold,
        )
        .await
    }
    pub async fn review_counted_connection_test(
        &self,
        prepared: PreparedInference,
        now_ms: i64,
    ) -> Result<RecoveryQuote, Error> {
        if prepared.snapshot.purpose != "ConnectionTest"
            || !matches!(
                prepared.snapshot.owner,
                InferenceOwner::ConnectionTest { .. }
            )
            || prepared.snapshot.count_execution.is_none()
            || prepared.counted_estimate.is_none()
        {
            return Err(Error::GateClosed);
        }
        self.connection_test_quote(prepared, now_ms).await
    }
    async fn connection_test_quote(
        &self,
        prepared: PreparedInference,
        now_ms: i64,
    ) -> Result<RecoveryQuote, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        check_frozen_facts_inner(&mut tx, &prepared.snapshot, now_ms, true).await?;
        let previous_execution_id: Option<String> = sqlx::query_scalar(
            "SELECT execution_id FROM native_connection_holds WHERE connection_id=? AND active=1",
        )
        .bind(&prepared.snapshot.connection.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let spec = &prepared.snapshot.spec;
        let price_expiry = match &spec.pricing {
            crate::model_contract::PricingDto::VerifiedNoCharge { evidence }
            | crate::model_contract::PricingDto::FixedRequest { evidence, .. }
            | crate::model_contract::PricingDto::Tokens { evidence, .. } => evidence.expires_at_ms,
            crate::model_contract::PricingDto::Unknown => return Err(Error::GateClosed),
        };
        let mut expires_at_ms = now_ms
            .checked_add(120_000)
            .ok_or(Error::Overflow)?
            .min(spec.capabilities.expires_at_ms)
            .min(spec.estimation.evidence.expires_at_ms)
            .min(price_expiry);
        if let Some(count) = &prepared.snapshot.count_execution {
            let completed: i64 = sqlx::query_scalar("SELECT completed_at_ms FROM native_input_count_receipts WHERE count_execution_id=? AND generation_execution_id=?").bind(count).bind(&prepared.snapshot.execution_id).fetch_one(&mut *tx).await.map_err(storage)?;
            expires_at_ms =
                expires_at_ms.min(completed.checked_add(120_000).ok_or(Error::Overflow)?);
        }
        tx.commit().await.map_err(storage)?;
        let mut reservations = vec![];
        for entry in &prepared.plan {
            let unit: String = sqlx::query_scalar(
                "SELECT unit FROM budget_account_definitions WHERE account_id=?",
            )
            .bind(&entry.account_id)
            .fetch_one(&self.pool)
            .await
            .map_err(storage)?;
            reservations.push(RecoveryReservationView {
                scope: scope_name(entry.scope).into(),
                amount: format_budget_amount(unit_value(&unit)?, entry.amount),
                unit,
            });
        }
        let additional_money = format_budget_amount(
            BudgetUnit::MoneyNanoUsd,
            prepared
                .plan
                .iter()
                .find(|entry| entry.scope == BudgetScope::AppDaily)
                .ok_or(Error::InvariantViolation)?
                .amount,
        );
        let view = RecoveryQuoteView {
            review_id: uuid::Uuid::new_v4().to_string(),
            new_execution_id: prepared.snapshot.execution_id.clone(),
            previous_execution_id,
            connection_id: prepared.snapshot.connection.id.clone(),
            profile_id: prepared.snapshot.profile.id.clone(),
            world_id: prepared.snapshot.world_id.clone(),
            model_id: prepared.snapshot.profile.model_id.clone(),
            url: prepared.snapshot.connection.url.clone(),
            max_output: prepared.snapshot.max_output,
            sample: FICTIONAL_SAMPLE.into(),
            hold_revision: prepared.snapshot.recovery_hold_revision,
            expires_at_ms,
            additional_money,
            counted_input_tokens: prepared
                .counted_estimate
                .as_ref()
                .map(|estimate| estimate.input_tokens.to_string()),
            reservations,
        };
        Ok(RecoveryQuote {
            prepared,
            view,
            created_at_ms: now_ms,
        })
    }
    /// Called only after the UI explicitly accepts the additional reservation.
    /// No HTTP or OS key access happens in this transaction.
    pub async fn approve_connection_recovery(
        &self,
        command_id: &str,
        quote: RecoveryQuote,
        now_ms: i64,
    ) -> Result<ApprovedRecovery, Error> {
        if quote.prepared.snapshot.recovery_hold_revision.is_none() {
            return Err(Error::GateClosed);
        }
        self.approve_connection_test(command_id, quote, now_ms)
            .await
    }
    pub async fn approve_connection_test(
        &self,
        command_id: &str,
        quote: RecoveryQuote,
        now_ms: i64,
    ) -> Result<ApprovedRecovery, Error> {
        ConnectionId::parse(command_id)?;
        if now_ms < quote.created_at_ms || now_ms >= quote.view.expires_at_ms {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_connection_recoveries WHERE command_id=? OR review_id=? UNION ALL SELECT 1 FROM native_connection_test_approvals WHERE command_id=? OR review_id=?)").bind(command_id).bind(&quote.view.review_id).bind(command_id).bind(&quote.view.review_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if exists {
            return Err(Error::Conflict);
        }
        let snapshot =
            serde_json::to_string(&quote.prepared.snapshot).map_err(|_| Error::Storage)?;
        if let Some(hold_revision) = quote.prepared.snapshot.recovery_hold_revision {
            sqlx::query("INSERT INTO native_connection_recoveries VALUES(?,?,?,?,?,?,?)")
                .bind(command_id)
                .bind(&quote.view.review_id)
                .bind(&quote.view.new_execution_id)
                .bind(&quote.view.connection_id)
                .bind(hold_revision)
                .bind(snapshot)
                .bind(quote.view.expires_at_ms)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        } else {
            sqlx::query("INSERT INTO native_connection_test_approvals VALUES(?,?,?,?,?,?)")
                .bind(command_id)
                .bind(&quote.view.review_id)
                .bind(&quote.view.new_execution_id)
                .bind(&quote.view.connection_id)
                .bind(snapshot)
                .bind(quote.view.expires_at_ms)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        Self::reserve_prepared_inference_in(&mut tx, &quote.prepared, now_ms).await?;
        tx.commit().await.map_err(storage)?;
        Ok(ApprovedRecovery {
            prepared: quote.prepared,
        })
    }
    /// Metadata replay must never return another HTTP capability.
    pub async fn connection_recovery_receipt(
        &self,
        command_id: &str,
        review_id: &str,
    ) -> Result<Option<RecoveryReceipt>, Error> {
        ConnectionId::parse(command_id)?;
        ConnectionId::parse(review_id)?;
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT review_id,execution_id FROM native_connection_recoveries WHERE command_id=? UNION ALL SELECT review_id,execution_id FROM native_connection_test_approvals WHERE command_id=?",
        )
        .bind(command_id)
        .bind(command_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        match row {
            None => Ok(None),
            Some((review, execution_id)) if review == review_id => Ok(Some(RecoveryReceipt {
                execution_id,
                replayed: true,
            })),
            Some(_) => Err(Error::Conflict),
        }
    }
    pub(crate) async fn resolve_connection_recovery_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution_id: &str,
    ) -> Result<(), Error> {
        let row: Option<(String,i64,String)> = sqlx::query_as("SELECT connection_id,hold_revision,snapshot_json FROM native_connection_recoveries WHERE execution_id=?")
            .bind(execution_id).fetch_optional(&mut **tx).await.map_err(storage)?;
        if let Some((connection, revision, snapshot)) = row {
            let frozen: BindingSnapshot =
                serde_json::from_str(&snapshot).map_err(|_| Error::Storage)?;
            let resolved = if current_connection_facts_in(tx, &frozen).await? {
                sqlx::query("UPDATE native_connection_holds SET active=0,revision=revision+1 WHERE connection_id=? AND revision=? AND active=1")
                    .bind(connection).bind(revision).execute(&mut **tx).await.map_err(storage)?.rows_affected() == 1
            } else {
                false
            };
            sqlx::query("INSERT INTO native_connection_recovery_results VALUES(?,?)")
                .bind(execution_id)
                .bind(resolved)
                .execute(&mut **tx)
                .await
                .map_err(storage)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate as mederium_desktop;
    include!("../../tests/support/inference_fixture.rs");
    use crate::{
        response_contract::parse_chat_response,
        transport::{RequestEvidence, TransportError, TransportFailure},
    };
    #[tokio::test]
    async fn ordinary_approval_failure_rolls_back_receipt_binding_and_every_reservation() {
        let (store, world, profile, _, _, _, activity) = binding_fixture().await;
        let before = freeze(&store).await;
        let quote = store
            .review_connection_test(&world, &profile, 100)
            .await
            .unwrap();
        assert!(matches!(
            store
                .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 100)
                .await,
            Err(Error::GateClosed)
        ));
        let quote = store
            .review_connection_test(&world, &profile, 100)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_normal_scope BEFORE INSERT ON reservations WHEN NEW.account_id='00000000-0000-4000-8000-000000000005' BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.pool).await.unwrap();
        assert!(matches!(
            store
                .approve_connection_test(&uuid::Uuid::new_v4().to_string(), quote, 100)
                .await,
            Err(Error::Storage)
        ));
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM native_connection_test_approvals")
                .fetch_one(&store.pool)
                .await
                .unwrap();
        assert_eq!(count, 0);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_execution_bindings")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
        for account in before {
            assert_eq!(
                store.balance(&account.account_id).await.unwrap(),
                (10, 0, 0)
            );
        }
    }
    async fn failed_fixture() -> (
        SqliteStore,
        String,
        String,
        String,
        String,
        String,
        RouteSnapshot,
    ) {
        let (store, world, profile_id, profile, _, route, activity) = binding_fixture().await;
        let before = freeze(&store).await;
        for account in before {
            assert_eq!(
                store.balance(&account.account_id).await.unwrap(),
                (10, 0, 0)
            );
        }
        let request = test_request();
        let owner = InferenceOwner::ConnectionTest {
            world_id: world.clone(),
            profile_id: profile_id.clone(),
        };
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        store
            .record_native_failure(
                &claim,
                &TransportError {
                    kind: TransportFailure::Connect,
                    evidence: RequestEvidence::Unknown,
                },
            )
            .await
            .unwrap();
        (
            store,
            world,
            profile_id,
            profile.connection_id,
            activity,
            request.execution_id,
            route,
        )
    }
    #[tokio::test]
    async fn successful_recovery_clears_only_connection_hold_and_preserves_the_old_unknown() {
        let (store, world, profile, connection, activity, old_id, route) = failed_fixture().await;
        let quote = store
            .review_connection_recovery(&world, &profile, 100)
            .await
            .unwrap();
        let review = quote.view().review_id.clone();
        let command = uuid::Uuid::new_v4().to_string();
        let approved = store
            .approve_connection_recovery(&command, quote, 100)
            .await
            .unwrap();
        let receipt = store
            .connection_recovery_receipt(&command, &review)
            .await
            .unwrap()
            .unwrap();
        assert!(receipt.replayed);
        assert_eq!(receipt.execution_id, approved.execution_id());
        let prepared = approved.prepared;
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(prepared.execution_id(), &route, 100)
            .await
            .unwrap();
        let response = parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        store.recover().await.unwrap();
        let hold = store.connection_hold(&connection).await.unwrap().unwrap();
        assert!(!hold.active);
        assert_eq!(hold.revision, 2);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 1));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 3, 3));
        }
        assert_eq!(store.execution_money_total(&old_id).await.unwrap(), None);
        assert_eq!(
            store
                .execution_money_total(prepared.execution_id())
                .await
                .unwrap(),
            Some(3)
        );
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id: profile,
        };
        store
            .prepare_approved_inference(&test_request(), &owner, 100)
            .await
            .unwrap();
    }
    #[tokio::test]
    async fn expired_or_reconfigured_quote_creates_neither_approval_nor_reservation() {
        let (store, world, profile, _, activity, _, _) = failed_fixture().await;
        let quote = store
            .review_connection_recovery(&world, &profile, 100)
            .await
            .unwrap();
        assert!(matches!(
            store
                .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 1000)
                .await,
            Err(Error::GateClosed)
        ));
        let quote = store
            .review_connection_recovery(&world, &profile, 100)
            .await
            .unwrap();
        let mut setting = store.catalog().await.unwrap().profiles.remove(0);
        setting.model_id = "changed after review".into();
        store.save_profile(setting).await.unwrap();
        assert!(matches!(
            store
                .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 100)
                .await,
            Err(Error::StaleBudgetSnapshot)
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_connection_recoveries")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
        }
    }
    #[tokio::test]
    async fn failed_last_scope_rolls_back_approval_binding_and_all_new_holds() {
        let (store, world, profile, _, activity, _, _) = failed_fixture().await;
        let quote = store
            .review_connection_recovery(&world, &profile, 100)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_recovery_scope BEFORE INSERT ON reservations WHEN NEW.account_id='00000000-0000-4000-8000-000000000005' BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.pool).await.unwrap();
        assert!(matches!(
            store
                .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 100)
                .await,
            Err(Error::Storage)
        ));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_connection_recoveries")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM native_execution_bindings")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 0, 3));
        }
    }
    #[tokio::test]
    async fn response_from_an_older_configuration_settles_but_does_not_clear_the_hold() {
        let (store, world, profile, connection, activity, _, route) = failed_fixture().await;
        let quote = store
            .review_connection_recovery(&world, &profile, 100)
            .await
            .unwrap();
        let approved = store
            .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 100)
            .await
            .unwrap();
        let prepared = approved.prepared;
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(prepared.execution_id(), &route, 100)
            .await
            .unwrap();
        store.record_native_headers(&claim, 200).await.unwrap();
        let mut profile = store.catalog().await.unwrap().profiles.remove(0);
        profile.model_id = "edited while body was pending".into();
        store.save_profile(profile).await.unwrap();
        let response = parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        let hold = store.connection_hold(&connection).await.unwrap().unwrap();
        assert!(hold.active);
        assert_eq!(hold.revision, 1);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 1));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 3, 3));
        }
    }
    #[tokio::test]
    async fn failed_recovery_result_write_keeps_hold_and_durable_header_then_db_only_retry_is_atomic(
    ) {
        let (store, world, profile, connection, activity, _, route) = failed_fixture().await;
        let quote = store
            .review_connection_recovery(&world, &profile, 100)
            .await
            .unwrap();
        let approved = store
            .approve_connection_recovery(&uuid::Uuid::new_v4().to_string(), quote, 100)
            .await
            .unwrap();
        let prepared = approved.prepared;
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(prepared.execution_id(), &route, 100)
            .await
            .unwrap();
        store.record_native_headers(&claim, 200).await.unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_recovery_result BEFORE INSERT ON native_connection_recovery_results BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.pool).await.unwrap();
        let response = parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        assert_eq!(
            store.record_native_response(&claim, 200, &response).await,
            Err(Error::Storage)
        );
        let hold = store.connection_hold(&connection).await.unwrap().unwrap();
        assert!(hold.active);
        assert_eq!(hold.revision, 1);
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 1));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 0, 6));
        }
        assert_eq!(
            store
                .execution_money_total(prepared.execution_id())
                .await
                .unwrap(),
            None
        );
        sqlx::raw_sql("DROP TRIGGER fail_recovery_result")
            .execute(&store.pool)
            .await
            .unwrap();
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        assert!(
            !store
                .connection_hold(&connection)
                .await
                .unwrap()
                .unwrap()
                .active
        );
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 3, 3));
        }
        assert_eq!(
            store
                .execution_money_total(prepared.execution_id())
                .await
                .unwrap(),
            Some(3)
        );
    }
}
