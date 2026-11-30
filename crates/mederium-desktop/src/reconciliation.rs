//! Human-attested numeric accounting facts, independent from response recovery.
use crate::{
    budget_amounts::{format_budget_amount, parse_budget_amount},
    dispatch_permit::DispatchPermit,
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{BudgetUnit, Pricing},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProofSource {
    ProviderUsage,
    BillingRecord,
    ConfirmedNoRequest,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconciliationInput {
    pub execution_id: String,
    pub expected_revision: i64,
    pub source: ProofSource,
    pub requests: Option<String>,
    pub tokens: Option<String>,
    pub money: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountingAccountView {
    pub scope: String,
    pub unit: String,
    pub state: String,
    pub reserved: String,
    pub held: String,
    pub accounted: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountingExecutionView {
    pub fee: FeeView,
    pub actor_name: String,
    pub purpose: String,
    pub reported_usage: Option<ReportedUsageView>,
    pub counted_input_tokens: Option<String>,
    pub execution_id: String,
    pub revision: i64,
    pub result_status: String,
    pub usage_status: String,
    pub accounts: Vec<AccountingAccountView>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeView {
    pub source: String,
    pub amount: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedUsageView {
    pub input: String,
    pub output: String,
    pub total: String,
    pub cached_input: Option<String>,
    pub reasoning_output: Option<String>,
}
async fn reported_usage_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
) -> Result<Option<ReportedUsageView>, Error> {
    let raw:Option<String>=sqlx::query_scalar("SELECT evidence_json FROM inference_evidence WHERE execution_id=? AND json_extract(evidence_json,'$.usage')='complete' ORDER BY revision DESC LIMIT 1").bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
    let Some(raw) = raw else { return Ok(None) };
    let value: serde_json::Value = serde_json::from_str(&raw).map_err(|_| Error::Storage)?;
    let counter = |name: &str| -> Result<i64, Error> {
        value[name]
            .as_i64()
            .filter(|n| *n >= 0)
            .ok_or(Error::Storage)
    };
    let optional = |name: &str| -> Result<Option<String>, Error> {
        if value[name].is_null() {
            Ok(None)
        } else {
            Ok(Some(counter(name)?.to_string()))
        }
    };
    let input = counter("input")?;
    let output = counter("output")?;
    Ok(Some(ReportedUsageView {
        input: input.to_string(),
        output: output.to_string(),
        total: input
            .checked_add(output)
            .ok_or(Error::Overflow)?
            .to_string(),
        cached_input: optional("cachedInput")?,
        reasoning_output: optional("reasoningOutput")?,
    }))
}
async fn revision_in(tx: &mut Transaction<'_, Sqlite>, execution: &str) -> Result<i64, Error> {
    sqlx::query_scalar("SELECT max(v) FROM (SELECT COALESCE(max(revision),0) v FROM inference_evidence WHERE execution_id=? UNION ALL SELECT COALESCE(max(settlement_revision),0) FROM reservations WHERE execution_id=?)")
        .bind(execution).bind(execution).fetch_one(&mut **tx).await.map_err(storage)
}
impl SqliteStore {
    /// Bounded newest-first management list; includes recently settled records
    /// so that a later invoice correction can be entered without a resend.
    pub async fn accounting_executions(&self) -> Result<Vec<AccountingExecutionView>, Error> {
        self.accounting_executions_for(None).await
    }
    pub async fn accounting_execution(
        &self,
        execution: &str,
    ) -> Result<Option<AccountingExecutionView>, Error> {
        uuid::Uuid::parse_str(execution).map_err(|_| Error::InvalidInput)?;
        Ok(self.accounting_executions_for(Some(execution)).await?.pop())
    }
    async fn accounting_executions_for(
        &self,
        execution: Option<&str>,
    ) -> Result<Vec<AccountingExecutionView>, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let rows=sqlx::query("SELECT e.id,e.result_status,e.usage_status,CASE WHEN json_extract(b.snapshot_json,'$.count_for') IS NOT NULL THEN 'InputTokenCount' ELSE json_extract(b.snapshot_json,'$.purpose') END,COALESCE(json_extract(a.data,'$.name'),CASE WHEN json_extract(b.snapshot_json,'$.owner.kind')='ConnectionTest' THEN '接続確認' ELSE '以前の住人' END) FROM executions e JOIN native_execution_bindings b ON b.execution_id=e.id LEFT JOIN agents a ON a.id=json_extract(b.snapshot_json,'$.owner.agentId') WHERE (? IS NULL OR e.id=?) AND e.transport_status IN ('SendIntentRecorded','Interrupted','Responded') ORDER BY EXISTS(SELECT 1 FROM reservations r WHERE r.execution_id=e.id AND r.state IN ('Held','Unknown')) DESC,b.rowid DESC LIMIT 100").bind(execution).bind(execution).fetch_all(&mut *tx).await.map_err(storage)?;
        let mut views = Vec::new();
        for row in rows {
            let execution: String = row.get(0);
            let accounts=sqlx::query("SELECT d.scope,d.unit,r.state,r.reserved_amount,r.held_remaining,r.accounted_total FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.execution_id=? ORDER BY d.scope").bind(&execution).fetch_all(&mut *tx).await.map_err(storage)?;
            let mut values = Vec::new();
            for a in accounts {
                let unit: String = a.get(1);
                let parsed = crate::budget_definitions::unit_value(&unit)?;
                values.push(AccountingAccountView {
                    scope: a.get(0),
                    unit,
                    state: a.get(2),
                    reserved: format_budget_amount(parsed, a.get(3)),
                    held: format_budget_amount(parsed, a.get(4)),
                    accounted: format_budget_amount(parsed, a.get(5)),
                });
            }
            let fee:Option<(String,Option<i64>)>=sqlx::query_as("SELECT source,amount_nano_usd FROM fee_facts WHERE execution_id=? ORDER BY revision DESC LIMIT 1").bind(&execution).fetch_optional(&mut *tx).await.map_err(storage)?;
            let fee = fee
                .map(|(source, amount)| FeeView {
                    source,
                    amount: amount.map(|v| format_budget_amount(BudgetUnit::MoneyNanoUsd, v)),
                })
                .unwrap_or(FeeView {
                    source: "Unknown".into(),
                    amount: None,
                });
            views.push(AccountingExecutionView {
                fee,
                actor_name: row.get(4),
                purpose: row.get(3),
                reported_usage: reported_usage_in(&mut tx, &execution).await?,
                counted_input_tokens: sqlx::query_scalar::<_,i64>("SELECT input_tokens FROM native_input_count_receipts WHERE count_execution_id=? OR generation_execution_id=?").bind(&execution).bind(&execution).fetch_optional(&mut *tx).await.map_err(storage)?.map(|n| n.to_string()),
                revision: revision_in(&mut tx, &execution).await?,
                execution_id: execution,
                result_status: row.get(1),
                usage_status: row.get(2),
                accounts: values,
            });
        }
        tx.commit().await.map_err(storage)?;
        Ok(views)
    }
    /// No HTTP, result text, memory update, hold clearing or dispatch capability.
    /// The driver owns the exclusive stopped-operation lease until commit.
    pub async fn reconcile_execution(
        &self,
        command: &str,
        input: &ReconciliationInput,
        permit: &impl DispatchPermit,
    ) -> Result<(), Error> {
        uuid::Uuid::parse_str(command).map_err(|_| Error::InvalidInput)?;
        uuid::Uuid::parse_str(&input.execution_id).map_err(|_| Error::InvalidInput)?;
        if input.expected_revision < 0 || !permit.is_current() {
            return Err(Error::GateClosed);
        }
        let parse =
            |u, v: &Option<String>| v.as_ref().map(|v| parse_budget_amount(u, v)).transpose();
        let requests = parse(BudgetUnit::Requests, &input.requests)?;
        let tokens = parse(BudgetUnit::Tokens, &input.tokens)?;
        let money = parse(BudgetUnit::MoneyNanoUsd, &input.money)?;
        if requests.is_some_and(|n| n > 1)
            || (requests.is_none() && tokens.is_none() && money.is_none())
        {
            return Err(Error::InvalidInput);
        }
        if input.source == ProofSource::ProviderUsage && money.is_some() {
            return Err(Error::InvalidInput);
        }
        if input.source == ProofSource::ConfirmedNoRequest
            && (requests != Some(0) || tokens != Some(0) || money != Some(0))
        {
            return Err(Error::InvalidInput);
        }
        if requests == Some(0)
            && (input.source != ProofSource::ConfirmedNoRequest
                || tokens != Some(0)
                || money != Some(0))
        {
            return Err(Error::InvalidInput);
        }
        let serialized = serde_json::to_string(input).map_err(|_| Error::InvalidInput)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior:Option<String>=sqlx::query_scalar("SELECT json_extract(evidence_json,'$.input') FROM inference_evidence WHERE json_extract(evidence_json,'$.manualCommandId')=?").bind(command).fetch_optional(&mut *tx).await.map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == serialized {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let stopped:bool=sqlx::query_scalar("SELECT lifecycle IN ('Stopped','Paused') AND run_intent=0 FROM checkpoint WHERE singleton=1").fetch_one(&mut *tx).await.map_err(storage)?;
        if !stopped {
            return Err(Error::Conflict);
        }
        let pricing = Self::frozen_execution_pricing_in(&mut tx, &input.execution_id).await?;
        let status: String =
            sqlx::query_scalar("SELECT transport_status FROM executions WHERE id=?")
                .bind(&input.execution_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if !matches!(
            status.as_str(),
            "SendIntentRecorded" | "Interrupted" | "Responded"
        ) {
            return Err(Error::Conflict);
        }
        let current = revision_in(&mut tx, &input.execution_id).await?;
        if current != input.expected_revision {
            return Err(Error::Conflict);
        }
        let revision = current.checked_add(1).ok_or(Error::Overflow)?;
        let verified:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_header_receipts WHERE execution_id=?) OR EXISTS(SELECT 1 FROM inference_evidence WHERE execution_id=? AND json_extract(evidence_json,'$.transportConfirmed')=1) OR EXISTS(SELECT 1 FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.execution_id=? AND d.unit='requests' AND r.accounted_total>0)").bind(&input.execution_id).bind(&input.execution_id).bind(&input.execution_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if requests == Some(0) && (verified || status == "Responded") {
            return Err(Error::Conflict);
        }
        let prior_money:Option<i64>=sqlx::query_scalar("SELECT target FROM execution_money_entries WHERE execution_id=? ORDER BY revision DESC LIMIT 1").bind(&input.execution_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let prior_request:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM inference_evidence WHERE execution_id=? AND json_extract(evidence_json,'$.manualRequests')=1)").bind(&input.execution_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if requests == Some(0) && prior_request {
            return Err(Error::Conflict);
        }
        let rejected = match (pricing, money.or(prior_money)) {
            (Pricing::VerifiedNoCharge, Some(n)) => n != 0,
            (Pricing::FixedRequest(price), Some(n))
                if verified || prior_request || requests == Some(1) =>
            {
                n != price
            }
            _ => false,
        };
        let evidence=serde_json::json!({"manualCommandId":command,"input":serialized,"manualRequests":requests,"manualTariffRejected":rejected}).to_string();
        sqlx::query("INSERT INTO inference_evidence VALUES(?,?,?)")
            .bind(&input.execution_id)
            .bind(revision)
            .bind(evidence)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        if let Some(target) = money {
            let previous:Option<i64>=sqlx::query_scalar("SELECT target FROM execution_money_entries WHERE execution_id=? ORDER BY revision DESC LIMIT 1").bind(&input.execution_id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let delta = target
                .checked_sub(previous.unwrap_or(0))
                .ok_or(Error::Overflow)?;
            sqlx::query("INSERT INTO execution_money_entries VALUES(?,?,?,?)")
                .bind(&input.execution_id)
                .bind(revision)
                .bind(target)
                .bind(delta)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        if let Some(amount) = money {
            Self::record_fee_fact_in(
                &mut tx,
                &input.execution_id,
                revision,
                crate::fee_facts::FeeObservation {
                    pricing,
                    money: Some(amount),
                    transport_confirmed: true,
                    unsupported_billing: false,
                    api_reported: false,
                },
            )
            .await?;
            sqlx::query("UPDATE fee_facts SET source='Calculated',reason='ExplicitManualReconciliation' WHERE execution_id=? AND revision=?").bind(&input.execution_id).bind(revision).execute(&mut *tx).await.map_err(storage)?;
        }
        let accounts=sqlx::query("SELECT r.account_id,d.unit,d.scope FROM reservations r JOIN budget_account_definitions d ON d.account_id=r.account_id WHERE r.execution_id=?").bind(&input.execution_id).fetch_all(&mut *tx).await.map_err(storage)?;
        let scopes: std::collections::BTreeSet<String> =
            accounts.iter().map(|r| r.get(2)).collect();
        let uncapped:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_execution_bindings WHERE execution_id=? AND json_extract(snapshot_json,'$.money_policy.mode')='Uncapped')").bind(&input.execution_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if (accounts.len() != 5 || scopes.len() != 5)
            && !(uncapped && accounts.len() == 1 && scopes.contains("activity"))
        {
            return Err(Error::GateClosed);
        }
        for account in accounts {
            let id: String = account.get(0);
            let unit: String = account.get(1);
            let target = match unit.as_str() {
                "money" => money,
                "tokens" => tokens,
                "requests" => requests,
                _ => return Err(Error::Storage),
            };
            if let Some(target) = target {
                Self::settle_in(&mut tx, &input.execution_id, &id, revision, target).await?;
            }
        }
        if rejected {
            Self::hold_connection_in(
                &mut tx,
                &input.execution_id,
                crate::connection_holds::HoldReason::SecurityRejected,
            )
            .await?;
        }
        let unknown:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reservations WHERE execution_id=? AND state IN ('Held','Unknown'))").bind(&input.execution_id).fetch_one(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE executions SET usage_status=? WHERE id=?")
            .bind(if unknown { "Partial" } else { "Complete" })
            .bind(&input.execution_id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        if !permit.is_current() {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)
    }
}
#[cfg(test)]
mod tests {
    use crate as mederium_desktop;
    include!("../tests/support/inference_fixture.rs");
    use super::*;
    struct AlwaysPermit;
    #[tokio::test]
    async fn provider_token_report_is_exact_metadata_independent_from_request_accounts() {
        let (store, world, profile_id, _, _, route, _) = binding_fixture().await;
        let request = test_request();
        let prepared = store
            .prepare_inference(
                &request,
                &InferenceOwner::ConnectionTest {
                    world_id: world,
                    profile_id,
                },
                &route,
                100,
            )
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
        let response = crate::response_contract::parse_chat_response(
            br#"{"choices":[],"usage":{"prompt_tokens":9007199254740993,"completion_tokens":2}}"#,
        );
        store
            .record_bound_inference_evidence(&request.execution_id, 1, &response, true)
            .await
            .unwrap();
        let view = store
            .accounting_execution(&request.execution_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(view.purpose, "ConnectionTest");
        let usage = view.reported_usage.unwrap();
        assert_eq!(usage.input, "9007199254740993");
        assert_eq!(usage.output, "2");
        assert_eq!(usage.total, "9007199254740995");
    }
    #[tokio::test]
    async fn lookup_reads_a_specific_native_execution_and_rejects_non_uuid_input() {
        let (store, world, profile_id, _, _, route, _) = binding_fixture().await;
        let request = test_request();
        let prepared = store
            .prepare_inference(
                &request,
                &InferenceOwner::ConnectionTest {
                    world_id: world,
                    profile_id,
                },
                &route,
                100,
            )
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
        let view = store
            .accounting_execution(&request.execution_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(view.execution_id, request.execution_id);
        assert_eq!(view.accounts.len(), 5);
        assert!(store
            .accounting_execution(&uuid::Uuid::new_v4().to_string())
            .await
            .unwrap()
            .is_none());
        assert!(matches!(
            store.accounting_execution("not-an-id").await,
            Err(Error::InvalidInput)
        ));
    }
    impl DispatchPermit for AlwaysPermit {
        fn is_current(&self) -> bool {
            true
        }
        fn register_waker(&self, _: &std::task::Waker) {}
    }
    #[tokio::test]
    async fn confirmed_no_request_releases_only_this_execution_without_restoring_a_result() {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let request = test_request();
        let prepared = store
            .prepare_inference(
                &request,
                &InferenceOwner::ConnectionTest {
                    world_id: world,
                    profile_id,
                },
                &route,
                100,
            )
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
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        store
            .record_bound_inference_evidence(
                &request.execution_id,
                1,
                &crate::response_contract::parse_chat_response(b"{}"),
                false,
            )
            .await
            .unwrap();
        let input = ReconciliationInput {
            execution_id: request.execution_id.clone(),
            expected_revision: 1,
            source: ProofSource::ConfirmedNoRequest,
            requests: Some("0".into()),
            tokens: Some("0".into()),
            money: Some("0".into()),
        };
        store
            .reconcile_execution(&uuid::Uuid::new_v4().to_string(), &input, &AlwaysPermit)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 0));
        for account in &IDS[1..] {
            assert_eq!(store.balance(account).await.unwrap(), (10, 0, 0));
        }
        let view = store.accounting_executions().await.unwrap().remove(0);
        assert_eq!(view.result_status, "Missing");
        assert_eq!(view.usage_status, "Complete");
        assert!(matches!(
            store
                .claim_bound_dispatch(&request.execution_id, &route, 100)
                .await,
            Err(Error::AlreadySent)
        ));
    }
    #[tokio::test]
    async fn cancellation_before_commit_rolls_back_the_manual_fee_and_tariff_hold() {
        struct Closing(std::sync::atomic::AtomicUsize);
        impl DispatchPermit for Closing {
            fn is_current(&self) -> bool {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0
            }
            fn register_waker(&self, _: &std::task::Waker) {}
        }
        let (store, world, profile_id, _, _, route, _) = binding_fixture().await;
        let request = test_request();
        let prepared = store
            .prepare_inference(
                &request,
                &InferenceOwner::ConnectionTest {
                    world_id: world,
                    profile_id,
                },
                &route,
                100,
            )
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
        store.record_native_headers(&claim, 200).await.unwrap();
        let revision = store.accounting_executions().await.unwrap()[0].revision;
        let input = ReconciliationInput {
            execution_id: request.execution_id.clone(),
            expected_revision: revision,
            source: ProofSource::BillingRecord,
            requests: None,
            tokens: None,
            money: Some("0".into()),
        };
        assert_eq!(
            store
                .reconcile_execution(
                    &uuid::Uuid::new_v4().to_string(),
                    &input,
                    &Closing(std::sync::atomic::AtomicUsize::new(0))
                )
                .await,
            Err(Error::GateClosed)
        );
        assert_eq!(
            store.accounting_executions().await.unwrap()[0].revision,
            revision
        );
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            None
        );
        assert!(store
            .connection_hold(&store.catalog().await.unwrap().connections[0].id)
            .await
            .unwrap()
            .is_none());
    }
    #[tokio::test]
    async fn unknown_partial_facts_and_atomic_correction_preserve_result_and_other_holds() {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        let request = test_request();
        let prepared = store
            .prepare_inference(
                &request,
                &InferenceOwner::ConnectionTest {
                    world_id: world,
                    profile_id,
                },
                &route,
                100,
            )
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
        store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        let missing = crate::response_contract::parse_chat_response(br#"{}"#);
        store
            .record_bound_inference_evidence(&request.execution_id, 1, &missing, false)
            .await
            .unwrap();
        let input = ReconciliationInput {
            execution_id: request.execution_id.clone(),
            expected_revision: 1,
            source: ProofSource::ProviderUsage,
            requests: Some("1".into()),
            tokens: None,
            money: None,
        };
        store
            .reconcile_execution(&uuid::Uuid::new_v4().to_string(), &input, &AlwaysPermit)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            None
        );
        for account in &IDS[1..] {
            assert_eq!(
                store
                    .reservation_state(&request.execution_id, account)
                    .await
                    .unwrap(),
                "Unknown"
            );
        }
        let invoice = ReconciliationInput {
            expected_revision: 2,
            source: ProofSource::BillingRecord,
            requests: None,
            money: Some("0.000000005".into()),
            ..input
        };
        sqlx::raw_sql("CREATE TRIGGER reject_manual BEFORE INSERT ON execution_money_entries BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&store.pool).await.unwrap();
        let command = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            store
                .reconcile_execution(&command, &invoice, &AlwaysPermit)
                .await,
            Err(Error::Storage)
        );
        assert_eq!(store.accounting_executions().await.unwrap()[0].revision, 2);
        sqlx::raw_sql("DROP TRIGGER reject_manual")
            .execute(&store.pool)
            .await
            .unwrap();
        store
            .reconcile_execution(&command, &invoice, &AlwaysPermit)
            .await
            .unwrap();
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(5)
        );
        for account in &IDS[1..] {
            assert_eq!(store.balance(account).await.unwrap(), (10, 5, 0));
        }
        let view = store.accounting_executions().await.unwrap().remove(0);
        assert_eq!(view.result_status, "Missing");
        assert_eq!(view.usage_status, "Complete");
        assert!(
            store
                .connection_hold(&store.catalog().await.unwrap().connections[0].id)
                .await
                .unwrap()
                .unwrap()
                .active
        );
        let profile_id = store.catalog().await.unwrap().profiles[0].id.clone();
        let mut tx = store.pool.begin().await.unwrap();
        assert_eq!(
            SqliteStore::check_model_billing_in(&mut tx, &profile_id, 1).await,
            Err(Error::ModelTariffRejected)
        );
        tx.rollback().await.unwrap();
        let corrected = ReconciliationInput {
            expected_revision: 3,
            money: Some("0.000000004".into()),
            ..invoice
        };
        store
            .reconcile_execution(&uuid::Uuid::new_v4().to_string(), &corrected, &AlwaysPermit)
            .await
            .unwrap();
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(4)
        );
        for account in &IDS[1..] {
            assert_eq!(store.balance(account).await.unwrap(), (10, 4, 0));
        }
    }
    #[tokio::test]
    async fn explicit_partial_reconciliation_keeps_unknowns_and_cannot_retry_or_publish() {
        let (store, world, profile_id, _, _, route, activity) = binding_fixture().await;
        assert_eq!(freeze(&store).await.len(), 5);
        let request = test_request();
        let prepared = store
            .prepare_inference(
                &request,
                &InferenceOwner::ConnectionTest {
                    world_id: world,
                    profile_id,
                },
                &route,
                100,
            )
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
        store.record_native_headers(&claim, 200).await.unwrap();
        let revision = store.accounting_executions().await.unwrap()[0].revision;
        let input = ReconciliationInput {
            execution_id: request.execution_id.clone(),
            expected_revision: revision,
            source: ProofSource::BillingRecord,
            requests: None,
            tokens: None,
            money: Some("0.000000002".into()),
        };
        let command = uuid::Uuid::new_v4().to_string();
        store
            .reconcile_execution(&command, &input, &AlwaysPermit)
            .await
            .unwrap();
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(2)
        );
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        assert!(matches!(
            store
                .claim_bound_dispatch(&request.execution_id, &route, 100)
                .await,
            Err(Error::AlreadySent)
        ));
        store
            .reconcile_execution(&command, &input, &AlwaysPermit)
            .await
            .unwrap();
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(2)
        );
        assert_eq!(
            store
                .reconcile_execution(&uuid::Uuid::new_v4().to_string(), &input, &AlwaysPermit)
                .await,
            Err(Error::Conflict)
        );
        let mut zero = input;
        zero.expected_revision = store.accounting_executions().await.unwrap()[0].revision;
        zero.source = ProofSource::ConfirmedNoRequest;
        zero.requests = Some("0".into());
        zero.money = Some("0".into());
        zero.tokens = Some("0".into());
        assert_eq!(
            store
                .reconcile_execution(&uuid::Uuid::new_v4().to_string(), &zero, &AlwaysPermit)
                .await,
            Err(Error::Conflict)
        );
    }
}
