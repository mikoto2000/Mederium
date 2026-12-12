//! Authority for the independent allocation monitor. No signing key is held by the owner.
use super::{
    resources::{Allocation, Observation},
    Amount, Grant, Lease, Refusal, ResourceCondition,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

const HOUR: i64 = 3_600_000;
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Policy {
    issuer_public_key: String,
    start_ms: i64,
    deadline_ms: i64,
    limit: Amount,
}

impl Policy {
    fn key(&self) -> Result<Vec<u8>, Refusal> {
        STANDARD
            .decode(&self.issuer_public_key)
            .ok()
            .filter(|k| k.len() == 32)
            .ok_or(Refusal::MissingEvidence)
    }
    pub(super) fn registration(&self, lease: &Lease, now: i64) -> Result<(), Refusal> {
        self.key()?;
        if lease.allocation != Allocation::SharedAuthorized
            || self.start_ms < 0
            || self.start_ms >= self.deadline_ms
            || self.deadline_ms.saturating_sub(self.start_ms) > 48 * HOUR
            || !self.limit.finite()
            || now >= lease.valid_until_ms
            || lease.valid_until_ms > self.deadline_ms
            || lease.valid_until_ms > now.saturating_add(6 * HOUR)
            || lease.observation.is_some()
        {
            return Err(Refusal::ResourceUnavailable);
        }
        Ok(())
    }
    pub(super) fn grant(&self, g: &Grant) -> Result<(), Refusal> {
        if !matches!(
            g.resource,
            ResourceCondition::MonitoredShared {
                allow_monitoring_gap: false,
                ..
            }
        ) || g.issuer_public_key.as_deref() != Some(self.issuer_public_key.as_str())
            || g.not_before_ms < self.start_ms
            || g.expires_ms > self.deadline_ms
            || !g.trial_limit.fits(self.limit)
            || !g.experiment_limit.fits(self.limit)
        {
            return Err(Refusal::ResourceUnavailable);
        }
        Ok(())
    }
    pub(super) fn verify(
        &self,
        op: Uuid,
        allocation: &str,
        mut terms: Value,
        source: &str,
        lease: &Lease,
        now: i64,
    ) -> Result<Value, Refusal> {
        if source.len() > 4096 || super::super::artifacts::looks_sensitive(source) {
            return Err(Refusal::MissingEvidence);
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Packet {
            signature: String,
            evidence: Value,
        }
        let packet: Packet = serde_json::from_str(source).map_err(|_| Refusal::MissingEvidence)?;
        let sig = STANDARD
            .decode(packet.signature)
            .map_err(|_| Refusal::MissingEvidence)?;
        terms
            .as_object_mut()
            .ok_or(Refusal::MissingEvidence)?
            .remove("sourceSha256");
        let msg = json!({"allocationDigest":allocation,"operationId":op,"terms":terms,"evidence":packet.evidence});
        let encoded = serde_json::to_vec(&msg).map_err(|_| Refusal::Storage)?;
        UnparsedPublicKey::new(&ED25519, self.key()?)
            .verify(&encoded, &sig)
            .map_err(|_| Refusal::MissingEvidence)?;
        let action = terms["action"].as_str().ok_or(Refusal::MissingEvidence)?;
        if matches!(action, "observe" | "renew") {
            let stale = lease.observation.as_ref().is_some_and(
                |ob| !matches!(ob,Observation::Current{valid_until_ms,..} if now < *valid_until_ms),
            );
            if stale
                || now < self.start_ms
                || now >= self.deadline_ms
                || now >= lease.valid_until_ms
                || packet.evidence["withinSharedLimits"] != true
            {
                return Err(Refusal::ResourceUnavailable);
            }
            if action == "observe" {
                let ob = &terms["observation"];
                if ob["status"] == "current" {
                    let at = ob["observed_ms"].as_i64().ok_or(Refusal::MissingEvidence)?;
                    let until = ob["valid_until_ms"]
                        .as_i64()
                        .ok_or(Refusal::MissingEvidence)?;
                    if at > now
                        || until <= now
                        || until > at.saturating_add(180000)
                        || until > self.deadline_ms
                    {
                        return Err(Refusal::ResourceUnavailable);
                    }
                }
            } else {
                let until = terms["validUntilMs"]
                    .as_i64()
                    .ok_or(Refusal::MissingEvidence)?;
                if until > self.deadline_ms
                    || until > now.saturating_add(6 * HOUR)
                    || !matches!(lease.observation,Some(Observation::Current{observed_ms,valid_until_ms,..}) if observed_ms<=now && valid_until_ms>now)
                {
                    return Err(Refusal::ResourceUnavailable);
                }
            }
        }
        if matches!(action, "release" | "reconcile-release")
            && (packet.evidence["queue"] != 0 || packet.evidence["inFlight"] != 0)
        {
            return Err(Refusal::ResourceUnavailable);
        }
        Ok(packet.evidence)
    }
}
