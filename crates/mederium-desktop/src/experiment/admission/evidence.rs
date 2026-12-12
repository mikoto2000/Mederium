//! An operator reviews the primary document and pins the digest of its interpretation separately.
use super::{Grant, Ledger, Pricing, Refusal, TransportClass};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PricingTerms {
    pub experiment: Uuid,
    pub issuer: String,
    pub route: String,
    pub model: String,
    pub adapter: String,
    pub max_output_tokens: u32,
    pub input_limit_enforced: bool,
    pub total_output_limit_enforced: bool,
    pub all_charges_included: bool,
    pub pricing: Pricing,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PricingEvidence {
    pub approved_terms_sha256: String,
    pub source_text: String,
    pub terms: PricingTerms,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl PricingTerms {
    fn encoded(&self) -> Result<String, Refusal> {
        let value = serde_json::to_value(self).map_err(|_| Refusal::Storage)?;
        serde_json::to_string(&value).map_err(|_| Refusal::Storage)
    }

    fn matches(&self, grant: &Grant) -> bool {
        self.adapter == grant.provider_api.as_deref().unwrap_or("OpenAIResponses")
            && self.experiment == grant.experiment
            && self.route == grant.route
            && self.model == grant.model
            && self.max_output_tokens >= grant.max_output_tokens
            && grant.pricing.as_ref() == Some(&self.pricing)
    }
}

impl Ledger {
    pub(crate) async fn register_pricing_evidence(
        &self,
        evidence: &PricingEvidence,
    ) -> Result<(), Refusal> {
        let terms = &evidence.terms;
        let body = terms.encoded()?;
        if super::super::artifacts::looks_sensitive(&body)
            || evidence.approved_terms_sha256 != hash(body.as_bytes())
            || evidence.source_text.trim().is_empty()
            || evidence.source_text.len() > 256 * 1024
            || terms.pricing.evidence_sha256 != hash(evidence.source_text.as_bytes())
            || terms.issuer.trim().is_empty()
            || terms.issuer.len() > 128
            || terms.issuer.chars().any(char::is_control)
            || terms.experiment.is_nil()
            || !matches!(
                terms.adapter.as_str(),
                "OpenAIResponses" | "CompatibleResponses"
            )
            || !terms.input_limit_enforced
            || !terms.total_output_limit_enforced
            || !terms.all_charges_included
            || terms.max_output_tokens == 0
        {
            return Err(Refusal::MissingEvidence);
        }
        let url =
            crate::route_policy::endpoint_url(&terms.route).map_err(|_| Refusal::Unapproved)?;
        if url.scheme() != "https" || terms.model.trim().is_empty() || terms.model.len() > 255 {
            return Err(Refusal::Unapproved);
        }
        terms.pricing.validate(terms.max_output_tokens)?;
        let mut tx = self.0.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("INSERT INTO pricing_evidence VALUES(?,?,?,?,?) ON CONFLICT DO NOTHING")
            .bind(terms.experiment.to_string())
            .bind(terms.pricing.id.to_string())
            .bind(terms.pricing.version)
            .bind(&evidence.approved_terms_sha256)
            .bind(&body)
            .execute(&mut *tx)
            .await?;
        let stored: String = sqlx::query_scalar(
            "SELECT digest FROM pricing_evidence WHERE experiment=? AND id=? AND version=?",
        )
        .bind(terms.experiment.to_string())
        .bind(terms.pricing.id.to_string())
        .bind(terms.pricing.version)
        .fetch_one(&mut *tx)
        .await?;
        if stored != evidence.approved_terms_sha256 {
            return Err(Refusal::Unapproved);
        }
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn require_pricing_evidence(
        conn: &mut sqlx::SqliteConnection,
        grant: &Grant,
    ) -> Result<(), Refusal> {
        if grant.transport != TransportClass::Https {
            return Ok(());
        }
        let pricing = grant.pricing.as_ref().ok_or(Refusal::MissingEvidence)?;
        let (digest, body): (String, String) = sqlx::query_as(
            "SELECT digest,body FROM pricing_evidence WHERE experiment=? AND id=? AND version=?",
        )
        .bind(grant.experiment.to_string())
        .bind(pricing.id.to_string())
        .bind(pricing.version)
        .fetch_optional(conn)
        .await?
        .ok_or(Refusal::MissingEvidence)?;
        let terms: PricingTerms = serde_json::from_str(&body).map_err(|_| Refusal::Storage)?;
        if digest != hash(body.as_bytes()) || !terms.matches(grant) {
            return Err(Refusal::MissingEvidence);
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn synthetic(grant: &mut Grant) -> PricingEvidence {
    let source_text = "Loopback fixture terms. The configured input and total output limits are enforced; the rates and fixed fees include all charges.".to_owned();
    let card = grant.pricing.as_mut().unwrap();
    card.evidence_sha256 = hash(source_text.as_bytes());
    let terms = PricingTerms {
        experiment: grant.experiment,
        issuer: "loopback fixture".into(),
        route: grant.route.clone(),
        model: grant.model.clone(),
        adapter: "OpenAIResponses".into(),
        max_output_tokens: grant.max_output_tokens,
        input_limit_enforced: true,
        total_output_limit_enforced: true,
        all_charges_included: true,
        pricing: card.clone(),
    };
    PricingEvidence {
        approved_terms_sha256: hash(terms.encoded().unwrap().as_bytes()),
        source_text,
        terms,
    }
}
