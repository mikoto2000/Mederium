//! Native token-only capability evidence. No price, currency or request budget.
use crate::{
    catalog::{ConnectionDto, ProfileDto},
    generation2::Generation2Store,
    transport::ModelEndpoint,
};
use mederium_domain::{
    configuration::ModelProfileId,
    resources::model::{ModelTokenContract, OutputCoverage},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Sqlite, Transaction};
use std::collections::BTreeSet;
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
/// This capability is explicitly recorded for the selected adapter and
/// model. API shape or a successful ordinary probe alone is not evidence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReasoningSupport {
    #[default]
    Unknown,
    Unsupported,
    ResponsesNone,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReasoningMode {
    #[default]
    Default,
    NonReasoning,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}
impl ReasoningMode {
    pub(crate) fn effort(self) -> Option<&'static str> {
        Some(match self {
            Self::Default => return None,
            Self::NonReasoning => "none",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReasoningEvidenceSource {
    OfficialSpecification,
    UserConfirmed,
    ApprovedObservation,
    ModelFormatCheck,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfirmedReasoning {
    pub source: ReasoningEvidenceSource,
    pub efforts: BTreeSet<ReasoningMode>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PurposeReasoning {
    pub support: ReasoningSupport,
    pub decision: ReasoningMode,
    pub utterance: ReasoningMode,
    pub summary: ReasoningMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<ConfirmedReasoning>,
}
impl PurposeReasoning {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
    fn validate(&self, endpoint: ModelEndpoint) -> Result<(), Error> {
        let modes = [self.decision, self.utterance, self.summary];
        let has_explicit_support =
            self.support == ReasoningSupport::ResponsesNone || self.confirmed.is_some();
        if endpoint != ModelEndpoint::Responses && has_explicit_support {
            return Err(Error::ModelReasoningUnavailable);
        }
        if let Some(confirmed) = &self.confirmed {
            if self.support == ReasoningSupport::Unsupported
                || confirmed.efforts.is_empty()
                || confirmed.efforts.contains(&ReasoningMode::Default)
            {
                return Err(Error::ModelReasoningUnavailable);
            }
            if confirmed.source == ReasoningEvidenceSource::ModelFormatCheck
                && (self.decision != ReasoningMode::Default
                    || self.utterance != ReasoningMode::Default
                    || confirmed.efforts.len() != 1
                    || !confirmed.efforts.contains(&ReasoningMode::NonReasoning))
            {
                return Err(Error::ModelReasoningUnavailable);
            }
        }
        let supported = |mode| {
            mode == ReasoningMode::Default
                || match &self.confirmed {
                    Some(evidence) => evidence.efforts.contains(&mode),
                    None => {
                        mode == ReasoningMode::NonReasoning
                            && self.support == ReasoningSupport::ResponsesNone
                    }
                }
        };
        if !modes.into_iter().all(supported) {
            return Err(Error::ModelReasoningUnavailable);
        }
        Ok(())
    }
    pub(crate) fn mode_for(&self, purpose: crate::resource_ledger::TokenPurpose) -> ReasoningMode {
        use crate::resource_ledger::TokenPurpose;
        match purpose {
            TokenPurpose::Decision => self.decision,
            TokenPurpose::Utterance => self.utterance,
            TokenPurpose::Summary => self.summary,
            TokenPurpose::ConnectionTest | TokenPurpose::Stamina | TokenPurpose::MemoryTraits => {
                ReasoningMode::Default
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TokenModelSetting {
    pub profile_id: String,
    pub profile_revision: i64,
    pub connection_revision: i64,
    pub revision: i64,
    pub model_name: String,
    pub adapter: String,
    pub input_method: String,
    pub total_output_confirmed: bool,
    pub evidence_source: String,
    #[serde(default, skip_serializing_if = "PurposeReasoning::is_default")]
    pub reasoning: PurposeReasoning,
}
impl TokenModelSetting {
    fn endpoint(&self) -> Result<ModelEndpoint, Error> {
        match (self.adapter.as_str(), self.input_method.as_str()) {
            ("OpenAIResponses", "OpenAIExactInputTokens") => Ok(ModelEndpoint::Responses),
            ("OpenAIResponses", "Unavailable") if !self.total_output_confirmed => {
                Ok(ModelEndpoint::Responses)
            }
            ("OpenAIChatCompletions", "Unavailable") if !self.total_output_confirmed => {
                Ok(ModelEndpoint::ChatCompletions)
            }
            _ => Err(Error::InvalidInput),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TokenModelReceipt {
    pub revision: i64,
}
pub struct LoadedTokenModel {
    setting: TokenModelSetting,
    profile: ProfileDto,
    connection: ConnectionDto,
    contract: ModelTokenContract,
    endpoint: ModelEndpoint,
}
impl LoadedTokenModel {
    pub(crate) fn endpoint(&self) -> ModelEndpoint {
        self.endpoint
    }

    pub(crate) fn reasoning_for(
        &self,
        purpose: crate::resource_ledger::TokenPurpose,
    ) -> ReasoningMode {
        self.setting.reasoning.mode_for(purpose)
    }

    pub(crate) fn memory_measurement_method(&self) -> &'static str {
        if self.setting.input_method == "Unavailable" {
            "LocalApproximation"
        } else {
            "OpenAIExactInputTokens"
        }
    }

    pub(crate) fn supports_counted_probe(&self) -> bool {
        self.setting.input_method == "OpenAIExactInputTokens" && self.setting.total_output_confirmed
    }
    #[cfg(feature = "local-evaluation-cli")]
    pub(crate) fn evaluation_reasoning(&self) -> &PurposeReasoning {
        &self.setting.reasoning
    }

    pub fn model_name(&self) -> &str {
        &self.setting.model_name
    }
    pub fn contract(&self) -> &ModelTokenContract {
        &self.contract
    }
    pub fn profile(&self) -> &ProfileDto {
        &self.profile
    }
    pub fn connection(&self) -> &ConnectionDto {
        &self.connection
    }
}
pub(crate) fn supports_official_input_count(connection: &ConnectionDto) -> bool {
    crate::resource_gateway::COUNTED_PROVIDER_READY && connection.url == "https://api.openai.com/v1"
}
pub(crate) fn validate(value: &TokenModelSetting) -> Result<(), Error> {
    ModelProfileId::parse(&value.profile_id)?;
    let bounded = |text: &str, max: usize| {
        !text.is_empty()
            && text.trim() == text
            && text.chars().count() <= max
            && !text.chars().any(char::is_control)
    };
    if value.revision < 0
        || value.profile_revision <= 0
        || value.connection_revision <= 0
        || !bounded(&value.model_name, 500)
        || (!value.evidence_source.is_empty() && !bounded(&value.evidence_source, 1000))
    {
        return Err(Error::InvalidInput);
    }
    value.reasoning.validate(value.endpoint()?)
}
async fn sources_in(
    tx: &mut Transaction<'_, Sqlite>,
    value: &TokenModelSetting,
) -> Result<(ProfileDto, ConnectionDto), Error> {
    let profile = crate::catalog::profile_in(tx, &value.profile_id).await?;
    let connection: String = sqlx::query_scalar("SELECT data FROM connections WHERE id=?")
        .bind(&profile.connection_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::ModelContractMissing)?;
    let connection: ConnectionDto =
        serde_json::from_str(&connection).map_err(|_| Error::Storage)?;
    if profile.revision != value.profile_revision
        || connection.revision != value.connection_revision
    {
        return Err(Error::ModelContractChanged);
    }
    if !matches!(profile.verification.as_str(), "Manual" | "DocVerified") {
        return Err(Error::ModelVerificationRequired);
    }
    if value.input_method == "Unavailable" {
        return Ok((profile, connection));
    }
    // Only the verified official endpoint can provide exact input evidence.
    if !supports_official_input_count(&connection) {
        return Err(Error::ModelApiFormatInvalid);
    }
    // Names/aliases alone are not capability evidence. A fixed snapshot is an
    // additional prerequisite for binding a remote count to a later generation.
    let date_start = profile
        .model_id
        .len()
        .checked_sub(10)
        .ok_or(Error::ModelFixedSnapshotRequired)?;
    if date_start <= 1
        || profile.model_id.as_bytes().get(date_start - 1) != Some(&b'-')
        || !profile
            .model_id
            .get(date_start..)
            .is_some_and(|date| date.parse::<jiff::civil::Date>().is_ok())
    {
        return Err(Error::ModelFixedSnapshotRequired);
    }
    Ok((profile, connection))
}

/// Resolves the effective profile id for a resident at an execution boundary.
/// An explicitly assigned profile is kept as-is; an unassigned resident inherits
/// the application default model, and no default means the model is missing.
pub(crate) async fn effective_profile_id_for_agent_in(
    tx: &mut Transaction<'_, Sqlite>,
    agent: &str,
) -> Result<String, Error> {
    let assigned: Option<Option<String>> =
        sqlx::query_scalar("SELECT model_profile_id FROM agents WHERE id=?")
            .bind(agent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    match assigned {
        Some(Some(profile)) => Ok(profile),
        Some(None) => default_resident_model_in(tx)
            .await?
            .ok_or(Error::ModelContractMissing),
        None => Err(Error::ModelContractMissing),
    }
}

/// The application-wide default model, or `None` when it is unset or retired.
pub(crate) async fn default_resident_model_in(
    tx: &mut Transaction<'_, Sqlite>,
) -> Result<Option<String>, Error> {
    sqlx::query_scalar("SELECT profile_id FROM default_resident_model WHERE singleton=1")
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)
        .map(Option::flatten)
}

pub(crate) async fn load_in(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &str,
) -> Result<LoadedTokenModel, Error> {
    ModelProfileId::parse(profile)?;
    let data:String=sqlx::query_scalar("SELECT data FROM resource_token_model_versions WHERE profile_id=? ORDER BY revision DESC LIMIT 1").bind(profile).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::ModelContractMissing)?;
    let setting: TokenModelSetting = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
    validate(&setting)?;
    if setting.profile_id != profile || setting.revision <= 0 {
        return Err(Error::InvariantViolation);
    }
    let (profile, connection) = sources_in(tx, &setting).await?;
    let endpoint = setting.endpoint()?;
    let coverage = match endpoint {
        ModelEndpoint::Responses if setting.total_output_confirmed => {
            OutputCoverage::TotalIncludingReasoning
        }
        ModelEndpoint::Responses | ModelEndpoint::ChatCompletions => OutputCoverage::Unknown,
        _ => return Err(Error::GateClosed),
    };
    let contract = ModelTokenContract::new(
        setting.revision,
        i64::from(profile.context_limit),
        i64::from(profile.max_output),
        true,
        coverage,
    )?;
    Ok(LoadedTokenModel {
        setting,
        profile,
        connection,
        contract,
        endpoint,
    })
}
impl Generation2Store {
    pub(crate) async fn save_default_resident_model(
        &self,
        profile_id: Option<&str>,
        revision: i64,
    ) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        if let Some(profile_id) = profile_id {
            ModelProfileId::parse(profile_id)?;
            let active: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM active_model_profiles WHERE id=?)")
                    .bind(profile_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            if !active {
                return Err(Error::InvalidInput);
            }
        }
        let updated = sqlx::query(
            "UPDATE default_resident_model SET profile_id=?, revision=revision+1
             WHERE singleton=1 AND revision=?",
        )
        .bind(profile_id)
        .bind(revision)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if updated.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn delete_profile(&self, id: &str, revision: i64) -> Result<(), Error> {
        ModelProfileId::parse(id)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let current: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM active_model_profiles WHERE id=?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if current != Some(revision) {
            return Err(Error::Conflict);
        }
        let target = format!("profile:{id}");
        let editing: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM pending_commands WHERE target=? AND status='Accepted')",
        )
        .bind(&target)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if editing {
            return Err(Error::Conflict);
        }
        let assigned: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM agents WHERE model_profile_id=?)
             OR EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted'
                       AND json_extract(payload,'$.kind')='Agent'
                       AND json_extract(payload,'$.value.modelProfileId')=?)",
        )
        .bind(id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if assigned {
            return Err(Error::ModelInUse);
        }
        let companion_pending: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM companion_executions WHERE profile_id=?
             AND (settlement='Held' OR (overrun=1 AND overrun_cleared=0)))",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if companion_pending {
            return Err(Error::CompanionModelInUse);
        }
        sqlx::query("INSERT INTO retired_model_profiles(profile_id) VALUES(?)")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        // Applied command receipts still refer to the target. Its preview must
        // no longer reintroduce the registration in the editing catalog.
        sqlx::query(
            "UPDATE management_targets SET preview='null',applied_payload='null' WHERE target=?",
        )
        .bind(target)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }

    pub async fn save_token_model(
        &self,
        command: &str,
        value: TokenModelSetting,
    ) -> Result<TokenModelReceipt, Error> {
        self.save_token_model_with_candidate(command, value, None)
            .await
    }

    pub(crate) async fn save_token_model_with_candidate(
        &self,
        command: &str,
        value: TokenModelSetting,
        candidate: Option<&crate::resource_probe::ModelFormatCandidate>,
    ) -> Result<TokenModelReceipt, Error> {
        let command_id = uuid::Uuid::parse_str(command).map_err(|_| Error::InvalidInput)?;
        if command_id.is_nil() || command_id.to_string() != command {
            return Err(Error::InvalidInput);
        }
        validate(&value)?;
        let semantic = match candidate {
            Some(candidate) => serde_json::to_string(&(&value, &candidate.id)),
            None => serde_json::to_string(&value),
        }
        .map_err(|_| Error::InvalidInput)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(command)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some((operation, request, receipt)) = prior {
            return if operation == "SaveTokenModel" && request == semantic {
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        let receipt = Self::save_token_model_in(&mut tx, value, candidate).await?;
        sqlx::query("INSERT INTO resource_commands VALUES(?,'SaveTokenModel',?,?)")
            .bind(command)
            .bind(semantic)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }

    pub(crate) async fn save_token_model_in(
        tx: &mut Transaction<'_, Sqlite>,
        mut value: TokenModelSetting,
        candidate: Option<&crate::resource_probe::ModelFormatCandidate>,
    ) -> Result<TokenModelReceipt, Error> {
        let stopped:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM checkpoint WHERE singleton=1 AND lifecycle IN ('Stopped','Paused') AND run_intent=0 AND NOT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL))").fetch_one(&mut **tx).await.map_err(storage)?;
        if !stopped {
            return Err(Error::GateClosed);
        }
        let (profile, connection) = sources_in(tx, &value).await?;
        let revision:i64=sqlx::query_scalar("SELECT COALESCE(max(revision),0) FROM resource_token_model_versions WHERE profile_id=?").bind(&value.profile_id).fetch_one(&mut **tx).await.map_err(storage)?;
        if revision != value.revision {
            return Err(Error::Conflict);
        }
        if let Some(candidate) = candidate {
            candidate.validate_save(tx, &value).await?;
        } else if let Some(evidence) = value
            .reasoning
            .confirmed
            .as_ref()
            .filter(|evidence| evidence.source == ReasoningEvidenceSource::ModelFormatCheck)
        {
            let previous: Option<String> = sqlx::query_scalar(
                "SELECT data FROM resource_token_model_versions WHERE profile_id=? AND revision=?",
            )
            .bind(&value.profile_id)
            .bind(revision)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
            let previous: Option<TokenModelSetting> = previous
                .as_deref()
                .map(serde_json::from_str)
                .transpose()
                .map_err(|_| Error::Storage)?;
            if previous.is_none_or(|previous| {
                previous.profile_revision != value.profile_revision
                    || previous.connection_revision != value.connection_revision
                    || previous.adapter != value.adapter
                    || previous.reasoning.confirmed.as_ref() != Some(evidence)
            }) {
                return Err(Error::StaleBudgetSnapshot);
            }
        }
        value.revision = revision.checked_add(1).ok_or(Error::Overflow)?;
        let data = serde_json::to_string(&value).map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO resource_token_model_versions VALUES(?,?,?,?,?)")
            .bind(&value.profile_id)
            .bind(value.revision)
            .bind(value.profile_revision)
            .bind(value.connection_revision)
            .bind(data)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        // A live originating profile must confirm its own contract. A late
        // correction to a retired profile can use a newly confirmed equivalent.
        sqlx::query(
            "UPDATE companion_executions SET recovery_profile_id=?1,recovery_contract_revision=?2
             WHERE connection_id=?3 AND model=?4 AND overrun=1 AND overrun_cleared=0
               AND settlement='Settled' AND (profile_id=?1 OR NOT EXISTS(
                   SELECT 1 FROM active_model_profiles p WHERE p.id=companion_executions.profile_id
               ))",
        )
        .bind(&profile.id)
        .bind(value.revision)
        .bind(&connection.id)
        .bind(&profile.model_id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        Ok(TokenModelReceipt {
            revision: value.revision,
        })
    }
    pub async fn load_token_model(&self, profile: &str) -> Result<LoadedTokenModel, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let loaded = load_in(&mut tx, profile).await?;
        tx.commit().await.map_err(storage)?;
        Ok(loaded)
    }
}

#[cfg(test)]
#[path = "../tests/support/token_model_contracts.rs"]
mod product_contracts;

#[cfg(test)]
mod resident_default_tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn default_resident_model_uses_active_profile_and_clears_only_on_retirement() {
        let store = Generation2Store::memory().await.unwrap();
        let pool = &store.resources().pool;
        let connection = uuid::Uuid::new_v4().to_string();
        let profile = uuid::Uuid::new_v4().to_string();
        let other = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO connections VALUES(?,1,?)")
            .bind(&connection)
            .bind(json!({"id":connection,"revision":1}).to_string())
            .execute(pool)
            .await
            .unwrap();
        for id in [&profile, &other] {
            sqlx::query("INSERT INTO model_profiles VALUES(?,1,?,?)")
                .bind(id)
                .bind(&connection)
                .bind(json!({"id":id,"revision":1,"connectionId":connection}).to_string())
                .execute(pool)
                .await
                .unwrap();
        }
        let initial = store.player_settings().await.unwrap();
        assert_eq!(initial.default_resident_model_profile_id, None);
        assert_eq!(initial.default_resident_model_revision, 0);
        store
            .save_default_resident_model(Some(&profile), 0)
            .await
            .unwrap();
        assert_eq!(
            store.save_default_resident_model(Some(&other), 0).await,
            Err(Error::Conflict)
        );
        let world = uuid::Uuid::new_v4().to_string();
        let resident = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO worlds VALUES(?,1,1,?)")
            .bind(&world)
            .bind(json!({"id":world,"revision":1,"markdown":"WORLD"}).to_string())
            .execute(pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO agents VALUES(?,1,?,?,?)")
            .bind(&resident)
            .bind(&world)
            .bind(&profile)
            .bind(json!({"id":resident,"worldId":world,"revision":1,"markdown":"SOUL","modelProfileId":profile}).to_string())
            .execute(pool).await.unwrap();
        assert_eq!(
            store.delete_profile(&profile, 1).await,
            Err(Error::ModelInUse)
        );
        store.delete_profile(&other, 1).await.unwrap();
        let selected = store.player_settings().await.unwrap();
        assert_eq!(
            selected.default_resident_model_profile_id.as_deref(),
            Some(profile.as_str())
        );
        assert_eq!(selected.default_resident_model_revision, 1);

        store.save_default_resident_model(None, 1).await.unwrap();
        let assigned: String = sqlx::query_scalar("SELECT model_profile_id FROM agents WHERE id=?")
            .bind(&resident)
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(assigned, profile);
        store
            .save_default_resident_model(Some(&profile), 2)
            .await
            .unwrap();
        sqlx::query("UPDATE agents SET model_profile_id=NULL WHERE id=?")
            .bind(&resident)
            .execute(pool)
            .await
            .unwrap();
        store.delete_profile(&profile, 1).await.unwrap();
        let cleared = store.player_settings().await.unwrap();
        assert_eq!(cleared.default_resident_model_profile_id, None);
        assert_eq!(cleared.default_resident_model_revision, 4);
        assert_eq!(
            store.save_default_resident_model(Some(&profile), 4).await,
            Err(Error::InvalidInput)
        );
        let executions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM resource_executions")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(executions, 0);
    }
}
