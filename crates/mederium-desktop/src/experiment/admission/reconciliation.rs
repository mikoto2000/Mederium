//! Evidence-bound correction of the external ledger from the trial's own G2 records.
use super::{Amount, DispatchBudget, Grant, Ledger, Refusal};
use crate::{
    experiment::{Driver, Request},
    resource_player::PlayerUsageEvidence,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Row, SqliteConnection};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    all: bool,
    after: Option<Uuid>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Terms {
    experiment: Uuid,
    trial: Uuid,
    execution: Uuid,
    expected_g2_revision: i64,
    action: String,
    source_sha256: String,
    reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Evidence {
    terms: Terms,
    source_text: String,
    approved_terms_sha256: String,
}

fn sql_error(_: sqlx::Error) -> &'static str {
    "AccountingUnavailable"
}
fn evidence_error(_: Refusal) -> &'static str {
    "AccountingReviewRequired"
}

async fn external(conn: &mut SqliteConnection, id: &str) -> Result<Value, &'static str> {
    let row = sqlx::query(
        "SELECT max_cost,max_tokens,max_requests,usage_revision,cost,tokens,requests,m.kind,
        EXISTS(SELECT 1 FROM unsent_releases n WHERE n.execution=r.execution) AS unsent,
        EXISTS(SELECT 1 FROM monetary_overruns o WHERE o.execution=r.execution) AS overrun
        FROM reservations r LEFT JOIN monetary_settlements m USING(execution) WHERE r.execution=?",
    )
    .bind(id)
    .fetch_one(conn)
    .await
    .map_err(sql_error)?;
    let max = super::read_amount(&row, 0).map_err(evidence_error)?;
    let revision: Option<i64> = row.get(3);
    let unsent: bool = row.get("unsent");
    let held = if revision.is_none() && !unsent {
        max
    } else {
        Amount::default()
    };
    let spent = if revision.is_some() {
        super::read_amount(&row, 4).map_err(evidence_error)?
    } else {
        Amount::default()
    };
    Ok(
        json!({"reserved":max,"held":held,"spent":spent,"settledRevision":revision,"unsentReleased":unsent,
        "overrun":row.get::<bool,_>("overrun"),"costKind":row.get::<Option<String>,_>("kind")}),
    )
}

async fn product(driver: &Driver, id: &str, count: bool) -> Result<Value, &'static str> {
    let pool = &driver.store().resources().pool;
    if count {
        let row: Option<(String, Option<i64>)> = sqlx::query_as(
            "SELECT status,input_tokens FROM resource_metadata_completions WHERE count_id=?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(sql_error)?;
        let (status, tokens) = row.unwrap_or(("Unknown".into(), None));
        return Ok(
            json!({"communication":status,"result":status,"usage":tokens,"g2Revision":if status=="Complete"{1}else{0},"unsentProof":status=="NotDispatched"}),
        );
    }
    let row=sqlx::query("SELECT (SELECT status FROM resource_communication_facts WHERE execution_id=?1) communication,
        (SELECT status FROM resource_result_facts WHERE execution_id=?1) result,
        (SELECT status FROM resource_effective_usage WHERE execution_id=?1) usage,
        (SELECT revision FROM resource_effective_usage WHERE execution_id=?1) revision,
        EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=?1) unsent")
        .bind(id).fetch_one(pool).await.map_err(sql_error)?;
    Ok(
        json!({"communication":row.get::<Option<String>,_>("communication"),"result":row.get::<Option<String>,_>("result"),
        "usage":row.get::<Option<String>,_>("usage"),"g2Revision":row.get::<Option<i64>,_>("revision").unwrap_or(0),
        "unsentProof":row.get::<bool,_>("unsent")}),
    )
}

impl Ledger {
    pub(in crate::experiment) async fn usage_operation(
        &self,
        driver: &Driver,
        experiment: Uuid,
        trial: Uuid,
        request: &Request<'_>,
    ) -> Result<Value, &'static str> {
        #[cfg(test)]
        crate::experiment::ir06::hit("ledger-usage");
        if request.method == "usageList" {
            let p: Page = serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            return self.usage_page(driver, experiment, trial, p).await;
        }
        if request.method == "usageHistory" {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct History {
                execution: Uuid,
                after: i64,
            }
            let p: History =
                serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
            let id = p.execution.to_string();
            let claim = self.read_claim(&id).await.map_err(evidence_error)?;
            if claim.experiment != experiment || claim.trial != trial || p.after < 0 {
                return Err("EvidenceMismatch");
            }
            let rows:Vec<(i64,String,String,Option<String>)>=sqlx::query_as("SELECT rowid,operation,terms,receipt FROM usage_reconciliations WHERE execution=? AND rowid>? ORDER BY rowid LIMIT 17").bind(&id).bind(p.after).fetch_all(&self.0).await.map_err(sql_error)?;
            let next = if rows.len() > 16 {
                Some(rows[15].0)
            } else {
                None
            };
            let mut events = Vec::new();
            for (sequence, op, terms, receipt) in rows.into_iter().take(16) {
                events.push(json!({"sequence":sequence,"operation":op,"terms":serde_json::from_str::<Value>(&terms).map_err(|_|"AccountingUnavailable")?,
                    "receipt":receipt.map(|r|serde_json::from_str::<Value>(&r)).transpose().map_err(|_|"AccountingUnavailable")?}));
            }
            return Ok(json!({"history":events,"next":next}));
        }
        let e: Evidence = serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let t = &e.terms;
        let terms = serde_json::to_value(t)
            .map_err(|_| "InvalidInput")?
            .to_string();
        if super::super::artifacts::looks_sensitive(&terms)
            || t.trial != trial
            || t.experiment != experiment
            || t.expected_g2_revision < 0
            || t.reason.trim().is_empty()
            || t.reason.len() > 256
            || t.reason.chars().any(char::is_control)
            || e.source_text.trim().is_empty()
            || e.source_text.len() > 262144
            || t.source_sha256 != format!("{:x}", Sha256::digest(e.source_text.as_bytes()))
            || e.approved_terms_sha256 != format!("{:x}", Sha256::digest(terms.as_bytes()))
        {
            return Err("EvidenceMismatch");
        }

