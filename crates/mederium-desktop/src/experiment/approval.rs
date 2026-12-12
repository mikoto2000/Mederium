//! Freeze the operator's HTTPS plan manifest alongside the Native definitions.
use super::{admission, PRODUCT_CONTRACT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DefinitionIdentity {
    pub contract_version: String,
    pub definitions_digest: String,
    pub approval_ref: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Plan {
    pub plan_digest: String,
    phases: Vec<Phase>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Phase {
    target: i64,
    grant_digest: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fixed_summary: Option<admission::FixedSummary>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Frozen {
    trial: Uuid,
    definition: DefinitionIdentity,
    plan: Plan,
}

pub(super) struct Proof {
    pub context: String,
    pub digest: String,
    pub terms: String,
}

fn sha(value: &Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string()))
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Plan {
    pub(super) fn single_fixed_fixture(&self) -> Option<admission::FixedSummary> {
        match self.phases.as_slice() {
            [phase] => phase.fixed_summary,
            _ => None,
        }
    }

    pub fn valid(&self) -> bool {
        valid_digest(&self.plan_digest)
            && (1..=128).contains(&self.phases.len())
            && (self.phases.len() == 1 || self.phases.iter().all(|p| p.fixed_summary.is_none()))
            && self.phases.iter().all(|p| {
                p.target > 0
                    && valid_digest(&p.grant_digest)
                    && p.fixed_summary
                        .is_none_or(|fixture| fixture.turn() == p.target)
            })
            && self.phases.windows(2).all(|p| p[0].target < p[1].target)
    }
}

impl Frozen {
    pub fn new(trial: Uuid, definitions_digest: String, approval_ref: Uuid, plan: Plan) -> Self {
        Self {
            trial,
            definition: DefinitionIdentity {
                contract_version: PRODUCT_CONTRACT.into(),
                definitions_digest,
                approval_ref,
            },
            plan,
        }
    }

    pub async fn store(&self, tx: &mut Transaction<'_, Sqlite>) -> Result<(), sqlx::Error> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS experiment_https_plan
            (trial TEXT PRIMARY KEY, body TEXT NOT NULL CHECK(json_valid(body))) STRICT",
        )
        .execute(&mut **tx)
        .await?;
        let body = serde_json::to_string(self).map_err(|e| sqlx::Error::Encode(e.into()))?;
        sqlx::query("INSERT INTO experiment_https_plan VALUES(?,?)")
            .bind(self.trial.to_string())
            .bind(body)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    pub async fn load(pool: &SqlitePool, trial: Uuid) -> Result<Self, &'static str> {
        Self::decode(
            sqlx::query_scalar("SELECT body FROM experiment_https_plan WHERE trial=?")
                .bind(trial.to_string())
                .fetch_one(pool)
                .await
                .map_err(|_| "ApprovalMismatch")?,
            trial,
        )
    }

    fn decode(body: String, trial: Uuid) -> Result<Self, &'static str> {
        let frozen: Self = serde_json::from_str(&body).map_err(|_| "ApprovalMismatch")?;
        if frozen.trial != trial
            || frozen.definition.contract_version != PRODUCT_CONTRACT
            || !valid_digest(&frozen.definition.definitions_digest)
            || frozen.definition.approval_ref.is_nil()
            || !frozen.plan.valid()
        {
            return Err("ApprovalMismatch");
        }
        Ok(frozen)
    }

    pub async fn inherit(
        tx: &mut Transaction<'_, Sqlite>,
        parent: Uuid,
        child: Uuid,
        replacement: Plan,
    ) -> Result<(), &'static str> {
        let body = sqlx::query_scalar("SELECT body FROM experiment_https_plan WHERE trial=?")
            .bind(parent.to_string())
            .fetch_one(&mut **tx)
            .await
            .map_err(|_| "ApprovalMismatch")?;
        let frozen = Self::decode(body, parent)?;
        if !replacement.valid()
            || !frozen
                .plan
                .phases
                .iter()
                .map(|p| (p.target, p.fixed_summary))
                .eq(replacement
                    .phases
                    .iter()
                    .map(|p| (p.target, p.fixed_summary)))
        {
            return Err("ApprovalMismatch");
        }
        Self {
            trial: child,
            plan: replacement,
            ..frozen
        }
        .store(tx)
        .await
        .map_err(|_| "ApprovalMismatch")
    }

    pub fn context(&self) -> Result<String, &'static str> {
        Ok(sha(
            &serde_json::to_value(self).map_err(|_| "ApprovalMismatch")?
        ))
    }

    pub fn accepts_advance(&self, phase: u32, completed: i64, target: i64) -> bool {
        let index = phase as usize;
        self.plan
            .phases
            .get(index)
            .is_some_and(|p| target == p.target && p.fixed_summary.is_none())
            && (index == 0 || self.plan.phases[index - 1].target <= completed)
    }

    pub fn fixed_summary(&self, phase: u32) -> Option<admission::FixedSummary> {
        self.plan.phases.get(phase as usize)?.fixed_summary
    }

    pub fn approve(
        &self,
        grant: &admission::Grant,
        definition: Option<DefinitionIdentity>,
        plan_digest: Option<&str>,
        approved_digest: Option<&str>,
        input: &str,
    ) -> Result<Proof, &'static str> {
        let digest = approved_digest.ok_or("ApprovalMismatch")?;
        let mut terms: Value = serde_json::from_str(input).map_err(|_| "InvalidInput")?;
        terms
            .as_object_mut()
            .ok_or("InvalidInput")?
            .remove("approvedDigest");
        let phase = self
            .plan
            .phases
            .get(grant.phase as usize)
            .ok_or("ApprovalMismatch")?;
        if definition.as_ref() != Some(&self.definition)
            || plan_digest != Some(self.plan.plan_digest.as_str())
            || terms
                .get("grant")
                .is_none_or(|v| sha(v) != phase.grant_digest)
            || sha(&terms) != digest
        {
            return Err("ApprovalMismatch");
        }
        Ok(Proof {
            context: self.context()?,
            digest: digest.into(),
            terms: terms.to_string(),
        })
    }
}
