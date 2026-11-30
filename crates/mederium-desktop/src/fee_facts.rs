//! Immutable per-execution fee facts. Totals describe known fees, never a full invoice.
use crate::storage::SqliteStore;
use mederium_domain::{budget::Pricing, Error};
use serde::Serialize;
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeeSummary {
    pub known_nano_usd: String,
    pub unknown_requests: i64,
    pub estimated_requests: i64,
}
pub(crate) struct FeeObservation {
    pub pricing: Pricing,
    pub money: Option<i64>,
    pub transport_confirmed: bool,
    pub unsupported_billing: bool,
    pub api_reported: bool,
}
impl SqliteStore {
    pub(crate) async fn record_fee_fact_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution: &str,
        revision: i64,
        observation: FeeObservation,
    ) -> Result<(), Error> {
        let FeeObservation {
            pricing,
            money,
            transport_confirmed: confirmed,
            unsupported_billing: unsupported,
            api_reported: reported,
        } = observation;
        let row=sqlx::query("SELECT json_extract(snapshot_json,'$.world_id'),json_extract(snapshot_json,'$.owner.agentId'),profile_id,json_extract(snapshot_json,'$.validated_at_ms'),COALESCE(json_extract(snapshot_json,'$.money_policy.mode'),'Protected') FROM native_execution_bindings WHERE execution_id=?").bind(execution).fetch_optional(&mut **tx).await.map_err(storage)?;
        let Some(row) = row else {
            return Ok(());
        };
        let source = match (pricing, money) {
            (_, None) => "Unknown",
            (_, Some(_)) if reported => "APIReported",
            (Pricing::VerifiedNoCharge, Some(0)) => "VerifiedNoCharge",
            _ => "Calculated",
        };
        let reason = if reported {
            "OpenRouterReportedCost"
        } else if !confirmed {
            "TransportUnconfirmed"
        } else if unsupported {
            "UnsupportedBillingComponents"
        } else {
            match pricing {
                Pricing::Unknown => "NoTariffEvidence",
                Pricing::VerifiedNoCharge => "FrozenNoChargeEvidence",
                Pricing::FixedRequest(_) => "FrozenFixedRequestTariff",
                Pricing::Tokens(_) => {
                    if money.is_some() {
                        "FrozenTokenTariff"
                    } else {
                        "MissingValidUsage"
                    }
                }
            }
        };
        sqlx::query("INSERT INTO fee_facts VALUES(?,?,?,?,?,?,?,?,?,?)")
            .bind(execution)
            .bind(revision)
            .bind(row.get::<String, _>(0))
            .bind(row.get::<Option<String>, _>(1))
            .bind(row.get::<String, _>(2))
            .bind(row.get::<i64, _>(3))
            .bind(row.get::<String, _>(4))
            .bind(source)
            .bind(money)
            .bind(reason)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(())
    }
    pub async fn fee_summary(&self) -> Result<FeeSummary, Error> {
        let rows=sqlx::query("SELECT COALESCE(f.source,'Unknown'),sum(f.amount_nano_usd),count(*) FROM native_execution_bindings b JOIN executions e ON e.id=b.execution_id LEFT JOIN fee_facts f ON f.execution_id=b.execution_id AND f.revision=(SELECT max(n.revision) FROM fee_facts n WHERE n.execution_id=b.execution_id) WHERE e.transport_status IN ('SendIntentRecorded','Responded','Interrupted') GROUP BY COALESCE(f.source,'Unknown')").fetch_all(&self.pool).await.map_err(storage)?;
        let (mut known, mut unknown, mut estimated) = (0i64, 0i64, 0i64);
        for row in rows {
            match row.get::<String, _>(0).as_str() {
                "Unknown" => unknown = row.get(2),
                "Estimated" => estimated = row.get(2),
                _ => {
                    known = known
                        .checked_add(row.get::<i64, _>(1))
                        .ok_or(Error::Overflow)?
                }
            }
        }
        Ok(FeeSummary {
            known_nano_usd: crate::budget_amounts::format_budget_amount(
                mederium_domain::budget::BudgetUnit::MoneyNanoUsd,
                known,
            ),
            unknown_requests: unknown,
            estimated_requests: estimated,
        })
    }
}