        let id = t.execution.to_string();
        let op = request.operation_id.to_string();
        let claim = self.read_claim(&id).await.map_err(evidence_error)?;
        if claim.trial != trial || claim.experiment != experiment {
            return Err("EvidenceMismatch");
        }
        let count = claim.purpose.starts_with("Count:");
        let prior: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT digest,receipt FROM usage_reconciliations WHERE operation=?")
                .bind(&op)
                .fetch_optional(&self.0)
                .await
                .map_err(sql_error)?;
        if let Some((hash, receipt)) = &prior {
            if hash != &e.approved_terms_sha256 {
                return Err("IdConflict");
            }
            if let Some(receipt) = receipt {
                return serde_json::from_str(receipt).map_err(|_| "AccountingUnavailable");
            }
        }
        let current = product(driver, &id, count).await?;
        let pool = &driver.store().resources().pool;
        let done: Option<i64> = sqlx::query_scalar(
            "SELECT revision FROM resource_usage_revisions WHERE execution_id=? AND command_id=?",
        )
        .bind(&id)
        .bind(&op)
        .fetch_optional(pool)
        .await
        .map_err(sql_error)?;
        if done.is_some() && prior.is_none() {
            return Err("IdConflict");
        }
        if current["g2Revision"].as_i64() != Some(done.unwrap_or(t.expected_g2_revision)) {
            return Err("StaleEvidence");
        }

        let review = match t.action.as_str() {
            "provider-statement"
                if !count && current["unsentProof"] != true && t.expected_g2_revision >= 1 =>
            {
                let usage = PlayerUsageEvidence {
                    input: t.input.clone().ok_or("InvalidInput")?,
                    output: t.output.clone().ok_or("InvalidInput")?,
                };
                if done.is_none() {
                    Some(
                        driver
                            .review_usage_confirmation(&id, usage)
                            .await
                            .map_err(|_| "UsageReviewRequired")?,
                    )
                } else {
                    None
                }
            }
            "g2-unsent"
                if current["unsentProof"] == true && t.input.is_none() && t.output.is_none() =>
            {
                None
            }
            "g2-settlement"
                if current["unsentProof"] != true
                    && t.input.is_none()
                    && t.output.is_none()
                    && t.expected_g2_revision >= 1 =>
            {
                None
            }
            _ => return Err("MissingG2Evidence"),
        };

