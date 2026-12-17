//! Adapter from the frozen native request and the G2 settlement evidence.
use super::{Claim, Cost, Grant, Ledger, Refusal, TransportClass};
use crate::{
    generation2::Generation2Store, resource_ledger::RequestIdentity,
    resource_payload::FrozenResourcePayload, route_policy::RouteSnapshot, transport::ModelEndpoint,
};
use mederium_domain::Error;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Duplicate => Error::AlreadySent,
            Refusal::Limit
            | Refusal::Unapproved
            | Refusal::Expired
            | Refusal::ResourceUnavailable => Error::GateClosed,
            Refusal::Unresolved | Refusal::MissingEvidence => Error::AccountingReviewRequired,
            Refusal::Storage => Error::Storage,
        }
    }
}

#[derive(Clone)]
pub(crate) struct DispatchBudget {
    ledger: Ledger,
    grant: Grant,
    pub(crate) tls_root: Option<reqwest::Certificate>,
    pub(crate) owner: Option<Uuid>,
    pub(crate) approval_context: Option<String>,
}

pub(crate) struct DispatchReservation {
    ledger: Ledger,
    claim: Claim,
    endpoint: ModelEndpoint,
    class: TransportClass,
    owner: Option<Uuid>,
    route: RouteSnapshot,
    approval_context: Option<String>,
}

fn digest_wire(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}

pub(crate) fn utc_ms() -> Result<i64, Refusal> {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Refusal::Expired)?
            .as_millis(),
    )
    .map_err(|_| Refusal::Expired)
}

impl DispatchBudget {
    pub fn new(ledger: Ledger, grant: Grant) -> Self {
        Self {
            ledger,
            grant,
            tls_root: None,
            owner: None,
            approval_context: None,
        }
    }

    pub(crate) async fn finish_owner(&self) -> Result<(), Error> {
        if let Some(owner) = self.owner {
            self.ledger.release_owner(&self.grant, owner).await?;
        }
        Ok(())
    }

    pub(crate) fn phase(&self) -> u32 {
        self.grant.phase
    }

    pub(crate) fn permits_sockets(&self) -> bool {
        self.grant.transport == TransportClass::Https
    }

