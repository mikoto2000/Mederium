use super::{resources::Allocation, Grant, Lease, Ledger, Refusal};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AllocationTerms {
    pub issuer: String,
    pub route: String,
    pub lease: Lease,
    pub non_cooperative_excluded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) managed: Option<super::managed::Policy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AllocationEvidence {
    pub terms: AllocationTerms,
    pub approved_terms_sha256: String,
    pub source_text: String,
}

impl Ledger {
    pub(crate) async fn register_allocation(
        &self,
        evidence: &AllocationEvidence,
    ) -> Result<(), Refusal> {
        #[cfg(test)]
        crate::experiment::ir06::hit("resource-register");
        let terms = &evidence.terms;
        let lease = &terms.lease;
        let value = serde_json::to_value(terms).map_err(|_| Refusal::Storage)?;
        let encoded = serde_json::to_string(&value).map_err(|_| Refusal::Storage)?;
        if super::super::artifacts::looks_sensitive(&encoded)
            || terms.issuer.trim().is_empty()
            || terms.issuer.len() > 128
            || terms.issuer.chars().any(char::is_control)
            || crate::route_policy::endpoint_url(&terms.route).is_err()
            || !terms.route.starts_with("https://")
            || evidence.source_text.trim().is_empty()
            || evidence.source_text.len() > 262144
            || lease.allocation_proof_sha256
                != format!("{:x}", Sha256::digest(evidence.source_text.as_bytes()))
            || (lease.allocation == Allocation::DedicatedEnforced
                && !terms.non_cooperative_excluded)
            || evidence.approved_terms_sha256 != format!("{:x}", Sha256::digest(encoded.as_bytes()))
        {
            return Err(Refusal::ResourceUnavailable);
        }
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        let previous: Option<String> =
            sqlx::query_scalar("SELECT digest FROM allocation_evidence WHERE id=?")
                .bind(lease.id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(previous) = previous {
            return if previous == evidence.approved_terms_sha256 {
                Ok(())
            } else {
                Err(Refusal::ResourceUnavailable)
            };
        }
        if let Some(policy) = &terms.managed {
            policy.registration(lease, super::utc_ms()?)?;
            sqlx::query("CREATE TABLE IF NOT EXISTS managed_last_dispatch(lease TEXT PRIMARY KEY,execution TEXT NOT NULL,claimed_ms INTEGER NOT NULL) STRICT").execute(&mut *tx).await?;
        }
        Self::record_lease_in(&mut tx, lease).await?;
        sqlx::query("INSERT INTO allocation_evidence VALUES(?,?,?) ON CONFLICT DO NOTHING")
            .bind(lease.id.to_string())
            .bind(&evidence.approved_terms_sha256)
            .bind(&encoded)
            .execute(&mut *tx)
            .await?;
        let stored: String =
            sqlx::query_scalar("SELECT digest FROM allocation_evidence WHERE id=?")
                .bind(lease.id.to_string())
                .fetch_one(&mut *tx)
                .await?;
        if stored != evidence.approved_terms_sha256 {
            return Err(Refusal::ResourceUnavailable);
        }
        sqlx::query("INSERT INTO lease_states VALUES(?,1,'Active',NULL)")
            .bind(lease.id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub(crate) async fn match_allocation(
        &self,
        grant: &Grant,
        lease: &Lease,
    ) -> Result<(), Refusal> {
        let mut conn = self.0.acquire().await?;
        Self::verified_allocation(&mut conn, grant, lease).await
    }

    pub(super) async fn verified_allocation(
        conn: &mut sqlx::SqliteConnection,
        grant: &Grant,
        lease: &Lease,
    ) -> Result<(), Refusal> {
        let (digest, body): (String, String) =
            sqlx::query_as("SELECT digest,body FROM allocation_evidence WHERE id=?")
                .bind(lease.id.to_string())
                .fetch_optional(conn)
                .await?
                .ok_or(Refusal::ResourceUnavailable)?;
        let terms: AllocationTerms = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
        if let Some(policy) = &terms.managed {
            policy.grant(grant)?;
        } else if grant.issuer_public_key.is_some() {
            return Err(Refusal::ResourceUnavailable);
        }
        if digest != format!("{:x}", Sha256::digest(body.as_bytes()))
            || terms.route != grant.route
            || terms.lease.keys != lease.keys
            || terms.lease.allocation != lease.allocation
            || terms.lease.allocation_proof_sha256 != lease.allocation_proof_sha256
            || terms.lease.id != lease.id
            || lease.trial != grant.trial
            || lease.experiment != grant.experiment
            || Some(lease.id) != grant.resource.lease_id()
        {
            return Err(Refusal::ResourceUnavailable);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) async fn fixture_allocation(
        &self,
        grant: &Grant,
        lease: &Lease,
    ) -> Result<(), Refusal> {
        let source_text = "Synthetic allocation of the loopback fixture".to_owned();
        let mut lease = lease.clone();
        lease.allocation_proof_sha256 = format!("{:x}", Sha256::digest(source_text.as_bytes()));
        let terms = AllocationTerms {
            issuer: "fixture".into(),
            managed: None,
            route: grant.route.clone(),
            non_cooperative_excluded: lease.allocation == Allocation::DedicatedEnforced,
            lease,
        };
        let value = serde_json::to_value(&terms).unwrap();
        let approved_terms_sha256 =
            format!("{:x}", Sha256::digest(serde_json::to_vec(&value).unwrap()));
        self.register_allocation(&AllocationEvidence {
            terms,
            source_text,
            approved_terms_sha256,
        })
        .await
    }
}
