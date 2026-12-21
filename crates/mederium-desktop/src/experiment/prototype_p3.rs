use super::{
    effective_from_state, fixture_state, positive_responses, project_scene, research_seed,
    research_seed::State, run_turn_with_wire, two_agent_state, Error, SyntheticDecision,
    TurnEnding, TurnEvidence, TurnReport, ID1, ID2,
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
    base: TrialSnapshot,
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
    budget_capacity: i64,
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
    next.random.position = next.random.position.checked_add(1).ok_or(Error::Overflow)?;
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
        if let Some((_, energy)) = evidence.final_energy.iter().find(|(agent, _)| agent == &id) {
            resident.stamina = energy.level().value();
            resident.vigor = energy.raw();
        }
        if let Some(full) = compact_experiences(&id, evidence) {
            let used = resident
                .short
                .iter()
                .map(|episode| MemoryUnits::from_text(&episode.text).get())
                .sum::<u64>();
            let remaining = resident.short_capacity.saturating_sub(used);
            if MemoryUnits::from_text(&full).get() > remaining {
                return Err(Error::MemoryCapacityExceeded);
            }
            resident
                .short
                .push(research_seed::Experience { turn, text: full });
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
            budget_capacity: self.budget_capacity,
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
        self.prepare_trial_turn_with_wire(
            responses,
            draw,
            required_energy,
            ending,
            ("synthetic-model", super::DECISION_MAX_OUTPUT, None),
        )
    }

    fn prepare_trial_turn_with_wire(
        &self,
        responses: &BTreeMap<String, SyntheticDecision>,
        draw: u64,
        required_energy: i64,
        ending: TurnEnding,
        wire: (&str, u32, Option<&str>),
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
        let (report, evidence) = run_turn_with_wire(
            scene,
            responses,
            draw,
            required_energy,
            &mut budget,
            ending,
            wire,
        )?;
        let confirmed = matches!(evidence.outcome.as_str(), "Spoken" | "Silent");
        Ok(PreparedTurn {
            base: self.snapshot()?,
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
        if prepared.base != self.snapshot()? {
            return Err(Error::Conflict);
        }
        if prepared.execution.confirmed {
            let next = apply_confirmed(&self.seed, &prepared.execution.evidence)?;
            let confirmed_turns = self.confirmed_turns.checked_add(1).ok_or(Error::Overflow)?;
            self.seed = next;
            self.confirmed_turns = confirmed_turns;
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
        assert_eq!(
            original_next.execution.contexts,
            resumed_next.execution.contexts
        );
        assert_eq!(
            original_next.execution.report,
            resumed_next.execution.report
        );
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

#[tokio::test]
async fn native_comparison_runs_silence_and_speech_for_two_turns() {
    use crate::experiment::{
        integration_contracts::prepare_comparison_fixture, isolation::Trial,
        offline::comparison_decision, research_store::Store, PRODUCT_CONTRACT,
    };
    use crate::{generation2::prototype_native_scene, resource_turn_runner::ResourceTurnOutcome};
    use mederium_engine::turn::Experience;
    use serde_json::{json, Value};
    use std::{path::Path, sync::atomic::Ordering};

    for (model, speaks) in [("fake-a", false), ("offline-public-fixture", true)] {
        let fixture = Box::pin(prepare_comparison_fixture(model)).await;
        let (_owner, stop) = tokio::sync::watch::channel(false);
        assert!(Box::pin(fixture.driver.start_offline(&stop)).await.unwrap());
        let pool = &fixture.store.resources().pool;
        let (opening, _) = prototype_native_scene(pool).await.unwrap();
        let resident = &opening.residents[0];
        assert_eq!(opening.residents.len(), 1);
        assert!(resident.can_decide && resident.can_speak);
        let id = resident.id.clone();
        let catalog = fixture.store.catalog().await.unwrap();
        let mut world = serde_json::to_value(catalog.world.unwrap()).unwrap();
        let mut place = serde_json::to_value(catalog.place.unwrap()).unwrap();
        world["revision"] = json!(0);
        place["revision"] = json!(0);
        let mut definition = serde_json::to_value(&catalog.agents[0]).unwrap();
        definition["revision"] = json!(0);
        definition["modelProfileId"] = Value::Null;
        let artifact = json!({
            "contract": "mederium-research-seed-v1",
            "definitions": {
                "contractVersion": PRODUCT_CONTRACT,
                "world": world,
                "place": place,
                "agents": [definition]
            },
            "coordinate": 0, "participantOrder": [id],
            "capacityTable": mederium_domain::memory::MEMORY_CAPACITY_TABLE_VERSION,
            "residents": [{
                "agentId":id, "abilityOrigin":"researchAssigned",
                "stamina":resident.energy.level().value(), "vigor":resident.energy.raw(),
                "shortLevel":1, "longLevel":1, "shortCapacity":8000, "longCapacity":4000,
                "activity":null, "frontier":0, "memoryRevision":0, "short":[], "long":null
            }],
            "sources":[], "publicHistory":[],
            "clock":{"utcMillis":1000,"monotonicMillis":0},
            "random":{"algorithm":"fixture-u64-v1","seed":17,"position":0}
        });
        let raw = research_seed::canonical(&artifact).unwrap();
        let mut envelope: Value = serde_json::from_str(include_str!(
            "../../../../scripts/experiment_harness/fixtures/research-envelope-v1.json"
        ))
        .unwrap();
        envelope["artifact"]["size"] = json!(raw.len());
        envelope["artifact"]["sha256"] = json!(research_seed::hash(&raw));
        envelope["provenance"]["sourceIds"] = json!([]);
        let envelope: research_seed::Envelope = serde_json::from_value(envelope).unwrap();
        let trial_id = Uuid::new_v4();
        let store = Store::new(
            Trial::claim_research(Uuid::new_v4(), trial_id, false).unwrap(),
            trial_id,
            true,
        )
        .unwrap();
        let prepared = store.prepare().unwrap();
        std::fs::write(
            Path::new(prepared["inputDirectory"].as_str().unwrap())
                .join(format!("{}.json", envelope.artifact.id)),
            &raw,
        )
        .unwrap();
        let receipt = store.install(Uuid::new_v4(), envelope).unwrap();
        let (seed, loaded) = store.prototype_read().unwrap();
        assert_eq!(loaded, receipt);
        assert_eq!(receipt["executable"], false);
        let mut trial = TrialState {
            seed,
            budget_capacity: 100_000_000,
            budget_consumed: 0,
            budget_held: 0,
            confirmed_turns: 0,
            committed: Vec::new(),
        };
        let an_opening = project_scene(&effective_from_state(&trial.seed).unwrap()).unwrap();
        assert_eq!(opening.world, an_opening.world);
        assert_eq!(opening.place, an_opening.place);
        assert_eq!(resident.energy, an_opening.residents[0].energy);
        assert_eq!(resident.soul, an_opening.residents[0].soul);
        let decision: Value = serde_json::from_str(&comparison_decision(speaks)).unwrap();
        let responses = BTreeMap::from([(
            id.clone(),
            SyntheticDecision {
                wants: speaks,
                desire: decision["speakingDesire"].as_u64().unwrap() as u8,
                reason: decision["reason"].as_str().unwrap().into(),
                activity_text: decision["currentActivity"].as_str().map(str::to_owned),
                activity_kind: ActivityKind::Normal,
            },
        )]);
        let shape = |scene: &mederium_engine::resource_turn::Scene| {
            scene.residents[0]
                .experiences
                .iter()
                .map(|value| match value {
                    Experience::Public(_) => "public",
                    Experience::OwnReflection(_) => "self",
                    Experience::MemorySummary(_) => "memory",
                    _ => "other",
                })
                .collect::<Vec<_>>()
        };
        for n in 1..=2 {
            let (before, _) = prototype_native_scene(pool).await.unwrap();
            let research_before =
                project_scene(&effective_from_state(&trial.seed).unwrap()).unwrap();
            let draws = fixture.draws.load(Ordering::Acquire);
            fixture.time.fetch_add(1000, Ordering::AcqRel);
            let result = Box::pin(fixture.driver.tick_offline(3, &stop))
                .await
                .unwrap()
                .unwrap();
            let ResourceTurnOutcome::Completed {
                receipt,
                failure: None,
            } = result
            else {
                panic!("Native turn did not commit: {result:?}");
            };
            let prepared = trial
                .prepare_trial_turn_with_wire(
                    &responses,
                    0,
                    1000,
                    TurnEnding::Valid,
                    (model, 512, Some("庭の風が心地いいね。")),
                )
                .unwrap();
            let tested = trial.commit_trial_turn(prepared).unwrap();
            assert!(tested.confirmed);
            assert_eq!(tested.outcome.to_ascii_lowercase(), receipt.outcome);
            let native_rows: Vec<(String, String)> = sqlx::query_as(
                "SELECT x.role,json_extract(e.identity,'$.payloadSha256') FROM generation2_turn_executions x
                 JOIN resource_executions e ON e.id=x.execution_id WHERE x.turn_id=? ORDER BY x.role",
            ).bind(&receipt.turn_id).fetch_all(pool).await.unwrap();
            let (after, _) = prototype_native_scene(pool).await.unwrap();
            let research_after =
                project_scene(&effective_from_state(&trial.seed).unwrap()).unwrap();
            let recovery: (i64, i64) = sqlx::query_as(
                "SELECT own_requested,own_applied FROM turn_recovery_receipts WHERE turn_id=? AND agent_id=?",
            ).bind(&receipt.turn_id).bind(&id).fetch_one(pool).await.unwrap();
            let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM memory_jobs")
                .fetch_one(pool)
                .await
                .unwrap();
            println!(
                "NATIVE_COMPARISON {}",
                json!({
                    "model": model, "turn": n, "outcome": receipt.outcome,
                    "nativeBefore": shape(&before), "researchBefore": shape(&research_before),
                    "nativeAfter": shape(&after), "researchAfter": shape(&research_after),
                    "nativeVigor": [before.residents[0].energy.raw(),after.residents[0].energy.raw()],
                    "researchVigor": [research_before.residents[0].energy.raw(),research_after.residents[0].energy.raw()],
                    "nativeRecovery": recovery, "researchRecovery": tested.report.recovery,
                    "nativeDraws": fixture.draws.load(Ordering::Acquire) - draws,
                    "researchPosition": trial.seed.random.position,
                    "nativeGenerationWires": native_rows, "researchGenerationWires": tested.evidence.generation_digests,
                    "nativeMemoryJobs": jobs
                })
            );
            assert_eq!(tested.report.recovery.len(), 1);
            assert!(tested.report.recovery[0].1.contains(&format!(
                "own_requested={};own_applied={};",
                recovery.0, recovery.1
            )));
            assert_eq!(
                after.residents[0].energy.raw(),
                research_after.residents[0].energy.raw()
            );
            assert_eq!(
                after.residents[0].activity,
                research_after.residents[0].activity
            );
            assert_ne!(shape(&before), shape(&research_before));
            assert_eq!(native_rows.len(), if speaks { 2 } else { 1 });
            assert_eq!(native_rows.len(), tested.evidence.generation_digests.len());
            assert!(native_rows
                .iter()
                .zip(&tested.evidence.generation_digests)
                .all(|((_, native), research)| native != research));
        }
        assert_eq!(trial.confirmed_turns, 2);
        assert_eq!(store.status().unwrap()["receipt"], loaded);
    }
}

#[test]
fn native_comparison_does_not_confirm_substituted_experience_when_full() {
    let mut trial = TrialState::new();
    let resident = &mut trial.seed.residents[0];
    let mut remaining = resident.short_capacity - 4;
    let mut turn = resident.frontier + 1;
    resident.short.clear();
    while remaining > 0 {
        let units = remaining.min(1024);
        resident.short.push(research_seed::Experience {
            turn,
            text: "x".repeat((units * 4) as usize),
        });
        remaining -= units;
        turn += 1;
    }
    let before = trial.snapshot().unwrap();
    assert!(matches!(
        trial.run_trial_turn(&positive_responses(), 1, 1000, TurnEnding::Valid),
        Err(Error::MemoryCapacityExceeded)
    ));
    assert_eq!(trial.snapshot().unwrap(), before);
}

#[test]
fn native_comparison_does_not_commit_a_prepared_turn_after_another_commit() {
    let mut trial = TrialState::new();
    let inputs = positive_responses();
    let first = trial
        .prepare_trial_turn(&inputs, 1, 1000, TurnEnding::Valid)
        .unwrap();
    let stale = trial
        .prepare_trial_turn(&inputs, 1, 1000, TurnEnding::Valid)
        .unwrap();
    assert!(trial.commit_trial_turn(first).unwrap().confirmed);
    let before = trial.snapshot().unwrap();
    assert!(matches!(
        trial.commit_trial_turn(stale),
        Err(Error::Conflict)
    ));
    assert_eq!(trial.snapshot().unwrap(), before);
}
