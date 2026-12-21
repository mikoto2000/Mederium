use super::{
    effective_from_state, fixture_state, positive_responses, project_scene, research_seed,
    research_seed::State, run_turn_with_budget_evidence, two_agent_state, Error,
    SyntheticDecision, TurnEnding, TurnEvidence, TurnReport, ID1, ID2,
};
use crate::memory::h1::prototype_probe as h1_probe;
use crate::memory::prototype_probe as memory_probe;
use mederium_domain::{
    memory::MemoryUnits,
    resources::{
        activity::ActivityKind,
        world::{Cycle, Policy, TokenBudget},
    },
};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Debug)]
struct CommittedTurn {
    turn: u32,
    contexts: Vec<String>,
    report: TurnReport,
    evidence: TurnEvidence,
}

struct TurnExecution {
    confirmed: bool,
    outcome: String,
    contexts: Vec<String>,
    report: TurnReport,
    evidence: TurnEvidence,
}

struct PreparedTurn {
    execution: TurnExecution,
    budget_consumed: i64,
    budget_held: i64,
}

#[derive(Debug, PartialEq, Eq)]
struct TrialSnapshot {
    seed: Vec<u8>,
    coordinate: u32,
    confirmed_turns: u32,
    committed_len: usize,
    budget_consumed: i64,
    budget_held: i64,
}

struct TrialState {
    seed: State,
    budget_capacity: i64,
    budget_consumed: i64,
    budget_held: i64,
    confirmed_turns: u32,
    committed: Vec<CommittedTurn>,
}

fn state_bytes(state: &State) -> Result<Vec<u8>, Error> {
    research_seed::canonical(state)
}

fn restore_state(bytes: &[u8]) -> Result<State, Error> {
    serde_json::from_slice(bytes).map_err(|_| Error::Storage)
}

fn kind_name(kind: ActivityKind) -> &'static str {
    match kind {
        ActivityKind::Normal => "normal",
        ActivityKind::Rest => "rest",
        ActivityKind::Maintenance => "maintenance",
    }
}

fn compact_experiences(agent_id: &str, evidence: &TurnEvidence) -> Option<String> {
    let parts = evidence
        .private_experiences
        .iter()
        .filter(|(agent, _)| agent == agent_id)
        .map(|(_, text)| {
            let mut fields = text.split('|');
            let _agent = fields.next();
            match fields.next() {
                Some("decision") => format!("decision:{}", fields.last().unwrap_or("")),
                Some("lottery") => format!("lottery:{}", fields.next().unwrap_or("")),
                Some("text") => format!("text:{}", fields.next().unwrap_or("")),
                _ => text.clone(),
            }
        })
        .collect::<Vec<_>>();
    (!parts.is_empty()).then(|| format!("合成更新:{}", parts.join(";")))
}

fn apply_confirmed(seed: &State, evidence: &TurnEvidence) -> Result<State, Error> {
    let mut next = restore_state(&state_bytes(seed)?)?;
    let turn = next.coordinate.checked_add(1).ok_or(Error::Overflow)?;
    next.coordinate = turn;
    next.clock.utc_millis = next
        .clock
        .utc_millis
        .checked_add(1_000)
        .ok_or(Error::Overflow)?;
    next.clock.monotonic_millis = next
        .clock
        .monotonic_millis
        .checked_add(1)
        .ok_or(Error::Overflow)?;
    next.random.position = next
        .random
        .position
        .checked_add(1)
        .ok_or(Error::Overflow)?;
    for resident in &mut next.residents {
        let id = resident.agent_id.to_string();
        if let Some((_, activity)) = evidence
            .activity_updates
            .iter()
            .find(|(agent, _)| agent == &id)
        {
            resident.activity = Some(research_seed::Active {
                text: activity.text().into(),
                kind: kind_name(activity.kind()).into(),
            });
        }
        if let Some((_, energy)) = evidence
            .final_energy
            .iter()
            .find(|(agent, _)| agent == &id)
        {
            resident.stamina = energy.level().value();
            resident.vigor = energy.available();
        }
        if let Some(full) = compact_experiences(&id, evidence) {
            let used = resident
                .short
                .iter()
                .map(|episode| MemoryUnits::from_text(&episode.text).get())
                .sum::<u64>();
            let remaining = resident.short_capacity.saturating_sub(used);
            let text = if MemoryUnits::from_text(&full).get() <= remaining {
                full
            } else {
                format!("t{turn}")
            };
            if MemoryUnits::from_text(&text).get() > remaining {
                return Err(Error::MemoryCapacityExceeded);
            }
            resident.short.push(research_seed::Experience { turn, text });
        }
    }
    if let Some((speaker, text)) = &evidence.utterance {
        next.public_history.push(research_seed::PublicEvent {
            turn,
            agent_id: Uuid::parse_str(speaker).map_err(|_| Error::InvalidInput)?,
            text: text.clone(),
        });
    }
    research_seed::prototype_validate(&next)?;
    let effective = effective_from_state(&next)?;
    project_scene(&effective)?;
    Ok(next)
}

