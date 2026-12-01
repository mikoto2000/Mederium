//! One approved new execution can retain, but never erase, old Unknown holds.
//! The native actor must separately authorize its valid turn/memory workflow.
use super::*;
use mederium_domain::{
    budget::ClockReading,
    resources::{
        usage::{BoundEvidence, ReservationBound},
        world::{Admission, TokenBudget},
    },
};
use sqlx::{Sqlite, Transaction};
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldRetryReview {
    pub review_id: String,
    pub old_execution_id: String,
    pub execution_id: String,
    pub retained_holds: String,
    pub new_reservation: String,
    pub available_after: Option<String>,
    pub connection_name: String,
    pub model_id: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldRetryReceipt {
    pub execution_id: String,
    pub old_execution_id: String,
    pub review_id: String,
}
pub struct ApprovedWorldRetry {
    pub receipt: WorldRetryReceipt,
    pub request: Option<ReservedResourceRequest>,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Snapshot {
    configuration_revision: i64,
    current_period: String,
    capacity: Option<i64>,
    cycle: String,
    consumed: i64,
    held: i64,
    periods: Vec<(String, i64, i64, i64)>,
    unknowns: Vec<(String, String, i64, i64, i64, i64)>,
    energies: Vec<(String, i64, i64, i64, i64)>,
    energy_holds: Vec<(String, String, i64, i64, i64)>,
}
/// One singleton recovery reservation; revisions include its creation and
/// independent account mutations. Never use this for a multi-request cohort.
pub(super) struct RecoveryOwnedAccount {
    pub execution: String,
    pub period: String,
    pub world_held: i64,
    pub world_accounted: i64,
    pub world_revision: i64,
    pub agent: String,
    pub energy_held: i64,
    pub energy_accounted: i64,
    pub energy_revision: i64,
}
impl Snapshot {
    pub(super) fn check_recovery(
        mut self,
        baseline: &str,
        owned: &[RecoveryOwnedAccount],
    ) -> Result<(), Error> {
        let baseline: Self = serde_json::from_str(baseline).map_err(|_| Error::Storage)?;
        let mut ids = std::collections::BTreeSet::new();
        for own in owned {
            if !ids.insert(&own.execution)
                || own.world_held < 0
                || own.energy_held < 0
                || own.world_accounted < 0
                || own.energy_accounted < 0
                || own.world_revision < 1
                || own.energy_revision < 1
            {
                return Err(Error::InvariantViolation);
            }
            if self.unknowns.iter().any(|u| u.0 == own.execution) {
                return Err(Error::AccountingReviewRequired);
            }
            let period = self
                .periods
                .iter_mut()
                .find(|p| p.0 == own.period)
                .ok_or(Error::InvariantViolation)?;
            period.1 = period
                .1
                .checked_sub(own.world_accounted)
                .filter(|n| *n >= 0)
                .ok_or(Error::InvariantViolation)?;
            period.2 = period
                .2
                .checked_sub(own.world_held)
                .filter(|n| *n >= 0)
                .ok_or(Error::InvariantViolation)?;
            period.3 = period
                .3
                .checked_sub(own.world_revision)
                .filter(|n| *n > 0)
                .ok_or(Error::InvariantViolation)?;
            if self.current_period == own.period {
                self.consumed = self
                    .consumed
                    .checked_sub(own.world_accounted)
                    .filter(|n| *n >= 0)
                    .ok_or(Error::InvariantViolation)?;
                self.held = self
                    .held
                    .checked_sub(own.world_held)
                    .filter(|n| *n >= 0)
                    .ok_or(Error::InvariantViolation)?;
            }
            let energy = self
                .energies
                .iter_mut()
                .find(|e| e.0 == own.agent)
                .ok_or(Error::InvariantViolation)?;
            energy.2 = energy
                .2
                .checked_add(own.energy_accounted)
                .ok_or(Error::Overflow)?;
            energy.3 = energy
                .3
                .checked_sub(own.energy_held)
                .filter(|n| *n >= 0)
                .ok_or(Error::InvariantViolation)?;
            energy.4 = energy
                .4
                .checked_sub(own.energy_revision)
                .filter(|n| *n > 0)
                .ok_or(Error::InvariantViolation)?;
            let index = self
                .energy_holds
                .iter()
                .position(|h| {
                    h.0 == own.execution
                        && h.1 == own.agent
                        && h.2 == own.energy_held
                        && h.3 == own.energy_accounted
                        && h.4 == own.energy_revision
                })
                .ok_or(Error::InvariantViolation)?;
            self.energy_holds.remove(index);
        }
        if self == baseline {
            Ok(())
        } else {
            Err(Error::StaleBudgetSnapshot)
        }
    }

    pub(super) fn encode(&self) -> Result<String, Error> {
        serde_json::to_string(self).map_err(|_| Error::Storage)
    }
    fn budget(&self) -> Result<TokenBudget, Error> {
        let policy = match self.capacity {
            Some(n) => Policy::capped(n, cycle_value(&self.cycle)?)?,
            None => Policy::Uncapped,
        };
        TokenBudget::new(policy, self.consumed, self.held)
    }
    pub(super) fn retained(&self) -> Result<i64, Error> {
        self.periods
            .iter()
            .try_fold(0i64, |sum, p| sum.checked_add(p.2).ok_or(Error::Overflow))
    }
    fn after(&self, bound: ReservationBound) -> Result<Option<String>, Error> {
        let b = self.budget()?;
        if !matches!(b.admit(&[bound], false)?, Admission::Ready { .. }) {
            return Err(Error::BudgetInsufficient);
        }
        b.available()?
            .map(|n| {
                n.checked_sub(bound.total())
                    .map(|n| n.to_string())
                    .ok_or(Error::Overflow)
            })
            .transpose()
    }
}
pub(super) async fn snapshot_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    allowed: Option<&str>,
) -> Result<Snapshot, Error> {
    let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AND (? IS NULL OR e.id!=?) AND (u.execution_id IS NULL OR (u.total IS NOT NULL AND EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions r WHERE r.execution_id=e.id AND r.account=a.account AND r.usage_revision=u.revision)))))").bind(world).bind(allowed).bind(allowed).fetch_one(&mut **tx).await.map_err(storage)?;
    let violation:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions e JOIN resource_usage_versions v ON v.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND (v.total>e.reservation_total OR json_extract(v.evidence,'$.input.tokens')>e.input_upper OR json_extract(v.evidence,'$.output.tokens')>e.output_upper) AND v.revision>COALESCE((SELECT max(a.violation_revision) FROM resource_overrun_acks a WHERE a.execution_id=e.id),0))").bind(world).fetch_one(&mut **tx).await.map_err(storage)?;
    if blocked || violation {
        return Err(Error::AccountingReviewRequired);
    }
    let row=sqlx::query("SELECT s.revision,s.current_period,s.capacity,s.cycle,p.consumed,p.held FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?").bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    let periods: Vec<(String, i64, i64, i64)> = sqlx::query_as(
        "SELECT id,consumed,held,revision FROM world_token_periods WHERE world_id=? ORDER BY id",
    )
    .bind(world)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    for (period, _, held, _) in &periods {
        let sum: i64 = sqlx::query_scalar(
            "SELECT COALESCE(sum(held),0) FROM resource_world_holds WHERE period_id=?",
        )
        .bind(period)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if sum != *held {
            return Err(Error::InvariantViolation);
        }
    }
    let unknowns=sqlx::query_as("SELECT e.id,e.period_id,h.held,h.accounted,h.revision,u.revision FROM resource_executions e JOIN resource_world_holds h ON h.execution_id=e.id JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND u.total IS NULL ORDER BY e.id").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
    let energies=sqlx::query_as("SELECT e.agent_id,e.capacity,e.raw,e.held,e.revision FROM resident_energy e JOIN resource_residents r USING(agent_id) WHERE r.world_id=? ORDER BY e.agent_id").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
    let energy_holds=sqlx::query_as("SELECT h.execution_id,h.agent_id,h.held,h.accounted,h.revision FROM resource_energy_holds h JOIN resource_residents r USING(agent_id) WHERE r.world_id=? ORDER BY h.execution_id").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
    Ok(Snapshot {
        configuration_revision: row.get("revision"),
        current_period: row.get("current_period"),
        capacity: row.get("capacity"),
        cycle: row.get("cycle"),
        consumed: row.get("consumed"),
        held: row.get("held"),
        periods,
        unknowns,
        energies,
        energy_holds,
    })
}
fn check_time(
    q: &sqlx::sqlite::SqliteRow,
    session: &ResourceClockSession,
    reading: ClockReading,
) -> Result<(), Error> {
    let now = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
    if q.get::<String, _>("session_id") != session.review_session()
        || now < q.get::<i64, _>("created_mono")
        || now >= q.get::<i64, _>("expires_mono")
    {
        return Err(Error::GateClosed);
    }
    Ok(())
}
fn bound_in(q: &sqlx::sqlite::SqliteRow) -> Result<ReservationBound, Error> {
    let evidence = match q.get::<String, _>("bound_evidence").as_str() {
        "VerifiedEnvelope" => BoundEvidence::VerifiedEnvelope,
        "ExactTokenizer" => BoundEvidence::ExactTokenizer,
        "VerifiedRemoteCount" => BoundEvidence::VerifiedRemoteCount,
        _ => return Err(Error::Storage),
    };
    ReservationBound::new(
        q.get("input_upper"),
        q.get("output_upper"),
        q.get("reservation_total"),
        Some(evidence),
    )
}
pub(super) async fn check_dispatch_in(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    session: &ResourceClockSession,
) -> Result<bool, Error> {
    let q=sqlx::query("SELECT q.*,a.dispatch_snapshot FROM resource_retry_approvals a JOIN resource_retry_reviews q ON q.id=a.review_id WHERE a.execution_id=?").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
    let Some(q) = q else { return Ok(false) };
    check_time(
        &q,
        session,
        session.observed_reading().ok_or(Error::GateClosed)?,
    )?;
    let world: String = q.get("world_id");
    if snapshot_in(tx, &world, Some(id)).await?.encode()? != q.get::<String, _>("dispatch_snapshot")
    {
        return Err(Error::StaleBudgetSnapshot);
    }
    Ok(true)
}
impl ResourceLedger {
    pub async fn review_world_retry(
        &self,
        old: &str,
        request: PreparedResourceRequest,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<WorldRetryReview, Error> {
        uuid(old)?;
        session.check_owner(self)?;
        if old == request.id {
            return Err(Error::AlreadySent);
        }
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        super::overrun_review::check_contract_floor_in(&mut tx, &request.identity).await?;
        let old_row=sqlx::query("SELECT e.world_id,e.agent_id,e.turn_id,e.purpose,u.total FROM resource_executions e JOIN resource_dispatch_claims c ON c.execution_id=e.id JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.id=? AND e.scope='World'").bind(old).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
        if old_row.get::<Option<i64>, _>("total").is_some()
            || old_row.get::<Option<String>, _>("agent_id") != request.agent
            || old_row.get::<String, _>("purpose") != request.purpose.value()
        {
            return Err(Error::InvalidInput);
        }
        if let Some(turn) = old_row.get::<Option<String>, _>("turn_id") {
            if request.turn.as_ref().is_none_or(|t| t == &turn) {
                return Err(Error::InvalidInput);
            }
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions WHERE id=?)")
                .bind(&request.id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if exists {
            return Err(Error::AlreadySent);
        }
        let world: String = old_row.get("world_id");
        super::energy::admission_in(&mut tx, &world, &request).await?;
        let snapshot = snapshot_in(&mut tx, &world, None).await?;
        let available = snapshot.after(request.bound)?;
        let retained = snapshot.retained()?;
        let review = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_retry_reviews(id,old_execution_id,execution_id,world_id,session_id,created_mono,expires_mono,snapshot,agent_id,turn_id,purpose,identity,input_upper,output_upper,reservation_total,bound_evidence) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)").bind(&review).bind(old).bind(&request.id).bind(&world).bind(session.review_session()).bind(created).bind(expires).bind(snapshot.encode()?).bind(&request.agent).bind(&request.turn).bind(request.purpose.value()).bind(request.identity.encode()?).bind(request.bound.input_upper()).bind(request.bound.max_total_output()).bind(request.bound.total()).bind(super::executions::evidence_name(request.bound.evidence())).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(WorldRetryReview {
            review_id: review,
            old_execution_id: old.into(),
            execution_id: request.id,
            retained_holds: retained.to_string(),
            new_reservation: request.bound.total().to_string(),
            available_after: available,
            connection_name: request.identity.facts().connection_name.clone(),
            model_id: request.identity.facts().model_id.clone(),
        })
    }
    pub async fn approve_world_retry(
        &self,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ApprovedWorldRetry, Error> {
        crate::profile::measure(
            crate::profile::Operation::BudgetReserve,
            crate::profile::Ids::default(),
            self.approve_world_retry_inner(command, review, current, session, reading),
        )
        .await
    }
    async fn approve_world_retry_inner(
        &self,
        command: &str,
        review: &str,
        current: &RequestIdentity,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<ApprovedWorldRetry, Error> {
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
            return if operation == "ApproveWorldRetry" && request == semantic {
                Ok(ApprovedWorldRetry {
                    receipt: serde_json::from_str(&receipt).map_err(|_| Error::Storage)?,
                    request: None,
                })
            } else {
                Err(Error::Conflict)
            };
        }
        let q = sqlx::query("SELECT * FROM resource_retry_reviews WHERE id=?")
            .bind(review)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        check_time(&q, session, reading)?;
        super::clock::check_clock_in(&mut tx, session, reading.utc_ms).await?;
        if q.get::<String, _>("identity") != current.encode()? {
            return Err(Error::StaleBudgetSnapshot);
        }
        let world: String = q.get("world_id");
        let id: String = q.get("execution_id");
        let snapshot = snapshot_in(&mut tx, &world, None).await?;
        if snapshot.encode()? != q.get::<String, _>("snapshot") {
            return Err(Error::StaleBudgetSnapshot);
        }
        let prepared = PreparedResourceRequest::from_native_snapshot(
            &id,
            Some(&q.get::<String, _>("agent_id")),
            q.get::<Option<String>, _>("turn_id").as_deref(),
            TokenPurpose::parse(&q.get::<String, _>("purpose"))?,
            bound_in(&q)?,
            current.clone(),
        )?;
        let mut reserved = self
            .reserve_world_in(
                &mut tx,
                &world,
                snapshot.configuration_revision,
                vec![prepared],
                reading.utc_ms,
            )
            .await?;
        let dispatch_snapshot = snapshot_in(&mut tx, &world, Some(&id)).await?.encode()?;
        sqlx::query("INSERT INTO resource_retry_approvals(review_id,execution_id,dispatch_snapshot,command_id) VALUES(?,?,?,?)").bind(review).bind(&id).bind(dispatch_snapshot).bind(command).execute(&mut *tx).await.map_err(storage)?;
        let receipt = WorldRetryReceipt {
            execution_id: id,
            old_execution_id: q.get("old_execution_id"),
            review_id: review.into(),
        };
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'ApproveWorldRetry',?,?)").bind(command).bind(semantic).bind(serde_json::to_string(&receipt).map_err(|_|Error::Storage)?).execute(&mut *tx).await.map_err(storage)?;
        let request = reserved.pop().ok_or(Error::InvariantViolation)?;
        tx.commit().await.map_err(storage)?;
        Ok(ApprovedWorldRetry {
            receipt,
            request: Some(request),
        })
    }
}

