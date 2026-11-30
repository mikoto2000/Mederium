//! Versioned capability/tariff metadata. No inference or credential side effects.
mod confirmation;
use crate::{
    budget_amounts::{format_budget_amount, parse_budget_amount},
    catalog::ProfileDto,
    model_contract::{CachePricingDto, ModelContractDto, PricingDto, ValidatedModelContract},
    storage::SqliteStore,
};
pub use confirmation::ConfirmationReview;
use mederium_domain::{
    budget::BudgetUnit,
    configuration::{ConnectionId, ModelProfileId},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelContractSettingDto {
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub review: Option<ConfirmationReview>,
    pub id: String,
    pub profile_revision: i64,
    pub connection_revision: i64,
    pub revision: i64,
    pub spec: ModelContractDto,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelContractReceipt {
    pub revision: i64,
    pub replayed: bool,
}
pub struct LoadedModelContract {
    pub revision: i64,
    pub connection_revision: i64,
    pub contract: ValidatedModelContract,
}
fn normalize_money(value: &mut String) -> Result<(), Error> {
    *value = format_budget_amount(
        BudgetUnit::MoneyNanoUsd,
        parse_budget_amount(BudgetUnit::MoneyNanoUsd, value)?,
    );
    Ok(())
}
fn canonical(value: &ModelContractSettingDto) -> Result<ModelContractSettingDto, Error> {
    ModelProfileId::parse(&value.id)?;
    if value.revision < 0 || value.profile_revision <= 0 || value.connection_revision <= 0 {
        return Err(Error::InvalidInput);
    }
    let mut value = value.clone();
    value.review = None;
    confirmation::clear_client_times(&mut value.spec);
    let price_result: Result<(), Error> = (|| {
        match &mut value.spec.pricing {
            PricingDto::FixedRequest {
                money_per_request, ..
            } => normalize_money(money_per_request)?,
            PricingDto::Tokens {
                input_per_million,
                output_per_million,
                cache,
                request_fee,
                ..
            } => {
                normalize_money(input_per_million)?;
                normalize_money(output_per_million)?;
                normalize_money(request_fee)?;
                if let CachePricingDto::Discount { money_per_million } = cache {
                    normalize_money(money_per_million)?;
                }
            }
            _ => {}
        }
        Ok(())
    })();
    price_result.map_err(|_| Error::ModelPricingInvalid)?;
    Ok(value)
}
pub(crate) async fn profile_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<ProfileDto, Error> {
    let row = sqlx::query("SELECT data,revision FROM model_profiles WHERE id=?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::ModelContractChanged)?;
    let profile: ProfileDto =
        serde_json::from_str(&row.get::<String, _>(0)).map_err(|_| Error::Storage)?;
    if profile.revision != row.get::<i64, _>(1) || profile.id != id {
        return Err(Error::Storage);
    }
    Ok(profile)
}
async fn connection_revision_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<i64, Error> {
    sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::ModelContractChanged)
}
pub(crate) async fn latest_contract_revision_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
) -> Result<i64, Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(max(revision),0) FROM model_contract_versions WHERE profile_id=?",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}
impl SqliteStore {
    pub async fn save_model_contract(
        &self,
        command: &str,
        value: &ModelContractSettingDto,
        now_ms: i64,
    ) -> Result<ModelContractReceipt, Error> {
        ConnectionId::parse(command)?;
        let mut value = canonical(value)?;
        let input = serde_json::to_string(&value).map_err(|_| Error::InvalidInput)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior = sqlx::query(
            "SELECT input_json,revision FROM model_contract_receipts WHERE command_id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some(prior) = prior {
            let archived: ModelContractSettingDto =
                serde_json::from_str(&prior.get::<String, _>(0)).map_err(|_| Error::Storage)?;
            let archived =
                serde_json::to_string(&canonical(&archived)?).map_err(|_| Error::Storage)?;
            if archived != input {
                return Err(Error::Conflict);
            }
            let revision = prior.get(1);
            tx.commit().await.map_err(storage)?;
            return Ok(ModelContractReceipt {
                revision,
                replayed: true,
            });
        }
        Self::ensure_budget_stopped_in(&mut tx).await?;
        let unfinished:i64=sqlx::query_scalar("SELECT count(*) FROM executions WHERE transport_status IN ('NotSent','SendIntentRecorded')").fetch_one(&mut *tx).await.map_err(storage)?;
        if unfinished != 0 {
            return Err(Error::Conflict);
        }
        let profile = profile_in(&mut tx, &value.id).await?;
        if profile.revision != value.profile_revision
            || connection_revision_in(&mut tx, &profile.connection_id).await?
                != value.connection_revision
            || latest_contract_revision_in(&mut tx, &value.id).await? != value.revision
        {
            return Err(Error::ModelContractChanged);
        }
        let (facts, _) = confirmation::facts_in(&mut tx, &profile).await?;
        let previous=sqlx::query("SELECT spec_json,facts_json FROM model_contract_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1").bind(&value.id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let old_spec: Option<ModelContractDto> = previous
            .as_ref()
            .map(|r| serde_json::from_str(&r.get::<String, _>(0)).map_err(|_| Error::Storage))
            .transpose()?;
        let old_facts: Option<serde_json::Value> = previous
            .as_ref()
            .and_then(|r| r.get::<Option<String>, _>(1))
            .map(|s| serde_json::from_str(&s).map_err(|_| Error::Storage))
            .transpose()?;
        let mut needed = confirmation::review(old_facts.as_ref(), &facts);
        if previous.is_some() {
            confirmation::add_observed(&mut tx, &value.id, value.revision, &mut needed).await?;
        }
        confirmation::stamp(&mut value.spec, old_spec.as_ref(), &needed, now_ms);
        let validated = ValidatedModelContract::new(&profile, &value.spec, now_ms)?;
        let spec = serde_json::to_string(validated.spec()).map_err(|_| Error::Storage)?;
        let revision = value.revision.checked_add(1).ok_or(Error::Overflow)?;
        sqlx::query("INSERT INTO model_contract_versions(profile_id,revision,profile_revision,connection_revision,spec_json,facts_json) VALUES(?,?,?,?,?,?)")
            .bind(&value.id)
            .bind(revision)
            .bind(value.profile_revision)
            .bind(value.connection_revision)
            .bind(spec)
            .bind(facts.to_string())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO model_contract_receipts VALUES(?,?,?,?)")
            .bind(command)
            .bind(&value.id)
            .bind(revision)
            .bind(input)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ModelContractReceipt {
            revision,
            replayed: false,
        })
    }
    /// Read configuration even when stale, so the UI can explain a required
    /// recheck. Never use this method as an admission/dispatch gate.
    pub async fn model_contract_setting(
        &self,
        id: &str,
    ) -> Result<Option<ModelContractSettingDto>, Error> {
        ModelProfileId::parse(id)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let profile = profile_in(&mut tx, id).await?;
        let (facts, _) = confirmation::facts_in(&mut tx, &profile).await?;
        let row=sqlx::query("SELECT revision,profile_revision,connection_revision,spec_json,facts_json FROM model_contract_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let mut result = row
            .map(|row| {
                let old: Option<serde_json::Value> = row
                    .get::<Option<String>, _>(4)
                    .map(|s| serde_json::from_str(&s).map_err(|_| Error::Storage))
                    .transpose()?;
                Ok(ModelContractSettingDto {
                    id: id.into(),
                    revision: row.get(0),
                    profile_revision: row.get(1),
                    connection_revision: row.get(2),
                    spec: serde_json::from_str(&row.get::<String, _>(3))
                        .map_err(|_| Error::Storage)?,
                    review: Some(confirmation::review(old.as_ref(), &facts)),
                })
            })
            .transpose();
        if let Ok(Some(v)) = &mut result {
            let review = v.review.as_mut().ok_or(Error::InvariantViolation)?;
            confirmation::add_observed(&mut tx, id, v.revision, review).await?;
        }
        tx.commit().await.map_err(storage)?;
        result
    }
    pub async fn load_validated_model_contract(
        &self,
        id: &str,
        now_ms: i64,
    ) -> Result<LoadedModelContract, Error> {
        ModelProfileId::parse(id)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let loaded = Self::load_validated_model_contract_in(&mut tx, id, now_ms).await?;
        tx.commit().await.map_err(storage)?;
        Ok(loaded)
    }
    pub(crate) async fn load_validated_model_contract_in(
        tx: &mut Transaction<'_, Sqlite>,
        id: &str,
        now_ms: i64,
    ) -> Result<LoadedModelContract, Error> {
        let profile = profile_in(tx, id).await?;
        let row=sqlx::query("SELECT revision,spec_json,facts_json FROM model_contract_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::ModelContractMissing)?;
        let (facts, connection_revision) = confirmation::facts_in(tx, &profile).await?;
        let old: Option<serde_json::Value> = row
            .get::<Option<String>, _>(2)
            .map(|s| serde_json::from_str(&s).map_err(|_| Error::Storage))
            .transpose()?;
        let needed = confirmation::review(old.as_ref(), &facts);
        if needed.capabilities_required {
            return Err(Error::ModelCapabilitiesChanged);
        }
        if needed.pricing_required {
            return Err(Error::ModelPricingChanged);
        }
        let spec: ModelContractDto =
            serde_json::from_str(&row.get::<String, _>(1)).map_err(|_| Error::Storage)?;
        let contract = ValidatedModelContract::new(&profile, &spec, now_ms)?;
        Self::check_model_billing_in(tx, id, row.get(0)).await?;
        let loaded = LoadedModelContract {
            revision: row.get(0),
            connection_revision,
            contract,
        };
        Ok(loaded)
    }
    /// An observed unknown paid component invalidates that tariff revision.
    /// Another model's successful connection test cannot silently restore it.
    pub(crate) async fn check_model_billing_in(
        tx: &mut Transaction<'_, Sqlite>,
        profile: &str,
        revision: i64,
    ) -> Result<(), Error> {
        let (blocked, bound_rejected) =
            Self::observed_contract_rejections_in(tx, profile, revision).await?;
        if blocked || bound_rejected {
            return Err(Error::ModelTariffRejected);
        }
        Ok(())
    }
    pub(super) async fn observed_contract_rejections_in(
        tx: &mut Transaction<'_, Sqlite>,
        profile: &str,
        revision: i64,
    ) -> Result<(bool, bool), Error> {
        let blocked: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_execution_bindings b JOIN inference_evidence e ON e.execution_id=b.execution_id WHERE b.profile_id=? AND b.contract_revision>=? AND ((COALESCE(json_extract(b.snapshot_json,'$.money_policy.mode'),'Protected')='Protected' AND json_extract(b.snapshot_json,'$.profile.billingClass')='Paid' AND json_extract(e.evidence_json,'$.unsupportedBilling')=1) OR json_extract(e.evidence_json,'$.manualTariffRejected')=1))")
            .bind(profile).bind(revision).fetch_one(&mut **tx).await.map_err(storage)?;
        let bound_rejected:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM native_execution_bindings b JOIN native_token_bound_failures f ON f.execution_id=b.execution_id WHERE b.profile_id=? AND b.contract_revision>=?)")
            .bind(profile).bind(revision).fetch_one(&mut **tx).await.map_err(storage)?;
        Ok((blocked, bound_rejected))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::ConnectionDto,
        model_contract::{EvidenceDto, InputEstimationDto},
    };
    #[tokio::test]
    async fn receipt_failure_rolls_back_the_contract_version() {
        let store = SqliteStore::memory().await.unwrap();
        let connection = uuid::Uuid::new_v4().to_string();
        let id = uuid::Uuid::new_v4().to_string();
        store
            .save_connection(ConnectionDto {
                id: connection.clone(),
                name: "fixture".into(),
                url: "http://localhost:8888/v1".into(),
                auth_mode: "none".into(),
                revision: 0,
            })
            .await
            .unwrap();
        store
            .save_profile(ProfileDto {
                id: id.clone(),
                connection_id: connection,
                model_id: "fixture".into(),
                context_limit: 8192,
                max_output: 1024,
                billing_class: "VerifiedNoCharge".into(),
                verification: "Manual".into(),
                source: "manual fixture".into(),
                confirmed_at: "1970-01-01T00:00:00Z".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let evidence = EvidenceDto {
            source: "manual fixture".into(),
            confirmed_at_ms: 0,
            expires_at_ms: 1000,
        };
        let value = ModelContractSettingDto {
            review: None,
            id: id.clone(),
            profile_revision: 1,
            connection_revision: 1,
            revision: 0,
            spec: ModelContractDto {
                adapter: "CompatibleChatCompletions".into(),
                output_parameter: "max_tokens".into(),
                capabilities: evidence.clone(),
                estimation: InputEstimationDto {
                    policy: "UnverifiedUtf8Bytes".into(),
                    bytes_per_token: 4,
                    fixed_overhead_tokens: 100,
                    safety_margin_tokens: 20,
                    evidence: evidence.clone(),
                },
                pricing: PricingDto::VerifiedNoCharge { evidence },
            },
        };
        sqlx::raw_sql("CREATE TRIGGER fail_model_receipt BEFORE INSERT ON model_contract_receipts BEGIN SELECT RAISE(ABORT,'fixture'); END").execute(&store.pool).await.unwrap();
        assert!(matches!(
            store
                .save_model_contract(&uuid::Uuid::new_v4().to_string(), &value, 100)
                .await,
            Err(Error::Storage)
        ));
        assert!(store.model_contract_setting(&id).await.unwrap().is_none());
        sqlx::raw_sql("DROP TRIGGER fail_model_receipt")
            .execute(&store.pool)
            .await
            .unwrap();
        assert_eq!(
            store
                .save_model_contract(&uuid::Uuid::new_v4().to_string(), &value, 100)
                .await
                .unwrap()
                .revision,
            1
        );
    }
}