impl TrialState {
    fn new() -> Self {
        Self {
            seed: two_agent_state(),
            budget_capacity: 1_000_000,
            budget_consumed: 0,
            budget_held: 0,
            confirmed_turns: 0,
            committed: Vec::new(),
        }
    }

    fn snapshot(&self) -> Result<TrialSnapshot, Error> {
        Ok(TrialSnapshot {
            seed: state_bytes(&self.seed)?,
            coordinate: self.seed.coordinate,
            confirmed_turns: self.confirmed_turns,
            committed_len: self.committed.len(),
            budget_consumed: self.budget_consumed,
            budget_held: self.budget_held,
        })
    }

    fn prepare_trial_turn(
        &self,
        responses: &BTreeMap<String, SyntheticDecision>,
        draw: u64,
        required_energy: i64,
        ending: TurnEnding,
    ) -> Result<PreparedTurn, Error> {
        research_seed::prototype_validate(&self.seed)?;
        let budget = TokenBudget::new(
            Policy::Capped {
                capacity: self.budget_capacity,
                cycle: Cycle::Manual,
            },
            self.budget_consumed,
            self.budget_held,
        )?;
        let effective = effective_from_state(&self.seed)?;
        let scene = project_scene(&effective)?;
        let mut budget = budget;
        let (report, evidence) = run_turn_with_budget_evidence(
            scene,
            responses,
            draw,
            required_energy,
            &mut budget,
            ending,
        )?;
        let confirmed = matches!(evidence.outcome.as_str(), "Spoken" | "Silent");
        Ok(PreparedTurn {
            execution: TurnExecution {
                confirmed,
                outcome: evidence.outcome.clone(),
                contexts: report.contexts.clone(),
                report,
                evidence,
            },
            budget_consumed: budget.consumed(),
            budget_held: budget.held(),
        })
    }

    fn commit_trial_turn(&mut self, prepared: PreparedTurn) -> Result<TurnExecution, Error> {
        if prepared.execution.confirmed {
            let next = apply_confirmed(&self.seed, &prepared.execution.evidence)?;
            research_seed::prototype_validate(&next)?;
            self.seed = next;
            self.confirmed_turns = self.confirmed_turns.checked_add(1).ok_or(Error::Overflow)?;
            self.budget_consumed = prepared.budget_consumed;
            self.budget_held = prepared.budget_held;
            self.committed.push(CommittedTurn {
                turn: self.seed.coordinate,
                contexts: prepared.execution.contexts.clone(),
                report: prepared.execution.report.clone(),
                evidence: prepared.execution.evidence.clone(),
            });
        }
        Ok(prepared.execution)
    }

