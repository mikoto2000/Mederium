use super::{effective_from_state, project_scene, research_seed, research_seed::State, Error};
use crate::resource_decision_contract::parse_decision_v4;
use crate::resource_ledger::TokenPurpose;
use crate::resource_payload::FrozenResourcePayload;
use mederium_domain::resources::{
    activity::{Activity, ActivityKind},
    energy::{Energy, StaminaLevel, DEFAULT_BALANCE},
    recovery::{plan_recovery, RecoveryOutcome, ResidentEnergy, Vigor},
    usage::{BoundEvidence, ReservationBound},
    world::{Admission, Cycle, Policy, TokenBudget},
};
use mederium_engine::{
    resource_turn::{Decision, Resident, Scene, Turn},
    turn::Experience,
};
use std::collections::BTreeMap;
use uuid::Uuid;

const ID1: &str = "00000000-0000-4000-8000-000000000003";
const ID2: &str = "00000000-0000-4000-8000-000000000005";
const GOOD: &[u8] =
    include_bytes!("../../../../scripts/experiment_harness/fixtures/research-seed-v1.json");
const ENVELOPE: &str =
    include_str!("../../../../scripts/experiment_harness/fixtures/research-envelope-v1.json");
const FIXED_CLOCK_TICK: u64 = 42;
const DECISION_MAX_OUTPUT: u32 = 256;
const SYNTHETIC_CONTEXT_LIMIT: i64 = 4096;

fn fixture_state() -> State {
    let envelope: research_seed::Envelope = serde_json::from_str(ENVELOPE).unwrap();
    envelope.verified_state(GOOD).unwrap()
}

fn two_agent_state() -> State {
    let mut state = fixture_state();
    state.residents[0].stamina = 3;
    state.residents[0].vigor = 100000;
    state.residents[0].activity = Some(research_seed::Active {
        text: "合成活動A".into(),
        kind: "normal".into(),
    });
    let second = Uuid::parse_str(ID2).unwrap();
    let mut agent = state.definitions.agents[0].clone();
    agent.id = second.to_string();
    agent.name = "別の合成住人".into();
    agent.markdown = "別の非公開SOUL".into();
    state.definitions.agents.push(agent);
    let mut resident = state.residents[0].clone();
    resident.agent_id = second;
    resident.stamina = 4;
    resident.vigor = 120000;
    resident.activity = Some(research_seed::Active {
        text: "合成活動B".into(),
        kind: "maintenance".into(),
    });
    resident.short = vec![research_seed::Experience {
        turn: 270,
        text: "別の本人経験".into(),
    }];
    let second_source = Uuid::parse_str("00000000-0000-4000-8000-000000000006").unwrap();
    state.sources.push(research_seed::Source {
        id: second_source,
        agent_id: second,
        turn: 268,
        text: "別の根拠となる合成経験".into(),
    });
    if let Some(long) = &mut resident.long {
        long.text = "別の長期要約".into();
        long.sources = vec![second_source];
    }
    state.residents.push(resident);
    state.participant_order.push(second);
    state
}

fn normal_scene() -> Scene {
    let public = "公開の合成発話";
    Scene {
        world: "合成世界の定義".into(),
        place: "合成場所の定義".into(),
        residents: vec![
            Resident {
                id: ID1.into(),
                name: "合成住人".into(),
                soul: "合成住人の定義".into(),
                activity: Some(Activity::new("合成活動A".into(), ActivityKind::Normal).unwrap()),
                energy: Energy::restore(StaminaLevel::new(3).unwrap(), 100000, 0).unwrap(),
                can_decide: true,
                can_speak: true,
                experiences: vec![
                    Experience::MemorySummary("合成の長期記憶".into()),
                    Experience::OwnReflection("合成の短期経験".into()),
                    Experience::Public(public.into()),
                ],
            },
            Resident {
                id: ID2.into(),
                name: "別の合成住人".into(),
                soul: "別の非公開SOUL".into(),
                activity: Some(
                    Activity::new("合成活動B".into(), ActivityKind::Maintenance).unwrap(),
                ),
                energy: Energy::restore(StaminaLevel::new(4).unwrap(), 120000, 0).unwrap(),
                can_decide: true,
                can_speak: true,
                experiences: vec![
                    Experience::MemorySummary("別の長期要約".into()),
                    Experience::OwnReflection("別の本人経験".into()),
                    Experience::Public(public.into()),
                ],
            },
        ],
    }
}

