//! Explicit finite metadata authorization, never a normal generation bypass.
use super::*;
use crate::resource_payload::FrozenResourcePayload;
use mederium_domain::budget::ClockReading;
use sqlx::{Sqlite, Transaction};
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeCountScopeReview {
    pub review_id: String,
    pub execution_id: String,
    pub max_tokens: String,
    pub max_metadata_requests: u8,
    pub max_generations: u8,
    pub expires_at_ms: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeCountScopeReceipt {
    pub review_id: String,
    pub execution_id: String,
    pub max_tokens: String,
}
/// Native owner/session-bound capability. No Clone/Debug/Serialize/constructor.
/// It permits only its own metadata count; a separate valid counted reservation
/// and C1 probe claim remain mandatory for the one new generation.
pub struct ProbeCountScope {
    owner: uuid::Uuid,
    review: String,
}
pub struct ApprovedProbeCountScope {
    pub receipt: ProbeCountScopeReceipt,
    pub scope: Option<ProbeCountScope>,
}
async fn fresh_in(
    tx: &mut Transaction<'_, Sqlite>,
    review: &str,
    current: &RequestIdentity,
    session: &ResourceClockSession,
    reading: ClockReading,
) -> Result<sqlx::sqlite::SqliteRow, Error> {
    let row = sqlx::query("SELECT * FROM resource_probe_scope_reviews WHERE id=?")
        .bind(review)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::GateClosed)?;
    let mono = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
    if row.get::<String, _>("session_id") != session.review_session()
        || row.get::<String, _>("identity") != current.encode()?
        || mono < row.get::<i64, _>("created_mono")
        || mono >= row.get::<i64, _>("expires_mono")
    {
        return Err(Error::GateClosed);
    }
    super::clock::check_clock_in(tx, session, reading.utc_ms).await?;
    Ok(row)
}
impl ResourceLedger {
    #[allow(clippy::too_many_arguments)]
    /// Explicit metadata scope for a connection check that is not owned by a
    /// world. The recorded `world_id` is NULL and no world is created.
    pub(crate) async fn review_probe_count_scope_unowned(
        &self,
        generation: &str,
        payload: &FrozenResourcePayload,
        current: &RequestIdentity,
        max_tokens: i64,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ProbeCountScopeReview, Error> {
        self.review_probe_count_scope_in(
            None, generation, payload, current, max_tokens, session, reading,
        )
        .await
    }
    pub async fn review_probe_count_scope(
        &self,
        world: &str,
        generation: &str,
        payload: &FrozenResourcePayload,
        current: &RequestIdentity,
        max_tokens: i64,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ProbeCountScopeReview, Error> {
        WorldId::parse(world)?;
        self.review_probe_count_scope_in(
            Some(world),
            generation,
            payload,
            current,
            max_tokens,
            session,
            reading,
        )
        .await
    }
    #[allow(clippy::too_many_arguments)]
    async fn review_probe_count_scope_in(
        &self,
        world: Option<&str>,
        generation: &str,
        payload: &FrozenResourcePayload,
        current: &RequestIdentity,
        max_tokens: i64,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ProbeCountScopeReview, Error> {
        uuid(generation)?;
        session.check_owner(self)?;
        let facts = current.facts();
        if max_tokens < i64::from(payload.max_output_tokens())
            || payload.purpose() != TokenPurpose::ConnectionTest
            || facts.prompt_version != payload.version()
            || !matches!(
                payload.version(),
                "connection-test-v2" | crate::resource_payload::COMPATIBLE_PROBE_VERSION
            )
            || facts.agent_revision.is_some()
            || facts.memory_revision.is_some()
            || facts.payload_sha256 != payload.payload_sha256()
            || facts.model_id != payload.model_id()
        {
            return Err(Error::InvalidInput);
        }
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let expires_at_ms = reading.utc_ms.checked_add(300000).ok_or(Error::Overflow)?;
        let review = uuid::Uuid::new_v4().to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        let used:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id=? UNION ALL SELECT 1 FROM resource_metadata_counts WHERE generation_id=?)").bind(generation).bind(generation).fetch_one(&mut *tx).await.map_err(storage)?;
        if used {
            return Err(Error::AlreadySent);
        }
        sqlx::query("INSERT INTO resource_probe_scope_reviews VALUES(?,?,?,?,?,?,?,?)")
            .bind(&review)
            .bind(generation)
            .bind(world)
            .bind(current.encode()?)
            .bind(max_tokens)
            .bind(session.review_session())
            .bind(created)
            .bind(expires)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ProbeCountScopeReview {
            review_id: review,
            execution_id: generation.into(),
            max_tokens: max_tokens.to_string(),
            max_metadata_requests: u8::from(payload.version() == "connection-test-v2"),
            max_generations: 1,
            expires_at_ms,
        })
    }
    #[cfg(feature = "app-shell")]
    pub(crate) async fn validate_probe_review(
        &self,
        review: &str,
        identity: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        session.check_owner(self)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        fresh_in(&mut tx, review, identity, session, reading).await?;
        tx.commit().await.map_err(storage)
    }

    pub async fn approve_probe_count_scope(
        &self,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ApprovedProbeCountScope, Error> {
        uuid(command)?;
        uuid(review)?;
        session.check_owner(self)?;
        let semantic = serde_json::json!({"reviewId":review}).to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return if operation == "ApproveProbeCountScope" && request == semantic {
                Ok(ApprovedProbeCountScope {
                    receipt: serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
                    scope: None,
                })
            } else {
                Err(Error::Conflict)
            };
        }
        let row = fresh_in(&mut tx, review, current, session, reading).await?;
        let receipt = ProbeCountScopeReceipt {
            review_id: review.into(),
            execution_id: row.get("generation_id"),
            max_tokens: row.get::<i64, _>("max_tokens").to_string(),
        };
        sqlx::query("INSERT INTO resource_probe_scope_approvals VALUES(?,?)")
            .bind(review)
            .bind(command)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_commands VALUES(?,'ApproveProbeCountScope',?,?)")
            .bind(command)
            .bind(semantic)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ApprovedProbeCountScope {
            receipt,
            scope: Some(ProbeCountScope {
                owner: self.instance_id,
                review: review.into(),
            }),
        })
    }
    pub async fn validate_probe_count_scope(
        &self,
        scope: &ProbeCountScope,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        if scope.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        session.check_owner(self)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        fresh_in(&mut tx, &scope.review, current, session, reading).await?;
        let approved: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_probe_scope_approvals WHERE review_id=?)",
        )
        .bind(&scope.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !approved {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn probe_generation_bound(
        &self,
        scope: &ProbeCountScope,
        counted: &CountedResourceInput,
        payload: &FrozenResourcePayload,
        contract: &mederium_domain::resources::model::ModelTokenContract,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<mederium_domain::resources::usage::ReservationBound, Error> {
        if scope.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        session.check_owner(self)?;
        let bound = counted.reservation(payload, contract)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let scope_row = fresh_in(&mut tx, &scope.review, current, session, reading).await?;
        if counted.generation_id() != scope_row.get::<String, _>("generation_id") {
            return Err(Error::GateClosed);
        }
        if bound.total() > scope_row.get::<i64, _>("max_tokens") {
            return Err(Error::BudgetInsufficient);
        }
        let count:Option<(String,String,i64,i64)>=sqlx::query_as("SELECT m.generation_id,m.identity,c.input_tokens,m.max_total_output FROM resource_probe_scope_metadata s JOIN resource_metadata_counts m ON m.id=s.count_id JOIN resource_metadata_completions c ON c.count_id=m.id AND c.status='Complete' JOIN resource_metadata_headers h ON h.count_id=m.id AND h.status BETWEEN 200 AND 299 WHERE s.scope_id=?").bind(&scope.review).fetch_optional(&mut *tx).await.map_err(storage)?;
        if count
            != Some((
                counted.generation_id().into(),
                current.encode()?,
                bound.input_upper(),
                bound.max_total_output(),
            ))
        {
            return Err(Error::GateClosed);
        }
        tx.commit().await.map_err(storage)?;
        Ok(bound)
    }
    pub async fn link_probe_generation(
        &self,
        scope: &ProbeCountScope,
        reserved: &ReservedTokenProbe,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        if scope.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        session.check_owner(self)?;
        reserved.check_owner(self)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let scope_row = fresh_in(&mut tx, &scope.review, current, session, reading).await?;
        let compatible =
            current.facts().prompt_version == crate::resource_payload::COMPATIBLE_PROBE_VERSION;
        let verified: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_executions e
             WHERE e.id=? AND e.scope='ConnectionTest' AND e.identity=?
               AND ((? AND e.input_upper IS NULL AND e.bound_evidence IS NULL AND e.reservation_total=?)
                    OR (NOT ? AND e.reservation_total<=? AND EXISTS(
                        SELECT 1 FROM resource_probe_scope_metadata l
                        JOIN resource_metadata_counts c ON c.id=l.count_id AND c.generation_id=e.id
                        JOIN resource_metadata_completions m ON m.count_id=c.id AND m.status='Complete'
                        WHERE l.scope_id=? AND m.input_tokens=e.input_upper AND c.max_total_output=e.output_upper))))")
            .bind(reserved.execution_id()).bind(current.encode()?)
            .bind(compatible).bind(scope_row.get::<i64,_>("max_tokens"))
            .bind(compatible).bind(scope_row.get::<i64,_>("max_tokens")).bind(&scope.review)
            .fetch_one(&mut *tx).await.map_err(storage)?;
        if reserved.execution_id() != scope_row.get::<String, _>("generation_id") || !verified {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO resource_probe_scope_generations VALUES(?,?)")
            .bind(&scope.review)
            .bind(reserved.execution_id())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    pub async fn link_probe_metadata(
        &self,
        scope: &ProbeCountScope,
        count: &ReservedMetadataCount,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<(), Error> {
        if scope.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        session.check_owner(self)?;
        count.check_owner(self)?;
        if current.facts().prompt_version != "connection-test-v2" {
            return Err(Error::GateClosed);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let scope_row = fresh_in(&mut tx, &scope.review, current, session, reading).await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_probe_scope_metadata WHERE scope_id=?)",
        )
        .bind(&scope.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        let row=sqlx::query("SELECT generation_id,identity,generation_sha256 FROM resource_metadata_counts WHERE id=? AND NOT EXISTS(SELECT 1 FROM resource_metadata_claims WHERE count_id=?)").bind(count.count_id()).bind(count.count_id()).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
        if row.get::<String, _>("generation_id") != scope_row.get::<String, _>("generation_id")
            || row.get::<String, _>("identity") != current.encode()?
            || row.get::<String, _>("generation_sha256") != current.facts().payload_sha256
        {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO resource_probe_scope_metadata VALUES(?,?)")
            .bind(&scope.review)
            .bind(count.count_id())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
}
#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::resource_payload::FrozenResourcePayload;
    use mederium_domain::budget::ClockReading;
    fn identity(payload: &FrozenResourcePayload) -> RequestIdentity {
        RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: "55555555-5555-4555-8555-555555555555".into(),
            connection_name: "fixture".into(),
            profile_id: "66666666-6666-4666-8666-666666666666".into(),
            model_id: payload.model_id().into(),
            model_name: "Fixed model".into(),
            connection_revision: 1,
            profile_revision: 1,
            count_towards_world_budget: true,
            contract_revision: 1,
            route_revision: 1,
            credential_revision: None,
            agent_revision: None,
            memory_revision: None,
            prompt_version: payload.version().into(),
            payload_sha256: payload.payload_sha256(),
            safety_sha256: "a".repeat(64),
        })
        .unwrap()
    }
    #[tokio::test]
    async fn probe_count_scope_is_explicit_single_use_expiring_and_independent_of_world_budget() {
        let ledger = ResourceLedger::memory().await.unwrap();
        let mut clock = ledger.clock_session().await.unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        ledger.observe_clock(&mut clock, now).await.unwrap();
        let payload = FrozenResourcePayload::for_probe("gpt-5.2-2025-12-11", 16).unwrap();
        let identity = identity(&payload);
        let generation = "44444444-4444-4444-8444-444444444444";
        let review = ledger
            .review_probe_count_scope(
                "11111111-1111-4111-8111-111111111111",
                generation,
                &payload,
                &identity,
                1000,
                &clock,
                now,
            )
            .await
            .unwrap();
        assert_eq!(review.max_metadata_requests, 1);
        assert_eq!(review.max_generations, 1);
        assert_eq!(review.max_tokens, "1000");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_metadata_counts")
                .fetch_one(&ledger.pool)
                .await
                .unwrap(),
            0
        );
        let command = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let approved = ledger
            .approve_probe_count_scope(command, &review.review_id, &identity, &clock, now)
            .await
            .unwrap();
        let scope = approved.scope.unwrap();
        assert!(ledger
            .approve_probe_count_scope(command, &review.review_id, &identity, &clock, now)
            .await
            .unwrap()
            .scope
            .is_none());
        ledger
            .validate_probe_count_scope(&scope, &identity, &clock, now)
            .await
            .unwrap();
        let count = ledger
            .prepare_metadata_count(
                "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
                generation,
                &payload,
                &identity,
                &clock,
                1000,
            )
            .await
            .unwrap();
        ledger
            .link_probe_metadata(&scope, &count, &identity, &clock, now)
            .await
            .unwrap();
        assert!(matches!(
            ledger
                .link_probe_metadata(&scope, &count, &identity, &clock, now)
                .await,
            Err(Error::AlreadySent)
        ));
        assert_eq!(
            ledger
                .world("11111111-1111-4111-8111-111111111111")
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_executions")
                .fetch_one(&ledger.pool)
                .await
                .unwrap(),
            0
        );
        let other = ResourceLedger::memory().await.unwrap();
        assert!(matches!(
            other
                .validate_probe_count_scope(&scope, &identity, &clock, now)
                .await,
            Err(Error::GateClosed)
        ));
        let restarted = ledger.clock_session().await.unwrap();
        assert!(matches!(
            ledger
                .validate_probe_count_scope(&scope, &identity, &restarted, now)
                .await,
            Err(Error::GateClosed)
        ));
        for tick in 1..=6 {
            ledger
                .observe_clock(
                    &mut clock,
                    ClockReading {
                        utc_ms: 1000 + tick * 50000,
                        monotonic_ms: tick as u64 * 50000,
                    },
                )
                .await
                .unwrap();
        }
        assert!(matches!(
            ledger
                .validate_probe_count_scope(
                    &scope,
                    &identity,
                    &clock,
                    ClockReading {
                        utc_ms: 301000,
                        monotonic_ms: 300000
                    }
                )
                .await,
            Err(Error::GateClosed)
        ));
        ledger.close().await;
        other.close().await;
    }
}