    fn run_trial_turn(
        &mut self,
        responses: &BTreeMap<String, SyntheticDecision>,
        draw: u64,
        required_energy: i64,
        ending: TurnEnding,
    ) -> Result<TurnExecution, Error> {
        let prepared = self.prepare_trial_turn(responses, draw, required_energy, ending)?;
        self.commit_trial_turn(prepared)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn h1_ratings(ids: &[&str]) -> String {
        let items = ids
            .iter()
            .map(|id| serde_json::json!({"id": id, "importance": 3}))
            .collect::<Vec<_>>();
        serde_json::json!({"items": items}).to_string()
    }

    #[test]
    fn p3_two_confirmed_turns_use_updated_state_for_the_next_input() {
        let mut trial = TrialState::new();
        let initial = trial.snapshot().unwrap();
        let fresh = TrialState::new();

        let first = trial
            .run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        assert_eq!(first.outcome, "Spoken");
        assert!(first.report.utterance.is_some());
        let after_first = trial.snapshot().unwrap();
        assert_eq!(after_first.confirmed_turns, 1);
        assert_eq!(after_first.committed_len, 1);
        assert_eq!(after_first.coordinate, initial.coordinate + 1);
        assert!(after_first.budget_held > initial.budget_held);
        assert_ne!(after_first.seed, initial.seed);

        let second = trial
            .run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        assert_eq!(second.outcome, "Spoken");
        let after_second = trial.snapshot().unwrap();
        assert_eq!(after_second.confirmed_turns, 2);
        assert_eq!(after_second.committed_len, 2);
        assert_eq!(after_second.coordinate, initial.coordinate + 2);
        assert!(after_second.budget_held > after_first.budget_held);
        assert_ne!(after_second.seed, after_first.seed);

        // 前ターンの活動・本人経験・公開履歴が第2ターンの入力へ反映される。
        assert_ne!(second.contexts, first.contexts);
        let second_input = second.contexts.join("\n");
        assert!(second_input.contains("合成の新しい活動A"));
        assert!(second_input.contains("合成の新しい活動B"));
        assert!(second_input.contains("合成更新:"));
        let spoken = first.report.utterance.as_ref().expect("first turn speaks");
        assert!(second_input.contains(&spoken.1));
        assert_ne!(second.report.energy_before, first.report.energy_before);

        // 初期値の使い回しを負例として検出する。
        let fresh_first = fresh
            .prepare_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        assert_eq!(fresh_first.execution.contexts, first.contexts);
        assert_ne!(fresh_first.execution.contexts, second.contexts);
        assert!(!fresh_first
            .execution
            .contexts
            .join("\n")
            .contains("合成の新しい活動A"));

        assert_eq!(trial.committed[0].turn, initial.coordinate + 1);
        assert_eq!(trial.committed[0].contexts, first.contexts);
        assert_eq!(trial.committed[0].report.outcome, "Spoken");
        assert_eq!(trial.committed[0].evidence.outcome, "Spoken");
        assert_eq!(trial.committed[1].turn, initial.coordinate + 2);
    }

    #[test]
    fn p3_committed_state_rereads_from_canonical_bytes_and_drives_turn_two() {
        let mut trial = TrialState::new();
        trial
            .run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        let committed = trial.snapshot().unwrap();

        let bytes = state_bytes(&trial.seed).unwrap();
        assert_eq!(bytes, committed.seed);
        let restored = restore_state(&bytes).unwrap();
        assert_eq!(state_bytes(&restored).unwrap(), bytes);
        research_seed::prototype_validate(&restored).unwrap();
        let effective = effective_from_state(&restored).unwrap();
        let scene = project_scene(&effective).unwrap();
        assert_eq!(scene.residents.len(), 2);

        let mut resumed = TrialState {
            seed: restored,
            budget_capacity: trial.budget_capacity,
            budget_consumed: trial.budget_consumed,
            budget_held: trial.budget_held,
            confirmed_turns: trial.confirmed_turns,
            committed: Vec::new(),
        };
        let original_next = trial
            .prepare_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        let resumed_next = resumed
            .prepare_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        assert_eq!(original_next.execution.contexts, resumed_next.execution.contexts);
        assert_eq!(original_next.execution.report, resumed_next.execution.report);
        assert_eq!(original_next.budget_consumed, resumed_next.budget_consumed);
        assert_eq!(original_next.budget_held, resumed_next.budget_held);

        let resumed_out = resumed
            .run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        assert_eq!(resumed_out.outcome, "Spoken");
        let resumed_snapshot = resumed.snapshot().unwrap();
        assert_eq!(resumed_snapshot.confirmed_turns, 2);
        assert_eq!(resumed_snapshot.coordinate, committed.coordinate + 1);
    }

    #[test]
    fn p3_h1_capacity_pressure_and_revision_reuse_existing_rules() {
        assert_eq!(h1_probe::revision(), "resource-memory-h1-v1");
        let ratings = h1_ratings(&["E001", "E002"]);
        let rows = [(1i64, "最初の経験", "decision"), (2, "次の経験", "speech")];

        let (input, reread, body) = h1_probe::round_trip(&rows, &ratings, 10_000, 2).unwrap();
        assert!(input.contains("\"id\":\"E001\""));
        assert!(input.contains("次の経験"));
        assert_eq!(reread, 2);
        assert!(body.contains("[E001]") && body.contains("[E002]"));

        // 容量不足は既存 H1 の選定規則で拒否される。
        assert!(matches!(
            h1_probe::round_trip(&rows, &ratings, 1, 2),
            Err(Error::MemoryCapacityExceeded)
        ));

        // through より後の確定範囲外候補は再読取りで拒否される。
        assert!(matches!(
            h1_probe::round_trip(&rows, &ratings, 10_000, 1),
            Err(Error::Storage)
        ));

        // 欠測・重複・範囲外の不正な評価出力は既存 ratings で拒否される。
        assert!(matches!(
            h1_probe::round_trip(&rows, &h1_ratings(&["E001"]), 10_000, 2),
            Err(Error::InvalidInput)
        ));
        assert!(matches!(
            h1_probe::round_trip(&rows, &h1_ratings(&["E001", "E001"]), 10_000, 2),
            Err(Error::InvalidInput)
        ));
        let out_of_range = serde_json::json!({
            "items": [
                {"id": "E001", "importance": 9},
                {"id": "E002", "importance": 3}
            ]
        })
        .to_string();
        assert!(matches!(
            h1_probe::round_trip(&rows, &out_of_range, 10_000, 2),
            Err(Error::InvalidInput)
        ));

        // 整理要否は prompt_revision と token_pressure の既存規則で決まる。
        let h1_pressure = memory_probe::job(h1_probe::revision(), true).unwrap();
        assert!(h1_pressure.is_h1());
        assert!(h1_pressure.requires_pressure_target());
        assert!(h1_pressure.check_summary_revision().is_ok());

        let h1_normal = memory_probe::job(h1_probe::revision(), false).unwrap();
        assert!(h1_normal.is_h1());
        assert!(!h1_normal.requires_pressure_target());
        assert!(h1_normal.check_summary_revision().is_ok());

        let legacy = memory_probe::job("resource-summary-capacity-v1", true).unwrap();
        assert!(!legacy.is_h1());
        assert!(!legacy.requires_pressure_target());
        assert!(legacy.check_summary_revision().is_ok());

        let unknown = memory_probe::job("unknown-revision", false).unwrap();
        assert!(!unknown.is_h1());
        assert!(matches!(
            unknown.check_summary_revision(),
            Err(Error::GateClosed)
        ));
    }

    #[test]
    fn p3_missing_state_and_revision_mismatch_are_rejected_without_progress() {
        let mut missing = TrialState::new();
        missing.seed.residents.pop();
        let missing_before = missing.snapshot().unwrap();
        assert!(matches!(
            missing.run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid),
            Err(Error::InvalidInput)
        ));
        assert_eq!(missing.snapshot().unwrap(), missing_before);
        assert_eq!(missing.snapshot().unwrap().confirmed_turns, 0);

        let mut mismatched = TrialState::new();
        mismatched.seed.contract = "mederium-research-seed-v0".into();
        let mismatched_before = mismatched.snapshot().unwrap();
        assert!(matches!(
            mismatched.run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid),
            Err(Error::InvalidInput)
        ));
        assert_eq!(mismatched.snapshot().unwrap(), mismatched_before);

