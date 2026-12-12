use super::{admission, Driver, Request, Worker};
use crate::{
    catalog::{ConnectionDto, ProfileDto},
    resource_model::TokenModelSetting,
    route_policy::PlaintextConsent,
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Settings {
    pub world_token_limit: i64,
    pub models: Vec<Model>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RoutePolicy {
    addresses: Vec<SocketAddr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interface: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ca_pem: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Model {
    pub connection_id: Uuid,
    pub profile_id: Uuid,
    pub model: String,
    pub route: String,
    pub auth_mode: String,
    pub context_limit: u32,
    pub max_output_tokens: u32,
    pub input_method: String,
    pub route_policy: RoutePolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    capability: Option<Capability>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Capability {
    api: String,
    revision: u32,
    evidence_sha256: String,
    support: crate::resource_model::ReasoningSupport,
    decision: crate::resource_model::ReasoningMode,
    utterance: crate::resource_model::ReasoningMode,
    summary: crate::resource_model::ReasoningMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    confirmed: Option<crate::resource_model::ConfirmedReasoning>,
}
impl Capability {
    fn reasoning(&self, model: &Model) -> Result<crate::resource_model::PurposeReasoning, Error> {
        let official = model.route == "https://api.openai.com/v1";
        let api = if official {
            "OpenAIResponses"
        } else {
            "CompatibleResponses"
        };
        if self.api != api
            || self.revision != 1
            || (!official && model.input_method != "Unavailable")
            || self.evidence_sha256.len() != 64
            || !self
                .evidence_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::InvalidInput);
        }
        Ok(crate::resource_model::PurposeReasoning {
            support: self.support,
            decision: self.decision,
            utterance: self.utterance,
            summary: self.summary,
            confirmed: self.confirmed.clone(),
        })
    }
}

impl Model {
    pub(crate) fn ca(&self) -> Result<Option<reqwest::Certificate>, Error> {
        self.route_policy
            .ca_pem
            .as_ref()
            .map(|pem| {
                if pem.len() > 16384
                    || !pem.starts_with("-----BEGIN CERTIFICATE-----")
                    || !pem.trim_end().ends_with("-----END CERTIFICATE-----")
                    || pem.contains("PRIVATE KEY")
                {
                    return Err(Error::InvalidInput);
                }
                reqwest::Certificate::from_pem(pem.as_bytes()).map_err(|_| Error::InvalidInput)
            })
            .transpose()
    }

    pub(crate) fn fingerprint(&self) -> Result<String, Error> {
        let value = serde_json::to_value(self).map_err(|_| Error::InvalidInput)?;
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&value).map_err(|_| Error::InvalidInput)?)
        ))
    }

    pub(super) async fn register(&self, driver: &Driver) -> Result<(), Error> {
        let url = crate::route_policy::endpoint_url(&self.route)?;
        if url.scheme() != "https"
            || self.connection_id.is_nil()
            || self.profile_id.is_nil()
            || !matches!(self.auth_mode.as_str(), "none" | "bearer")
            || !matches!(
                self.input_method.as_str(),
                "Unavailable" | "OpenAIExactInputTokens"
            )
            || self.route_policy.addresses.is_empty()
            || self.route_policy.addresses.len() > 32
            || self.route_policy.addresses.windows(2).any(|p| p[0] >= p[1])
            || self
                .route_policy
                .addresses
                .iter()
                .any(|a| Some(a.port()) != url.port_or_known_default())
        {
            return Err(Error::InvalidInput);
        }
        self.ca()?;
        let reasoning = self
            .capability
            .as_ref()
            .map(|c| c.reasoning(self))
            .transpose()?
            .unwrap_or_default();
        let evidence_source = self.capability.as_ref().map_or_else(
            || "approved experiment definition".to_string(),
            |c| format!("{} v{} sha256={}", c.api, c.revision, c.evidence_sha256),
        );
        let store = driver.store();
        let connection = self.connection_id.to_string();
        let profile = self.profile_id.to_string();
        store
            .save_connection(ConnectionDto {
                id: connection.clone(),
                name: connection.clone(),
                url: self.route.clone(),
                auth_mode: self.auth_mode.clone(),
                revision: 0,
            })
            .await?;
        store
            .save_profile(ProfileDto {
                id: profile.clone(),
                connection_id: connection,
                model_id: self.model.clone(),
                context_limit: self.context_limit,
                max_output: self.max_output_tokens,
                count_towards_world_budget: true,
                verification: "Manual".into(),
                source: "approved experiment definition".into(),
                confirmed_at: String::new(),
                revision: 0,
            })
            .await?;
        store
            .save_token_model(
                &Uuid::new_v4().to_string(),
                TokenModelSetting {
                    profile_id: profile.clone(),
                    profile_revision: 1,
                    connection_revision: 1,
                    revision: 0,
                    model_name: self.model.clone(),
                    adapter: "OpenAIResponses".into(),
                    input_method: self.input_method.clone(),
                    total_output_confirmed: self.input_method == "OpenAIExactInputTokens",
                    evidence_source,
                    reasoning,
                },
            )
            .await?;
        sqlx::query("INSERT INTO experiment_https_models VALUES(?,?,?)")
            .bind(profile)
            .bind(self.connection_id.to_string())
            .bind(serde_json::to_string(self).map_err(|_| Error::InvalidInput)?)
            .execute(&store.resources().pool)
            .await
            .map_err(|_| Error::Storage)?;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProfileRef {
    profile_id: Uuid,
}

impl Worker {
    pub(super) async fn mutate_https_credential(
        &self,
        set: bool,
        profile: Uuid,
        operation: Uuid,
        revision: i64,
    ) -> Result<crate::credential_commands::CredentialReceipt, &'static str> {
        use std::io::Read;
        let driver = if set {
            self.stopped_driver().await?
        } else {
            if self.running.is_some() {
                return Err("QuiescenceRequired");
            }
            self.driver.as_deref().ok_or("ReadinessBlocked")?
        };
        let model = self.https_model(profile).await?;
        if model.auth_mode != "bearer" {
            return Err("CredentialUnavailable");
        }
        let command = crate::credential_commands::CredentialMutation {
            command_id: operation.to_string(),
            connection_id: model.connection_id.to_string(),
            connection_revision: 1,
            credential_revision: revision,
        };
        if set {
            let mut secret = zeroize::Zeroizing::new(String::new());
            std::io::stdin()
                .lock()
                .take(16385)
                .read_to_string(&mut secret)
                .map_err(|_| "InvalidInput")?;
            if secret.is_empty()
                || secret.len() > 16384
                || !secret.bytes().all(|b| b.is_ascii_graphic())
            {
                return Err("InvalidInput");
            }
            driver.store_credential(&command, secret, true).await
        } else {
            driver.remove_credential(&command, true).await
        }
        .map_err(|_| "CredentialUnavailable")
    }

    pub(super) async fn stopped_driver(&self) -> Result<&Driver, &'static str> {
        let driver = self.driver.as_deref().ok_or("ReadinessBlocked")?;
        if self.running.is_some()
            || self.blocked
            || !driver
                .experiment_progress()
                .await
                .map_err(|_| "ReadinessBlocked")?
                .ready_stopped
        {
            return Err("QuiescenceRequired");
        }
        Ok(driver)
    }

    pub(super) async fn https_model(&self, profile: Uuid) -> Result<Model, &'static str> {
        let pool = &self
            .driver
            .as_ref()
            .ok_or("ReadinessBlocked")?
            .store()
            .resources()
            .pool;
        let body: String =
            sqlx::query_scalar("SELECT body FROM experiment_https_models WHERE profile=?")
                .bind(profile.to_string())
                .fetch_optional(pool)
                .await
                .map_err(|_| "ReadinessBlocked")?
                .ok_or("HttpsConfigurationRequired")?;
        serde_json::from_str(&body).map_err(|_| "ReadinessBlocked")
    }

    pub(super) async fn https_configuration(
        &self,
        request: &Request<'_>,
    ) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        let driver = self.stopped_driver().await?;
        let reference: ProfileRef =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let model = self.https_model(reference.profile_id).await?;
        let connection = model.connection_id.to_string();
        let credential = driver
            .store()
            .credential_state(&connection)
            .await
            .map_err(|_| "CredentialUnavailable")?;
        if request.method == "approveHttpsRoute" {
            let prior: Option<(String, i64)> = sqlx::query_as(
                "SELECT connection_id,revision FROM route_approval_receipts WHERE command_id=?",
            )
            .bind(request.operation_id.to_string())
            .fetch_optional(&driver.store().resources().pool)
            .await
            .map_err(|_| "ReadinessBlocked")?;
            if let Some((prior, revision)) = prior {
                if prior != connection {
                    return Err("IdConflict");
                }
                return Ok(json!({"routeRevision":revision,"connectionId":connection}));
            }
            let review = driver
                .review_connection_route(&connection, 1, model.route_policy.interface, true)
                .await
                .map_err(|_| "RouteUnavailable")?;
            let observed = review
                .addresses
                .iter()
                .map(|s| s.parse::<SocketAddr>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "RouteMismatch")?;
            if review.url != model.route
                || review.auth_mode != model.auth_mode
                || review.plaintext
                || observed != model.route_policy.addresses
            {
                return Err("RouteMismatch");
            }
            // Re-observe and persist the native snapshot using the product's bounded review.
            let receipt = driver
                .approve_connection_route(
                    &request.operation_id.to_string(),
                    &review.review_id,
                    PlaintextConsent::Denied,
                    true,
                )
                .await
                .map_err(|_| "RouteMismatch")?;
            return Ok(json!({"routeRevision":receipt.revision,"connectionId":connection}));
        }
        Ok(
            json!({"connectionId":connection,"profileId":reference.profile_id,"route":model.route,
            "model":model.model,"configurationDigest":model.fingerprint().map_err(|_| "InvalidInput")?,
            "credential":credential}),
        )
    }

    pub(super) async fn register_allocation(
        &self,
        request: &Request<'_>,
    ) -> Result<Value, &'static str> {
        self.stopped_driver().await?;
        let evidence: admission::allocation::AllocationEvidence =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        if evidence.terms.lease.experiment != self.trial.experiment_id
            || evidence.terms.lease.trial != self.trial_id
        {
            return Err("ResourceUnavailable");
        }
        let (path, _pin) = self
            .trial
            .admission_path()
            .map_err(|_| "ResourceUnavailable")?;
        let ledger = self.open_registration_ledger(&path).await?;
        ledger
            .register_allocation(&evidence)
            .await
            .map_err(|_| "ResourceUnavailable")?;
        Ok(json!({"lease":evidence.terms.lease.id,"termsDigest":evidence.approved_terms_sha256}))
    }

    pub(super) async fn connection_test(
        &self,
        request: &Request<'_>,
    ) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        let reference: super::BudgetRef =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let driver = self.stopped_driver().await?;
        let pool = &driver.store().resources().pool;
        let command = request.operation_id.to_string();
        let trial = self.trial_id.to_string();
        let approval = reference.id.to_string();
        let prior: Option<(String, String, u32, String)> = sqlx::query_as(
            "SELECT trial,approval,version,status FROM experiment_probe_operations WHERE id=?",
        )
        .bind(&command)
        .fetch_optional(pool)
        .await
        .map_err(|_| "ReadinessBlocked")?;
        if let Some((previous, grant, version, status)) = prior {
            if previous != trial || grant != approval || version != reference.version {
                return Err("IdConflict");
            }
            return if status == "Completed" {
                Ok(json!({"completed":true}))
            } else {
                Err("ReconciliationRequired")
            };
        }
        let budget = self
            .budget_for(Some(&reference), true)
            .await?
            .ok_or("ApprovalRequired")?;
        let (path, _pin) = self
            .trial
            .admission_path()
            .map_err(|_| "ResourceUnavailable")?;
        let ledger = admission::Ledger::open(&path)
            .await
            .map_err(|_| "ResourceUnavailable")?;
        let grant = ledger
            .load_grant(reference.id, reference.version)
            .await
            .map_err(|_| "ApprovalRequired")?;
        if !grant.purposes.iter().any(|s| s == "ConnectionTest")
            || !["system", "fixedConnectionTest"]
                .iter()
                .all(|k| grant.data.iter().any(|s| s == k))
        {
            return Err("ApprovalRequired");
        }
        let review = driver
            .review_connection_probe(&grant.profile_id.to_string(), grant.ceiling.tokens, true)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        sqlx::query("INSERT INTO experiment_probe_operations VALUES(?,?,?,?,'Pending')")
            .bind(&command)
            .bind(&trial)
            .bind(&approval)
            .bind(reference.version)
            .execute(pool)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        let ok = driver
            .approve_connection_probe(&command, &review.budget.review_id, true)
            .await
            .is_ok()
            && Box::pin(driver.execute_probe_with_budget(
                &review.budget.review_id,
                true,
                Some(budget.clone()),
            ))
            .await
            .is_ok();
        budget
            .finish_owner()
            .await
            .map_err(|_| "ResourceUnavailable")?;
        sqlx::query("UPDATE experiment_probe_operations SET status=? WHERE id=?")
            .bind(if ok { "Completed" } else { "Blocked" })
            .bind(&command)
            .execute(pool)
            .await
            .map_err(|_| "ReadinessBlocked")?;
        if ok {
            Ok(json!({"completed":true}))
        } else {
            Err("ReconciliationRequired")
        }
    }

    pub(super) async fn preflight_https(
        &self,
        request: &Request<'_>,
    ) -> Result<Value, &'static str> {
        self.check_revision(request)?;
        let reference: super::BudgetRef =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        self.budget_for(Some(&reference), true).await?;
        Ok(
            json!({"approvalId":reference.id,"version":reference.version,"ready":true,"sentRequests":0}),
        )
    }

    pub(super) async fn validate_https_grant(
        &self,
        grant: &admission::Grant,
    ) -> Result<Model, &'static str> {
        let (model, route) = self.inspect_https_binding(grant).await?;
        match (model.auth_mode.as_str(), grant.credential_revision) {
            ("none", None) => {}
            ("bearer", Some(revision)) => {
                let reference = crate::credential_commands::DispatchCredentialRef {
                    connection_id: model.connection_id.to_string(),
                    connection_revision: grant.connection_revision,
                    credential_revision: revision,
                    consent_revision: grant.route_revision,
                };
                self.stopped_driver()
                    .await?
                    .store()
                    .dispatch_credential(&reference, &route)
                    .await
                    .map_err(|_| "CredentialUnavailable")?;
            }
            _ => return Err("CredentialUnavailable"),
        }
        Ok(model)
    }

    pub(super) async fn inspect_https_binding(
        &self,
        grant: &admission::Grant,
    ) -> Result<(Model, crate::route_policy::RouteSnapshot), &'static str> {
        let driver = self.stopped_driver().await?;
        let model = self.https_model(grant.profile_id).await?;
        let baseline: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='experiment_capture_policy')").fetch_one(&driver.store().resources().pool).await.map_err(|_| "ReadinessBlocked")?;
        if baseline && (grant.issuer_public_key.is_none() || model.capability.is_none()) {
            return Err("ReadinessBlocked");
        }
        if grant.transport != admission::TransportClass::Https
            || grant.connection_id != model.connection_id
            || grant.model != model.model
            || grant.provider_api.as_deref() != model.capability.as_ref().map(|c| c.api.as_str())
            || grant.route != model.route
            || grant.max_output_tokens != model.max_output_tokens
            || grant.configuration_sha256.as_deref()
                != Some(&model.fingerprint().map_err(|_| "InvalidInput")?)
        {
            return Err("ReadinessBlocked");
        }
        let snapshot = driver
            .store()
            .load_token_model(&grant.profile_id.to_string())
            .await
            .map_err(|_| "ReadinessBlocked")?;
        let mut tx = driver
            .store()
            .resources()
            .pool
            .begin()
            .await
            .map_err(|_| "ReadinessBlocked")?;
        let route = crate::storage::SqliteStore::approved_route_in(
            &mut tx,
            &model.connection_id.to_string(),
            grant.connection_revision,
        )
        .await
        .map_err(|_| "RouteUnavailable")?;
        crate::resource_ledger::ResourceLedger::connection_ready_in(
            &mut tx,
            &model.connection_id.to_string(),
        )
        .await
        .map_err(|_| "ReadinessBlocked")?;
        crate::storage::SqliteStore::connection_route_approval_in(
            &mut tx,
            &model.connection_id.to_string(),
            grant.connection_revision,
            grant.route_revision,
            &route,
        )
        .await
        .map_err(|_| "RevisionMismatch")?;
        tx.commit().await.map_err(|_| "ReadinessBlocked")?;
        if snapshot.connection().revision != grant.connection_revision
            || snapshot.profile().revision != grant.profile_revision
            || snapshot.contract().revision() != grant.contract_revision
        {
            return Err("RevisionMismatch");
        }
        Ok((model, route))
    }
}