fn experience_text(episode: &Experience) -> &str {
    match episode {
        Experience::Public(value)
        | Experience::OwnReflection(value)
        | Experience::MemorySummary(value) => value,
        _ => "<other>",
    }
}

#[derive(Clone, Debug)]
struct SyntheticDecision {
    wants: bool,
    desire: u8,
    reason: String,
    activity_text: Option<String>,
    activity_kind: ActivityKind,
}

impl SyntheticDecision {
    fn contract_json(&self) -> String {
        let (activity, kind) = match &self.activity_text {
            Some(text) => (
                serde_json::Value::String(text.clone()),
                serde_json::Value::String(
                    match self.activity_kind {
                        ActivityKind::Normal => "NORMAL",
                        ActivityKind::Rest => "REST",
                        ActivityKind::Maintenance => "MAINTENANCE",
                    }
                    .into(),
                ),
            ),
            None => (serde_json::Value::Null, serde_json::Value::Null),
        };
        serde_json::json!({
            "wantsToSpeak": self.wants,
            "speakingDesire": self.desire,
            "reason": self.reason,
            "currentActivity": activity,
            "activityKind": kind,
        })
        .to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TurnReport {
    contexts: Vec<String>,
    clock_tick: u64,
    energy_before: Vec<(String, String)>,
    energy_after: Vec<(String, String)>,
    digests: Vec<(String, String, u32)>,
    prospective_len: usize,
    candidate_not_final: bool,
    outcome: String,
    utterance: Option<(String, String)>,
    activity_updates: Vec<String>,
    private_experiences: Vec<String>,
    recovery: Vec<(String, String)>,
}

#[derive(Clone, Copy)]
enum TurnEnding {
    Valid,
    InvalidUtterance,
    Interrupted,
}

fn context_signature(context: &mederium_engine::resource_turn::Context) -> String {
    let experiences = context
        .experiences
        .iter()
        .map(experience_text)
        .collect::<Vec<_>>()
        .join("|");
    let participants = context
        .participants
        .iter()
        .map(|p| format!("{}|{}", p.name, p.current_activity.as_deref().unwrap_or("")))
        .collect::<Vec<_>>()
        .join(";");
    format!(
        "{}|{}|{}|{}|{}|{:?}|{}|{}|{}|own={}",
        context.agent_id,
        context.name,
        context.soul,
        context.world,
        context.place,
        context.current_activity,
        context.fatigue.label(),
        experiences,
        participants,
        context.own_decision.is_none()
    )
}

fn synthetic_bound(payload: &FrozenResourcePayload) -> Result<ReservationBound, Error> {
    ReservationBound::new(
        payload.payload_sha256().len() as i64,
        i64::from(payload.max_output_tokens()),
        SYNTHETIC_CONTEXT_LIMIT,
        Some(BoundEvidence::VerifiedEnvelope),
    )
}

fn run_turn(
    scene: Scene,
    responses: &BTreeMap<String, SyntheticDecision>,
    draw: u64,
    required_energy: i64,
) -> Result<TurnReport, Error> {
    let mut budget = TokenBudget::new(
        Policy::Capped {
            capacity: 1_000_000,
            cycle: Cycle::Manual,
        },
        0,
        0,
    )?;
    run_turn_with_budget(scene, responses, draw, required_energy, &mut budget)
}

fn run_turn_with_budget(
    scene: Scene,
    responses: &BTreeMap<String, SyntheticDecision>,
    draw: u64,
    required_energy: i64,
    budget: &mut TokenBudget,
) -> Result<TurnReport, Error> {
    run_turn_with_budget_ending(
        scene,
        responses,
        draw,
        required_energy,
        budget,
        TurnEnding::Valid,
    )
}

#[derive(Clone, Debug)]
struct TurnEvidence {
    outcome: String,
    utterance: Option<(String, String)>,
    activity_updates: Vec<(String, Activity)>,
    private_experiences: Vec<(String, String)>,
    final_energy: Vec<(String, Energy)>,
    generation_digests: Vec<String>,
}

fn private_experience_text(agent_id: &str, experience: &Experience) -> (String, String) {
    let text = match experience {
        Experience::OwnDecision(decision) => format!(
            "{}|decision|{}|{}|{}|{}",
            agent_id,
            decision.current_activity.as_deref().unwrap_or(""),
            decision.wants,
            decision.desire,
            decision.reason
        ),
        Experience::OwnLottery { won } => format!("{}|lottery|{}", agent_id, won),
        Experience::Public(text)
        | Experience::OwnReflection(text)
        | Experience::MemorySummary(text) => format!("{}|text|{}", agent_id, text),
    };
    (agent_id.to_string(), text)
}

fn run_turn_with_budget_ending(
    scene: Scene,
    responses: &BTreeMap<String, SyntheticDecision>,
    draw: u64,
    required_energy: i64,
    budget: &mut TokenBudget,
    ending: TurnEnding,
) -> Result<TurnReport, Error> {
    Ok(run_turn_with_budget_evidence(scene, responses, draw, required_energy, budget, ending)?.0)
}

fn run_turn_with_budget_evidence(
    scene: Scene,
    responses: &BTreeMap<String, SyntheticDecision>,
    draw: u64,
    required_energy: i64,
    budget: &mut TokenBudget,
    ending: TurnEnding,
) -> Result<(TurnReport, TurnEvidence), Error> {
    run_turn_with_wire(
        scene,
        responses,
        draw,
        required_energy,
        budget,
        ending,
        ("synthetic-model", DECISION_MAX_OUTPUT, None),
    )
}

fn run_turn_with_wire(
    mut scene: Scene,
    responses: &BTreeMap<String, SyntheticDecision>,
    draw: u64,
    required_energy: i64,
    budget: &mut TokenBudget,
    ending: TurnEnding,
    wire: (&str, u32, Option<&str>),
) -> Result<(TurnReport, TurnEvidence), Error> {
    let residents_template = scene.residents.clone();
    let energy_before = residents_template
        .iter()
        .map(|r| (r.id.clone(), format!("{:?}", r.energy)))
        .collect::<Vec<_>>();
    let names: BTreeMap<String, String> = residents_template
        .iter()
        .map(|r| (r.id.clone(), r.name.clone()))
        .collect();
    let original_energies: BTreeMap<String, Energy> = residents_template
        .iter()
        .map(|r| (r.id.clone(), r.energy))
        .collect();
    let current_activities: BTreeMap<String, Activity> = residents_template
        .iter()
        .filter_map(|r| r.activity.clone().map(|activity| (r.id.clone(), activity)))
        .collect();
    let mut reserved = BTreeMap::new();
    for resident in &mut scene.residents {
        if !resident.can_decide {
            continue;
        }
        match resident.energy.reserve(required_energy) {
            Ok(energy) => {
                resident.energy = energy;
                reserved.insert(resident.id.clone(), energy);
            }
            Err(Error::BudgetInsufficient) => resident.can_decide = false,
            Err(error) => return Err(error),
        }
    }
    let mut turn = Turn::new(scene)?;
    let contexts = turn.decision_contexts();
    let context_signatures = contexts.iter().map(context_signature).collect::<Vec<_>>();
    let mut prepared = Vec::new();
    let mut decision_bounds = Vec::new();
    for context in &contexts {
        let payload =
            FrozenResourcePayload::for_context(wire.0, wire.1, TokenPurpose::Decision, context)?;
        decision_bounds.push(synthetic_bound(&payload)?);
        prepared.push((
            context.agent_id.clone(),
            payload.payload_sha256(),
            payload.max_output_tokens(),
        ));
    }
    if !decision_bounds.is_empty() {
        match budget.admit(&decision_bounds, false)? {
            Admission::Ready { hold } => {
                let held = budget.held().checked_add(hold).ok_or(Error::Overflow)?;
                *budget = TokenBudget::new(budget.policy(), budget.consumed(), held)?;
            }
            _ => return Err(Error::BudgetInsufficient),
        }
    }
    let mut digests = Vec::with_capacity(prepared.len());
    for (context, digest) in contexts.iter().zip(prepared) {
        digests.push(digest);
        let response = responses
            .get(&context.agent_id)
            .ok_or(Error::InvalidInput)?;
        let text = response.contract_json();
        let current = current_activities.get(&context.agent_id);
        let parsed = parse_decision_v4(&text, current, &[]).map_err(|_| Error::InvalidInput)?;
        let (wants, desire, reason, update) = parsed.into_parts();
        let decision = Decision::new(wants, desire, reason, update)?;
        let energy = *reserved.get(&context.agent_id).ok_or(Error::InvalidInput)?;
        turn.record_decision(&context.agent_id, Ok(decision), energy, true)?;
    }
    let prospective_len = turn.prospective_utterances()?.len();
    let candidate_not_final = turn.outcome().is_none() && turn.utterance().is_none();
    turn.arbitrate(draw.into())?;
    let mut generation_digests: Vec<_> = digests
        .iter()
        .map(|(_, digest, _)| digest.clone())
        .collect();
    let mut utterance = None;
    if turn.outcome().is_none() {
        let emitted = turn.take_utterance()?.ok_or(Error::InvalidInput)?;
        let speaker_name = names.get(&emitted.agent_id).ok_or(Error::InvalidInput)?;
        let payload =
            FrozenResourcePayload::for_context(wire.0, wire.1, TokenPurpose::Utterance, &emitted)?;
        generation_digests.push(payload.payload_sha256());
        let bound = synthetic_bound(&payload)?;
        match budget.admit(&[bound], false)? {
            Admission::Ready { hold } => {
                let held = budget.held().checked_add(hold).ok_or(Error::Overflow)?;
                *budget = TokenBudget::new(budget.policy(), budget.consumed(), held)?;
                let text = match ending {
                    TurnEnding::Valid | TurnEnding::Interrupted => wire
                        .2
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("{}：合成の発話", speaker_name)),
                    TurnEnding::InvalidUtterance => format!("{}：  ", speaker_name),
                };
                turn.finish_utterance(Ok(text))?;
                if matches!(ending, TurnEnding::Interrupted) {
                    turn.interrupt_unpublished();
                }
            }
            _ => turn.finish_utterance(Err(Error::BudgetInsufficient))?,
        }
        utterance = turn
            .utterance()
            .map(|(id, text)| (id.to_string(), text.to_string()));
    }
    let outcome = format!("{:?}", turn.outcome().ok_or(Error::InvalidInput)?);
    let activity_evidence = turn.activity_updates();
    let activity_updates = activity_evidence
        .iter()
        .map(|(id, activity)| format!("{}|{:?}", id, activity))
        .collect::<Vec<_>>();
    let private_episodes = turn.private_experiences();
    let private_evidence = private_episodes
        .iter()
        .map(|episode| private_experience_text(&episode.agent_id, &episode.experience))
        .collect::<Vec<_>>();
    let private_experiences = private_evidence
        .iter()
        .map(|(_, text)| text.clone())
        .collect::<Vec<_>>();
    let speaker = utterance.as_ref().map(|(id, _)| id.clone());
    let mut kinds: BTreeMap<String, ActivityKind> = residents_template
        .iter()
        .filter_map(|r| r.activity.as_ref().map(|a| (r.id.clone(), a.kind())))
        .collect();
    for (id, activity) in &activity_evidence {
        kinds.insert(id.clone(), activity.kind());
    }
    let mut states = Vec::new();
    for resident in &residents_template {
        let mut energy = reserved
            .get(&resident.id)
            .copied()
            .unwrap_or(original_energies[&resident.id]);
        if speaker.as_deref() == Some(resident.id.as_str()) {
            if let Some((_, text)) = &utterance {
                energy = DEFAULT_BALANCE.spend_for_speech(energy, text);
            }
        }
        states.push(ResidentEnergy {
            id: resident.id.as_str(),
            energy,
            present: true,
            kind: kinds
                .get(&resident.id)
                .copied()
                .unwrap_or(ActivityKind::Normal),
        });
    }
    let energy_after = states
        .iter()
        .map(|state| (state.id.to_string(), format!("{:?}", state.energy)))
        .collect::<Vec<_>>();
    let grants = if matches!(outcome.as_str(), "Spoken" | "Silent") {
        plan_recovery(
            &states,
            speaker.as_deref(),
            Vigor::Moderate,
            RecoveryOutcome::Normal,
        )?
    } else {
        Vec::new()
    };
    let recovery = grants
        .iter()
        .map(|grant| {
            (
                grant.id.to_string(),
                format!(
                    "{:?};own_requested={};own_applied={};other_requested={};other_applied={}",
                    grant.energy,
                    grant.own_requested,
                    grant.own_applied,
                    grant.other_requested,
                    grant.other_applied
                ),
            )
        })
        .collect::<Vec<_>>();
    let mut final_energy = states
        .iter()
        .map(|state| (state.id.to_string(), state.energy))
        .collect::<BTreeMap<_, _>>();
    for grant in &grants {
        final_energy.insert(grant.id.to_string(), grant.energy);
    }
    let report = TurnReport {
        contexts: context_signatures,
        clock_tick: FIXED_CLOCK_TICK,
        energy_before,
        energy_after,
        digests,
        prospective_len,
        candidate_not_final,
        outcome: outcome.clone(),
        utterance: utterance.clone(),
        activity_updates,
        private_experiences,
        recovery,
    };
    let evidence = TurnEvidence {
        outcome,
        utterance,
        activity_updates: activity_evidence,
        private_experiences: private_evidence,
        final_energy: final_energy.into_iter().collect(),
        generation_digests,
    };
    Ok((report, evidence))
}

fn positive_responses() -> BTreeMap<String, SyntheticDecision> {
    BTreeMap::from([
        (
            ID1.into(),
            SyntheticDecision {
                wants: true,
                desire: 80,
                reason: "合成の決定理由A".into(),
                activity_text: Some("合成の新しい活動A".into()),
                activity_kind: ActivityKind::Normal,
            },
        ),
        (
            ID2.into(),
            SyntheticDecision {
                wants: true,
                desire: 40,
                reason: "合成の決定理由B".into(),
                activity_text: Some("合成の新しい活動B".into()),
                activity_kind: ActivityKind::Rest,
            },
        ),
    ])
}

fn silent_responses() -> BTreeMap<String, SyntheticDecision> {
    BTreeMap::from([
        (
            ID1.into(),
            SyntheticDecision {
                wants: false,
                desire: 10,
                reason: "合成の沈黙理由A".into(),
                activity_text: Some("合成の沈黙活動A".into()),
                activity_kind: ActivityKind::Normal,
            },
        ),
        (
            ID2.into(),
            SyntheticDecision {
                wants: false,
                desire: 20,
                reason: "合成の沈黙理由B".into(),
                activity_text: Some("合成の沈黙活動B".into()),
                activity_kind: ActivityKind::Rest,
            },
        ),
    ])
}

fn research_scene() -> Scene {
    let effective = effective_from_state(&two_agent_state()).unwrap();
    project_scene(&effective).unwrap()
}

#[test]
fn p2_normal_and_research_paths_match_for_one_confirmed_turn() {
    let normal = run_turn(normal_scene(), &positive_responses(), 1, 1000).unwrap();
    let research = run_turn(research_scene(), &positive_responses(), 1, 1000).unwrap();
    assert_eq!(normal, research);
    assert!(normal.candidate_not_final);
    assert_eq!(normal.contexts.len(), 2);
    assert!(normal.utterance.is_some());
    assert!(normal.activity_updates.len() >= 2);
    assert!(!normal.private_experiences.is_empty());
    assert!(!normal.recovery.is_empty());
}

#[test]
fn p2_all_silent_is_a_confirmed_silent_turn_with_recovery() {
    let report = run_turn(normal_scene(), &silent_responses(), 0, 1000).unwrap();
    assert_eq!(report.outcome, "Silent");
    assert!(report.utterance.is_none());
    assert_eq!(report.recovery.len(), 2);
    assert!(report.activity_updates.len() >= 2);
    assert!(!report.private_experiences.is_empty());
}

#[test]
fn p2_invalid_decision_is_rejected_before_confirmation() {
    let mut responses = positive_responses();
    responses.get_mut(ID1).unwrap().desire = 101;
    assert!(matches!(
        run_turn(normal_scene(), &responses, 0, 1000),
        Err(Error::InvalidInput)
    ));
}

#[test]
fn p2_energy_insufficient_prevents_selection_and_turn_confirmation() {
    let mut scene = normal_scene();
    for resident in &mut scene.residents {
        resident.energy = Energy::restore(StaminaLevel::new(3).unwrap(), 50000, 0).unwrap();
    }
    let report = run_turn(scene, &positive_responses(), 0, 60000).unwrap();
    assert!(report.contexts.is_empty());
    assert_eq!(report.outcome, "Silent");
    assert!(report.utterance.is_none());
    assert!(report.private_experiences.is_empty());
}

#[test]
fn p2_energy_request_above_capacity_is_rejected() {
    assert!(run_turn(normal_scene(), &positive_responses(), 0, 100001).is_err());
}

fn run_with_capacity(capacity: i64) -> Result<TurnReport, Error> {
    let mut budget = TokenBudget::new(
        Policy::Capped {
            capacity,
            cycle: Cycle::Manual,
        },
        0,
        0,
    )?;
    run_turn_with_budget(normal_scene(), &positive_responses(), 1, 1000, &mut budget)
}

#[test]
fn p2_world_budget_boundary_blocks_decision_cohort_and_utterance_without_confirmation() {
    let mut lo = 0i64;
    let mut hi = 1_000_000i64;
    while lo < hi {
        let mid = (lo + hi) / 2;
        if run_with_capacity(mid).is_ok() {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let first_decision = lo;
    assert!(first_decision > 0);
    assert!(matches!(
        run_with_capacity(first_decision - 1),
        Err(Error::BudgetInsufficient)
    ));

    let after_decisions = run_with_capacity(first_decision).unwrap();
    assert_eq!(after_decisions.outcome, "Failed");
    assert!(after_decisions.utterance.is_none());
    assert!(after_decisions.activity_updates.is_empty());
    assert!(after_decisions.private_experiences.is_empty());
    assert!(after_decisions.recovery.is_empty());

    let mut lo = first_decision;
    let mut hi = 1_000_000i64;
    while lo < hi {
        let mid = (lo + hi) / 2;
        let confirmed = matches!(run_with_capacity(mid), Ok(report) if report.utterance.is_some());
        if confirmed {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let first_utterance = lo;
    assert!(first_utterance > first_decision);
    let before_utterance = run_with_capacity(first_utterance - 1).unwrap();
    assert_eq!(before_utterance.outcome, "Failed");
    assert!(before_utterance.utterance.is_none());
    let confirmed = run_with_capacity(first_utterance).unwrap();
    assert!(confirmed.utterance.is_some());
    assert!(!confirmed.activity_updates.is_empty());
    assert!(!confirmed.private_experiences.is_empty());
}

fn with_recovery_headroom(headroom: i64) -> Scene {
    let mut scene = normal_scene();
    let specs = [(3u8, 100_000i64), (4u8, 120_000i64)];
    for (resident, (level, capacity)) in scene.residents.iter_mut().zip(specs) {
        resident.energy =
            Energy::restore(StaminaLevel::new(level).unwrap(), capacity - headroom, 0).unwrap();
    }
    scene
}

fn recovery_requested_applied(entry: &str) -> (i64, i64) {
    let mut own_requested = 0i64;
    let mut own_applied = 0i64;
    let mut other_requested = 0i64;
    let mut other_applied = 0i64;
    for part in entry.split(';') {
        if let Some(value) = part.strip_prefix("own_requested=") {
            own_requested = value.parse().unwrap();
        } else if let Some(value) = part.strip_prefix("own_applied=") {
            own_applied = value.parse().unwrap();
        } else if let Some(value) = part.strip_prefix("other_requested=") {
            other_requested = value.parse().unwrap();
        } else if let Some(value) = part.strip_prefix("other_applied=") {
            other_applied = value.parse().unwrap();
        }
    }
    (own_requested + other_requested, own_applied + other_applied)
}

#[test]
fn p2_recovery_request_is_capped_by_capacity_and_applied_in_full_with_headroom() {
    let capped = run_turn(with_recovery_headroom(100), &positive_responses(), 1, 1000).unwrap();
    assert!(!capped.recovery.is_empty());
    let capped_amounts = capped
        .recovery
        .iter()
        .map(|(_, entry)| recovery_requested_applied(entry))
        .collect::<Vec<_>>();
    assert!(capped_amounts.iter().all(|(_, applied)| *applied <= 100));
    assert!(capped_amounts
        .iter()
        .any(|(requested, applied)| *requested > *applied));

    let roomy = run_turn(
        with_recovery_headroom(20_000),
        &positive_responses(),
        1,
        1000,
    )
    .unwrap();
    assert!(!roomy.recovery.is_empty());
    let roomy_amounts = roomy
        .recovery
        .iter()
        .map(|(_, entry)| recovery_requested_applied(entry))
        .collect::<Vec<_>>();
    assert!(roomy_amounts
        .iter()
        .all(|(requested, applied)| requested == applied));
    assert!(roomy_amounts.iter().any(|(requested, _)| *requested > 0));
}

#[test]
fn p2_invalid_utterance_and_interruption_publish_no_confirmed_turn() {
    for (ending, expected) in [
        (TurnEnding::InvalidUtterance, "Failed"),
        (TurnEnding::Interrupted, "Interrupted"),
    ] {
        let mut budget = TokenBudget::new(
            Policy::Capped {
                capacity: 1_000_000,
                cycle: Cycle::Manual,
            },
            0,
            0,
        )
        .unwrap();
        let report = run_turn_with_budget_ending(
            normal_scene(),
            &positive_responses(),
            1,
            1000,
            &mut budget,
            ending,
        )
        .unwrap();
        assert_eq!(report.outcome, expected);
        assert!(report.candidate_not_final);
        assert!(report.utterance.is_none());
        assert!(report.activity_updates.is_empty());
        assert!(report.private_experiences.is_empty());
        assert!(report.recovery.is_empty());
    }
}

#[cfg(test)]
#[path = "prototype_p3.rs"]
mod p3;
