//! One fixed private SOUL count for an explicitly approved new Stamina ID.
//! This scope cannot count a turn/Memory payload or release an old Unknown.
use super::*;
use crate::resource_payload::FrozenResourcePayload;
use mederium_domain::{
    budget::ClockReading,
    resources::{model::ModelTokenContract, usage::ReservationBound},
};
use sqlx::{Sqlite, Transaction};
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaminaRetryScopeReview {
    pub review_id: String,
    pub old_execution_id: String,
    pub execution_id: String,
    pub max_tokens: String,
    pub retained_holds: String,
    pub max_metadata_requests: u8,
    pub max_generations: u8,
    pub expires_at_ms: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StaminaRetryScopeReceipt {
    pub review_id: String,
    pub old_execution_id: String,
    pub execution_id: String,
    pub max_tokens: String,
}
pub struct StaminaRetryScope {
    owner: uuid::Uuid,
    review: String,
}
pub struct ApprovedStaminaRetryScope {
    pub receipt: StaminaRetryScopeReceipt,
    pub scope: Option<StaminaRetryScope>,
}
async fn fresh_in(
    tx: &mut Transaction<'_, Sqlite>,
    review: &str,
    current: &RequestIdentity,
    session: &ResourceClockSession,
    reading: ClockReading,
) -> Result<sqlx::sqlite::SqliteRow, Error> {
    let row = sqlx::query("SELECT * FROM resource_stamina_retry_reviews WHERE id=?")
        .bind(review)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::GateClosed)?;
    let mono = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
    if row.get::<String, _>("session_id") != session.review_session()
        || mono < row.get::<i64, _>("created_mono")
        || mono >= row.get::<i64, _>("expires_mono")
        || row.get::<String, _>("identity") != current.encode()?
    {
        return Err(Error::GateClosed);
    }
    super::clock::check_clock_in(tx, session, reading.utc_ms).await?;
    let snapshot = super::retry::snapshot_in(tx, &row.get::<String, _>("world_id"), None).await?;
    if snapshot.encode()? != row.get::<String, _>("snapshot") {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(row)
}
pub(super) async fn check_postpaid_preparation_in(
    tx: &mut Transaction<'_, Sqlite>,
    ledger: &ResourceLedger,
    scope: &StaminaRetryScope,
    request: &PreparedResourceRequest,
    world: &str,
    session: &ResourceClockSession,
    reading: ClockReading,
) -> Result<(), Error> {
    if scope.owner != ledger.instance_id {
        return Err(Error::GateClosed);
    }
    let review = fresh_in(tx, &scope.review, request.identity(), session, reading).await?;
    let approved: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_stamina_retry_scope_approvals WHERE review_id=?)",
    )
    .bind(&scope.review)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !approved
        || review.get::<String, _>("world_id") != world
        || review.get::<String, _>("execution_id") != request.execution_id()
        || Some(review.get::<&str, _>("agent_id")) != request.agent_id()
    {
        return Err(Error::GateClosed);
    }
    Ok(())
}

pub(super) async fn check_postpaid_dispatch_in(
    tx: &mut Transaction<'_, Sqlite>,
    execution: &str,
    session: &ResourceClockSession,
) -> Result<(), Error> {
    let row = sqlx::query(
        "SELECT q.session_id,q.created_mono,q.expires_mono, a.review_id IS NOT NULL AS approved
         FROM resource_stamina_retry_reviews q
         LEFT JOIN resource_stamina_retry_scope_approvals a ON a.review_id=q.id
         WHERE q.execution_id=?",
    )
    .bind(execution)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some(row) = row {
        let now = session.observed_reading().ok_or(Error::GateClosed)?;
        let monotonic = i64::try_from(now.monotonic_ms).map_err(|_| Error::Overflow)?;
        if row.get::<String, _>("session_id") != session.review_session()
            || !row.get::<bool, _>("approved")
            || monotonic < row.get::<i64, _>("created_mono")
            || monotonic >= row.get::<i64, _>("expires_mono")
        {
            return Err(Error::GateClosed);
        }
    }
    Ok(())
}