#[cfg(test)]
mod recovery_snapshot_tests {
    use super::*;
    fn baseline() -> Snapshot {
        Snapshot {
            configuration_revision: 3,
            current_period: "period".into(),
            capacity: Some(10000),
            cycle: "Manual".into(),
            consumed: 40,
            held: 549,
            periods: vec![("period".into(), 40, 549, 8)],
            unknowns: vec![("old".into(), "period".into(), 549, 0, 1, 1)],
            energies: vec![("resident".into(), 100000, 99960, 549, 8)],
            energy_holds: vec![("old".into(), "resident".into(), 549, 0, 1)],
        }
    }
    #[test]
    fn a_recovery_snapshot_allows_only_its_own_new_hold_or_known_cost() {
        let original = baseline().encode().unwrap();
        let own = RecoveryOwnedAccount {
            execution: "new".into(),
            period: "period".into(),
            world_held: 53,
            world_accounted: 0,
            world_revision: 1,
            agent: "resident".into(),
            energy_held: 53,
            energy_accounted: 0,
            energy_revision: 1,
        };
        let mut reserved = baseline();
        reserved.held += 53;
        reserved.periods[0].2 += 53;
        reserved.periods[0].3 += 1;
        reserved.energies[0].3 += 53;
        reserved.energies[0].4 += 1;
        reserved
            .energy_holds
            .push(("new".into(), "resident".into(), 53, 0, 1));
        assert!(reserved.check_recovery(&original, &[own]).is_ok());
        let own = RecoveryOwnedAccount {
            execution: "new".into(),
            period: "period".into(),
            world_held: 0,
            world_accounted: 5,
            world_revision: 2,
            agent: "resident".into(),
            energy_held: 0,
            energy_accounted: 5,
            energy_revision: 2,
        };
        let mut settled = baseline();
        settled.consumed += 5;
        settled.periods[0].1 += 5;
        settled.periods[0].3 += 2;
        settled.energies[0].2 -= 5;
        settled.energies[0].4 += 2;
        settled
            .energy_holds
            .push(("new".into(), "resident".into(), 0, 5, 2));
        assert!(settled.check_recovery(&original, &[own]).is_ok());
    }
    #[test]
    fn recovery_snapshot_rejects_new_unknown_external_cost_old_hold_changes_and_policy_edits() {
        let original = baseline().encode().unwrap();
        let mut changed = baseline();
        changed.consumed += 1;
        changed.periods[0].1 += 1;
        assert_eq!(
            changed.check_recovery(&original, &[]),
            Err(Error::StaleBudgetSnapshot)
        );
        let mut changed = baseline();
        changed.unknowns[0].5 += 1;
        assert_eq!(
            changed.check_recovery(&original, &[]),
            Err(Error::StaleBudgetSnapshot)
        );
        let mut changed = baseline();
        changed.configuration_revision += 1;
        assert_eq!(
            changed.check_recovery(&original, &[]),
            Err(Error::StaleBudgetSnapshot)
        );
        let mut changed = baseline();
        changed
            .unknowns
            .push(("new".into(), "period".into(), 53, 0, 1, 1));
        assert_eq!(
            changed.check_recovery(&original, &[]),
            Err(Error::StaleBudgetSnapshot)
        );
    }
}