    pub fn actual_request(
        &self,
        id: &str,
        identity: &RequestIdentity,
        route: &RouteSnapshot,
        payload: &FrozenResourcePayload,
        endpoint: ModelEndpoint,
    ) -> Result<DispatchReservation, Refusal> {
        let counting = endpoint == ModelEndpoint::ResponseInputTokens;
        if !counting && endpoint != ModelEndpoint::Responses {
            return Err(Refusal::Unapproved);
        }
        let body = if counting {
            payload.count_body()
        } else {
            payload.generation_body()
        };
        let wire: Value = serde_json::from_slice(body).map_err(|_| Refusal::Unapproved)?;
        let input = wire
            .get("input")
            .and_then(Value::as_array)
            .ok_or(Refusal::Unapproved)?;
        if input.len() != 2
            || input[0]["role"] != "system"
            || input[1]["role"] != "user"
            || wire["truncation"] != "disabled"
            || (!counting
                && (wire["store"] != false
                    || wire["stream"] != false
                    || wire["max_output_tokens"] != payload.max_output_tokens()))
        {
            return Err(Refusal::Unapproved);
        }
        let facts = identity.facts();
        if wire["model"] != facts.model_id
            || payload.model_id() != facts.model_id
            || (!counting && facts.payload_sha256 != digest_wire(body))
        {
            return Err(Refusal::Unapproved);
        }
        let user = input[1]["content"].as_str().ok_or(Refusal::Unapproved)?;
        let data = if payload.purpose() == crate::resource_ledger::TokenPurpose::ConnectionTest {
            if user != "こんにちは。" {
                return Err(Refusal::Unapproved);
            }
            vec!["system".to_owned(), "fixedConnectionTest".to_owned()]
        } else if payload.purpose() == crate::resource_ledger::TokenPurpose::Summary
            && payload.version() == crate::memory::h1::VERSION
        {
            // The versioned H1 request replaces the legacy object with an
            // array of the same resident's frozen memory sources.
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Candidate<'a> {
                id: &'a str,
                #[serde(rename = "text")]
                _text: std::borrow::Cow<'a, str>,
            }
            let rows: Vec<&serde_json::value::RawValue> =
                serde_json::from_str(user).map_err(|_| Refusal::Unapproved)?;
            if facts.prompt_version != payload.version()
                || input[0]["content"] != crate::memory::h1::SYSTEM
                || rows.is_empty()
            {
                return Err(Refusal::Unapproved);
            }
            for row in rows {
                let json = row.get();
                // Require object syntax, then parse the original text to reject duplicate fields.
                if !json.starts_with('{') {
                    return Err(Refusal::Unapproved);
                }
                let candidate: Candidate<'_> =
                    serde_json::from_str(json).map_err(|_| Refusal::Unapproved)?;
                if candidate.id.is_empty() {
                    return Err(Refusal::Unapproved);
                }
            }
            vec!["system".to_owned(), "ownMemorySource".to_owned()]
        } else {
            let body_data: Value = serde_json::from_str(user).map_err(|_| Refusal::Unapproved)?;
            let own = body_data.as_object().ok_or(Refusal::Unapproved)?;
            std::iter::once("system".to_owned())
                .chain(own.keys().cloned())
                .collect()
        };
        let purpose = if counting {
            format!("Count:{}", payload.purpose().value())
        } else {
            payload.purpose().value().to_owned()
        };
        Ok(DispatchReservation {
            ledger: self.ledger.clone(),
            endpoint,
            class: self.grant.transport,
            owner: self.owner,
            approval_context: self.approval_context.clone(),
            route: route.clone(),
            claim: Claim {
                approval: self.grant.id,
                approval_version: self.grant.version,
                experiment: self.grant.experiment,
                trial: self.grant.trial,
                phase: self.grant.phase,
                execution: Uuid::parse_str(id).map_err(|_| Refusal::Unapproved)?,
                route: route.base_url().to_owned(),
                model: payload.model_id().to_owned(),
                connection_id: Uuid::parse_str(&facts.connection_id)
                    .map_err(|_| Refusal::Unapproved)?,
                profile_id: Uuid::parse_str(&facts.profile_id).map_err(|_| Refusal::Unapproved)?,
                connection_revision: facts.connection_revision,
                route_revision: facts.route_revision,
                profile_revision: facts.profile_revision,
                contract_revision: facts.contract_revision,
                credential_revision: facts.credential_revision,
                purpose,
                data,
                wire_bytes: body.len(),
                output_tokens: if counting {
                    0
                } else {
                    payload.max_output_tokens()
                },
                wire_digest: digest_wire(body),
                transport: self.grant.transport,
            },
        })
    }

    pub async fn settle_g2(
        &self,
        id: &str,
        store: &Generation2Store,
        counting: bool,
    ) -> Result<(), Error> {
        self.settle_revision(id, store, counting, None).await
    }

    pub(super) async fn settle_revision(
        &self,
        id: &str,
        store: &Generation2Store,
        counting: bool,
        operation: Option<Uuid>,
    ) -> Result<(), Error> {
        // Query G2 only after its own immutable facts and required account versions commit.
        let facts: Option<(i64, i64, Option<i64>, Option<i64>)> = if counting {
            sqlx::query_as(
                "SELECT 1,input_tokens,input_tokens,NULL FROM resource_metadata_completions
                 WHERE count_id=? AND status='Complete'",
            )
            .bind(id)
            .fetch_optional(&store.resources().pool)
            .await
        } else {
            sqlx::query_as(
                "SELECT u.revision,u.total,
                   CASE WHEN json_extract(u.evidence,'$.input.source')='Reported'
                        THEN json_extract(u.evidence,'$.input.tokens') END,
                   CASE WHEN json_extract(u.evidence,'$.output.source')='Reported'
                        THEN json_extract(u.evidence,'$.output.tokens') END
                 FROM resource_effective_usage u
                 JOIN resource_communication_facts c USING(execution_id)
                 WHERE u.execution_id=? AND u.status='Known' AND (c.status='Response' OR EXISTS(SELECT 1 FROM resource_usage_revisions z JOIN resource_usage_reviews v ON v.id=z.review_id WHERE z.execution_id=u.execution_id AND z.revision=u.revision AND v.source='ProviderStatement'))
                 AND NOT EXISTS (SELECT 1 FROM resource_required_accounts a
                   WHERE a.execution_id=u.execution_id AND NOT EXISTS (
                    SELECT 1 FROM resource_account_versions v WHERE v.execution_id=a.execution_id
                    AND v.account=a.account AND v.usage_revision=u.revision AND v.overrun=0))",
            )
            .bind(id)
            .fetch_optional(&store.resources().pool)
            .await
        }
        .map_err(|_| Error::Storage)?;
        let claim = self.ledger.read_claim(id).await?;
        if claim.approval != self.grant.id
            || claim.approval_version != self.grant.version
            || claim.trial != self.grant.trial
            || claim.experiment != self.grant.experiment
        {
            return Err(Error::GateClosed);
        }
        let Some((revision, tokens, input, output)) = facts else {
            if !counting {
                let overrun: Option<i64> = sqlx::query_scalar(
                    "SELECT u.revision FROM resource_effective_usage u
                     WHERE u.execution_id=? AND EXISTS (SELECT 1 FROM resource_account_versions v
                         WHERE v.execution_id=u.execution_id AND v.usage_revision=u.revision AND v.overrun=1)",
                ).bind(id).fetch_optional(&store.resources().pool).await.map_err(|_| Error::Storage)?;
                if let Some(revision) = overrun {
                    self.ledger.record_overrun(&claim, revision).await?;
                }
            }
            return Err(Error::AccountingReviewRequired);
        };
        // G2 can account a successful compatible-provider result using local estimates.
        // A partial report can leave one locally estimated component in G2's total.
        // Keep the full external hold until both billable components have provider evidence.
        if self.grant.transport == TransportClass::Https
            && !counting
            && (input.is_none() || output.is_none())
        {
            return Err(Error::AccountingReviewRequired);
        }
        if !(0..=self.grant.ceiling.tokens).contains(&tokens) {
            self.ledger.record_overrun(&claim, revision).await?;
            return Err(Error::AccountingReviewRequired);
        }
        let cost = match &self.grant.pricing {
            Some(pricing) => {
                let token_cap = pricing
                    .max_input_tokens
                    .checked_add(i64::from(claim.output_tokens))
                    .ok_or(Error::Overflow)?;
                let totals_match = match (input, output) {
                    (Some(input), Some(output)) => input.checked_add(output) == Some(tokens),
                    _ => true,
                };
                if tokens > token_cap || !totals_match {
                    self.ledger.record_overrun(&claim, revision).await?;
                    return Err(Error::AccountingReviewRequired);
                }
                match pricing.settle(input, output, claim.output_tokens, counting) {
                    Ok(cost) => cost,
                    Err(_) => {
                        self.ledger.record_overrun(&claim, revision).await?;
                        return Err(Error::AccountingReviewRequired);
                    }
                }
            }
            None => Cost::Conservative(self.grant.ceiling.cost),
        };
        self.ledger
            .settle_cost(&claim, revision, tokens, cost, operation)
            .await?;
        Ok(())
    }
}

