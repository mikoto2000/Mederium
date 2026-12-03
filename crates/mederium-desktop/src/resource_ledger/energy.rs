//! Same-pool energy reservations and independent idempotent account settlement.
use super::*;
use mederium_domain::resources::{
    energy::{Energy, EnergySettlement, StaminaLevel},
    usage::{NormalizedUsage, Report, ReportedUsage},
};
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
pub(super) async fn admission_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    request: &PreparedResourceRequest,
) -> Result<Option<(Energy, i64)>, Error> {
    if request.purpose == TokenPurpose::Stamina {
        return Ok(None);
    }
    let agent = request.agent.as_deref().ok_or(Error::InvalidInput)?;
    let row=sqlx::query("SELECT a.stamina_level,e.capacity,e.raw,e.held,e.revision FROM resident_energy e JOIN resident_assessments a USING(agent_id) JOIN resource_residents r USING(agent_id) WHERE e.agent_id=? AND r.world_id=? AND r.state='Assessed'").bind(agent).bind(world).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    let sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(held),0) FROM resource_energy_holds WHERE agent_id=?",
    )
    .bind(agent)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if sum != row.get::<i64, _>("held") {
        return Err(Error::InvariantViolation);
    }
    let energy = restore(&row)?;
    let next = if request.is_postpaid() {
        if energy.available() == 0 {
            return Err(Error::GateClosed);
        }
        energy
    } else {
        energy.reserve(request.bound()?.total())?
    };
    Ok(Some((next, row.get("revision"))))
}
pub(super) async fn reserve_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    request: &PreparedResourceRequest,
) -> Result<(), Error> {
    let Some((next, revision)) = admission_in(tx, world, request).await? else {
        return Ok(());
    };
    let agent = request.agent.as_deref().ok_or(Error::InvalidInput)?;
    sqlx::query("UPDATE resident_energy SET held=?,revision=? WHERE agent_id=?")
        .bind(next.held())
        .bind(revision.checked_add(1).ok_or(Error::Overflow)?)
        .bind(agent)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO resource_energy_holds VALUES(?,?,?,0,1)")
        .bind(&request.id)
        .bind(agent)
        .bind(if request.is_postpaid() {
            0
        } else {
            request.bound()?.total()
        })
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'Energy')")
        .bind(&request.id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
pub(super) async fn cancel_in(tx: &mut Transaction<'_, Sqlite>, id: &str) -> Result<(), Error> {
    let row=sqlx::query("SELECT h.agent_id,h.held AS own_hold,h.accounted,h.revision AS hold_revision,e.held,e.revision FROM resource_energy_holds h JOIN resident_energy e USING(agent_id) WHERE h.execution_id=?").bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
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
        sqlx::query("UPDATE resource_energy_holds SET held=0,revision=? WHERE execution_id=?")
            .bind(
                r.get::<i64, _>("hold_revision")
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
            .bind(id)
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
        if let Some(r)=sqlx::query("SELECT a.target,a.delta,a.released,a.overrun,c.discarded_credit FROM resource_account_versions a JOIN resource_effective_usage u ON u.execution_id=a.execution_id AND u.revision=a.usage_revision JOIN resource_energy_credits c ON c.execution_id=a.execution_id AND c.usage_revision=a.usage_revision WHERE a.execution_id=? AND a.account='Energy'").bind(id).fetch_optional(&mut *tx).await.map_err(storage)? {
            return Ok(EnergySettlementReceipt{target:r.get("target"),delta:r.get("delta"),released:r.get("released"),overrun:r.get("overrun"),discarded_credit:r.get("discarded_credit")});
        }
        let r=sqlx::query("SELECT h.agent_id,h.held AS own_hold,h.accounted,h.revision AS hold_revision,e.capacity,e.raw,e.held,e.revision,a.stamina_level,x.reservation_total,x.input_upper,x.output_upper,u.total,u.revision AS usage_revision,json_extract(u.evidence,'$.input.tokens') AS actual_input,json_extract(u.evidence,'$.output.tokens') AS actual_output FROM resource_energy_holds h JOIN resident_energy e USING(agent_id) JOIN resident_assessments a USING(agent_id) JOIN resource_executions x ON x.id=h.execution_id JOIN resource_effective_usage u ON u.execution_id=x.id WHERE h.execution_id=?").bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(Error::AccountingReviewRequired)?;
        let target = r
            .get::<Option<i64>, _>("total")
            .ok_or(Error::AccountingReviewRequired)?;
        let bound: Option<i64> = r.get("reservation_total");
        let own: i64 = r.get("own_hold");
        let accounted: i64 = r.get("accounted");
        let (energy, delta, discarded_credit, overrun, unapplied_debit) = if let Some(bound) = bound
        {
            let usage = NormalizedUsage::resolve(
                Report::Valid(ReportedUsage::new(
                    Some(0),
                    Some(target),
                    None,
                    None,
                    Some(target),
                )?),
                None,
                None,
            )?;
            let EnergySettlement::Known {
                energy,
                delta,
                discarded_credit,
                ..
            } = restore(&r)?.settle(bound, own, accounted, usage)?
            else {
                return Err(Error::AccountingReviewRequired);
            };
            let overrun = target > bound
                || r.get::<Option<i64>, _>("actual_input")
                    .is_some_and(|n| n > r.get::<i64, _>("input_upper"))
                || r.get::<Option<i64>, _>("actual_output")
                    .is_some_and(|n| n > r.get::<i64, _>("output_upper"));
            (energy, delta, discarded_credit, overrun, 0)
        } else {
            if own != 0 {
                return Err(Error::InvariantViolation);
            }
            let unapplied = sqlx::query_scalar(
                "SELECT unapplied_debit FROM resource_energy_credits WHERE execution_id=? ORDER BY usage_revision DESC LIMIT 1",
            )
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .unwrap_or(0);
            let receipt = restore(&r)?.charge_postpaid_usage(accounted, target, unapplied)?;
            (
                receipt.energy,
                receipt.delta,
                receipt.discarded_credit,
                false,
                receipt.unapplied_debit,
            )
        };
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
        sqlx::query(
            "UPDATE resource_energy_holds SET held=0,accounted=?,revision=? WHERE execution_id=?",
        )
        .bind(target)
        .bind(
            r.get::<i64, _>("hold_revision")
                .checked_add(1)
                .ok_or(Error::Overflow)?,
        )
        .bind(id)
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
