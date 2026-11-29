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
                Some("MemoryConfigurationBlocked" | "MemoryNoProgress") => "Settings",
                Some("MemoryProviderFailed") => "Connection",
                _ => "Review",
            };
            Some(MemoryNotice {
                agent_id: record.agent_id.clone(),
                job_id: record.job_id.clone(),
                kind,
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

#[cfg(test)]
mod tests {
    use super::*;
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