impl DispatchReservation {
    pub(crate) fn is_socket(&self) -> bool {
        self.class == TransportClass::Https
    }

    pub(crate) fn expects_credential(&self) -> bool {
        self.claim.credential_revision.is_some()
    }

    pub async fn before_wire(
        &self,
        endpoint: ModelEndpoint,
        route: &RouteSnapshot,
        body: &[u8],
    ) -> Result<(), Refusal> {
        if self.endpoint != endpoint
            || &self.route != route
            || self.claim.route != route.base_url()
            || self.claim.wire_bytes != body.len()
            || self.claim.wire_digest != digest_wire(body)
        {
            return Err(Refusal::Unapproved);
        }
        self.ledger
            .reserve_wire(
                &self.claim,
                self.owner,
                self.approval_context.as_deref(),
                utc_ms,
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        experiment::admission::{Allocation, Lease, ResourceCondition, Totals},
        resource_gateway::NativeHttpSource,
        route_policy::AuthMode,
        transport::{PinnedTransport, RawWire, RequestEvidence, TransportFailure, TransportLimits},
    };
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        time::Duration,
    };

    #[derive(Default)]
    struct CountingWire(AtomicUsize);

    impl RawWire for CountingWire {
        fn respond(
            &self,
            endpoint: ModelEndpoint,
            _: &[u8],
        ) -> Result<(u16, Vec<u8>), TransportFailure> {
            self.0.fetch_add(1, Ordering::Relaxed);
            let response: &[u8] = match endpoint {
                ModelEndpoint::ResponseInputTokens => br#"{"input_tokens":10}"#,
                ModelEndpoint::Responses => br#"{"output":[]}"#,
                _ => return Err(TransportFailure::InvalidConfiguration),
            };
            Ok((200, response.to_vec()))
        }
    }

