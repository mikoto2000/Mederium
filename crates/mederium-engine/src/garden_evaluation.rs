//! Deterministic garden evaluation using only the regular turn engine.
use crate::{
    resource_turn::{Decision, Outcome, Resident, Scene, Turn},
    turn::Experience,
};
use mederium_domain::{
    resources::{
        activity::{Activity, ActivityKind, ActivityUpdate},
        energy::{Energy, StaminaLevel},
    },
    Error,
};

pub const MAX_TURNS: u8 = 2;
pub const WORLD: &str = "静かな庭のある架空の世界。";
pub const PLACE: &str = "芽が出た花壇。";
pub const RESIDENT: &str = "庭番";
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
const FIRST_ACTIVITY: &str = "花壇に水をやる";
const SECOND_ACTIVITY: &str = "花壇のそばで休む";
const FIRST_SPEECH: &str = "芽が出ました。";

pub struct Garden {
    scene: Scene,
    completed: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GardenTurn {
    pub number: u8,
    pub outcome: Outcome,
    pub speech: Option<String>,
    pub activity: String,
}

impl Garden {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            scene: Scene {
                world: WORLD.into(),
                place: PLACE.into(),
                residents: vec![Resident {
                    id: "gardener".into(),
                    name: RESIDENT.into(),
                    soul: "花壇の世話をする。".into(),
                    activity: Some(Activity::new("old-gardener".into(), ActivityKind::Normal)?),
                    energy: Energy::restore(StaminaLevel::new(3)?, 100000, 0)?,
                    can_decide: true,
                    can_speak: true,
                    experiences: Vec::new(),
                }],
            },
            completed: 0,
        })
    }

    pub fn advance(&mut self) -> Result<Option<GardenTurn>, Error> {
        if self.completed == MAX_TURNS {
            return Ok(None);
        }
        let mut turn = Turn::new(self.scene.clone())?;
        let contexts = turn.decision_contexts();
        let [context] = contexts.as_slice() else {
            return Err(Error::InvariantViolation);
        };
        let number = self.completed + 1;
        let (wants, desire, activity, kind) = match (number, context.experiences.as_slice()) {
            (1, []) => (true, 100, FIRST_ACTIVITY, ActivityKind::Normal),
            (
                2,
                [Experience::OwnDecision(previous), Experience::OwnLottery { won: true }, Experience::Public(body)],
            ) if previous.wants
                && previous.current_activity.as_deref() == Some(FIRST_ACTIVITY)
                && context
                    .participants
                    .first()
                    .and_then(|participant| participant.current_activity.as_deref())
                    == Some(FIRST_ACTIVITY)
                && body == FIRST_SPEECH =>
            {
                (false, 0, SECOND_ACTIVITY, ActivityKind::Rest)
            }
            _ => return Err(Error::InvariantViolation),
        };
        let decision = Decision::new(
            wants,
            desire,
            "own-reason".into(),
            ActivityUpdate::Set(Activity::new(activity.into(), kind)?),
        )?;
        let resident = &mut self.scene.residents[0];
        turn.record_decision(&context.agent_id, Ok(decision), resident.energy, true)?;
        turn.arbitrate(0)?;
        if let Some(speaker) = turn.take_utterance()? {
            if number != 1 || speaker.agent_id != context.agent_id {
                return Err(Error::InvariantViolation);
            }
            turn.finish_utterance(Ok(format!("{}：{FIRST_SPEECH}", speaker.name)))?;
        }

        let confirmed = turn.activity_updates();
        let [(agent, activity)] = confirmed.as_slice() else {
            return Err(Error::InvariantViolation);
        };
        if agent != &resident.id {
            return Err(Error::InvariantViolation);
        }
        let outcome = turn.outcome().ok_or(Error::InvariantViolation)?;
        let utterance = turn.utterance();
        let speech = match (number, outcome, utterance) {
            (1, Outcome::Spoken, Some((speaker, text))) if speaker == resident.id => {
                let mut facts = Vec::new();
                for entry in turn.private_experiences() {
                    if entry.agent_id != resident.id {
                        return Err(Error::InvariantViolation);
                    }
                    facts.push(entry.experience);
                }
                facts.push(Experience::Public(text.to_owned()));
                resident.experiences = facts;
                Some(text.to_owned())
            }
            (2, Outcome::Silent, None) => None,
            _ => return Err(Error::InvariantViolation),
        };
        resident.activity = Some(activity.clone());
        self.completed = number;
        Ok(Some(GardenTurn {
            number,
            outcome,
            speech,
            activity: activity.text().to_owned(),
        }))
    }
}
