//! Research-only semantic subprocess for the E11-C1 independent runner.
//! This example has no HTTP, credentials, production state or database access.
use mederium_desktop::{
    resource_decision_contract::parse_decision_v4,
    resource_ledger::{ResourceUsage, TokenPurpose},
    resource_payload::FrozenResourcePayload,
    resource_response::parse_responses_resource,
};
use mederium_domain::{
    resources::{
        activity::ActivityKind,
        energy::{Energy, StaminaLevel, DEFAULT_BALANCE},
        recovery::{plan_recovery, RecoveryOutcome, ResidentEnergy, Vigor},
    },
    Error,
};
use mederium_engine::{
    random::uniform_below_u128,
    resource_turn::{Context, Decision, Outcome, Resident, Scene, Turn},
    turn::Experience,
    RandomSource,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const MODEL: &str = "DeepSeek-V4.1-Flash-1017";

#[derive(Deserialize)]
struct Memory {
    body: String,
    short: Vec<Block>,
}
#[derive(Deserialize)]
struct Block {
    text: String,
}
#[derive(Deserialize)]
struct Fixture {
    world: String,
    place: String,
    soul: String,
    partner: String,
    partner_soul: String,
    opening: String,
    memory: Memory,
    turns: u8,
    seed: u64,
}

struct Seed(u64);
impl RandomSource for Seed {
    fn next_u64(&mut self) -> Result<u64, Error> {
        // SplitMix64 supplies deterministic independent draws for each trial.
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut mix = self.0;
        mix = (mix ^ (mix >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        mix = (mix ^ (mix >> 27)).wrapping_mul(0x94d049bb133111eb);
        Ok(mix ^ (mix >> 31))
    }
}

fn send(out: &mut impl Write, item: &Value) -> Result<(), Error> {
    writeln!(out, "{item}").map_err(|_| Error::Storage)?;
    out.flush().map_err(|_| Error::Storage)
}

fn response(
    input: &mut impl BufRead,
    output: &mut impl Write,
    purpose: TokenPurpose,
    context: &Context,
) -> Result<String, Error> {
    let wire = FrozenResourcePayload::for_context(MODEL, 3000, purpose, context)?;
    let body = std::str::from_utf8(wire.generation_body()).map_err(|_| Error::InvalidInput)?;
    send(
        output,
        &json!({"kind":"request", "purpose":wire.version(), "actor":context.agent_id,
                "sha":wire.payload_sha256(), "wire":body}),
    )?;
    let mut line = String::new();
    input.read_line(&mut line).map_err(|_| Error::Storage)?;
    let parsed = parse_responses_resource(line.as_bytes());
    if !matches!(parsed.usage, ResourceUsage::Normalized(_)) {
        return Err(Error::InvalidInput);
    }
    parsed.result.map_err(|_| Error::InvalidInput)
}

fn build_scene(fixture: &Fixture) -> Result<Scene, Error> {
    if !matches!(fixture.turns, 1 | 2) || fixture.memory.short.len() != 118 {
        return Err(Error::InvalidInput);
    }
    let energy = Energy::full(StaminaLevel::new(3)?);
    let opening = Experience::Public(fixture.opening.clone());
    let mut experiences = vec![Experience::MemorySummary(fixture.memory.body.clone())];
    experiences.extend(
        fixture
            .memory
            .short
            .iter()
            .map(|block| Experience::Public(block.text.clone())),
    );
    experiences.push(opening.clone());
    Ok(Scene {
        world: fixture.world.clone(),
        place: fixture.place.clone(),
        residents: vec![
            Resident {
                id: "record".into(),
                name: "記録係".into(),
                soul: fixture.soul.clone(),
                activity: None,
                energy,
                can_decide: true,
                can_speak: true,
                experiences,
            },
            Resident {
                id: "partner".into(),
                name: fixture.partner.clone(),
                soul: fixture.partner_soul.clone(),
                activity: None,
                energy,
                can_decide: true,
                can_speak: true,
                experiences: vec![opening],
            },
        ],
    })
}

fn commit(scene: &mut Scene, turn: &Turn) -> Result<Vec<Value>, Error> {
    let mut events = Vec::new();
    let mut public = Vec::new();
    for (id, activity) in turn.activity_updates() {
        let resident = scene
            .residents
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or(Error::Conflict)?;
        public.push(Experience::Public(format!(
            "{}: {}",
            resident.name,
            activity.text()
        )));
        events.push(json!({"kind":"action","speaker":resident.name,"text":activity.text()}));
        resident.activity = Some(activity);
    }
    let speaker = turn.utterance().map(|(id, _)| id);
    if let Some((id, text)) = turn.utterance() {
        let resident = scene
            .residents
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or(Error::Conflict)?;
        resident.energy = DEFAULT_BALANCE.spend_for_speech(resident.energy, text);
        public.push(Experience::Public(text.to_owned()));
        events.push(json!({"kind":"speech","speaker":resident.name,"text":text}));
    } else {
        public.push(Experience::Public("場は静かだった。".into()));
        events.push(json!({"kind":"silence"}));
    }
    let recover = scene
        .residents
        .iter()
        .map(|resident| ResidentEnergy {
            id: &resident.id,
            energy: resident.energy,
            present: true,
            kind: resident
                .activity
                .as_ref()
                .map_or(ActivityKind::Normal, |a| a.kind()),
        })
        .collect::<Vec<_>>();
    let grants = plan_recovery(&recover, speaker, Vigor::Moderate, RecoveryOutcome::Normal)?
        .into_iter()
        .map(|grant| (grant.id.to_owned(), grant.energy))
        .collect::<Vec<_>>();
    let private = turn.private_experiences();
    for resident in &mut scene.residents {
        // Preserve the product's activity / private facts / public speech order.
        let activities = events
            .iter()
            .filter(|event| event["kind"] == "action")
            .count();
        resident
            .experiences
            .extend_from_slice(&public[..activities]);
        resident.experiences.extend(
            private
                .iter()
                .filter(|fact| fact.agent_id == resident.id)
                .map(|fact| fact.experience.clone()),
        );
        resident
            .experiences
            .extend_from_slice(&public[activities..]);
        resident.energy = grants
            .iter()
            .find(|(id, _)| id == &resident.id)
            .ok_or(Error::Conflict)?
            .1;
    }
    Ok(events)
}

fn run(input: &mut impl BufRead, output: &mut impl Write) -> Result<(), Error> {
    let mut first = String::new();
    input.read_line(&mut first).map_err(|_| Error::Storage)?;
    let fixture: Fixture = serde_json::from_str(&first).map_err(|_| Error::InvalidInput)?;
    let mut scene = build_scene(&fixture)?;
    let mut random = Seed(fixture.seed);
    for _ in 0..fixture.turns {
        let mut turn = Turn::new(scene.clone())?;
        for context in turn.decision_contexts() {
            let resident = scene
                .residents
                .iter()
                .find(|r| r.id == context.agent_id)
                .ok_or(Error::Conflict)?;
            let raw = response(input, output, TokenPurpose::Decision, &context)?;
            let (wants, desire, reason, update) =
                parse_decision_v4(&raw, resident.activity.as_ref(), &[])
                    .map_err(|_| Error::InvalidInput)?
                    .into_parts();
            let decision = Decision::new(wants, desire, reason, update)?;
            turn.record_decision(
                &resident.id,
                Ok(decision),
                resident.energy,
                resident.energy.available() > 0,
            )?;
        }
        let total = turn.total_weight()?;
        let draw = if total == 0 {
            0
        } else {
            uniform_below_u128(&mut random, total)?
        };
        turn.arbitrate(draw)?;
        if let Some(context) = turn.take_utterance()? {
            send(output, &json!({"kind":"speaker","actor":context.agent_id}))?;
            let raw = response(input, output, TokenPurpose::Utterance, &context)?;
            turn.finish_utterance(Ok(raw))?;
        }
        if !matches!(turn.outcome(), Some(Outcome::Spoken | Outcome::Silent)) {
            return Err(Error::InvalidInput);
        }
        let events = commit(&mut scene, &turn)?;
        send(output, &json!({"kind":"committed", "events":events}))?;
    }
    send(output, &json!({"kind":"done"}))
}

fn main() {
    if run(&mut io::stdin().lock(), &mut io::stdout().lock()).is_err() {
        let _ = send(&mut io::stdout().lock(), &json!({"kind":"technical_stop"}));
        std::process::exit(1);
    }
}
