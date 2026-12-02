//! Normal UI projections. Engine diagnostics remain in the separate inspector.
use super::*;

// The player approves the resulting cost bound, never configures engine limits.
const RECOVERY_MAX_STEPS: u16 = 8;

#[derive(Deserialize)]
pub enum PlayerActionKind {
    Continue,
    Reevaluate,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerMemoryAction {
    action: PlayerActionKind,
}
impl PlayerMemoryAction {
    pub fn choice(self) -> MemoryRecoveryChoice {
        match self.action {
            PlayerActionKind::Continue => MemoryRecoveryChoice::Continue {
                max_steps: RECOVERY_MAX_STEPS,
            },
            PlayerActionKind::Reevaluate => MemoryRecoveryChoice::Reevaluate,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryNotice {
    pub agent_id: String,
    pub job_id: Option<String>,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}
pub fn notices(records: &[MemoryStatus]) -> Vec<MemoryNotice> {
    records
        .iter()
        .filter_map(|record| {
            if record.failure.is_none()
                && matches!(record.status.as_str(), "Ready" | "Preparing" | "Running")
            {
                return None;
            }
            let kind = match record.failure.as_deref() {
                Some("MemoryBudgetWaiting" | "MemoryInputCountUnavailable") => "Budget",
                Some(
                    "MemoryConfigurationBlocked"
                    | "MemoryNoProgress"
                    | "MemorySummaryValidationFailed",
                ) => "Settings",
                Some("MemoryProviderFailed") => "Connection",
                _ => "Review",
            };
            Some(MemoryNotice {
                agent_id: record.agent_id.clone(),
                job_id: record.job_id.clone(),
                kind,
                reason: None,
            })
        })
        .collect()
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerMemoryHold {
    amount: String,
    state: String,
    unit: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerMemoryReview {
    review_id: String,
    agent_id: String,
    action: String,
    max_requests: u16,
    max_auxiliary_requests: u16,
    worst_money_nano_usd: Option<String>,
    activity_unit: String,
    activity_bound: String,
    old_holds: Vec<PlayerMemoryHold>,
    recipient: Option<String>,
    model: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerMemoryReceipt {
    review_id: String,
    replayed: bool,
}
impl From<MemoryRecoveryReceipt> for PlayerMemoryReceipt {
    fn from(value: MemoryRecoveryReceipt) -> Self {
        Self {
            review_id: value.review_id,
            replayed: value.replayed,
        }
    }
}
impl From<MemoryRecoveryReview> for PlayerMemoryReview {
    fn from(view: MemoryRecoveryReview) -> Self {
        Self {
            review_id: view.review_id,
            agent_id: view.agent_id,
            action: view.action,
            max_requests: view.max_steps,
            max_auxiliary_requests: view.max_auxiliary_requests,
            worst_money_nano_usd: view.worst_money_nano_usd,
            activity_unit: view.activity_unit,
            activity_bound: view.activity_bound,
            old_holds: view
                .old_holds
                .into_iter()
                .map(|hold| PlayerMemoryHold {
                    amount: hold.amount,
                    state: hold.state,
                    unit: hold.unit,
                })
                .collect(),
            recipient: view.recipient,
            model: view.model,
        }
    }
}

// Closed projection: provider text, internal snapshots, IDs and token counters
// never become a normal-player explanation. Historical missing facts stay unknown.
#[cfg(test)]
fn response_reason(failure: Option<&str>, status: Option<i64>) -> &'static str {
    match status {
        Some(401 | 403) => return "Authentication",
        Some(429) => return "RateLimited",
        Some(500..=599) => return "ProviderUnavailable",
        Some(400..=499) => return "RequestRejected",
        _ => {}
    }
    match failure {
        Some("Truncated") => "OutputTruncated",
        Some("Empty") => "EmptyResponse",
        Some("Refused") => "Refused",
        Some("CredentialEcho") => "UnsafeResponse",
        Some("PurposeContract" | "Malformed" | "ToolRequested" | "Unsupported") => {
            "InvalidResponse"
        }
        _ => "ResponseUnknown",
    }
}
#[cfg(test)]
impl crate::storage::SqliteStore {
    pub(crate) async fn player_memory_notices(
        &self,
        records: &[MemoryStatus],
    ) -> Result<Vec<MemoryNotice>, Error> {
        let mut notices = notices(records);
        let mut tx = self.pool.begin().await.map_err(storage)?;
        for notice in &mut notices {
            let failure = records
                .iter()
                .find(|r| r.agent_id == notice.agent_id)
                .and_then(|r| r.failure.as_deref());
            notice.reason = Some(match failure {
                Some("MemoryLimitReached") => "ProcessingLimit",
                Some("MemoryNoProgress") => "NoProgress",
                Some("MemorySummaryValidationFailed") => "ValidationFailed",
                Some("MemoryConfigurationBlocked") => "Settings",
                Some("MemoryBudgetWaiting") => "Budget",
                Some("MemoryInputCountUnavailable") => "InputCount",
                Some("MemoryInterrupted") => "Interrupted",
                Some("MemoryProviderFailed" | "MemoryResultMissing") => {
                    let evidence: Option<(Option<String>,Option<i64>)> = sqlx::query_as("SELECT json_extract(e.evidence_json,'$.resultFailure'),h.status FROM memory_jobs j JOIN memory_steps s ON s.job_id=j.id JOIN memory_attempts a ON a.step_id=s.id AND a.job_generation=j.generation LEFT JOIN inference_evidence e ON e.execution_id=a.execution_id AND e.revision=(SELECT max(n.revision) FROM inference_evidence n WHERE n.execution_id=a.execution_id) LEFT JOIN native_header_receipts h ON h.execution_id=a.execution_id WHERE j.id=? AND j.agent_id=? AND j.failure IN ('MemoryProviderFailed','MemoryResultMissing') AND j.status NOT IN ('Committed','Superseded') ORDER BY a.rowid DESC LIMIT 1")
                        .bind(&notice.job_id).bind(&notice.agent_id).fetch_optional(&mut *tx).await.map_err(storage)?;
                    match evidence {
                        Some((reason, status)) => response_reason(reason.as_deref(), status),
                        None => "ResponseUnknown",
                    }
                }
                _ => "ResponseUnknown",
            });
        }
        tx.commit().await.map_err(storage)?;
        Ok(notices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn http_causes_are_closed_and_take_precedence_over_response_content() {
        for (status, reason) in [
            (401, "Authentication"),
            (403, "Authentication"),
            (429, "RateLimited"),
            (503, "ProviderUnavailable"),
            (400, "RequestRejected"),
        ] {
            assert_eq!(response_reason(Some("Truncated"), Some(status)), reason);
        }
        assert_eq!(
            response_reason(Some("PRIVATE-SENTINEL"), Some(200)),
            "ResponseUnknown"
        );
    }
    #[tokio::test]
    async fn fault_notice_uses_current_job_evidence_without_leaking_raw_failures() {
        let store = crate::storage::SqliteStore::memory().await.unwrap();
        store.load_samples().await.unwrap();
        let agent = store.catalog().await.unwrap().agents[0].id.clone();
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status,failure) VALUES('notice-job',?,0,0,0,'{}','fixture','ResultMissing','MemoryProviderFailed')").bind(&agent).execute(&store.pool).await.unwrap();
        sqlx::query("INSERT INTO memory_steps(id,job_id,ordinal,depth,ranges_json,input_hash) VALUES('notice-step','notice-job',0,1,'[]','fixture')").execute(&store.pool).await.unwrap();
        sqlx::query("INSERT INTO memory_attempts(execution_id,step_id,generation,job_generation,state) VALUES('notice-execution','notice-step',1,1,'ResultMissing')").execute(&store.pool).await.unwrap();
        sqlx::query("INSERT INTO executions(id,transport_status,result_status,usage_status) VALUES('notice-execution','Responded','Invalid','Complete')").execute(&store.pool).await.unwrap();
        for (raw, expected) in [
            (Some("Truncated"), "OutputTruncated"),
            (Some("Empty"), "EmptyResponse"),
            (Some("Refused"), "Refused"),
            (Some("Malformed"), "InvalidResponse"),
            (Some("CredentialEcho"), "UnsafeResponse"),
            (Some("PRIVATE-PROVIDER-SENTINEL"), "ResponseUnknown"),
            (None, "ResponseUnknown"),
        ] {
            sqlx::query("DELETE FROM inference_evidence")
                .execute(&store.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO inference_evidence VALUES('notice-execution',1,?)")
                .bind(serde_json::json!({"result":"Invalid","resultFailure":raw}).to_string())
                .execute(&store.pool)
                .await
                .unwrap();
            let records = store.memory_statuses().await.unwrap();
            let value =
                serde_json::to_value(store.player_memory_notices(&records).await.unwrap()).unwrap();
            assert_eq!(value[0]["reason"], expected);
            assert!(!value.to_string().contains("PRIVATE-"));
            assert!(!value.to_string().contains("resultFailure"));
        }
        // Startup can replace the job's failure with ResultMissing. The
        // completed attempt's recorded cause must remain visible.
        sqlx::query("UPDATE memory_jobs SET failure='MemoryResultMissing'")
            .execute(&store.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE inference_evidence SET evidence_json='{\"result\":\"Invalid\",\"resultFailure\":\"Truncated\"}'")
            .execute(&store.pool)
            .await
            .unwrap();
        let records = store.memory_statuses().await.unwrap();
        assert_eq!(
            serde_json::to_value(store.player_memory_notices(&records).await.unwrap()).unwrap()[0]
                ["reason"],
            "OutputTruncated"
        );
        sqlx::query("UPDATE memory_jobs SET failure='MemoryProviderFailed'")
            .execute(&store.pool)
            .await
            .unwrap();
        // New recovery generation must never inherit the previous attempt's cause.
        sqlx::query("UPDATE memory_jobs SET generation=2")
            .execute(&store.pool)
            .await
            .unwrap();
        let records = store.memory_statuses().await.unwrap();
        assert_eq!(
            serde_json::to_value(store.player_memory_notices(&records).await.unwrap()).unwrap()[0]
                ["reason"],
            "ResponseUnknown"
        );
        use sqlx::Row;
        let row = sqlx::query("SELECT generation,status,failure FROM memory_jobs")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(row.get::<i64, _>(0), 2);
        assert_eq!(row.get::<String, _>(1), "ResultMissing");
        assert_eq!(row.get::<String, _>(2), "MemoryProviderFailed");
    }
    #[test]
    fn player_cannot_override_internal_recovery_limits() {
        let choice: PlayerMemoryAction = serde_json::from_str(r#"{"action":"Continue"}"#).unwrap();
        assert!(matches!(
            choice.choice(),
            MemoryRecoveryChoice::Continue { max_steps: 8 }
        ));
        for value in [
            r#"{"action":"Continue","maxSteps":128}"#,
            r#"{"action":"Reevaluate","maxDepth":99}"#,
        ] {
            assert!(serde_json::from_str::<PlayerMemoryAction>(value).is_err());
        }
    }
    #[test]
    fn only_fault_notices_cross_the_player_boundary() {
        let mut record = MemoryStatus {
            agent_id: "a".into(),
            job_id: Some("j".into()),
            status: "Ready".into(),
            failure: None,
            head_revision: 15,
            retained_turns: 80,
            compacted_through: 20,
            started_steps: 3,
        };
        for state in ["Ready", "Preparing", "Running"] {
            record.status = state.into();
            assert!(notices(std::slice::from_ref(&record)).is_empty());
        }
        record.failure = Some("UNTRUSTED-FAILURE".into());
        let json = serde_json::to_value(notices(&[record])).unwrap();
        assert_eq!(
            json[0],
            serde_json::json!({"agentId":"a", "jobId":"j", "kind":"Review"})
        );
    }
    #[test]
    fn player_recovery_review_preserves_costs_and_holds_without_engine_diagnostics() {
        let quote = MemoryRecoveryReview {
            review_id: "r".into(),
            job_id: "INTERNAL-job".into(),
            agent_id: "a".into(),
            action: "Continue".into(),
            generation: 3,
            max_steps: 8,
            max_depth: 16,
            max_measurements: 1024,
            max_auxiliary_requests: 1032,
            worst_money_nano_usd: Some("9007199254740993".into()),
            activity_unit: "tokens".into(),
            activity_bound: "8192".into(),
            kept_stages: 4,
            old_holds: vec![super::super::recovery::MemoryRecoveryHold {
                execution_id: "INTERNAL-execution".into(),
                account_id: "INTERNAL-account".into(),
                amount: "77".into(),
                state: "Unknown".into(),
                unit: "tokens".into(),
            }],
            expires_at_ms: 300000,
            recipient: Some("https://fixture.invalid/v1".into()),
            model: Some("fixture".into()),
            source_turn_count: 80,
            from_through: 20,
            target_through: 100,
        };
        let view = serde_json::to_value(PlayerMemoryReview::from(quote)).unwrap();
        assert_eq!(view["maxRequests"], 8);
        assert_eq!(view["maxAuxiliaryRequests"], 1032);
        assert_eq!(view["worstMoneyNanoUsd"], "9007199254740993");
        assert_eq!(
            view["oldHolds"][0],
            serde_json::json!({"amount":"77","state":"Unknown","unit":"tokens"})
        );
        for field in [
            "generation",
            "maxSteps",
            "maxDepth",
            "maxMeasurements",
            "keptStages",
            "sourceTurnCount",
            "fromThrough",
            "targetThrough",
        ] {
            assert!(view.get(field).is_none());
        }
        assert!(!view.to_string().contains("INTERNAL-"));
    }
}
