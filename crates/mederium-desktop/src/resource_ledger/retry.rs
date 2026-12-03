//! Budget snapshot shared by explicitly approved stamina and memory recovery.
use super::*;
use sqlx::{Sqlite, Transaction};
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
    pub energy_applied: i64,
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
                .checked_add(own.energy_applied)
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
    pub(super) fn retained(&self) -> Result<i64, Error> {
        self.periods
            .iter()
            .try_fold(0i64, |sum, p| sum.checked_add(p.2).ok_or(Error::Overflow))
    }
}
pub(super) async fn snapshot_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    allowed: Option<&str>,
) -> Result<Snapshot, Error> {
    let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions e LEFT JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AND (? IS NULL OR e.id!=?) AND (u.execution_id IS NULL OR (u.total IS NOT NULL AND EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id AND NOT EXISTS(SELECT 1 FROM resource_account_versions r WHERE r.execution_id=e.id AND r.account=a.account AND r.usage_revision=u.revision)))))").bind(world).bind(allowed).bind(allowed).fetch_one(&mut **tx).await.map_err(storage)?;
    if blocked {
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
    let unknowns=sqlx::query_as("SELECT e.id,e.period_id,h.held,h.accounted,h.revision,u.revision FROM resource_executions e JOIN resource_world_account_state h ON h.execution_id=e.id JOIN resource_effective_usage u ON u.execution_id=e.id WHERE e.world_id=? AND e.scope='World' AND u.total IS NULL ORDER BY e.id").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
    let energies=sqlx::query_as("SELECT e.agent_id,e.capacity,e.raw,e.held,e.revision FROM resident_energy e JOIN resource_residents r USING(agent_id) WHERE r.world_id=? ORDER BY e.agent_id").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
    let energy_holds=sqlx::query_as("SELECT h.execution_id,h.agent_id,h.held,h.accounted,h.revision FROM resource_energy_account_state h JOIN resource_residents r USING(agent_id) WHERE r.world_id=? ORDER BY h.execution_id").bind(world).fetch_all(&mut **tx).await.map_err(storage)?;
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
            energy_applied: 0,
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
            energy_applied: 5,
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
