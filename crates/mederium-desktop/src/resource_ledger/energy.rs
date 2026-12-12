//! Confirmed energy admission and independent idempotent account settlement.
use super::*;
use mederium_domain::resources::energy::{Energy, StaminaLevel};
use sqlx::{Sqlite, Transaction};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnergySettlementReceipt {
    pub target: i64,
    pub delta: i64,
    pub released: i64,
    pub overrun: bool,
    pub discarded_credit: i64,
}
pub(super) fn restore(row: &sqlx::sqlite::SqliteRow) -> Result<Energy, Error> {
    Energy::restore_assessed(
        StaminaLevel::new(
            row.get::<i64, _>("stamina_level")
                .try_into()
                .map_err(|_| Error::Storage)?,
        )?,
        row.get("capacity"),
        row.get("raw"),
        row.get("held"),
    )
}
pub(super) async fn check_resident_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    request: &PreparedResourceRequest,
) -> Result<(), Error> {
    if matches!(
        request.purpose,
        TokenPurpose::Stamina | TokenPurpose::MemoryTraits
    ) {
        return Ok(());
    }
    let agent = request.agent.as_deref().ok_or(Error::InvalidInput)?;
    let raw: i64 = sqlx::query_scalar("SELECT e.raw FROM resident_energy e JOIN resource_residents r USING(agent_id) WHERE e.agent_id=? AND r.world_id=? AND r.state='Assessed'")
        .bind(agent).bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    if request.purpose == TokenPurpose::Utterance && raw <= 0 {
        return Err(Error::GateClosed);
    }
    Ok(())
}
pub(super) async fn cancel_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<(), Error> {
    let row=sqlx::query("SELECT h.agent_id,h.held AS own_hold,h.accounted,e.held,e.revision FROM resource_energy_account_state h JOIN resident_energy e USING(agent_id) WHERE h.execution_id=?").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
    if let Some(r) = row {
        if r.get::<i64, _>("accounted") != 0 {
            return Err(Error::InvariantViolation);
        }
        let held = r
            .get::<i64, _>("held")
            .checked_sub(r.get("own_hold"))
            .filter(|n| *n >= 0)
            .ok_or(Error::InvariantViolation)?;
        sqlx::query("UPDATE resident_energy SET held=?,revision=? WHERE agent_id=?")
            .bind(held)
            .bind(
                r.get::<i64, _>("revision")
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
            .bind(r.get::<String, _>("agent_id"))
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
    }
    Ok(())
}
impl ResourceLedger {
    pub async fn settle_energy(&self, id: &str) -> Result<EnergySettlementReceipt, Error> {
        let result = crate::profile::measure(
            crate::profile::Operation::EnergySettle,
            crate::profile::Ids::execution(id),
            self.settle_energy_inner(id),
        )
        .await;
        #[cfg(feature = "diagnostic-dev")]
        if result.is_ok() {
            self.trace_execution(
                id,
                crate::diagnostic::observations::ExecutionStage::EnergySettled,
            )
            .await;
        }
        result
    }
    async fn settle_energy_inner(&self, id: &str) -> Result<EnergySettlementReceipt, Error> {
        uuid(id)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        // New generations have no personal usage account. Only pre-cutover
        // executions can have outstanding historical accounting obligations.
        let current: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM resource_executions x JOIN resource_effective_usage u ON u.execution_id=x.id WHERE x.id=? AND x.scope='World' AND x.purpose!='Stamina' AND u.total IS NOT NULL AND NOT EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=x.id AND a.account='Energy'))")
            .bind(id).fetch_one(&mut *tx).await.map_err(storage)?;
        if current {
            return Ok(EnergySettlementReceipt {
                target: 0,
                delta: 0,
                released: 0,
                overrun: false,
                discarded_credit: 0,
            });
        }
        if let Some(r)=sqlx::query("SELECT a.target,a.delta,a.released,a.overrun,c.discarded_credit FROM resource_account_versions a JOIN resource_effective_usage u ON u.execution_id=a.execution_id AND u.revision=a.usage_revision JOIN resource_energy_credits c ON c.execution_id=a.execution_id AND c.usage_revision=a.usage_revision WHERE a.execution_id=? AND a.account='Energy'").bind(id).fetch_optional(&mut *tx).await.map_err(storage)? {
            return Ok(EnergySettlementReceipt{target:r.get("target"),delta:r.get("delta"),released:r.get("released"),overrun:r.get("overrun"),discarded_credit:r.get("discarded_credit")});
        }
        let r=sqlx::query("SELECT h.agent_id,h.held AS own_hold,h.accounted,e.capacity,e.raw,e.held,e.revision,a.stamina_level,u.total,u.revision AS usage_revision FROM resource_energy_account_state h JOIN resident_energy e USING(agent_id) JOIN resident_assessments a USING(agent_id) JOIN resource_executions x ON x.id=h.execution_id JOIN resource_effective_usage u ON u.execution_id=x.id WHERE h.execution_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::AccountingReviewRequired)?;
        let target = r
            .get::<Option<i64>, _>("total")
            .ok_or(Error::AccountingReviewRequired)?;
        let accounted: i64 = r.get("accounted");
        let unapplied = sqlx::query_scalar(
            "SELECT unapplied_debit FROM resource_energy_credits WHERE execution_id=? ORDER BY usage_revision DESC LIMIT 1",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .unwrap_or(0);
        let receipt = restore(&r)?.charge_postpaid_usage(accounted, target, unapplied)?;
        let energy = receipt.energy;
        let delta = receipt.delta;
        let discarded_credit = receipt.discarded_credit;
        let unapplied_debit = receipt.unapplied_debit;
        let overrun = false;
        sqlx::query("UPDATE resident_energy SET raw=?,held=?,revision=? WHERE agent_id=?")
            .bind(energy.raw())
            .bind(energy.held())
            .bind(
                r.get::<i64, _>("revision")
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
            .bind(r.get::<String, _>("agent_id"))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let rev: i64 = r.get("usage_revision");
        if rev == 1 {
            sqlx::query("INSERT INTO resource_account_receipts VALUES(?,'Energy',?,?,?,?)")
                .bind(id)
                .bind(target)
                .bind(delta)
                .bind(r.get::<i64, _>("own_hold"))
                .bind(overrun)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        } else {
            sqlx::query("INSERT INTO resource_account_adjustments VALUES(?,'Energy',?,?,?,?,?)")
                .bind(id)
                .bind(rev)
                .bind(target)
                .bind(delta)
                .bind(r.get::<i64, _>("own_hold"))
                .bind(overrun)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("INSERT INTO resource_energy_credits(execution_id,usage_revision,discarded_credit,unapplied_debit) VALUES(?,?,?,?)")
            .bind(id)
            .bind(rev)
            .bind(discarded_credit)
            .bind(unapplied_debit)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(EnergySettlementReceipt {
            target,
            delta,
            released: r.get("own_hold"),
            overrun,
            discarded_credit,
        })
    }
}