    #[tokio::test]
    async fn h1_count_rejects_invalid_candidates_before_wire() {
        check_h1_candidates(ModelEndpoint::ResponseInputTokens).await;
    }

    #[tokio::test]
    async fn h1_generation_rejects_invalid_candidates_before_wire() {
        check_h1_candidates(ModelEndpoint::Responses).await;
    }

    async fn check_h1_candidates(endpoint: ModelEndpoint) {
        let (store, draft) = crate::resource_gateway::tests::fixture().await;
        let approval = draft.revalidate_route(&store, draft.route()).await.unwrap();
        let facts = draft.identity().facts();
        let counting = endpoint == ModelEndpoint::ResponseInputTokens;
        let purpose = if counting { "Count:Summary" } else { "Summary" };
        let good = r#"[ {"id":"E001","text":"合成経験"}, {"text":"別の経験","id":"E002"} ]"#;
        let cases = [
            ("positional", r#"[["E001","合成経験"]]"#),
            (
                "mixed",
                r#"[{"id":"E001","text":"合成経験"},["E002","別の経験"]]"#,
            ),
            ("empty-array", "[]"),
            ("outer-object", r#"{"id":"E001","text":"合成経験"}"#),
            ("non-object-row", "[null]"),
            ("missing-id", r#"[{"text":"合成経験"}]"#),
            ("missing-text", r#"[{"id":"E001"}]"#),
            (
                "unknown-field",
                r#"[{"id":"E001","text":"合成経験","extra":true}]"#,
            ),
            ("empty-id", r#"[{"id":"","text":"合成経験"}]"#),
            ("wrong-id-type", r#"[{"id":1,"text":"合成経験"}]"#),
            ("wrong-text-type", r#"[{"id":"E001","text":false}]"#),
            (
                "duplicate-id-field",
                r#"[{"id":"E001","id":"E002","text":"合成経験"}]"#,
            ),
            (
                "duplicate-text-field",
                r#"[{"id":"E001","text":"合成経験","text":"別の経験"}]"#,
            ),
            ("wrong-system", good),
            ("wrong-version", good),
            ("wrong-purpose", good),
            ("missing-memory-scope", good),
            ("valid", good),
        ];

        for (name, input) in cases {
            let (mut grant, _) = crate::experiment::admission_contract::fixture();
            grant.route = draft.route().base_url().into();
            grant.model.clone_from(&facts.model_id);
            grant.connection_id = Uuid::parse_str(&facts.connection_id).unwrap();
            grant.profile_id = Uuid::parse_str(&facts.profile_id).unwrap();
            grant.connection_revision = facts.connection_revision;
            grant.route_revision = facts.route_revision;
            grant.profile_revision = facts.profile_revision;
            grant.contract_revision = facts.contract_revision;
            grant.credential_revision = facts.credential_revision;
            grant.expires_ms = utc_ms().unwrap() + 60_000;
            grant.max_wire_bytes = 16_384;
            grant.purposes = vec![if name == "wrong-purpose" {
                if counting { "Summary" } else { "Count:Summary" }.into()
            } else {
                purpose.into()
            }];
            grant.data = vec!["system".into()];
            if name != "missing-memory-scope" {
                grant.data.push("ownMemorySource".into());
            }
            let lease = Lease {
                id: Uuid::new_v4(),
                experiment: grant.experiment,
                trial: grant.trial,
                keys: vec!["offline-h1".into()],
                allocation: Allocation::UnrestrictedAuthorized,
                allocation_proof_sha256: "a".repeat(64),
                valid_until_ms: grant.expires_ms,
                observation: None,
            };
            grant.resource = ResourceCondition::Unrestricted {
                lease: Some(lease.id),
            };
            let dir = std::env::temp_dir().join(format!("mederium-h1-scope-{}", Uuid::new_v4()));
            std::fs::create_dir(&dir).unwrap();
            let ledger = Ledger::create(&dir.join("admission.sqlite"), &grant)
                .await
                .unwrap();
            ledger.record_lease(&lease).await.unwrap();
            let budget = DispatchBudget::new(ledger.clone(), grant.clone());
            let payload =
                FrozenResourcePayload::for_memory_job(&facts.model_id, 30, input, true).unwrap();
            let payload = if name == "wrong-system" {
                payload.with_test_h1_system("Different synthetic system", input)
            } else {
                payload
            };
            let mut actual_facts = facts.clone();
            actual_facts.payload_sha256 = digest_wire(payload.generation_body());
            actual_facts.prompt_version = if name == "wrong-version" {
                "wrong-h1-version".into()
            } else {
                payload.version().into()
            };
            let identity = RequestIdentity::from_native_facts(actual_facts).unwrap();
            let wire = Arc::<CountingWire>::default();
            let body = if counting {
                payload.count_body()
            } else {
                payload.generation_body()
            };

            let (classified, accepted) = match budget.actual_request(
                &Uuid::new_v4().to_string(),
                &identity,
                draft.route(),
                &payload,
                endpoint,
            ) {
                Err(refusal) => {
                    assert_eq!(refusal, Refusal::Unapproved, "{purpose}/{name}");
                    (false, false)
                }
                Ok(reservation) => {
                    assert_eq!(reservation.claim.data, ["system", "ownMemorySource"]);
                    let transport = PinnedTransport::new_at_endpoint(
                        &approval,
                        draft.route(),
                        AuthMode::None,
                        facts.route_revision,
                        TransportLimits {
                            connect: Duration::from_secs(1),
                            body_idle: Duration::from_secs(1),
                            total: Duration::from_secs(10),
                            max_body: 1024,
                        },
                        endpoint,
                    )
                    .unwrap()
                    .with_test_wire(wire.clone())
                    .with_experiment_reservation(reservation);
                    let (_keep, mut cancel) = tokio::sync::watch::channel(false);
                    match transport.post_chat(body, &mut cancel, draft.signal()).await {
                        Ok(_) => (true, true),
                        Err(error) => {
                            assert_eq!(
                                (error.kind, error.evidence),
                                (TransportFailure::GateClosed, RequestEvidence::NotDispatched),
                                "{purpose}/{name}"
                            );
                            (true, false)
                        }
                    }
                }
            };

            let totals = ledger.totals(&grant.trial).await.unwrap();
            let fake_sends = wire.0.load(Ordering::Relaxed);
            ledger.close().await;
            std::fs::remove_file(dir.join("admission.sqlite")).unwrap();
            std::fs::remove_dir(&dir).unwrap();
            let reaches_final_reservation =
                matches!(name, "valid" | "wrong-purpose" | "missing-memory-scope");
            assert_eq!(classified, reaches_final_reservation, "{purpose}/{name}");
            if name == "valid" {
                assert!(accepted, "{purpose}/{name}");
                assert_eq!(
                    (totals.held, totals.spent, fake_sends),
                    (grant.ceiling, Default::default(), 1),
                    "{purpose}/{name}"
                );
            } else {
                assert_eq!(
                    (accepted, totals, fake_sends),
                    (false, Totals::default(), 0),
                    "{purpose}/{name}"
                );
            }
        }
        store.close().await;
    }
}
