//! Review-owned, finite format checks. Each selected trial still uses the
//! existing persistent single-generation approval, claim and ConnectionTest account.
use super::*;

pub(crate) const FORMAT_CHECK_VERSION: &str = "model-format-check-v1";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FormatTrial {
    Responses,
    ChatCompletions,
    ResponsesNone,
}

#[cfg(any(feature = "app-shell", test))]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelFormatReview {
    pub review_id: String,
    pub base_url: String,
    pub connection_name: String,
    pub model_id: String,
    pub instructions: &'static str,
    pub input: &'static str,
    pub output_limit: u32,
    pub per_trial_tokens: String,
    pub max_tokens: String,
    pub max_generations: u8,
    pub try_chat: bool,
    pub try_none: bool,
    pub expires_at_ms: i64,
}

#[cfg(any(feature = "app-shell", test))]
pub(crate) struct PreparedModelFormatCheck {
    pub first: PreparedResourceProbe,
    pub chat: Option<PreparedResourceProbe>,
    pub none: Option<PreparedResourceProbe>,
    review: ModelFormatReview,
    pub binding: String,
    pub profile_id: String,
}

#[cfg(any(feature = "app-shell", test))]
impl PreparedModelFormatCheck {
    pub(crate) fn signal(&self) -> &SignalPermit {
        &self.first.signal
    }

    pub(crate) fn review(&self) -> &ModelFormatReview {
        &self.review
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FormatResultReason {
    Accepted,
    FormatUnsupported,
    Authentication,
    EndpointOrModelUnknown,
    RateLimited,
    ProviderUnavailable,
    ProviderRejected,
    InvalidResponse,
    SecurityRejected,
    #[cfg(any(feature = "app-shell", test))]
    Timeout,
    #[cfg(any(feature = "app-shell", test))]
    Interrupted,
    #[cfg(any(feature = "app-shell", test))]
    ConditionsChanged,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FormatAccounting {
    Settled,
    Unknown,
    Overrun,
    #[cfg(any(feature = "app-shell", test))]
    Unavailable,
}

#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FormatAttempt {
    pub trial: FormatTrial,
    pub execution_id: String,
    pub http_status: Option<u16>,
    pub reason: FormatResultReason,
    pub accepted: bool,
    pub accounting: FormatAccounting,
    pub total: Option<String>,
    pub reported_input: Option<String>,
    pub reported_output: Option<String>,
    pub reasoning_tokens: Option<String>,
}

#[cfg(any(feature = "app-shell", test))]
impl FormatAttempt {
    pub(crate) fn confirmed(&self) -> bool {
        self.accepted && self.accounting == FormatAccounting::Settled
    }
}

#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelFormatCandidate {
    pub id: String,
    pub adapter: &'static str,
    pub summary_non_reasoning: bool,
    #[serde(skip)]
    pub profile_id: String,
    #[serde(skip)]
    pub binding: String,
}

impl ModelFormatCandidate {
    pub(crate) async fn validate_save(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        value: &crate::resource_model::TokenModelSetting,
    ) -> Result<(), Error> {
        use crate::resource_model::{ReasoningEvidenceSource, ReasoningMode};
        let observed = value
            .reasoning
            .confirmed
            .as_ref()
            .is_some_and(|confirmation| {
                confirmation.source == ReasoningEvidenceSource::ModelFormatCheck
            });
        if self.profile_id != value.profile_id || self.adapter != value.adapter {
            return Err(Error::Conflict);
        }
        if observed
            && (!self.summary_non_reasoning
                || value
                    .reasoning
                    .confirmed
                    .as_ref()
                    .is_none_or(|confirmation| {
                        confirmation.efforts.len() != 1
                            || !confirmation.efforts.contains(&ReasoningMode::NonReasoning)
                    }))
        {
            return Err(Error::Conflict);
        }
        if source_in(tx, &value.profile_id, "", true, false)
            .await?
            .binding
            != self.binding
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        Ok(())
    }
}

#[cfg(any(feature = "app-shell", test))]
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelFormatResult {
    pub attempts: Vec<FormatAttempt>,
    pub candidate: Option<ModelFormatCandidate>,
    pub stopped_before_second: bool,
}

#[cfg(any(feature = "app-shell", test))]
pub(crate) async fn format_binding_current(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &str,
    binding: &str,
) -> Result<bool, Error> {
    match source_in(tx, profile, "", true, false).await {
        Ok(source) => Ok(source.binding == binding),
        Err(Error::Storage | Error::InvariantViolation | Error::Overflow) => Err(Error::Storage),
        Err(_) => Ok(false),
    }
}

#[cfg(any(feature = "app-shell", test))]
impl Generation2Store {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare_model_format_check(
        &self,
        profile: &str,
        profile_revision: i64,
        connection_revision: i64,
        try_chat: bool,
        try_none: bool,
        signal: SignalPermit,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<PreparedModelFormatCheck, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        self.resources().recover_connection_issues().await?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let world: String = sqlx::query_scalar("SELECT id FROM worlds WHERE singleton=1")
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::GateClosed)?;
        let first_id = uuid::Uuid::new_v4().to_string();
        // The owned plan can approve at most one alternative after consuming
        // its initial single-use review. Unchosen scopes have no approval.
        let first = source_in(&mut tx, profile, &first_id, true, true).await?;
        if (first.profile.revision, first.connection.revision)
            != (profile_revision, connection_revision)
        {
            return Err(Error::Conflict);
        }
        let chat = if try_chat {
            Some(
                source_in(
                    &mut tx,
                    profile,
                    &uuid::Uuid::new_v4().to_string(),
                    true,
                    true,
                )
                .await?,
            )
        } else {
            None
        };
        let none = if try_none {
            Some(
                source_in(
                    &mut tx,
                    profile,
                    &uuid::Uuid::new_v4().to_string(),
                    true,
                    true,
                )
                .await?,
            )
        } else {
            None
        };
        tx.commit().await.map_err(storage)?;

        let context = i64::from(first.profile.context_limit);
        let output = first.profile.max_output;
        let max_generations = 1 + u8::from(try_chat || try_none);
        let mut review = ModelFormatReview {
            review_id: String::new(),
            base_url: first.route.base_url().into(),
            connection_name: first.connection.name.clone(),
            model_id: first.profile.model_id.clone(),
            instructions: PROBE_SYSTEM,
            input: PROBE_INPUT,
            output_limit: output,
            per_trial_tokens: context.to_string(),
            max_tokens: (context * i64::from(max_generations)).to_string(),
            max_generations,
            try_chat,
            try_none,
            expires_at_ms: 0,
        };
        let binding = first.binding.clone();
        let prepare = async |source: Source, trial: FormatTrial| {
            let payload =
                FrozenResourcePayload::for_format_check(&source.profile.model_id, output, trial)?;
            let identity = source.identity(&payload)?;
            self.prepare_probe_source(
                world.clone(),
                source,
                payload,
                identity,
                context,
                signal.clone(),
                clock,
                reading,
            )
            .await
        };
        let first = prepare(first, FormatTrial::Responses).await?;
        review.review_id = first.review().budget.review_id.clone();
        review.expires_at_ms = first.review().budget.expires_at_ms;
        let chat = match chat {
            Some(source) => Some(prepare(source, FormatTrial::ChatCompletions).await?),
            None => None,
        };
        let none = match none {
            Some(source) => Some(prepare(source, FormatTrial::ResponsesNone).await?),
            None => None,
        };
        Ok(PreparedModelFormatCheck {
            first,
            chat,
            none,
            review,
            binding,
            profile_id: profile.into(),
        })
    }
}