        // Intent first. Until the terminal external receipt exists, admission remains closed.
        let mut tx = self
            .0
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sql_error)?;
        let old = external(&mut tx, &id).await?;
        if t.action == "g2-unsent"
            && (!old["settledRevision"].is_null()
                || old["overrun"] == true
                || old["unsentReleased"] == true)
        {
            return Err("ConflictingEvidence");
        }
        if prior.is_none() {
            #[cfg(test)]
            crate::experiment::ir06::hit("ledger-reconcile");
            sqlx::query("INSERT INTO usage_reconciliations VALUES(?,?,?,?,?,NULL)")
                .bind(&op)
                .bind(&id)
                .bind(&e.approved_terms_sha256)
                .bind(&terms)
                .bind(old.to_string())
                .execute(&mut *tx)
                .await
                .map_err(|_| "ReconciliationPending")?;
        }
        tx.commit().await.map_err(sql_error)?;
        if let Some(review) = review {
            driver
                .approve_usage_confirmation(&op, &review.review_id)
                .await
                .map_err(|_| "G2SettlementPending")?;
        } else if done.is_some() {
            driver
                .store()
                .resources()
                .recover_abandoned_execution(&id)
                .await
                .map_err(|_| "G2SettlementPending")?;
        }

        if t.action != "g2-unsent" {
            // A superseded grant still prices the original execution.
            let body: String =
                sqlx::query_scalar("SELECT body FROM approvals WHERE id=? AND version=?")
                    .bind(claim.approval.to_string())
                    .bind(claim.approval_version)
                    .fetch_one(&self.0)
                    .await
                    .map_err(sql_error)?;
            let grant: Grant = serde_json::from_str(&body).map_err(|_| "AccountingUnavailable")?;
            if let Err(error) = DispatchBudget::new(self.clone(), grant)
                .settle_revision(&id, driver.store(), count, Some(request.operation_id))
                .await
            {
                // An unsuccessful evidence-only lookup cannot obstruct a later provider statement.
                // A committed G2 correction stays pending until the external view catches up.
                if t.action == "g2-settlement"
                    && error == mederium_domain::Error::AccountingReviewRequired
                    && old["settledRevision"].is_null()
                {
                    let held = json!({"operation":op,"execution":id,"state":"Held","reason":"MissingG2Evidence","prior":old,"current":old});
                    sqlx::query("UPDATE usage_reconciliations SET receipt=? WHERE operation=? AND receipt IS NULL").bind(held.to_string()).bind(&op).execute(&self.0).await.map_err(sql_error)?;
                    return Ok(held);
                }
                return Err("AccountingReviewRequired");
            }
        }
        let mut tx = self
            .0
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(sql_error)?;
        if t.action == "g2-unsent" {
            let before = external(&mut tx, &id).await?;
            if !before["settledRevision"].is_null() || before["overrun"] == true {
                return Err("ConflictingEvidence");
            }
            sqlx::query("INSERT INTO unsent_releases VALUES(?,?)")
                .bind(&id)
                .bind(&op)
                .execute(&mut *tx)
                .await
                .map_err(sql_error)?;
        }
        let new = external(&mut tx, &id).await?;
        let old: String =
            sqlx::query_scalar("SELECT old_value FROM usage_reconciliations WHERE operation=?")
                .bind(&op)
                .fetch_one(&mut *tx)
                .await
                .map_err(sql_error)?;
        let receipt = json!({"operation":op,"execution":id,"action":t.action,"reason":t.reason,"sourceSha256":t.source_sha256,
            "prior":serde_json::from_str::<Value>(&old).map_err(|_|"AccountingUnavailable")?,"current":new});
        sqlx::query(
            "UPDATE usage_reconciliations SET receipt=? WHERE operation=? AND receipt IS NULL",
        )
        .bind(receipt.to_string())
        .bind(&op)
        .execute(&mut *tx)
        .await
        .map_err(sql_error)?;
        tx.commit().await.map_err(sql_error)?;
        Ok(receipt)
    }
    async fn usage_page(
        &self,
        driver: &Driver,
        experiment: Uuid,
        trial: Uuid,
        page: Page,
    ) -> Result<Value, &'static str> {
        let mut tx = self.0.begin().await.map_err(sql_error)?;
        let ids:Vec<(String,String)>=sqlx::query_as("SELECT execution,json_extract(evidence,'$.purpose') FROM reservations r
            WHERE experiment=? AND trial=? AND execution>? AND (? OR (usage_revision IS NULL AND NOT EXISTS(SELECT 1 FROM unsent_releases n WHERE n.execution=r.execution))
                OR EXISTS(SELECT 1 FROM monetary_overruns o WHERE o.execution=r.execution)
                OR EXISTS(SELECT 1 FROM usage_reconciliations h WHERE h.execution=r.execution AND h.receipt IS NULL))
            ORDER BY execution LIMIT 17").bind(experiment.to_string()).bind(trial.to_string()).bind(page.after.map(|id|id.to_string()).unwrap_or_default())
            .bind(page.all).fetch_all(&mut *tx).await.map_err(sql_error)?;
        let mut rows = Vec::new();
        for (id, purpose) in ids.iter().take(16) {
            let mut row = external(&mut tx, id).await?;
            let g2 = product(driver, id, purpose.starts_with("Count:")).await?;
            row.as_object_mut()
                .unwrap()
                .extend(g2.as_object().unwrap().clone());
            row["execution"] = json!(id);
            let history:Vec<(String,String,Option<String>)>=sqlx::query_as("SELECT operation,terms,receipt FROM usage_reconciliations WHERE execution=? ORDER BY rowid DESC LIMIT 9")
                .bind(id).fetch_all(&mut *tx).await.map_err(sql_error)?;
            row["earlierHistory"] = json!(history.len() > 8);
            let mut records = Vec::new();
            for (op, terms, receipt) in history.into_iter().take(8) {
                records.push(json!({"operation":op,"terms":serde_json::from_str::<Value>(&terms).map_err(|_|"AccountingUnavailable")?,
                    "receipt":receipt.map(|r|serde_json::from_str::<Value>(&r)).transpose().map_err(|_|"AccountingUnavailable")?}));
            }
            row["history"] = json!(records);
            rows.push(row);
        }
        Ok(json!({"executions":rows,"next":if ids.len()>16{Some(&ids[15].0)}else{None}}))
    }
}
