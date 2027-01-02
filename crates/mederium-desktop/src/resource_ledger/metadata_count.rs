//! Finite native count receipts. These do not authorize HTTP or generation;
//! the gateway must first bind actual catalog, route, credentials and lifecycle.
use super::*;
use crate::{input_token_count::InputCountEvidence, resource_payload::FrozenResourcePayload};
use mederium_domain::resources::{
    model::{InputEstimator, InputUpperBound, ModelTokenContract},
    usage::{BoundEvidence, ReservationBound},
};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
pub struct ReservedMetadataCount {
    owner: uuid::Uuid,
    id: String,
    identity: RequestIdentity,
}
impl ReservedMetadataCount {
    pub(crate) fn check_owner(&self, ledger: &ResourceLedger) -> Result<(), Error> {
        if self.owner == ledger.instance_id {
            Ok(())
        } else {
            Err(Error::GateClosed)
        }
    }
    pub(crate) fn count_id(&self) -> &str {
        &self.id
    }
}
pub struct MetadataCountClaim {
    owner: uuid::Uuid,
    id: String,
}
impl MetadataCountClaim {
    pub fn count_id(&self) -> &str {
        &self.id
    }
}
pub struct CountedResourceInput {
    generation: String,
    payload_hash: String,
    output: i64,
    contract_revision: i64,
    input: i64,
}
impl CountedResourceInput {
    pub fn generation_id(&self) -> &str {
        &self.generation
    }
    /// Progress metric only; context admission still uses reservation().
    pub(crate) fn measured_input(
        &self,
        payload: &FrozenResourcePayload,
        contract: &ModelTokenContract,
    ) -> Result<i64, Error> {
        if payload.payload_sha256() != self.payload_hash
            || i64::from(payload.max_output_tokens()) != self.output
            || contract.revision() != self.contract_revision
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        Ok(self.input)
    }
    pub fn reservation(
        &self,
        payload: &FrozenResourcePayload,
        contract: &ModelTokenContract,
    ) -> Result<ReservationBound, Error> {
        if payload.payload_sha256() != self.payload_hash
            || i64::from(payload.max_output_tokens()) != self.output
            || contract.revision() != self.contract_revision
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        struct Count<'a>(&'a CountedResourceInput);
        impl InputEstimator for Count<'_> {
            fn upper_bound(&self, _: i64, bytes: &[u8]) -> Result<Option<InputUpperBound>, Error> {
                if format!("{:x}", Sha256::digest(bytes)) != self.0.payload_hash {
                    return Err(Error::StaleBudgetSnapshot);
                }
                Ok(Some(InputUpperBound::new(
                    self.0.input,
                    BoundEvidence::VerifiedRemoteCount,
                )?))
            }
        }
        payload.reservation(contract, &Count(self))
    }
}
async fn epoch_in(tx: &mut Transaction<'_, Sqlite>) -> Result<i64, Error> {
    super::clock::approval_epoch_in(tx).await
}
async fn fresh_in(
    tx: &mut Transaction<'_, Sqlite>,
    row: &sqlx::sqlite::SqliteRow,
    session: &ResourceClockSession,
) -> Result<(), Error> {
    let now = i64::try_from(
        session
            .observed_reading()
            .ok_or(Error::GateClosed)?
            .monotonic_ms,
    )
    .map_err(|_| Error::Overflow)?;
    if row.get::<String, _>("session_id") != session.review_session()
        || row.get::<i64, _>("clock_epoch") != epoch_in(tx).await?
        || now < row.get::<i64, _>("created_mono")
        || now >= row.get::<i64, _>("expires_mono")
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(())
}
pub(super) async fn validate_generation_in(
    tx: &mut Transaction<'_, Sqlite>,
    request: &PreparedResourceRequest,
    session: &ResourceClockSession,
) -> Result<(), Error> {
    let row=sqlx::query("SELECT m.*,h.status AS http_status,c.status AS completion,c.input_tokens FROM resource_metadata_counts m JOIN resource_metadata_claims d ON d.count_id=m.id JOIN resource_metadata_headers h ON h.count_id=m.id JOIN resource_metadata_completions c ON c.count_id=m.id WHERE m.generation_id=?").bind(request.execution_id()).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    fresh_in(tx, &row, session).await?;
    validate_generation_row(&row, request)
}
/// A completed fixed-payload count is immutable quantity evidence, never a
/// timed HTTP/send permission. Native callers separately prove current source,
/// clock, route/key revisions, whole-cohort admission and the one dispatch claim.
pub(super) async fn validate_frozen_generation_in(
    tx: &mut Transaction<'_, Sqlite>,
    request: &PreparedResourceRequest,
) -> Result<(), Error> {
    let row=sqlx::query("SELECT m.*,h.status AS http_status,c.status AS completion,c.input_tokens FROM resource_metadata_counts m JOIN resource_metadata_claims d ON d.count_id=m.id JOIN resource_metadata_headers h ON h.count_id=m.id JOIN resource_metadata_completions c ON c.count_id=m.id WHERE m.generation_id=?").bind(request.execution_id()).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    validate_generation_row(&row, request)
}
fn validate_generation_row(
    row: &sqlx::sqlite::SqliteRow,
    request: &PreparedResourceRequest,
) -> Result<(), Error> {
    let prompt_version = request.identity().facts().prompt_version.as_str();
    let valid_prompt = match request.purpose() {
        TokenPurpose::Decision => {
            prompt_version == crate::resource_decision_contract::DECISION_VERSION
        }
        TokenPurpose::Utterance => {
            prompt_version == crate::resource_decision_contract::UTTERANCE_VERSION
        }
        TokenPurpose::Summary => matches!(
            prompt_version,
            crate::memory::payload::SUMMARY_VERSION | crate::memory::h1::VERSION
        ),
        TokenPurpose::Stamina => prompt_version == "stamina-v1",
        TokenPurpose::MemoryTraits => false,
        TokenPurpose::ConnectionTest => prompt_version == "connection-test-v2",
    };
    if row.get::<String, _>("identity") != request.identity().encode()?
        || row.get::<String, _>("generation_sha256") != request.identity().facts().payload_sha256
        || row.get::<String, _>("completion") != "Complete"
        || !(200..300).contains(&row.get::<i64, _>("http_status"))
        || row.get::<i64, _>("input_tokens") != request.bound()?.input_upper()
        || row.get::<i64, _>("max_total_output") != request.bound()?.max_total_output()
        || !valid_prompt
        || request.bound()?.evidence() != BoundEvidence::VerifiedRemoteCount
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(())
}
impl ResourceLedger {
    pub(crate) async fn restore_completed_count(
        &self,
        draft: &crate::resource_binding::NativeResourceDraft,
    ) -> Result<Option<CountedResourceInput>, Error> {
        let row=sqlx::query("SELECT m.identity,m.generation_sha256,m.max_total_output,h.status AS http_status,c.status AS completion,c.input_tokens,d.count_id AS claimed FROM resource_metadata_counts m LEFT JOIN resource_metadata_claims d ON d.count_id=m.id LEFT JOIN resource_metadata_headers h ON h.count_id=m.id LEFT JOIN resource_metadata_completions c ON c.count_id=m.id WHERE m.generation_id=?").bind(draft.generation_id()).fetch_optional(&self.pool).await.map_err(storage)?;
        let Some(row) = row else { return Ok(None) };
        if row.get::<String, _>("identity") != draft.identity().encode()?
            || row.get::<String, _>("generation_sha256") != draft.payload().payload_sha256()
            || row.get::<i64, _>("max_total_output")
                != i64::from(draft.payload().max_output_tokens())
        {
            return Err(Error::StaleBudgetSnapshot);
        }
        if row.get::<Option<String>, _>("claimed").is_none()
            || !row
                .get::<Option<i64>, _>("http_status")
                .is_some_and(|s| (200..300).contains(&s))
            || row.get::<Option<String>, _>("completion").as_deref() != Some("Complete")
        {
            return Err(Error::AlreadySent);
        }
        Ok(Some(CountedResourceInput {
            generation: draft.generation_id().into(),
            payload_hash: draft.payload().payload_sha256(),
            output: i64::from(draft.payload().max_output_tokens()),
            contract_revision: draft.token_contract().revision(),
            input: row
                .get::<Option<i64>, _>("input_tokens")
                .ok_or(Error::Storage)?,
        }))
    }
    pub(crate) async fn validate_reserved_count(
        &self,
        reserved: &ReservedResourceRequest,
        payload: &FrozenResourcePayload,
        contract: &ModelTokenContract,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<(), Error> {
        reserved.check_owner(self)?;
        session.check_owner(self)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc).await?;
        let row=sqlx::query("SELECT e.agent_id,e.turn_id,e.purpose,e.identity,e.input_upper,e.output_upper,e.reservation_total,e.bound_evidence FROM resource_executions e WHERE e.id=?").bind(reserved.execution_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        if row.get::<String, _>("identity") != reserved.identity().encode()?
            || row.get::<String, _>("bound_evidence") != "VerifiedRemoteCount"
        {
            return Err(Error::GateClosed);
        }
        let bound = ReservationBound::new(
            row.get("input_upper"),
            row.get("output_upper"),
            row.get("reservation_total"),
            Some(BoundEvidence::VerifiedRemoteCount),
        )?;
        let request = PreparedResourceRequest {
            id: reserved.execution_id().into(),
            agent: row.get("agent_id"),
            turn: row.get("turn_id"),
            purpose: TokenPurpose::parse(&row.get::<String, _>("purpose"))?,
            bound: Some(bound),
            identity: reserved.identity().clone(),
        };
        validate_frozen_generation_in(&mut tx, &request).await?;
        let r=sqlx::query("SELECT c.input_tokens FROM resource_metadata_counts m JOIN resource_metadata_completions c ON c.count_id=m.id WHERE m.generation_id=? AND c.status='Complete'").bind(reserved.execution_id()).fetch_one(&mut *tx).await.map_err(storage)?;
        let counted = CountedResourceInput {
            generation: reserved.execution_id().into(),
            payload_hash: request.identity().facts().payload_sha256.clone(),
            output: bound.max_total_output(),
            contract_revision: request.identity().facts().contract_revision,
            input: r.get("input_tokens"),
        };
        if counted.reservation(payload, contract)? != bound {
            return Err(Error::StaleBudgetSnapshot);
        }
        tx.commit().await.map_err(storage)
    }
    /// Read-only receipt verification, not a dispatch permit. The native
    /// gateway must also revalidate current catalog/route/key/lifecycle sources.
    pub async fn validate_counted_request(
        &self,
        request: &PreparedResourceRequest,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc).await?;
        validate_generation_in(&mut tx, request, session).await?;
        tx.commit().await.map_err(storage)
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn prepare_metadata_count(
        &self,
        count: &str,
        generation: &str,
        payload: &FrozenResourcePayload,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<ReservedMetadataCount, Error> {
        self.prepare_metadata_count_in(None, count, generation, payload, identity, session, utc)
            .await
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn prepare_bound_metadata_count(
        &self,
        world: Option<&str>,
        count: &str,
        generation: &str,
        payload: &FrozenResourcePayload,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<ReservedMetadataCount, Error> {
        if let Some(world) = world {
            WorldId::parse(world)?;
        }
        self.prepare_metadata_count_in(world, count, generation, payload, identity, session, utc)
            .await
    }
    #[allow(clippy::too_many_arguments)]
    async fn prepare_metadata_count_in(
        &self,
        world: Option<&str>,
        count: &str,
        generation: &str,
        payload: &FrozenResourcePayload,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<ReservedMetadataCount, Error> {
        uuid(count)?;
        uuid(generation)?;
        session.check_owner(self)?;
        if count == generation
            || identity.facts().model_id != payload.model_id()
            || identity.facts().payload_sha256 != payload.payload_sha256()
            || identity.facts().prompt_version != payload.version()
        {
            return Err(Error::InvalidInput);
        }
        let now = i64::try_from(
            session
                .observed_reading()
                .ok_or(Error::GateClosed)?
                .monotonic_ms,
        )
        .map_err(|_| Error::Overflow)?;
        let expires = now.checked_add(120_000).ok_or(Error::Overflow)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc).await?;
        let epoch = epoch_in(&mut tx).await?;
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id IN (?,?) UNION ALL SELECT 1 FROM resource_metadata_counts WHERE id IN (?,?) OR generation_id IN (?,?))",
        )
        .bind(count)
        .bind(generation)
        .bind(count)
        .bind(generation)
        .bind(count)
        .bind(generation)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if used {
            return Err(Error::AlreadySent);
        }
        #[cfg(all(test, windows, feature = "experiment-dev"))]
        crate::experiment::ir06::hit("g2-metadata-prepare");
        sqlx::query("INSERT INTO resource_metadata_counts VALUES(?,?,?,?,?,?,?,?,?,?,?)")
            .bind(count)
            .bind(generation)
            .bind(identity.encode()?)
            .bind(format!("{:x}", Sha256::digest(payload.count_body())))
            .bind(payload.payload_sha256())
            .bind(i64::from(payload.max_output_tokens()))
            .bind(session.review_session())
            .bind(epoch)
            .bind(utc)
            .bind(now)
            .bind(expires)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        if payload.purpose() == super::TokenPurpose::ConnectionTest && world.is_none() {
            // A connection check count without a world is still attributed.
            sqlx::query(
                "INSERT INTO resource_metadata_context VALUES(?,NULL,NULL,'ConnectionTest')",
            )
            .bind(count)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        } else if let Some(world) = world {
            let scope = if payload.purpose() == super::TokenPurpose::ConnectionTest {
                "ConnectionTest"
            } else {
                "World"
            };
            let period: Option<String> = sqlx::query_scalar(
                "SELECT current_period FROM world_token_settings WHERE world_id=?",
            )
            .bind(world)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if scope == "World" && period.is_none() {
                return Err(Error::GateClosed);
            }
            sqlx::query("INSERT INTO resource_metadata_context VALUES(?,?,?,?)")
                .bind(count)
                .bind(world)
                .bind(period)
                .bind(scope)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(ReservedMetadataCount {
            owner: self.instance_id,
            id: count.into(),
            identity: identity.clone(),
        })
    }
    pub async fn claim_metadata_count(
        &self,
        reserved: &ReservedMetadataCount,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        utc: i64,
    ) -> Result<MetadataCountClaim, Error> {
        if reserved.owner != self.instance_id || &reserved.identity != current {
            return Err(Error::StaleBudgetSnapshot);
        }
        session.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, utc).await?;
        let row = sqlx::query("SELECT * FROM resource_metadata_counts WHERE id=?")
            .bind(&reserved.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        fresh_in(&mut tx, &row, session).await?;
        if row.get::<String, _>("identity") != current.encode()? {
            return Err(Error::StaleBudgetSnapshot);
        }
        let prior: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_metadata_claims WHERE count_id=?)",
        )
        .bind(&reserved.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if prior {
            return Err(Error::AlreadySent);
        }
        #[cfg(all(test, feature = "experiment-dev", windows))]
        crate::experiment::ir06::hit("g2-metadata-claim");
        sqlx::query("INSERT INTO resource_metadata_claims VALUES(?,?)")
            .bind(&reserved.id)
            .bind(utc)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(MetadataCountClaim {
            owner: self.instance_id,
            id: reserved.id.clone(),
        })
    }
    pub async fn record_metadata_headers(
        &self,
        claim: &MetadataCountClaim,
        status: u16,
    ) -> Result<(), Error> {
        if claim.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        if !(100..=599).contains(&status) {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<i64> =
            sqlx::query_scalar("SELECT status FROM resource_metadata_headers WHERE count_id=?")
                .bind(&claim.id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == i64::from(status) {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        sqlx::query("INSERT INTO resource_metadata_headers VALUES(?,?)")
            .bind(&claim.id)
            .bind(i64::from(status))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn complete_metadata_count(
        &self,
        claim: &MetadataCountClaim,
        evidence: &InputCountEvidence,
    ) -> Result<CountedResourceInput, Error> {
        if claim.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let header: Option<i64> =
            sqlx::query_scalar("SELECT status FROM resource_metadata_headers WHERE count_id=?")
                .bind(&claim.id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if !header.is_some_and(|s| (200..300).contains(&s)) {
            return Err(Error::GateClosed);
        }
        let prior: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT status,input_tokens FROM resource_metadata_completions WHERE count_id=?",
        )
        .bind(&claim.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some((status, input)) = prior {
            if status != "Complete" || input != Some(evidence.input_tokens()) {
                return Err(Error::Conflict);
            }
        } else {
            sqlx::query("INSERT INTO resource_metadata_completions VALUES(?,'Complete',?)")
                .bind(&claim.id)
                .bind(evidence.input_tokens())
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        let r=sqlx::query("SELECT generation_id,generation_sha256,max_total_output,json_extract(identity,'$.contractRevision') AS contract_revision FROM resource_metadata_counts WHERE id=?").bind(&claim.id).fetch_one(&mut *tx).await.map_err(storage)?;
        let counted = CountedResourceInput {
            generation: r.get("generation_id"),
            payload_hash: r.get("generation_sha256"),
            output: r.get("max_total_output"),
            contract_revision: r.get("contract_revision"),
            input: evidence.input_tokens(),
        };
        tx.commit().await.map_err(storage)?;
        Ok(counted)
    }
    pub async fn record_metadata_transport_failure(
        &self,
        claim: &MetadataCountClaim,
        failure: &crate::transport::TransportError,
    ) -> Result<(), Error> {
        use crate::transport::RequestEvidence;
        if !matches!(failure.evidence, RequestEvidence::NotDispatched) {
            if let RequestEvidence::ResponseHeaders { status } = failure.evidence {
                self.record_metadata_headers(claim, status).await?;
            }
            return self.fail_metadata_count(claim).await;
        }
        if claim.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let header: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_metadata_headers WHERE count_id=?)",
        )
        .bind(&claim.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if header {
            return Err(Error::Conflict);
        }
        let prior: Option<String> =
            sqlx::query_scalar("SELECT status FROM resource_metadata_completions WHERE count_id=?")
                .bind(&claim.id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == "NotDispatched" {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        sqlx::query("INSERT INTO resource_metadata_completions VALUES(?,'NotDispatched',NULL)")
            .bind(&claim.id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn fail_metadata_count(&self, claim: &MetadataCountClaim) -> Result<(), Error> {
        if claim.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<String> =
            sqlx::query_scalar("SELECT status FROM resource_metadata_completions WHERE count_id=?")
                .bind(&claim.id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if let Some(prior) = prior {
            return if prior == "Failed" {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        sqlx::query("INSERT INTO resource_metadata_completions VALUES(?,'Failed',NULL)")
            .bind(&claim.id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}

#[cfg(test)]
mod usage_context_tests {
    use super::*;
    async fn fixture() -> (
        crate::generation2::Generation2Store,
        crate::resource_binding::NativeResourceDraft,
        ResourceClockSession,
    ) {
        let (store, draft) = crate::resource_gateway::tests::fixture().await;
        store
            .resources()
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                draft.world_id(),
                0,
                WorldConfiguration {
                    policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: true,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let mut clock = store.resources().clock_session().await.unwrap();
        store
            .resources()
            .observe_clock(
                &mut clock,
                mederium_domain::budget::ClockReading {
                    utc_ms: 1000,
                    monotonic_ms: 0,
                },
            )
            .await
            .unwrap();
        (store, draft, clock)
    }
    #[cfg(all(windows, feature = "experiment-dev"))]
    #[tokio::test]
    async fn ir06_metadata_prepare_persists_without_claim() {
        let (store, draft, clock) = fixture().await;
        let count = uuid::Uuid::new_v4().to_string();
        let ledger = store.resources();
        ledger
            .prepare_bound_metadata_count(
                Some(draft.world_id()),
                &count,
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let persisted: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM resource_metadata_counts WHERE id=?1),
                    (SELECT count(*) FROM resource_metadata_context WHERE count_id=?1),
                    (SELECT count(*) FROM resource_metadata_claims WHERE count_id=?1)",
        )
        .bind(&count)
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
        assert_eq!(persisted, (1, 1, 0));
        store.close().await;
    }

    #[tokio::test]
    async fn metadata_world_and_period_are_frozen_before_a_generation_exists() {
        let (store, draft, clock) = fixture().await;
        let count = uuid::Uuid::new_v4().to_string();
        let reserved = store
            .resources()
            .prepare_bound_metadata_count(
                Some(draft.world_id()),
                &count,
                draft.generation_id(),
                draft.payload(),
                draft.identity(),
                &clock,
                1000,
            )
            .await
            .unwrap();
        let (world, period, scope): (String, Option<String>, String) = sqlx::query_as(
            "SELECT world_id,period_id,scope FROM resource_metadata_context WHERE count_id=?",
        )
        .bind(&count)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        assert_eq!(world, draft.world_id());
        assert_eq!(
            period,
            Some(
                store
                    .resources()
                    .world(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .period_id
            )
        );
        assert_eq!(scope, "World");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            0
        );
        store
            .resources()
            .claim_metadata_count(&reserved, draft.identity(), &clock, 1000)
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_claims")
                .fetch_one(&store.resources().pool)
                .await
                .unwrap(),
            1
        );
        store.close().await;
    }
    #[tokio::test]
    async fn failed_metadata_context_rolls_back_the_count_and_cannot_leave_an_unattributed_http_claim(
    ) {
        let (store, draft, clock) = fixture().await;
        sqlx::raw_sql("CREATE TRIGGER reject_metadata_context BEFORE INSERT ON resource_metadata_context BEGIN SELECT RAISE(ABORT,'InjectedMetadataContextFailure'); END;").execute(&store.resources().pool).await.unwrap();
        assert!(matches!(
            store
                .resources()
                .prepare_bound_metadata_count(
                    Some(draft.world_id()),
                    &uuid::Uuid::new_v4().to_string(),
                    draft.generation_id(),
                    draft.payload(),
                    draft.identity(),
                    &clock,
                    1000
                )
                .await,
            Err(Error::Storage)
        ));
        for sql in [
            "SELECT count(*) FROM resource_metadata_counts",
            "SELECT count(*) FROM resource_metadata_context",
            "SELECT count(*) FROM resource_metadata_claims",
        ] {
            assert_eq!(
                sqlx::query_scalar::<_, i64>(sql)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap(),
                0
            );
        }
        store.close().await;
    }
}
#[cfg(test)]
#[tokio::test]
async fn h1_r4_summary_count_rejects_unknown_version_and_mismatched_evidence() {
    use mederium_domain::resources::usage::{BoundEvidence, ReservationBound};

    let (store, signal, _) = crate::resource_binding::tests::assessed_fixture().await;
    let agent = store.catalog().await.unwrap().agents.remove(0).id;
    let draft = store
        .prepare_memory_trait_draft(&agent, signal.permit())
        .await
        .unwrap();
    let mut facts = draft.identity().facts().clone();
    facts.prompt_version = crate::memory::h1::VERSION.into();
    let bound =
        ReservationBound::new(37, 512, 4096, Some(BoundEvidence::VerifiedRemoteCount)).unwrap();
    let execution = uuid::Uuid::new_v4().to_string();
    for mismatch in [
        None,
        Some("version"),
        Some("sha"),
        Some("purpose"),
        Some("connection"),
    ] {
        let mut request_facts = facts.clone();
        if mismatch == Some("version") {
            request_facts.prompt_version = "unknown-summary".into();
        }
        if mismatch == Some("connection") {
            request_facts.connection_id = uuid::Uuid::new_v4().to_string();
        }
        let identity = RequestIdentity::from_native_facts(request_facts).unwrap();
        let request = PreparedResourceRequest::from_native_snapshot(
            &execution,
            Some(&agent),
            None,
            if mismatch == Some("purpose") {
                TokenPurpose::Stamina
            } else {
                TokenPurpose::Summary
            },
            bound,
            identity.clone(),
        )
        .unwrap();
        // A row can claim the same unknown version, so comparison alone is insufficient.
        let evidence_identity = if mismatch == Some("connection") {
            RequestIdentity::from_native_facts(facts.clone()).unwrap()
        } else {
            identity
        };
        let evidence_sha = if mismatch == Some("sha") {
            "0".repeat(64)
        } else {
            facts.payload_sha256.clone()
        };
        let row = sqlx::query(
            "SELECT ? AS identity, ? AS generation_sha256, 'Complete' AS completion,
              200 AS http_status, 37 AS input_tokens, 512 AS max_total_output",
        )
        .bind(evidence_identity.encode().unwrap())
        .bind(evidence_sha)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
        let actual = validate_generation_row(&row, &request);
        if mismatch.is_none() {
            assert_eq!(actual, Ok(()));
        } else {
            assert_eq!(actual, Err(Error::StaleBudgetSnapshot), "{mismatch:?}");
        }
    }
}