impl ResourceLedger {
    #[allow(clippy::too_many_arguments)]
    pub async fn review_stamina_retry_scope(
        &self,
        agent: &str,
        old: &str,
        generation: &str,
        payload: &FrozenResourcePayload,
        current: &RequestIdentity,
        max_tokens: i64,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<StaminaRetryScopeReview, Error> {
        uuid(agent)?;
        uuid(old)?;
        uuid(generation)?;
        session.check_owner(self)?;
        let facts = current.facts();
        if old == generation
            || max_tokens < i64::from(payload.max_output_tokens())
            || payload.purpose() != TokenPurpose::Stamina
            || facts.prompt_version != "stamina-v1"
            || facts.agent_revision.is_none()
            || facts.memory_revision.is_some()
            || facts.payload_sha256 != payload.payload_sha256()
            || facts.model_id != payload.model_id()
        {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        let world:Option<String>=sqlx::query_scalar("SELECT e.world_id FROM resource_executions e JOIN stamina_completions c ON c.execution_id=e.id AND c.successful=0 JOIN resource_residents r ON r.agent_id=e.agent_id AND r.world_id=e.world_id AND r.state='Pending' WHERE e.id=? AND e.agent_id=? AND e.purpose='Stamina' AND e.scope='World'").bind(old).bind(agent).fetch_optional(&mut *tx).await.map_err(storage)?;
        let world = world.ok_or(Error::GateClosed)?;
        let snapshot = super::retry::snapshot_in(&mut tx, &world, None).await?;
        let retained = snapshot.retained()?;
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let expires_at_ms = reading.utc_ms.checked_add(300000).ok_or(Error::Overflow)?;
        let used:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id=? UNION ALL SELECT 1 FROM resource_metadata_counts WHERE generation_id=?)").bind(generation).bind(generation).fetch_one(&mut *tx).await.map_err(storage)?;
        if used {
            return Err(Error::AlreadySent);
        }
        let review = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_stamina_retry_reviews VALUES(?,?,?,?,?,?,?,?,?,?,?)")
            .bind(&review)
            .bind(old)
            .bind(generation)
            .bind(world)
            .bind(agent)
            .bind(current.encode()?)
            .bind(snapshot.encode()?)
            .bind(max_tokens)
            .bind(session.review_session())
            .bind(created)
            .bind(expires)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(StaminaRetryScopeReview {
            review_id: review,
            old_execution_id: old.into(),
            execution_id: generation.into(),
            max_tokens: max_tokens.to_string(),
            retained_holds: retained.to_string(),
            max_metadata_requests: 1,
            max_generations: 1,
            expires_at_ms,
        })
    }
    pub async fn approve_stamina_retry_scope(
        &self,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ApprovedStaminaRetryScope, Error> {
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
            return if operation == "ApproveStaminaRetryScope" && request == semantic {
                Ok(ApprovedStaminaRetryScope {
                    receipt: serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
                    scope: None,
                })
            } else {
                Err(Error::Conflict)
            };
        }
        let row = fresh_in(&mut tx, review, current, session, reading).await?;
        let receipt = StaminaRetryScopeReceipt {
            review_id: review.into(),
            old_execution_id: row.get("old_execution_id"),
            execution_id: row.get("execution_id"),
            max_tokens: row.get::<i64, _>("max_tokens").to_string(),
        };
        sqlx::query("INSERT INTO resource_stamina_retry_scope_approvals VALUES(?,?)")
            .bind(review)
            .bind(command)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO resource_commands VALUES(?,'ApproveStaminaRetryScope',?,?)")
            .bind(command)
            .bind(semantic)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ApprovedStaminaRetryScope {
            receipt,
            scope: Some(StaminaRetryScope {
                owner: self.instance_id,
                review: review.into(),
            }),
        })
    }
    pub async fn validate_stamina_retry_scope(
        &self,
        scope: &StaminaRetryScope,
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
            "SELECT EXISTS(SELECT 1 FROM resource_stamina_retry_scope_approvals WHERE review_id=?)",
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
    pub async fn link_stamina_retry_metadata(
        &self,
        scope: &StaminaRetryScope,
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
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let row = fresh_in(&mut tx, &scope.review, current, session, reading).await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM resource_stamina_retry_metadata WHERE scope_id=?)",
        )
        .bind(&scope.review)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        let count_row:Option<(String,String)>=sqlx::query_as("SELECT generation_id,identity FROM resource_metadata_counts WHERE id=? AND NOT EXISTS(SELECT 1 FROM resource_metadata_claims WHERE count_id=?)").bind(count.count_id()).bind(count.count_id()).fetch_optional(&mut *tx).await.map_err(storage)?;
        if count_row != Some((row.get("execution_id"), current.encode()?)) {
            return Err(Error::GateClosed);
        }
        sqlx::query("INSERT INTO resource_stamina_retry_metadata VALUES(?,?)")
            .bind(&scope.review)
            .bind(count.count_id())
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn stamina_retry_bound(
        &self,
        scope: &StaminaRetryScope,
        counted: &CountedResourceInput,
        payload: &FrozenResourcePayload,
        contract: &ModelTokenContract,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ReservationBound, Error> {
        if scope.owner != self.instance_id {
            return Err(Error::GateClosed);
        }
        session.check_owner(self)?;
        let bound = counted.reservation(payload, contract)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let row = fresh_in(&mut tx, &scope.review, current, session, reading).await?;
        if counted.generation_id() != row.get::<String, _>("execution_id") {
            return Err(Error::GateClosed);
        }
        if bound.total() > row.get::<i64, _>("max_tokens") {
            return Err(Error::BudgetInsufficient);
        }
        let saved:Option<(String,String,i64,i64)>=sqlx::query_as("SELECT m.generation_id,m.identity,c.input_tokens,m.max_total_output FROM resource_stamina_retry_metadata s JOIN resource_metadata_counts m ON m.id=s.count_id JOIN resource_metadata_completions c ON c.count_id=m.id AND c.status='Complete' JOIN resource_metadata_headers h ON h.count_id=m.id AND h.status BETWEEN 200 AND 299 WHERE s.scope_id=?").bind(&scope.review).fetch_optional(&mut *tx).await.map_err(storage)?;
        if saved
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
}
