//! Acknowledged quantity evidence is appended, never substituted for old facts.
use super::*;
use mederium_domain::{
    budget::ClockReading,
    resources::usage::{NormalizedUsage, Quantity, Source},
};
#[derive(Clone, Copy)]
pub enum QuantityEvidenceSource {
    ProviderStatement,
    VerifiedAdapterRecount,
}
impl QuantityEvidenceSource {
    fn value(self) -> &'static str {
        match self {
            Self::ProviderStatement => "ProviderStatement",
            Self::VerifiedAdapterRecount => "VerifiedAdapterRecount",
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReview {
    pub review_id: String,
    pub execution_id: String,
    pub total: String,
    pub input: String,
    pub output: String,
    pub input_source: String,
    pub output_source: String,
    pub source: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsageApprovalReceipt {
    pub execution_id: String,
    pub usage_revision: i64,
}
pub struct UsageRevisionView {
    pub revision: i64,
    pub total: Option<i64>,
}
fn rank(source: Option<&str>) -> u8 {
    match source {
        Some("Reported") => 3,
        Some("Tokenizer") => 2,
        Some("ConservativeEstimate") => 1,
        _ => 0,
    }
}
fn check_priority(old: &str, new: &str) -> Result<(), Error> {
    let old: serde_json::Value = serde_json::from_str(old).map_err(|_| Error::Storage)?;
    let new: serde_json::Value = serde_json::from_str(new).map_err(|_| Error::Storage)?;
    if ["input", "output"]
        .iter()
        .any(|part| rank(new[part]["source"].as_str()) < rank(old[part]["source"].as_str()))
    {
        Err(Error::InvalidInput)
    } else {
        Ok(())
    }
}
impl ResourceLedger {
    pub async fn usage_history(&self, id: &str) -> Result<Vec<UsageRevisionView>, Error> {
        uuid(id)?;
        let rows=sqlx::query("SELECT revision,total FROM resource_usage_versions WHERE execution_id=? ORDER BY revision").bind(id).fetch_all(&self.pool).await.map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|r| UsageRevisionView {
                revision: r.get("revision"),
                total: r.get("total"),
            })
            .collect())
    }
    pub async fn prepare_usage_review(
        &self,
        id: &str,
        usage: NormalizedUsage,
        source: QuantityEvidenceSource,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<UsageReview, Error> {
        session.check_owner(self)?;
        uuid(id)?;
        if matches!(source, QuantityEvidenceSource::ProviderStatement)
            && [usage.input(), usage.output()].iter().any(|q| {
                !matches!(
                    q,
                    Quantity::Known {
                        source: Source::Reported,
                        ..
                    }
                )
            })
        {
            return Err(Error::InvalidInput);
        }
        let encoded = NativeOutcome {
            communication: CommunicationFact::Interrupted,
            result: ResultFact::Missing,
            usage: ResourceUsage::Normalized(usage),
        }
        .encode()?;
        let total = encoded.total.ok_or(Error::AccountingReviewRequired)?;
        let component = |q: Quantity| -> Result<(String, String), Error> {
            match q {
                Quantity::Known { tokens, source } => Ok((
                    tokens.to_string(),
                    match source {
                        Source::Reported => "Reported",
                        Source::Tokenizer => "Tokenizer",
                        Source::ConservativeEstimate => "ConservativeEstimate",
                    }
                    .into(),
                )),
                Quantity::Unknown => Err(Error::AccountingReviewRequired),
            }
        };
        let (input, input_source) = component(usage.input())?;
        let (output, output_source) = component(usage.output())?;
        let created = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        let expires = created.checked_add(300000).ok_or(Error::Overflow)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let row = sqlx::query(
            "SELECT u.revision,u.evidence FROM resource_effective_usage u
             JOIN resource_executions e ON e.id=u.execution_id
             WHERE u.execution_id=? AND NOT EXISTS(
                 SELECT 1 FROM worlds w WHERE w.id=e.world_id AND w.singleton IS NULL)",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(Error::InvalidInput)?;
        check_priority(&row.get::<String, _>("evidence"), &encoded.evidence)?;
        let review = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO resource_usage_reviews(id,execution_id,session_id,created_mono,expires_mono,expected_revision,total,evidence,source) VALUES(?,?,?,?,?,?,?,?,?)").bind(&review).bind(id).bind(session.review_session()).bind(created).bind(expires).bind(row.get::<i64,_>("revision")).bind(total).bind(encoded.evidence).bind(source.value()).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(UsageReview {
            review_id: review,
            execution_id: id.into(),
            total: total.to_string(),
            input,
            output,
            input_source,
            output_source,
            source: source.value().into(),
        })
    }
    pub async fn approve_usage_review(
        &self,
        command: &str,
        review: &str,
        session: &ResourceClockSession,
        reading: ClockReading,
    ) -> Result<UsageApprovalReceipt, Error> {
        session.check_owner(self)?;
        uuid(command)?;
        uuid(review)?;
        let semantic = serde_json::json!({"reviewId":review}).to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return if operation == "ApproveUsage" && request == semantic {
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        let q = sqlx::query("SELECT * FROM resource_usage_reviews WHERE id=?")
            .bind(review)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let now = i64::try_from(reading.monotonic_ms).map_err(|_| Error::Overflow)?;
        if q.get::<String, _>("session_id") != session.review_session()
            || now < q.get::<i64, _>("created_mono")
            || now >= q.get::<i64, _>("expires_mono")
        {
            return Err(Error::GateClosed);
        }
        let id: String = q.get("execution_id");
        let current = sqlx::query(
            "SELECT u.revision,u.evidence FROM resource_effective_usage u
             JOIN resource_executions e ON e.id=u.execution_id
             WHERE u.execution_id=? AND NOT EXISTS(
                 SELECT 1 FROM worlds w WHERE w.id=e.world_id AND w.singleton IS NULL)",
        )
        .bind(&id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let expected: i64 = q.get("expected_revision");
        if current.get::<i64, _>("revision") != expected {
            return Err(Error::StaleBudgetSnapshot);
        }
        let evidence: String = q.get("evidence");
        check_priority(&current.get::<String, _>("evidence"), &evidence)?;
        let revision = expected.checked_add(1).ok_or(Error::Overflow)?;
        sqlx::query("INSERT INTO resource_usage_revisions(execution_id,revision,total,evidence,review_id,command_id) VALUES(?,?,?,?,?,?)").bind(&id).bind(revision).bind(q.get::<i64,_>("total")).bind(evidence).bind(review).bind(command).execute(&mut *tx).await.map_err(storage)?;
        let receipt = UsageApprovalReceipt {
            execution_id: id,
            usage_revision: revision,
        };
        sqlx::query("INSERT INTO resource_commands(id,operation,request,receipt) VALUES(?,'ApproveUsage',?,?)").bind(command).bind(semantic).bind(serde_json::to_string(&receipt).map_err(|_|Error::Storage)?).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        self.trace_execution(
            &receipt.execution_id,
            crate::diagnostic::observations::ExecutionStage::Corrected,
        )
        .await;
        Ok(receipt)
    }
}
