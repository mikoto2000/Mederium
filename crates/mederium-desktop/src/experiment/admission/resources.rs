//! Typed evidence from the allocation authority. Leases are never inferred from an idle sample.
use super::{Grant, Ledger, Refusal, TransportClass};
use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum ResourceCondition {
    Unrestricted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lease: Option<Uuid>,
    },
    Exclusive {
        lease: Uuid,
    },
    MonitoredShared {
        lease: Uuid,
        #[serde(rename = "allowMonitoringGap")]
        allow_monitoring_gap: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Allocation {
    DedicatedEnforced,
    SharedAuthorized,
    UnrestrictedAuthorized,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Observation {
    Current {
        observed_ms: i64,
        valid_until_ms: i64,
        competition: bool,
    },
    Missing {
        observed_ms: i64,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Lease {
    pub id: Uuid,
    pub experiment: Uuid,
    pub trial: Uuid,
    pub keys: Vec<String>,
    pub allocation: Allocation,
    pub allocation_proof_sha256: String,
    pub valid_until_ms: i64,
    pub observation: Option<Observation>,
}

impl ResourceCondition {
    pub(crate) fn lease_id(&self) -> Option<Uuid> {
        match *self {
            Self::Unrestricted { lease } => lease,
            Self::Exclusive { lease } | Self::MonitoredShared { lease, .. } => Some(lease),
        }
    }
}

impl Observation {
    pub(super) fn observed_ms(&self) -> i64 {
        match self {
            Self::Current { observed_ms, .. } | Self::Missing { observed_ms, .. } => *observed_ms,
        }
    }
}

impl Lease {
    pub(super) fn validate(&self) -> Result<(), Refusal> {
        let keys_valid = (1..=32).contains(&self.keys.len())
            && self.keys.windows(2).all(|keys| keys[0] < keys[1])
            && self.keys.iter().all(|key| {
                (1..=128).contains(&key.len())
                    && key
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"._:-/".contains(&byte))
            });
        let proof = &self.allocation_proof_sha256;
        if !keys_valid
            || [self.id, self.experiment, self.trial]
                .into_iter()
                .any(|id| id.is_nil())
            || proof.len() != 64
            || !proof
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            || self.valid_until_ms <= 0
        {
            return Err(Refusal::ResourceUnavailable);
        }
        match &self.observation {
            Some(Observation::Current {
                observed_ms,
                valid_until_ms,
                ..
            }) if *observed_ms >= 0 && valid_until_ms > observed_ms => Ok(()),
            Some(Observation::Missing {
                observed_ms,
                reason,
            }) if *observed_ms >= 0
                && !reason.is_empty()
                && reason.len() <= 64
                && reason
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-') =>
            {
                Ok(())
            }
            None => Ok(()),
            _ => Err(Refusal::ResourceUnavailable),
        }
    }

    fn overlaps(&self, peer: &Self) -> bool {
        self.keys
            .iter()
            .any(|key| peer.keys.binary_search(key).is_ok())
    }
}

impl Ledger {
    pub async fn record_lease(&self, lease: &Lease) -> Result<(), Refusal> {
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let reviewed: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM allocation_evidence WHERE id=?)")
                .bind(lease.id.to_string())
                .fetch_one(&mut *tx)
                .await?;
        if reviewed {
            return Err(Refusal::ResourceUnavailable);
        }
        Self::record_lease_in(&mut tx, lease).await?;
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn record_lease_in(
        tx: &mut SqliteConnection,
        lease: &Lease,
    ) -> Result<(), Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("lease-register");
        lease.validate()?;
        let current = available(tx).await?;
        for active in current {
            if active.id == lease.id {
                let same = active.experiment == lease.experiment
                    && active.trial == lease.trial
                    && active.allocation == lease.allocation
                    && active.keys == lease.keys
                    && active.allocation_proof_sha256 == lease.allocation_proof_sha256;
                if !same {
                    return Err(Refusal::ResourceUnavailable);
                }
            } else if lease.overlaps(&active)
                && (lease.allocation == Allocation::DedicatedEnforced
                    || active.allocation == Allocation::DedicatedEnforced)
            {
                // Expiry alone never releases an assignment held by another trial.
                return Err(Refusal::ResourceUnavailable);
            }
        }
        let body = serde_json::to_string(lease).map_err(|_| Refusal::Storage)?;
        sqlx::query(
            "INSERT INTO leases VALUES(?,?) ON CONFLICT(id) DO UPDATE SET body=excluded.body",
        )
        .bind(lease.id.to_string())
        .bind(body)
        .execute(&mut *tx)
        .await?;
        Ok(())
    }
}

async fn available(conn: &mut SqliteConnection) -> Result<Vec<Lease>, Refusal> {
    let bodies: Vec<String> = sqlx::query_scalar("SELECT l.body FROM leases l LEFT JOIN lease_states s USING(id) WHERE s.state IS NULL OR s.state<>'Released' LIMIT 1025")
        .fetch_all(conn)
        .await?;
    if bodies.len() > 1024 {
        return Err(Refusal::ResourceUnavailable);
    }
    bodies
        .into_iter()
        .map(|body| {
            let lease: Lease = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
            lease.validate()?;
            Ok(lease)
        })
        .collect()
}

pub(super) async fn admit(
    conn: &mut SqliteConnection,
    grant: &Grant,
    now: i64,
) -> Result<(), Refusal> {
    let condition = &grant.resource;
    let (key, required) = match *condition {
        ResourceCondition::Unrestricted { lease: None } => {
            // Only an explicitly synthetic transport may use an unmanaged resource.
            return if grant.transport == TransportClass::Fake
                && grant.route.ends_with(".invalid/v1")
            {
                Ok(())
            } else {
                Err(Refusal::ResourceUnavailable)
            };
        }
        ResourceCondition::Unrestricted { lease: Some(lease) } => {
            (lease, Allocation::UnrestrictedAuthorized)
        }
        ResourceCondition::Exclusive { lease } => (lease, Allocation::DedicatedEnforced),
        ResourceCondition::MonitoredShared { lease, .. } => (lease, Allocation::SharedAuthorized),
    };
    let leases = available(conn).await?;
    let lease = leases
        .iter()
        .find(|item| item.id == key)
        .ok_or(Refusal::ResourceUnavailable)?;
    if lease.experiment != grant.experiment
        || lease.trial != grant.trial
        || lease.valid_until_ms <= now
        || lease.allocation != required
        || leases.iter().any(|peer| {
            peer.id != key
                && lease.overlaps(peer)
                && (peer.allocation == Allocation::DedicatedEnforced
                    || required == Allocation::DedicatedEnforced)
        })
    {
        return Err(Refusal::ResourceUnavailable);
    }
    let governed: Option<String> = sqlx::query_scalar("SELECT state FROM lease_states WHERE id=?")
        .bind(key.to_string())
        .fetch_optional(&mut *conn)
        .await?;
    if governed.as_deref().is_some_and(|state| state != "Active") {
        return Err(Refusal::ResourceUnavailable);
    }
    if grant.transport == TransportClass::Https || governed.is_some() {
        Ledger::verified_allocation(conn, grant, lease).await?;
    }
    if let ResourceCondition::MonitoredShared {
        allow_monitoring_gap,
        ..
    } = condition
    {
        let fresh = matches!(lease.observation,
            Some(Observation::Current { observed_ms, valid_until_ms, .. })
            if observed_ms <= now && now < valid_until_ms);
        let approved_gap = *allow_monitoring_gap
            && matches!(&lease.observation,Some(Observation::Missing{observed_ms,..}) if *observed_ms<=now);
        if !fresh && !approved_gap {
            return Err(Refusal::ResourceUnavailable);
        }
    }
    Ok(())
}
