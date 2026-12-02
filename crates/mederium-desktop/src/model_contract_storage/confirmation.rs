//! Fact-scoped confirmations. No elapsed-time policy or provider calls.
use super::*;
use crate::catalog::ConnectionDto;
use crate::catalog::ProfileDto;
use serde_json::{json, Value};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfirmationReview {
    pub capabilities_required: bool,
    pub pricing_required: bool,
    pub reasons: Vec<String>,
}
pub(super) async fn facts_in(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &ProfileDto,
) -> Result<(Value, i64), Error> {
    let row = sqlx::query("SELECT data,revision FROM connections WHERE id=?")
        .bind(&profile.connection_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let c: ConnectionDto =
        serde_json::from_str(&row.get::<String, _>(0)).map_err(|_| Error::Storage)?;
    Ok((
        json!({"url":c.url,"authMode":c.auth_mode,"modelId":profile.model_id,"billingClass":profile.billing_class,"contextLimit":profile.context_limit,"maxOutput":profile.max_output}),
        row.get(1),
    ))
}
pub(super) fn review(old: Option<&Value>, current: &Value) -> ConfirmationReview {
    let mut result = ConfirmationReview::default();
    let Some(old) = old else {
        return ConfirmationReview {
            capabilities_required: true,
            pricing_required: true,
            reasons: vec!["InitialOrLegacyConfirmation".into()],
        };
    };
    for key in ["url", "authMode", "modelId"] {
        if old[key] != current[key] {
            result.capabilities_required = true;
            result.pricing_required = true;
            result.reasons.push(key.into());
        }
    }
    for key in ["contextLimit", "maxOutput"] {
        if old[key] != current[key] {
            result.capabilities_required = true;
            result.reasons.push(key.into());
        }
    }
    if old["billingClass"] != current["billingClass"] {
        result.pricing_required = true;
        result.reasons.push("billingClass".into());
    }
    result
}
pub(super) fn pricing_evidence(
    price: &mut PricingDto,
) -> Option<&mut crate::model_contract::EvidenceDto> {
    match price {
        PricingDto::Unknown => None,
        PricingDto::VerifiedNoCharge { evidence }
        | PricingDto::FixedRequest { evidence, .. }
        | PricingDto::Tokens { evidence, .. } => Some(evidence),
    }
}
pub(super) fn clear_client_times(spec: &mut ModelContractDto) {
    for e in [&mut spec.capabilities, &mut spec.estimation.evidence] {
        e.confirmed_at_ms = 0;
        e.expires_at_ms = 0;
    }
    if let Some(e) = pricing_evidence(&mut spec.pricing) {
        e.confirmed_at_ms = 0;
        e.expires_at_ms = 0;
    }
}
fn capability_shape(spec: &ModelContractDto) -> Value {
    json!([
        spec.adapter,
        spec.output_parameter,
        spec.estimation.policy,
        spec.estimation.bytes_per_token,
        spec.estimation.fixed_overhead_tokens,
        spec.estimation.safety_margin_tokens
    ])
}
fn price_shape(spec: &ModelContractDto) -> Value {
    let mut value = serde_json::to_value(&spec.pricing).expect("plain pricing DTO");
    value
        .as_object_mut()
        .expect("tagged pricing DTO")
        .remove("evidence");
    value
}
pub(super) fn stamp(
    spec: &mut ModelContractDto,
    old: Option<&ModelContractDto>,
    needed: &ConfirmationReview,
    now: i64,
) {
    let cap_time = old
        .filter(|s| !needed.capabilities_required && capability_shape(s) == capability_shape(spec))
        .map_or(now, |s| s.capabilities.confirmed_at_ms);
    let price_time = old
        .filter(|s| !needed.pricing_required && price_shape(s) == price_shape(spec))
        .and_then(|s| {
            let mut price = s.pricing.clone();
            pricing_evidence(&mut price).map(|e| e.confirmed_at_ms)
        })
        .unwrap_or(now);
    spec.capabilities.confirmed_at_ms = cap_time;
    spec.estimation.evidence.confirmed_at_ms = cap_time;
    if let Some(e) = pricing_evidence(&mut spec.pricing) {
        e.confirmed_at_ms = price_time;
    }
}

pub(super) async fn add_observed(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    revision: i64,
    review: &mut ConfirmationReview,
) -> Result<(), Error> {
    let (tariff, bound) = SqliteStore::observed_contract_rejections_in(tx, id, revision).await?;
    if tariff {
        review.pricing_required = true;
        review.reasons.push("ObservedTariffRejected".into());
    }
    if bound {
        review.capabilities_required = true;
        review.reasons.push("ObservedBoundRejected".into());
    }
    Ok(())
}
