//! Frozen individual decisions and a single utterance. Native admission must
//! first fund the entire cohort; this pure machine grants no dispatch authority.
use crate::turn::Experience;
use mederium_domain::{
    resources::{
        activity::{Activity, ActivityUpdate},
        energy::{Energy, Fatigue},
        lottery::{Candidate, Lottery},
    },
    turn::validated_utterance,
    Error,
};
use std::collections::{BTreeMap, BTreeSet};

/// Shared validation; callers may validate before accounting without stripping
/// twice. The engine publishes the returned body exactly once.
pub fn validated_speaker_utterance<'a>(text: &'a str, name: &str) -> Result<&'a str, Error> {
    let text = validated_utterance(text)?;
    let body = text
        .strip_prefix(name)
        .filter(|_| !name.is_empty())
        .map(|tail| tail.trim_start_matches([' ', '\t', '\u{3000}']))
        .and_then(|tail| tail.strip_prefix([':', '：']))
        .unwrap_or(text);
    validated_utterance(body)
}
#[derive(Clone)]
pub struct Decision {
    wants: bool,
    desire: u8,
    reason: String,
    update: ActivityUpdate,
}
impl Decision {
    pub fn new(
        wants: bool,
        desire: u8,
        reason: String,
        update: ActivityUpdate,
    ) -> Result<Self, Error> {
        if desire > 100
            || reason.trim().is_empty()
            || reason.chars().count() > 500
            || reason.len() > 2048
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            wants,
            desire,
            reason,
            update,
        })
    }
    pub fn wants(&self) -> bool {
        self.wants
    }
    pub fn desire(&self) -> u8 {
        self.desire
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub fn update(&self) -> &ActivityUpdate {
        &self.update
    }
    fn resolve(mut self, current: Option<&Activity>) -> Result<Self, Error> {
        if let ActivityUpdate::Set(next) = &self.update {
            self.update = ActivityUpdate::resolve(current, Some(next.text()), Some(next.kind()))?;
        }
        Ok(self)
    }
}
/// Typed provenance of participation inputs. Adapters supply typed values; a
/// precomputed eligibility flag from another path is never an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Present,
    Absent,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability {
    Assessed,
    ResearchAssigned,
    Unevaluated,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InferenceReadiness {
    NotRequired,
    Ready,
    Unavailable,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParticipationInput {
    pub presence: Presence,
    pub ability: Ability,
    pub readiness: InferenceReadiness,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Participation {
    pub can_decide: bool,
    pub can_speak: bool,
}
/// Shared participation rule. Unknown or partial inputs fail closed.
pub fn participation(input: ParticipationInput) -> Participation {
    let allowed = matches!(input.presence, Presence::Present)
        && matches!(input.ability, Ability::Assessed | Ability::ResearchAssigned)
        && matches!(
            input.readiness,
            InferenceReadiness::Ready | InferenceReadiness::NotRequired
        );
    Participation {
        can_decide: allowed,
        can_speak: allowed,
    }
}
#[derive(Clone)]
pub struct Resident {
    pub id: String,
    pub name: String,
    pub soul: String,
    pub activity: Option<Activity>,
    pub energy: Energy,
    pub can_decide: bool,
    pub can_speak: bool,
    pub experiences: Vec<Experience>,
}
#[derive(Clone)]
pub struct Scene {
    pub world: String,
    pub place: String,
    pub residents: Vec<Resident>,
}
/// Explicit public participant allowlist. No SOUL, energy, reason or kind.
pub struct Participant {
    pub name: String,
    pub current_activity: Option<String>,
}
pub struct OwnDecision {
    pub wants: bool,
    pub desire: u8,
    pub reason: String,
}
/// Only this projection enters prompt composition. Internal energy and activity
/// kind stay in the machine; other residents keep their committed public action.
pub struct Context {
    pub agent_id: String,
    pub name: String,
    pub soul: String,
    pub world: String,
    pub place: String,
    pub current_activity: Option<String>,
    pub participants: Vec<Participant>,
    pub fatigue: Fatigue,
    pub experiences: Vec<Experience>,
    pub own_decision: Option<OwnDecision>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Spoken,
    Silent,
    Failed,
    Interrupted,
}
pub struct PrivateExperience {
    pub agent_id: String,
    pub experience: Experience,
}
struct Evaluation {
    decision: Option<Decision>,
    energy: Energy,
    can_speak: bool,
}
#[derive(PartialEq, Eq)]
enum Stage {
    Evaluating,
    Arbitrated,
    Generating,
    Complete,
}
pub struct Turn {
    scene: Scene,
    selected: BTreeSet<String>,
    evaluations: BTreeMap<String, Evaluation>,
    stage: Stage,
    winner: Option<String>,
    lottery: Vec<(String, bool)>,
    outcome: Option<Outcome>,
    utterance: Option<String>,
}
impl Turn {
    pub fn new(mut scene: Scene) -> Result<Self, Error> {
        if scene.residents.is_empty() {
            return Err(Error::InvalidInput);
        }
        scene.residents.sort_by(|a, b| a.id.cmp(&b.id));
        let mut ids = BTreeSet::new();
        let mut selected = BTreeSet::new();
        for r in &scene.residents {
            if r.id.trim().is_empty() || r.id.trim() != r.id || !ids.insert(&r.id) {
                return Err(Error::InvalidInput);
            }
            if r.can_decide {
                selected.insert(r.id.clone());
            }
        }
        Ok(Self {
            scene,
            selected,
            evaluations: BTreeMap::new(),
            stage: Stage::Evaluating,
            winner: None,
            lottery: vec![],
            outcome: None,
            utterance: None,
        })
    }
    fn context(&self, id: &str, own: Option<&Decision>) -> Result<Context, Error> {
        let r = self
            .scene
            .residents
            .iter()
            .find(|r| r.id == id)
            .ok_or(Error::InvalidInput)?;
        let activity = own
            .map(|d| d.update.clone().apply(r.activity.as_ref()))
            .unwrap_or_else(|| r.activity.clone());
        let energy = if own.is_some() {
            self.evaluations
                .get(id)
                .map(|e| e.energy)
                .unwrap_or(r.energy)
        } else {
            r.energy
        };
        Ok(Context {
            agent_id: r.id.clone(),
            name: r.name.clone(),
            soul: r.soul.clone(),
            world: self.scene.world.clone(),
            place: self.scene.place.clone(),
            current_activity: activity.map(|a| a.text().to_owned()),
            participants: self
                .scene
                .residents
                .iter()
                .map(|r| Participant {
                    name: r.name.clone(),
                    current_activity: r.activity.as_ref().map(|a| a.text().to_owned()),
                })
                .collect(),
            fatigue: energy.fatigue(),
            experiences: r.experiences.clone(),
            own_decision: own.map(|d| OwnDecision {
                wants: d.wants,
                desire: d.desire,
                reason: d.reason.clone(),
            }),
        })
    }
    pub fn decision_contexts(&self) -> Vec<Context> {
        self.selected
            .iter()
            .filter_map(|id| self.context(id, None).ok())
            .collect()
    }
    fn checked_energy(&self, id: &str, energy: Energy) -> Result<&Resident, Error> {
        let initial = self
            .scene
            .residents
            .iter()
            .find(|r| r.id == id)
            .ok_or(Error::InvalidInput)?;
        if initial.energy.level() != energy.level()
            || initial.energy.capacity() != energy.capacity()
        {
            return Err(Error::InvariantViolation);
        }
        Ok(initial)
    }
    pub fn record_decision(
        &mut self,
        id: &str,
        result: Result<Decision, Error>,
        energy: Energy,
        can_speak: bool,
    ) -> Result<(), Error> {
        if self.stage != Stage::Evaluating
            || !self.selected.contains(id)
            || self.evaluations.contains_key(id)
        {
            return Err(Error::Conflict);
        }
        let initial = self.checked_energy(id, energy)?;
        let decision = result
            .and_then(|d| d.resolve(initial.activity.as_ref()))
            .ok();
        let can_speak = initial.can_speak && can_speak;
        self.evaluations.insert(
            id.into(),
            Evaluation {
                decision,
                energy,
                can_speak,
            },
        );
        Ok(())
    }
    pub fn refresh_candidate(
        &mut self,
        id: &str,
        energy: Energy,
        can_speak: bool,
    ) -> Result<(), Error> {
        if self.stage != Stage::Evaluating || self.evaluations.len() != self.selected.len() {
            return Err(Error::Conflict);
        }
        let can_speak = self.checked_energy(id, energy)?.can_speak && can_speak;
        let e = self.evaluations.get_mut(id).ok_or(Error::Conflict)?;
        e.energy = energy;
        e.can_speak = can_speak;
        Ok(())
    }
    fn required_failed(&self) -> bool {
        self.evaluations.values().any(|e| e.decision.is_none())
    }
    fn lottery(&self) -> Result<Lottery<'_>, Error> {
        if self.evaluations.len() != self.selected.len() {
            return Err(Error::Conflict);
        }
        if self.required_failed() {
            return Lottery::new(&[]);
        }
        let candidates: Vec<_> = self
            .evaluations
            .iter()
            .filter_map(|(id, e)| {
                e.decision.as_ref().map(|d| Candidate {
                    agent_id: id,
                    wants: d.wants,
                    desire: d.desire,
                    energy: e.energy,
                    can_reserve: e.can_speak,
                })
            })
            .collect();
        Lottery::new(&candidates)
    }
    pub fn total_weight(&self) -> Result<u128, Error> {
        Ok(self.lottery()?.total())
    }
    pub fn lottery_weights(&self) -> Result<Vec<(String, u128)>, Error> {
        Ok(self
            .lottery()?
            .weights()
            .iter()
            .map(|(id, w)| ((*id).into(), *w))
            .collect())
    }
    pub fn prospective_utterances(&self) -> Result<Vec<Context>, Error> {
        if self.stage != Stage::Evaluating {
            return Err(Error::Conflict);
        }
        self.lottery()?
            .weights()
            .iter()
            .map(|(id, _)| self.context(id, self.evaluations[*id].decision.as_ref()))
            .collect()
    }
    pub fn arbitrate(&mut self, draw: u128) -> Result<(), Error> {
        if self.stage != Stage::Evaluating {
            return Err(Error::Conflict);
        }
        let lottery = self.lottery()?;
        let winner = lottery.pick(draw)?.map(str::to_owned);
        let participants: Vec<_> = lottery
            .weights()
            .iter()
            .map(|(id, _)| ((*id).to_owned(), winner.as_deref() == Some(*id)))
            .collect();
        self.winner = winner;
        self.lottery = participants;
        if self.required_failed() {
            self.outcome = Some(Outcome::Failed);
            self.stage = Stage::Complete;
        } else if self.winner.is_none() {
            self.outcome = Some(Outcome::Silent);
            self.stage = Stage::Complete;
        } else {
            self.stage = Stage::Arbitrated;
        }
        Ok(())
    }
    /// Native admission may reserve only this winner, once arbitration is over.
    /// This identifies a candidate; it grants no resource or transport permit.
    pub fn pending_speaker(&self) -> Option<&str> {
        if matches!(self.stage, Stage::Arbitrated | Stage::Generating) {
            self.winner.as_deref()
        } else {
            None
        }
    }
    pub fn take_utterance(&mut self) -> Result<Option<Context>, Error> {
        if matches!(
            self.outcome,
            Some(Outcome::Silent | Outcome::Failed | Outcome::Interrupted)
        ) {
            return Ok(None);
        }
        if self.stage != Stage::Arbitrated {
            return Err(Error::Conflict);
        }
        let id = self.winner.as_deref().ok_or(Error::Conflict)?;
        let context = self.context(id, self.evaluations[id].decision.as_ref())?;
        self.stage = Stage::Generating;
        Ok(Some(context))
    }
    pub fn finish_utterance(&mut self, result: Result<String, Error>) -> Result<(), Error> {
        if self.stage != Stage::Generating {
            return Err(Error::Conflict);
        }
        let speaker = self
            .scene
            .residents
            .iter()
            .find(|r| Some(&r.id) == self.winner.as_ref())
            .ok_or(Error::Conflict)?;
        self.utterance = result.ok().and_then(|s| {
            validated_speaker_utterance(&s, &speaker.name)
                .map(str::to_owned)
                .ok()
        });
        self.outcome = Some(if self.utterance.is_some() {
            Outcome::Spoken
        } else {
            Outcome::Failed
        });
        self.stage = Stage::Complete;
        Ok(())
    }
    /// A required native preparation/transport/contract failure cannot become
    /// a successful silence, even if no speaker was selected yet.
    pub fn fail_unpublished(&mut self) {
        self.stage = Stage::Complete;
        self.outcome = Some(Outcome::Failed);
        self.utterance = None;
    }
    pub fn interrupt_unpublished(&mut self) {
        self.stage = Stage::Complete;
        self.outcome = Some(Outcome::Interrupted);
        self.utterance = None;
    }
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }
    pub fn utterance(&self) -> Option<(&str, &str)> {
        if self.outcome != Some(Outcome::Spoken) {
            return None;
        }
        Some((self.winner.as_deref()?, self.utterance.as_deref()?))
    }
    pub fn activity_updates(&self) -> Vec<(String, Activity)> {
        if !matches!(self.outcome, Some(Outcome::Spoken | Outcome::Silent)) {
            return vec![];
        }
        self.evaluations
            .iter()
            .filter_map(|(id, e)| match &e.decision.as_ref()?.update {
                ActivityUpdate::Set(next) => Some((id.clone(), next.clone())),
                ActivityUpdate::Keep => None,
            })
            .collect()
    }
    /// Experience remains the existing private Memory input allowlist. Kind and
    /// energy never enter it. Failed/interrupted turns publish no normal facts.
    pub fn private_experiences(&self) -> Vec<PrivateExperience> {
        if !matches!(self.outcome, Some(Outcome::Spoken | Outcome::Silent)) {
            return vec![];
        }
        let mut result: Vec<_> = self
            .evaluations
            .iter()
            .filter_map(|(id, e)| {
                e.decision.as_ref().map(|d| PrivateExperience {
                    agent_id: id.clone(),
                    experience: Experience::OwnDecision(crate::turn::Decision {
                        current_activity: match &d.update {
                            ActivityUpdate::Keep => None,
                            ActivityUpdate::Set(a) => Some(a.text().into()),
                        },
                        wants: d.wants,
                        desire: d.desire,
                        reason: d.reason.clone(),
                    }),
                })
            })
            .collect();
        result.extend(self.lottery.iter().map(|(id, won)| PrivateExperience {
            agent_id: id.clone(),
            experience: Experience::OwnLottery { won: *won },
        }));
        result
    }
}
