//! Fixed public probe source. It accepts no resident/Memory/user prompt and
//! constructs no HTTP authority until a finite explicit scope is approved.
use crate::{
    catalog::{ConnectionDto, ProfileDto},
    dispatch_permit::{DispatchPermit, SignalPermit},
    generation2::Generation2Store,
    resource_ledger::{
        NativeRequestFacts, ProbeCountScope, ProbeCountScopeReceipt, ProbeCountScopeReview,
        RequestIdentity, ResourceClockSession, ResourceLedger,
    },
    resource_model::LoadedTokenModel,
    resource_payload::FrozenResourcePayload,
    route_policy::RouteSnapshot,
    storage::SqliteStore,
};
use mederium_domain::{budget::ClockReading, Error};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
mod format_check;
pub(crate) use format_check::*;
pub(crate) const PROBE_SYSTEM: &str =
    "接続確認です。次の架空の挨拶へ短く返答してください。外部操作やツールは使用しません。";
pub(crate) const PROBE_INPUT: &str = "こんにちは。";

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
struct Source {
    generation: String,
    model: Option<LoadedTokenModel>,
    profile: ProfileDto,
    connection: ConnectionDto,
    model_name: String,
    binding: String,
    route: RouteSnapshot,
    route_revision: i64,
    credential_revision: Option<i64>,
    guard_revision: i64,
    fingerprint: String,
    retained_probe: i64,
}
async fn source_in(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &str,
    generation: &str,
    format: bool,
    for_dispatch: bool,
) -> Result<Source, Error> {
    crate::storage::ensure_stopped_in(tx).await?;
    let mode: (String, i64) =
        sqlx::query_as("SELECT mode,revision FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if mode.0 != "Native" {
        return Err(Error::GateClosed);
    }
    let model = if format {
        None
    } else {
        Some(crate::resource_model::load_in(tx, profile).await?)
    };
    let (profile, connection, model_name, contract_revision) = if let Some(model) = &model {
        (
            model.profile().clone(),
            model.connection().clone(),
            model.model_name().to_owned(),
            Some(model.contract().revision()),
        )
    } else {
        let profile = crate::catalog::profile_in(tx, profile).await?;
        let data: String = sqlx::query_scalar("SELECT data FROM connections WHERE id=?")
            .bind(&profile.connection_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        let connection: ConnectionDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
        let editing: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_commands WHERE status='Accepted' AND target IN (?,?))")
            .bind(format!("profile:{}", profile.id)).bind(format!("connection:{}", connection.id))
            .fetch_one(&mut **tx).await.map_err(storage)?;
        if editing {
            return Err(Error::Conflict);
        }
        let revision: Option<i64> = sqlx::query_scalar(
            "SELECT max(revision) FROM resource_token_model_versions WHERE profile_id=?",
        )
        .bind(&profile.id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        let name = profile.model_id.clone();
        (profile, connection, name, revision)
    };
    let guard_revision = if format && for_dispatch {
        ResourceLedger::connection_ready_in(tx, &connection.id).await?
    } else {
        ResourceLedger::connection_guard_in(tx, &connection.id)
            .await?
            .0
    };
    let route = SqliteStore::approved_route_in(tx, &connection.id, connection.revision)
        .await
        .map_err(|error| match error {
            Error::GateClosed => Error::RouteApprovalRequired,
            other => other,
        })?;
    let route_revision: i64 = sqlx::query_scalar(
        "SELECT max(revision) FROM connection_route_approvals WHERE connection_id=?",
    )
    .bind(&connection.id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    let credential:Option<(i64,i64,Option<i64>,String)>=sqlx::query_as("SELECT config_revision,revision,generation,state FROM credential_states WHERE connection_id=?").bind(&connection.id).fetch_optional(&mut **tx).await.map_err(storage)?;
    let credential_revision = match connection.auth_mode.as_str() {
        "none" => None,
        "bearer" => match &credential {
            Some((revision, credential_revision, Some(_), state))
                if *revision == connection.revision && state == "Stored" =>
            {
                Some(*credential_revision)
            }
            _ => return Err(Error::CredentialUnavailable),
        },
        _ => return Err(Error::GateClosed),
    };
    let retained_probe: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(h.held),0) FROM resource_probe_holds h
         JOIN resource_executions e ON e.id=h.execution_id
         WHERE ((? AND json_extract(e.identity,'$.connectionId')=?)
             OR (NOT ? AND json_extract(e.identity,'$.profileId')=?)) AND e.id!=?",
    )
    .bind(format)
    .bind(&connection.id)
    .bind(format)
    .bind(&profile.id)
    .bind(generation)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if format && for_dispatch && retained_probe != 0 {
        return Err(Error::AccountingReviewRequired);
    }
    let digest = |value: serde_json::Value| format!("{:x}", Sha256::digest(value.to_string()));
    let binding = digest(serde_json::json!({
        "profile": profile, "contractRevision": contract_revision, "connection": connection,
        "route": {"base":route.base_url(),"addresses":route.addresses(),"network":route.network_identity(),
                  "interface":route.interface(),"revision":route_revision},
        "credential": credential, "policy": format.then_some(FORMAT_CHECK_VERSION),
    }));
    // The world is deliberately not part of the safety fingerprint: an
    // explicit connection check is bound to its connection, model, route and
    // credential, so adding, switching or deleting an unrelated world neither
    // changes nor invalidates a pending review or approved probe.
    let fingerprint = digest(serde_json::json!({
        "binding": binding, "guardRevision": guard_revision, "mode": mode,
        "retainedProbe": retained_probe, "generation": generation,
    }));
    Ok(Source {
        generation: generation.into(),
        model,
        profile,
        connection,
        model_name,
        binding,
        route,
        route_revision,
        credential_revision,
        guard_revision,
        fingerprint,
        retained_probe,
    })
}
impl Source {
    fn identity(&self, payload: &FrozenResourcePayload) -> Result<RequestIdentity, Error> {
        let facts = NativeRequestFacts {
            connection_id: self.connection.id.clone(),
            connection_name: self.connection.name.clone(),
            profile_id: self.profile.id.clone(),
            model_id: self.profile.model_id.clone(),
            model_name: self.model_name.clone(),
            connection_revision: self.connection.revision,
            profile_revision: self.profile.revision,
            count_towards_world_budget: true,
            contract_revision: self
                .model
                .as_ref()
                .map_or(0, |model| model.contract().revision()),
            route_revision: self.route_revision,
            credential_revision: self.credential_revision,
            agent_revision: None,
            memory_revision: None,
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: self.fingerprint.clone(),
        };
        if self.model.is_some() {
            RequestIdentity::from_native_facts(facts)
        } else {
            RequestIdentity::for_format_check(facts)
        }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceProbeReview {
    pub budget: ProbeCountScopeReview,
    pub connection_name: String,
    pub model_id: String,
    pub model_name: String,
    pub retained_probe_tokens: String,
}
pub struct PreparedResourceProbe {
    owner: uuid::Uuid,
    /// Explicit connection checks are recorded without a world; the
    /// world-bound ledger API remains available for its existing callers.
    world: Option<String>,
    source: Source,
    pub(crate) payload: FrozenResourcePayload,
    identity: RequestIdentity,
    signal: SignalPermit,
    review: ResourceProbeReview,
}
pub struct ApprovedResourceProbe {
    owner: uuid::Uuid,
    world: Option<String>,
    source: Source,
    payload: FrozenResourcePayload,
    identity: RequestIdentity,
    signal: SignalPermit,
    scope: ProbeCountScope,
    receipt: ProbeCountScopeReceipt,
}
async fn validate(
    store: &Generation2Store,
    owner: uuid::Uuid,
    source: &Source,
    signal: &SignalPermit,
) -> Result<(), Error> {
    if owner != store.resources().owner_instance() || !signal.is_current() {
        return Err(Error::GateClosed);
    }
    let mut tx = store.resources().pool.begin().await.map_err(storage)?;
    let current = source_in(
        &mut tx,
        &source.profile.id,
        &source.generation,
        source.model.is_none(),
        true,
    )
    .await?;
    if current.fingerprint != source.fingerprint || !signal.is_current() {
        return Err(Error::StaleBudgetSnapshot);
    }
    tx.commit().await.map_err(storage)
}
impl PreparedResourceProbe {
    pub fn identity(&self) -> &RequestIdentity {
        &self.identity
    }
    pub fn review(&self) -> &ResourceProbeReview {
        &self.review
    }
    #[cfg(feature = "app-shell")]
    pub(crate) async fn validate_review(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        mut now: ClockReading,
    ) -> Result<(), Error> {
        if now.utc_ms >= self.review.budget.expires_at_ms {
            return Err(Error::GateClosed);
        }
        // Polling checks the last trusted UTC anchor and current monotonic age.
        // Approval separately observes the clock and validates the request.
        now.utc_ms = clock.observed_reading().ok_or(Error::GateClosed)?.utc_ms;
        validate(store, self.owner, &self.source, &self.signal).await?;
        store
            .resources()
            .validate_probe_review(&self.review.budget.review_id, &self.identity, clock, now)
            .await
    }

    pub async fn approve(
        self,
        store: &Generation2Store,
        command: &str,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(ProbeCountScopeReceipt, Option<ApprovedResourceProbe>), Error> {
        validate(store, self.owner, &self.source, &self.signal).await?;
        let approved = store
            .resources()
            .approve_probe_count_scope(
                command,
                &self.review.budget.review_id,
                &self.identity,
                clock,
                reading,
            )
            .await?;
        let receipt = approved.receipt;
        let draft = approved.scope.map(|scope| ApprovedResourceProbe {
            owner: self.owner,
            world: self.world,
            source: self.source,
            payload: self.payload,
            identity: self.identity,
            signal: self.signal,
            scope,
            receipt: receipt.clone(),
        });
        Ok((receipt, draft))
    }
}
impl ApprovedResourceProbe {
    pub fn identity(&self) -> &RequestIdentity {
        &self.identity
    }
    pub fn payload(&self) -> &FrozenResourcePayload {
        &self.payload
    }
    pub fn generation_id(&self) -> &str {
        &self.receipt.execution_id
    }
    /// The world that owns this probe, or `None` when the explicit
    /// connection check was approved without a world.
    pub fn world_id(&self) -> Option<&str> {
        self.world.as_deref()
    }
    pub fn route(&self) -> &RouteSnapshot {
        &self.source.route
    }
    pub fn count_scope(&self) -> &ProbeCountScope {
        &self.scope
    }
    pub fn receipt(&self) -> &ProbeCountScopeReceipt {
        &self.receipt
    }
    pub fn signal(&self) -> &SignalPermit {
        &self.signal
    }
    pub fn token_contract(&self) -> &mederium_domain::resources::model::ModelTokenContract {
        self.source
            .model
            .as_ref()
            .expect("counted probe requires a saved contract")
            .contract()
    }
    pub(crate) fn context_limit(&self) -> i64 {
        i64::from(self.source.profile.context_limit)
    }
    pub fn connection_guard_revision(&self) -> i64 {
        self.source.guard_revision
    }
    pub async fn validate_source(&self, store: &Generation2Store) -> Result<(), Error> {
        validate(store, self.owner, &self.source, &self.signal).await
    }
    pub async fn validate_scope(
        &self,
        store: &Generation2Store,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        self.validate_source(store).await?;
        store
            .resources()
            .validate_probe_count_scope(&self.scope, &self.identity, clock, reading)
            .await
    }
}
impl Generation2Store {
    pub async fn prepare_resource_probe(
        &self,
        profile: &str,
        max_tokens: i64,
        signal: SignalPermit,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<PreparedResourceProbe, Error> {
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        // Called under the exclusive stopped native operation. Materialize
        // terminal issues before capturing the explicit probe's guard revision.
        self.resources().recover_connection_issues().await?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let generation = uuid::Uuid::new_v4().to_string();
        let source = source_in(&mut tx, profile, &generation, false, true).await?;
        // A response check is connection/model scoped and recorded as a
        // world-independent ConnectionTest: never by creating or selecting a
        // world, and never invalidated by an unrelated world change.
        let world = None;
        let model = source.model.as_ref().ok_or(Error::InvariantViolation)?;
        let profile = &source.profile;
        // Keep the historic counted probe small. Local reasoning models may need
        // their configured output allowance to produce a visible greeting.
        let (payload, max_tokens) = if model.supports_counted_probe() {
            (
                FrozenResourcePayload::for_probe(&profile.model_id, profile.max_output.min(16))?,
                max_tokens,
            )
        } else {
            // Without exact counting, ask permission for the full configured context.
            // No estimated input or hidden reasoning count is treated as verified.
            let context = i64::from(profile.context_limit);
            if max_tokens < context {
                return Err(Error::ProbeContextLimitRequired);
            }
            let payload =
                FrozenResourcePayload::for_compatible_probe(&profile.model_id, profile.max_output)?;
            (
                crate::resource_binding::bind_payload(model, payload)?,
                context,
            )
        };
        let identity = source.identity(&payload)?;
        tx.commit().await.map_err(storage)?;
        self.prepare_probe_source(
            world, source, payload, identity, max_tokens, signal, clock, reading,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn prepare_probe_source(
        &self,
        world: Option<String>,
        source: Source,
        payload: FrozenResourcePayload,
        identity: RequestIdentity,
        max_tokens: i64,
        signal: SignalPermit,
        clock: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<PreparedResourceProbe, Error> {
        let generation = &source.generation;
        let budget = match &world {
            Some(world) => {
                self.resources()
                    .review_probe_count_scope(
                        world, generation, &payload, &identity, max_tokens, clock, reading,
                    )
                    .await?
            }
            None => {
                self.resources()
                    .review_probe_count_scope_unowned(
                        generation, &payload, &identity, max_tokens, clock, reading,
                    )
                    .await?
            }
        };
        if !signal.is_current() {
            return Err(Error::GateClosed);
        }
        let review = ResourceProbeReview {
            budget,
            connection_name: source.connection.name.clone(),
            model_id: source.profile.model_id.clone(),
            model_name: source.model_name.clone(),
            retained_probe_tokens: source.retained_probe.to_string(),
        };
        Ok(PreparedResourceProbe {
            owner: self.resources().owner_instance(),
            world,
            source,
            payload,
            identity,
            signal,
            review,
        })
    }
}
#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn native_probe_contains_only_a_fixed_public_sample_and_requires_current_explicit_approval(
    ) {
        let (store, signal) = crate::resource_binding::tests::fixture().await;
        let catalog = store.catalog().await.unwrap();
        let profile = &catalog.profiles[0];
        let connection = &catalog.connections[0];
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&store.resources().pool)
            .await
            .unwrap();
        let route = crate::route_policy::RouteSnapshot::new(
            &connection.url,
            &["8.8.8.8:443".parse().unwrap()],
            "offline-network",
            None,
        )
        .unwrap();
        let service = crate::route_consents::RouteConsentService::new();
        let review = service
            .review(store.native_catalog(), &connection.id, 1, &route, 0)
            .await
            .unwrap();
        service
            .approve_generation2(
                &store,
                "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaac",
                &review.review_id,
                crate::route_policy::PlaintextConsent::Denied,
                &route,
                1,
            )
            .await
            .unwrap();
        let mut clock = store.resources().clock_session().await.unwrap();
        let now = mederium_domain::budget::ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        store
            .resources()
            .observe_clock(&mut clock, now)
            .await
            .unwrap();
        let probe = store
            .prepare_resource_probe(&profile.id, 1000, signal.permit(), &clock, now)
            .await
            .unwrap();
        let wire = String::from_utf8_lossy(probe.payload.generation_body());
        assert!(wire.contains("こんにちは。"));
        for private in [
            "own SOUL",
            "WORLD must",
            "SOUL",
            "MEMORY",
            "resident",
            "staminaLevel",
            "activityKind",
        ] {
            assert!(!wire.contains(private));
        }
        assert_eq!(probe.identity().facts().agent_revision, None);
        assert_eq!(probe.identity().facts().memory_revision, None);
        assert_eq!(probe.review().budget.max_generations, 1);
        assert_eq!(probe.review().budget.max_metadata_requests, 1);
        assert!(store
            .resources()
            .world(&catalog.world.unwrap().id)
            .await
            .unwrap()
            .is_none());
        let (_, approved) = probe
            .approve(&store, "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb", &clock, now)
            .await
            .unwrap();
        let approved = approved.unwrap();
        approved.validate_source(&store).await.unwrap();
        // Conditional accounting fixture only: its own new probe reservation
        // must not invalidate the captured source or alter the world budget.
        let bound = mederium_domain::resources::usage::ReservationBound::new(
            37,
            16,
            4096,
            Some(mederium_domain::resources::usage::BoundEvidence::VerifiedRemoteCount),
        )
        .unwrap();
        let reservation = store
            .resources()
            .review_probe_budget_unowned(
                approved.generation_id(),
                crate::resource_ledger::ProbeBudget::Counted(bound),
                approved.identity(),
                &clock,
                now,
            )
            .await
            .unwrap();
        store
            .resources()
            .approve_token_probe(
                "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                &reservation.review_id,
                approved.identity(),
                &clock,
                now,
            )
            .await
            .unwrap();
        approved.validate_source(&store).await.unwrap();
        store
            .resources()
            .cancel_unclaimed(approved.generation_id())
            .await
            .unwrap();
        signal.close();
        assert!(approved.validate_source(&store).await.is_err());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_counts")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        store.close().await;
    }
}

#[cfg(test)]
#[tokio::test]
async fn format_check_reviews_two_bounded_attempts_without_a_saved_contract() {
    let (store, signal) = crate::resource_binding::tests::fixture().await;
    let catalog = store.catalog().await.unwrap();
    let connection = &catalog.connections[0];
    let mut profile = catalog.profiles[0].clone();
    profile.id = uuid::Uuid::new_v4().to_string();
    profile.revision = 0;
    store.save_profile(profile.clone()).await.unwrap();
    profile.revision = 1;
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let route = crate::route_policy::RouteSnapshot::new(
        &connection.url,
        &["8.8.8.8:443".parse().unwrap()],
        "offline-network",
        None,
    )
    .unwrap();
    let service = crate::route_consents::RouteConsentService::new();
    let review = service
        .review(store.native_catalog(), &connection.id, 1, &route, 0)
        .await
        .unwrap();
    service
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            crate::route_policy::PlaintextConsent::Denied,
            &route,
            1,
        )
        .await
        .unwrap();
    let mut clock = store.resources().clock_session().await.unwrap();
    let now = mederium_domain::budget::ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    store
        .resources()
        .observe_clock(&mut clock, now)
        .await
        .unwrap();
    let prepared = store
        .prepare_model_format_check(
            &profile.id,
            profile.revision,
            connection.revision,
            true,
            true,
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    assert_eq!(prepared.review().max_generations, 2);
    assert_eq!(
        prepared.review().max_tokens,
        (2 * i64::from(profile.context_limit)).to_string()
    );
    assert_eq!(prepared.review().output_limit, profile.max_output);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[cfg(test)]
#[tokio::test]
async fn format_check_runs_without_any_world_and_never_creates_or_selects_one() {
    let (store, signal) = crate::resource_binding::tests::worldless_probe_fixture().await;
    let catalog = store.catalog().await.unwrap();
    assert!(catalog.world.is_none());
    let connection = &catalog.connections[0];
    let profile = &catalog.profiles[0];
    let mut clock = store.resources().clock_session().await.unwrap();
    let now = mederium_domain::budget::ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    store
        .resources()
        .observe_clock(&mut clock, now)
        .await
        .unwrap();
    let prepared = store
        .prepare_model_format_check(
            &profile.id,
            profile.revision,
            connection.revision,
            false,
            true,
            signal.permit(),
            &clock,
            now,
        )
        .await
        .expect("format check must not require an observation world");
    assert_eq!(prepared.review().max_generations, 2);
    let (_, approved) = prepared
        .first
        .approve(&store, "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb", &clock, now)
        .await
        .unwrap();
    let approved = approved.expect("approved format check");
    assert_eq!(approved.world_id(), None);
    let worldless_scopes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_probe_scope_reviews WHERE world_id IS NULL",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(worldless_scopes, 2);
    // No token reservation exists until execution starts.
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_probe_reviews")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM worlds")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_send_intents")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[cfg(test)]
#[tokio::test]
async fn approved_response_probe_records_connection_test_without_a_world() {
    let (store, signal) = crate::resource_binding::tests::worldless_probe_fixture().await;
    let catalog = store.catalog().await.unwrap();
    assert!(catalog.world.is_none());
    let profile = &catalog.profiles[0];
    let mut clock = store.resources().clock_session().await.unwrap();
    let now = mederium_domain::budget::ClockReading {
        utc_ms: 1000,
        monotonic_ms: 0,
    };
    store
        .resources()
        .observe_clock(&mut clock, now)
        .await
        .unwrap();
    let prepared = store
        .prepare_resource_probe(&profile.id, 4096, signal.permit(), &clock, now)
        .await
        .expect("response check must not require an observation world");
    assert_eq!(prepared.review().budget.max_generations, 1);
    let (_, approved) = prepared
        .approve(&store, "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbc", &clock, now)
        .await
        .unwrap();
    let approved = approved.expect("approved response probe");
    assert_eq!(approved.world_id(), None);
    approved.validate_source(&store).await.unwrap();
    // The counted execution is reserved when the approved probe runs, and a
    // probe without a world records a world-independent ConnectionTest row.
    let bound = mederium_domain::resources::usage::ReservationBound::new(
        37,
        16,
        53,
        Some(mederium_domain::resources::usage::BoundEvidence::VerifiedRemoteCount),
    )
    .unwrap();
    let budget = crate::resource_ledger::ProbeBudget::Counted(bound);
    let reservation = store
        .resources()
        .review_probe_budget_unowned(
            approved.generation_id(),
            budget,
            approved.identity(),
            &clock,
            now,
        )
        .await
        .unwrap();
    store
        .resources()
        .approve_token_probe(
            "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbd",
            &reservation.review_id,
            approved.identity(),
            &clock,
            now,
        )
        .await
        .unwrap();
    let (world_id, scope, purpose): (Option<String>, String, String) =
        sqlx::query_as("SELECT world_id,scope,purpose FROM resource_executions WHERE id=?")
            .bind(approved.generation_id())
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    assert_eq!(world_id, None);
    assert_eq!(scope, "ConnectionTest");
    assert_eq!(purpose, "ConnectionTest");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM worlds")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[cfg(test)]
#[tokio::test]
async fn pending_model_checks_stay_valid_across_world_switch_and_deletion() {
    use crate::catalog::WorldDto;
    let (store, signal, clock) = crate::resource_binding::tests::assessed_fixture().await;
    let catalog = store.catalog().await.unwrap();
    let connection = &catalog.connections[0];
    let profile = &catalog.profiles[0];
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let now = clock.observed_reading().unwrap();
    // Both checks are pending while a world is currently selected.
    let format = store
        .prepare_model_format_check(
            &profile.id,
            profile.revision,
            connection.revision,
            false,
            false,
            signal.permit(),
            &clock,
            now,
        )
        .await
        .unwrap();
    // Switch the selected world to a second world: the pending review is not
    // invalidated because it is bound to connection/model/route/credential.
    let other = uuid::Uuid::new_v4().to_string();
    store
        .save_world(WorldDto {
            id: other.clone(),
            name: "other".into(),
            markdown: "other".into(),
            revision: 0,
            interval_seconds: 180,
        })
        .await
        .unwrap();
    sqlx::query(
        "UPDATE worlds SET singleton=NULL WHERE id=(SELECT id FROM worlds WHERE singleton=1)",
    )
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("UPDATE worlds SET singleton=1 WHERE id=?")
        .bind(&other)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(store.catalog().await.unwrap().world.unwrap().id, other);
    let (_, approved) = format
        .first
        .approve(&store, "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbe", &clock, now)
        .await
        .expect("a world switch must not invalidate a pending format check");
    let approved = approved.expect("approved format check");
    assert_eq!(approved.world_id(), None);
    // The approved probe still validates. Its scope review and approval remain
    // world-independent even though a different world is now selected.
    approved.validate_source(&store).await.unwrap();
    let worldless_scopes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM resource_probe_scope_reviews WHERE generation_id=? AND world_id IS NULL",
    )
    .bind(approved.generation_id())
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(worldless_scopes, 1);
    let approvals: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_probe_scope_approvals")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(approvals, 1);
    store.close().await;
}

#[cfg(test)]
#[tokio::test]
async fn world_scope_execution_still_requires_a_world_after_0082() {
    use mederium_domain::resources::world::{Cycle, Policy};
    let (store, _signal) = crate::resource_binding::tests::fixture().await;
    let world_id = store.catalog().await.unwrap().world.unwrap().id;
    store
        .resources()
        .configure(
            &uuid::Uuid::new_v4().to_string(),
            &world_id,
            0,
            crate::resource_ledger::WorldConfiguration {
                policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let period: String =
        sqlx::query_scalar("SELECT current_period FROM world_token_settings WHERE world_id=?")
            .bind(&world_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
    let insert = |id: &str, world: Option<&str>| {
        let id = id.to_owned();
        let period = period.clone();
        let world = world.map(str::to_owned);
        let pool = store.resources().pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO resource_executions
                 (id,cohort_id,world_id,period_id,turn_id,scope,purpose,configuration_revision,identity,created_ms)
                 VALUES(?1,?1,?2,?3,NULL,'World','Decision',1,'{}',1)",
            )
            .bind(&id)
            .bind(world)
            .bind(&period)
            .execute(&pool)
            .await
        }
    };
    // A World-scope execution with no world is still rejected by the schema.
    assert!(insert(&uuid::Uuid::new_v4().to_string(), None)
        .await
        .is_err());
    // The same row with its world is accepted, so the rejection is specific
    // to the missing world.
    insert(&uuid::Uuid::new_v4().to_string(), Some(&world_id))
        .await
        .unwrap();
    store.close().await;
}

pub(crate) async fn validate_format_claim_in(
    tx: &mut Transaction<'_, Sqlite>,
    identity: &RequestIdentity,
    execution_id: &str,
) -> Result<(), Error> {
    let facts = identity.facts();
    let source = source_in(tx, &facts.profile_id, execution_id, true, true).await?;
    if source.fingerprint != facts.safety_sha256 {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(())
}