        let mut stale_revision = two_agent_state();
        stale_revision.residents[0].memory_revision = stale_revision.coordinate + 1;
        assert!(matches!(
            research_seed::prototype_validate(&stale_revision),
            Err(Error::InvalidInput)
        ));

        let mut fixture = fixture_state();
        fixture.contract = "mederium-research-seed-v0".into();
        assert!(matches!(
            research_seed::prototype_validate(&fixture),
            Err(Error::InvalidInput)
        ));
    }

    #[test]
    fn p3_injected_failures_stop_without_progress_and_preserve_prior_commit() {
        let mut trial = TrialState::new();
        trial
            .run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        let baseline = trial.snapshot().unwrap();
        assert_eq!(baseline.confirmed_turns, 1);

        // 不正な判断出力（範囲外 desire）。
        let mut invalid = positive_responses();
        invalid.get_mut(ID1).unwrap().desire = 101;
        assert!(matches!(
            trial.run_trial_turn(&invalid, 1, 1000, TurnEnding::Valid),
            Err(Error::InvalidInput)
        ));
        assert_eq!(trial.snapshot().unwrap(), baseline);

        // 合成応答の欠測。
        let mut incomplete = positive_responses();
        incomplete.remove(ID2);
        assert!(matches!(
            trial.run_trial_turn(&incomplete, 1, 1000, TurnEnding::Valid),
            Err(Error::InvalidInput)
        ));
        assert_eq!(trial.snapshot().unwrap(), baseline);

        // 想定外の元気要求（容量超過）。
        assert!(matches!(
            trial.run_trial_turn(&positive_responses(), 1, 200_000, TurnEnding::Valid),
            Err(Error::InvalidInput)
        ));
        assert_eq!(trial.snapshot().unwrap(), baseline);

        // 不正発話・中断は確定扱いにしない。
        for (ending, expected) in [
            (TurnEnding::InvalidUtterance, "Failed"),
            (TurnEnding::Interrupted, "Interrupted"),
        ] {
            let execution = trial
                .run_trial_turn(&positive_responses(), 1, 1000, ending)
                .unwrap();
            assert!(!execution.confirmed);
            assert_eq!(execution.outcome, expected);
            assert!(execution.report.utterance.is_none());
            assert_eq!(trial.snapshot().unwrap(), baseline);
        }

        // 世界予算は前ターンの予約状態を保持し、枯渇時は新規進捗を作らない。
        trial.budget_capacity = baseline.budget_held;
        let budget_limited = trial.snapshot().unwrap();
        assert!(matches!(
            trial.run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid),
            Err(Error::BudgetInsufficient)
        ));
        assert_eq!(trial.snapshot().unwrap(), budget_limited);
        trial.budget_capacity = 1_000_000;

        // 既確定の成果と根拠は維持され、次の正常ターンへ進める。
        assert_eq!(trial.snapshot().unwrap(), baseline);
        let next = trial
            .run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid)
            .unwrap();
        assert_eq!(next.outcome, "Spoken");
        assert!(next.contexts.join("\n").contains("合成更新:"));
        let after = trial.snapshot().unwrap();
        assert_eq!(after.confirmed_turns, 2);
        assert_eq!(after.coordinate, baseline.coordinate + 1);
        assert_eq!(trial.committed.len(), 2);
    }

    #[test]
    fn p3_memory_capacity_exhaustion_blocks_progress_and_keeps_state() {
        let mut trial = TrialState::new();
        let short_capacity = trial.seed.residents[0].short_capacity;
        let frontier = trial.seed.residents[0].frontier;
        let coordinate = trial.seed.coordinate;
        let mut short = Vec::new();
        let mut used = 0u64;
        let mut turn = frontier + 1;
        while used < short_capacity {
            let remaining = short_capacity - used;
            let chars = if remaining >= 1024 {
                1365
            } else {
                ((remaining * 4) / 3) as usize
            };
            let text = "あ".repeat(chars);
            let units = MemoryUnits::from_text(&text).get();
            assert!(units > 0);
            short.push(research_seed::Experience { turn, text });
            used += units;
            turn += 1;
            assert!(turn <= coordinate + 1);
        }
        assert_eq!(used, short_capacity);
        trial.seed.residents[0].short = short;
        research_seed::prototype_validate(&trial.seed).unwrap();

        let baseline = trial.snapshot().unwrap();
        assert!(matches!(
            trial.run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid),
            Err(Error::MemoryCapacityExceeded)
        ));
        assert_eq!(trial.snapshot().unwrap(), baseline);
        assert_eq!(trial.snapshot().unwrap().confirmed_turns, 0);
    }
}
