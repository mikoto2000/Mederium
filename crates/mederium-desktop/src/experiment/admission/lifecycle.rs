use super::{resources::Observation, Grant, Lease, Ledger, Refusal};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Transition {
    pub experiment: Uuid,
    pub trial: Uuid,
    pub lease: Uuid,
    issuer: String,
    expected_revision: i64,
    action: String,
    source_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    valid_until_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observation: Option<Observation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    external_drained: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Event {
    pub terms: Transition,
    pub source_text: String,
    pub approved_terms_sha256: String,
}

impl Ledger {
    /// Stop-only authority. The writer lock also serializes the final dispatch reservation.
    pub(crate) async fn monitor_stop(
        &self,
        experiment: Uuid,
        trial: Uuid,
        id: Uuid,
        reason: &str,
    ) -> Result<Value, Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("resource-stop");
        if reason.is_empty()
            || reason.len() > 64
            || !reason.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            return Err(Refusal::MissingEvidence);
        }
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let key = id.to_string();
        let state: String = sqlx::query_scalar("SELECT s.state FROM lease_states s JOIN allocation_evidence a USING(id)
            WHERE s.id=? AND json_extract(a.body,'$.lease.experiment')=? AND json_extract(a.body,'$.lease.trial')=?
            AND json_type(a.body,'$.managed')='object'")
            .bind(&key).bind(experiment.to_string()).bind(trial.to_string()).fetch_optional(&mut *tx).await?.ok_or(Refusal::ResourceUnavailable)?;
        let previous: Option<String> =
            sqlx::query_scalar("SELECT reason FROM managed_monitor_stops WHERE lease=?")
                .bind(&key)
                .fetch_optional(&mut *tx)
                .await?;
        let first_reason = if let Some(previous) = previous {
            previous
        } else {
            if state == "Released" {
                return Err(Refusal::ResourceUnavailable);
            }
            sqlx::query("INSERT INTO managed_monitor_stops VALUES(?,?,?)")
                .bind(&key)
                .bind(trial.to_string())
                .bind(reason)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE lease_states SET state='Revoked',revision=revision+1 WHERE id=? AND state='Active'")
                .bind(&key).execute(&mut *tx).await?;
            reason.to_owned()
        };
        tx.commit().await?;
        Ok(json!({"lease":id,"stopReason":first_reason}))
    }

    pub(crate) async fn lease_status(
        &self,
        experiment: Uuid,
        trial: Uuid,
        id: Uuid,
    ) -> Result<Value, Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("resource-status");
        let (state,revision,owner,body):(String,i64,Option<String>,String)=sqlx::query_as(
            "SELECT s.state,s.revision,s.owner,l.body FROM lease_states s JOIN leases l USING(id)
             WHERE s.id=? AND json_extract(l.body,'$.trial')=? AND json_extract(l.body,'$.experiment')=?").bind(id.to_string()).bind(trial.to_string()).bind(experiment.to_string())
            .fetch_optional(&self.0).await?.ok_or(Refusal::ResourceUnavailable)?;
        let lease: Lease = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
        let managed: Option<String> = sqlx::query_scalar(
            "SELECT json_extract(body,'$.managed') FROM allocation_evidence WHERE id=?",
        )
        .bind(id.to_string())
        .fetch_one(&self.0)
        .await?;
        let policy: Option<Value> = managed
            .map(|m| serde_json::from_str(&m))
            .transpose()
            .map_err(|_| Refusal::Storage)?;
        let last: Option<(String, i64)> = if policy.is_some() {
            sqlx::query_as("SELECT execution,claimed_ms FROM managed_last_dispatch WHERE lease=?")
                .bind(id.to_string())
                .fetch_optional(&self.0)
                .await?
        } else {
            None
        };
        let reason: Option<String> =
            sqlx::query_scalar("SELECT reason FROM managed_monitor_stops WHERE lease=?")
                .bind(id.to_string())
                .fetch_optional(&self.0)
                .await?;
        Ok(
            json!({"monitorStopReason":reason,"state":state,"revision":revision,"ownerEpoch":owner,"lease":lease,"managed":policy,
            "lastDispatch":last.map(|(id,at)|json!({"executionId":id,"claimedMs":at}))}),
        )
    }

    pub(crate) async fn transition(&self, operation: Uuid, event: Event) -> Result<Value, Refusal> {
        self.transition_with_clock(operation, event, super::utc_ms)
            .await
    }

    pub(crate) async fn transition_with_clock(
        &self,
        operation: Uuid,
        event: Event,
        clock: impl FnOnce() -> Result<i64, Refusal>,
    ) -> Result<Value, Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("resource-change");
        let terms = event.terms;
        let encoded =
            serde_json::to_string(&serde_json::to_value(&terms).map_err(|_| Refusal::Storage)?)
                .map_err(|_| Refusal::Storage)?;
        if operation.is_nil()
            || super::super::artifacts::looks_sensitive(&encoded)
            || event.approved_terms_sha256 != format!("{:x}", Sha256::digest(encoded.as_bytes()))
            || terms.source_sha256 != format!("{:x}", Sha256::digest(event.source_text.as_bytes()))
            || event.source_text.trim().is_empty()
            || event.source_text.len() > 262144
        {
            return Err(Refusal::MissingEvidence);
        }
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let replay: Option<(String, String)> =
            sqlx::query_as("SELECT digest,receipt FROM lease_events WHERE operation=?")
                .bind(operation.to_string())
                .fetch_optional(&mut *tx)
                .await?;
        if let Some((hash, receipt)) = replay {
            if hash != event.approved_terms_sha256 {
                return Err(Refusal::Duplicate);
            }
            return serde_json::from_str(&receipt).map_err(|_| Refusal::Storage);
        }
        let (body,issuer,state,revision,owner):(String,String,String,i64,Option<String>)=sqlx::query_as(
            "SELECT l.body,json_extract(a.body,'$.issuer'),s.state,s.revision,s.owner FROM leases l
             JOIN allocation_evidence a USING(id) JOIN lease_states s USING(id) WHERE l.id=?")
            .bind(terms.lease.to_string()).fetch_optional(&mut *tx).await?.ok_or(Refusal::ResourceUnavailable)?;
        let mut lease: Lease = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
        if terms.issuer != issuer
            || lease.trial != terms.trial
            || lease.experiment != terms.experiment
            || revision != terms.expected_revision
            || state == "Released"
        {
            return Err(Refusal::ResourceUnavailable);
        }
        let now = clock()?;
        let (managed, allocation_digest): (Option<String>, String) = sqlx::query_as(
            "SELECT json_extract(body,'$.managed'),digest FROM allocation_evidence WHERE id=?",
        )
        .bind(lease.id.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if let Some(raw) = managed {
            let policy: super::managed::Policy =
                serde_json::from_str(&raw).map_err(|_| Refusal::Storage)?;
            let value = serde_json::to_value(&terms).map_err(|_| Refusal::Storage)?;
            let proof = policy.verify(
                operation,
                &allocation_digest,
                value,
                &event.source_text,
                &lease,
                now,
            )?;
            if matches!(terms.action.as_str(), "release" | "reconcile-release") {
                let last: Option<(String, i64)> = sqlx::query_as(
                    "SELECT execution,claimed_ms FROM managed_last_dispatch WHERE lease=?",
                )
                .bind(lease.id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
                let ended = proof["drainedAtMs"]
                    .as_i64()
                    .ok_or(Refusal::MissingEvidence)?;
                if ended > now
                    || ended < last.as_ref().map_or(0, |(_, at)| *at)
                    || proof.get("lastExecutionId") != Some(&json!(last.map(|(id, _)| id)))
                {
                    return Err(Refusal::ResourceUnavailable);
                }
            }
            sqlx::query("CREATE TABLE IF NOT EXISTS managed_lease_evidence(operation TEXT PRIMARY KEY, lease TEXT NOT NULL, evidence TEXT NOT NULL) STRICT")
                .execute(&mut *tx).await?;
            let count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM managed_lease_evidence WHERE lease=?")
                    .bind(lease.id.to_string())
                    .fetch_one(&mut *tx)
                    .await?;
            if count >= 4096 {
                return Err(Refusal::Limit);
            }
            sqlx::query("INSERT INTO managed_lease_evidence VALUES(?,?,?)")
                .bind(operation.to_string())
                .bind(lease.id.to_string())
                .bind(&event.source_text)
                .execute(&mut *tx)
                .await?;
        }
        let new_state = match terms.action.as_str() {
            "renew"
                if state == "Active"
                    && lease.valid_until_ms > now
                    && terms.observation.is_none()
                    && terms.external_drained.is_none() =>
            {
                let until = terms
                    .valid_until_ms
                    .filter(|n| *n > lease.valid_until_ms)
                    .ok_or(Refusal::ResourceUnavailable)?;
                lease.valid_until_ms = until;
                "Active"
            }
            "observe"
                if state == "Active"
                    && terms.valid_until_ms.is_none()
                    && terms.external_drained.is_none() =>
            {
                let next = terms.observation.clone().ok_or(Refusal::MissingEvidence)?;
                if next.observed_ms() > now
                    || lease
                        .observation
                        .as_ref()
                        .is_some_and(|old| next.observed_ms() <= old.observed_ms())
                {
                    return Err(Refusal::ResourceUnavailable);
                }
                lease.observation = Some(next);
                lease.validate()?;
                "Active"
            }
            "revoke" | "owner-lost"
                if state == "Active"
                    && terms.valid_until_ms.is_none()
                    && terms.observation.is_none()
                    && terms.external_drained.is_none() =>
            {
                if terms.action == "revoke" {
                    "Revoked"
                } else {
                    "OwnerLost"
                }
            }
            "release" | "reconcile-release"
                if terms.external_drained == Some(true)
                    && terms.valid_until_ms.is_none()
                    && terms.observation.is_none() =>
            {
                if (terms.action == "release" && (owner.is_some() || state != "Active"))
                    || (terms.action == "reconcile-release" && state == "Active")
                {
                    return Err(Refusal::ResourceUnavailable);
                }
                let in_flight:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reservations r JOIN approvals a ON a.id=r.approval AND a.version=json_extract(r.evidence,'$.approvalVersion') WHERE ((r.usage_revision IS NULL AND NOT EXISTS(SELECT 1 FROM unsent_releases n WHERE n.execution=r.execution)) OR EXISTS(SELECT 1 FROM monetary_overruns o WHERE o.execution=r.execution) OR EXISTS(SELECT 1 FROM usage_reconciliations h WHERE h.execution=r.execution AND h.receipt IS NULL)) AND json_extract(a.body,'$.resource.lease')=?)")
                    .bind(lease.id.to_string()).fetch_one(&mut *tx).await?;
                if in_flight {
                    return Err(Refusal::Unresolved);
                }
                "Released"
            }
            _ => return Err(Refusal::ResourceUnavailable),
        };
        let revision = revision.checked_add(1).ok_or(Refusal::Storage)?;
        sqlx::query("UPDATE leases SET body=? WHERE id=?")
            .bind(serde_json::to_string(&lease).map_err(|_| Refusal::Storage)?)
            .bind(lease.id.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE lease_states SET revision=?,state=?,owner=CASE WHEN ?='Released' THEN NULL ELSE owner END WHERE id=?")
            .bind(revision).bind(new_state).bind(new_state).bind(lease.id.to_string()).execute(&mut *tx).await?;
        let receipt = json!({"lease":lease.id,"state":new_state,"revision":revision});
        sqlx::query("INSERT INTO lease_events VALUES(?,?,?,?,?)")
            .bind(operation.to_string())
            .bind(lease.id.to_string())
            .bind(event.approved_terms_sha256)
            .bind(&encoded)
            .bind(receipt.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(receipt)
    }

    pub(crate) async fn observe_owner_loss(&self, trial: Uuid, epoch: Uuid) -> Result<(), Refusal> {
        // Caller acquired the trial OS lock. An old epoch cannot issue another dispatch but its
        // already admitted external work may still exist. Keep all conflict keys until reconciliation.
        sqlx::query("UPDATE lease_states SET state='OwnerLost',revision=revision+1 WHERE state='Active'
             AND owner IS NOT NULL AND owner<>? AND id IN (SELECT id FROM leases WHERE json_extract(body,'$.trial')=?)")
            .bind(epoch.to_string()).bind(trial.to_string()).execute(&self.0).await?;
        Ok(())
    }

    pub(crate) async fn release_owner(&self, grant: &Grant, owner: Uuid) -> Result<(), Refusal> {
        if let Some(id) = grant.resource.lease_id() {
            sqlx::query("UPDATE lease_states SET owner=NULL WHERE id=? AND owner=? AND NOT EXISTS(
                SELECT 1 FROM reservations r JOIN approvals a ON a.id=r.approval AND a.version=json_extract(r.evidence,'$.approvalVersion')
                WHERE ((r.usage_revision IS NULL AND NOT EXISTS(SELECT 1 FROM unsent_releases n WHERE n.execution=r.execution)) OR EXISTS(SELECT 1 FROM monetary_overruns o WHERE o.execution=r.execution) OR EXISTS(SELECT 1 FROM usage_reconciliations h WHERE h.execution=r.execution AND h.receipt IS NULL)) AND json_extract(a.body,'$.resource.lease')=?)")
                .bind(id.to_string()).bind(owner.to_string()).bind(id.to_string()).execute(&self.0).await?;
        }
        Ok(())
    }
}