#[cfg(test)]
mod fixed_material_admission_tests {
    use super::*;
    use crate::resource_model::{
        ConfirmedReasoning, ReasoningEvidenceSource, ReasoningMode, ReasoningSupport,
    };

    #[test]
    fn exact_count_for_astra_does_not_enable_exact_count_for_compatible_deepseek() {
        let mut capability = Capability {
            api: "OpenAIResponses".into(),
            revision: 1,
            evidence_sha256: "a".repeat(64),
            support: ReasoningSupport::Unknown,
            decision: ReasoningMode::Default,
            utterance: ReasoningMode::Default,
            summary: ReasoningMode::Low,
            confirmed: Some(ConfirmedReasoning {
                source: ReasoningEvidenceSource::OfficialSpecification,
                efforts: [ReasoningMode::Low].into_iter().collect(),
            }),
        };
        let mut model = Model {
            connection_id: Uuid::new_v4(),
            profile_id: Uuid::new_v4(),
            model: "gpt-6.3-astra".into(),
            route: "https://api.openai.com/v1".into(),
            auth_mode: "bearer".into(),
            context_limit: 58_000,
            max_output_tokens: 8_000,
            input_method: "OpenAIExactInputTokens".into(),
            route_policy: RoutePolicy {
                addresses: vec![],
                interface: None,
                ca_pem: None,
            },
            capability: None,
        };
        let official = capability.reasoning(&model).unwrap();
        assert_eq!(official.summary, ReasoningMode::Low);
        assert_eq!(official.decision, ReasoningMode::Default);

        model.model = "DeepSeek-V4.1-Flash-1017".into();
        model.route = "https://compatible.invalid/v1".into();
        capability.api = "CompatibleResponses".into();
        capability.support = ReasoningSupport::ResponsesNone;
        capability.summary = ReasoningMode::NonReasoning;
        capability.confirmed = None;
        assert!(matches!(
            capability.reasoning(&model),
            Err(Error::InvalidInput)
        ));
        model.input_method = "Unavailable".into();
        assert_eq!(
            capability.reasoning(&model).unwrap().summary,
            ReasoningMode::NonReasoning
        );
    }
}
