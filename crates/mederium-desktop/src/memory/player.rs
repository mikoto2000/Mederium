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
// The G2 player service owns fault notices and the token-only review projection.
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
}
