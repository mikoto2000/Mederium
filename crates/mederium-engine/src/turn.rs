//! A frozen turn plan; no clock, runtime, SQL, HTTP, or observer DTO enters here.
use mederium_domain::{
    turn::{self, Candidate},
    Error,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub current_activity: Option<String>,
    pub wants: bool,
    pub desire: u8,
    pub reason: String,
}
impl Decision {
    pub fn validate(&self) -> Result<(), Error> {
        let text = self.reason.trim();
        if self.desire > 100 || text.is_empty() || text.chars().count() > 500 || text.len() > 2048 {
            return Err(Error::InvalidInput);
        }
        if let Some(activity) = &self.current_activity {
            validate_activity(activity)?;
        }
        Ok(())
    }
}
/// Bounded plain observation. Semantic privacy also requires the prompt policy.
pub fn validate_activity(text: &str) -> Result<(), Error> {
    if text.trim() != text
        || text.is_empty()
        || text.chars().count() > 64
        || text.len() > 256
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c, '「' | '」' | '『' | '』' | '<' | '>'))
    {
        return Err(Error::InvalidInput);
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Experience {
    Public(String),
    OwnReflection(String),
    MemorySummary(String),
    OwnDecision(Decision),
    OwnLottery { won: bool },
}
#[derive(Clone, Debug)]
pub struct AgentInput {
    pub current_activity: Option<String>,
    pub id: String,
    pub name: String,
    pub soul: String,
    pub energy: u8,
    pub can_decide: bool,
    pub can_speak: bool,
    pub experiences: Vec<Experience>,
}
#[derive(Clone, Debug)]
pub struct TurnSnapshot {
    pub world: String,
    pub place: String,
    pub agents: Vec<AgentInput>,
}
/// Explicit allowlist. IDs are routing metadata, excluded by the prompt adapter.
#[derive(Clone, Debug)]
pub struct AgentContext {
    pub current_activity: Option<String>,
    pub participants: Vec<(String, Option<String>)>,
    pub agent_id: String,
    pub name: String,
    pub soul: String,
    pub world: String,
    pub place: String,
    pub names: Vec<String>,
    pub energy: u8,
    pub experiences: Vec<Experience>,
    pub own_decision: Option<Decision>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Spoken,
    Silent,
    Failed,
    Interrupted,
}
#[derive(Clone, Debug)]
pub struct PrivateExperience {
    pub agent_id: String,
    pub experience: Experience,
}

struct Evaluation {
    decision: Option<Decision>,
    energy: u8,
    can_speak: bool,
}
#[derive(PartialEq, Eq)]
enum Stage {
    Evaluating,
    Arbitrated,
    Generating,
    Complete,
}
pub struct TurnMachine {
    snapshot: TurnSnapshot,
    selected: BTreeSet<String>,
    evaluations: BTreeMap<String, Evaluation>,
    stage: Stage,
    winner: Option<String>,
    lottery: Vec<PrivateExperience>,
    outcome: Option<Outcome>,
    utterance: Option<String>,
}
impl TurnMachine {
    pub fn new(mut snapshot: TurnSnapshot, draws: &[u8]) -> Result<Self, Error> {
        if snapshot.agents.len() != draws.len() {
            return Err(Error::InvalidInput);
        }
        // Draws are assigned in stable ID order, independently of response order.
        snapshot.agents.sort_by(|a, b| a.id.cmp(&b.id));
        let mut ids = BTreeSet::new();
        let mut selected = BTreeSet::new();
        for (a, draw) in snapshot.agents.iter().zip(draws) {
            if a.id.is_empty() || !ids.insert(&a.id) {
                return Err(Error::InvalidInput);
            }
            let participates = turn::participation(a.energy, *draw)?;
            if a.can_decide && participates {
                selected.insert(a.id.clone());
            }
        }
        Ok(Self {
            snapshot,
            selected,
            evaluations: BTreeMap::new(),
            stage: Stage::Evaluating,
            winner: None,
            lottery: vec![],
            outcome: None,
            utterance: None,
        })
    }
    fn context(&self, id: &str, own_decision: Option<Decision>) -> Result<AgentContext, Error> {
        let a = self
            .snapshot
            .agents
            .iter()
            .find(|a| a.id == id)
            .ok_or(Error::InvalidInput)?;
        Ok(AgentContext {
            current_activity: own_decision
                .as_ref()
                .and_then(|d| d.current_activity.clone())
                .or_else(|| a.current_activity.clone()),
            participants: self
                .snapshot
                .agents
                .iter()
                .map(|a| (a.name.clone(), a.current_activity.clone()))
                .collect(),
            agent_id: a.id.clone(),
            name: a.name.clone(),
            soul: a.soul.clone(),
            world: self.snapshot.world.clone(),
            place: self.snapshot.place.clone(),
            names: self
                .snapshot
                .agents
                .iter()
                .map(|a| a.name.clone())
                .collect(),
            energy: a.energy,
            experiences: a.experiences.clone(),
            own_decision,
        })
    }
    pub fn decision_contexts(&self) -> Vec<AgentContext> {
        self.selected
            .iter()
            .filter_map(|id| self.context(id, None).ok())
            .collect()
    }
    pub fn record_decision(
        &mut self,
        id: &str,
        result: Result<Decision, Error>,
        energy: u8,
        can_speak: bool,
    ) -> Result<(), Error> {
        if self.stage != Stage::Evaluating
            || !self.selected.contains(id)
            || self.evaluations.contains_key(id)
        {
            return Err(Error::Conflict);
        }
        if energy > 100 {
            return Err(Error::InvalidInput);
        }
        let decision = result.ok().filter(|d| d.validate().is_ok());
        let initial = self
            .snapshot
            .agents
            .iter()
            .find(|a| a.id == id)
            .ok_or(Error::InvalidInput)?;
        self.evaluations.insert(
            id.into(),
            Evaluation {
                decision,
                energy,
                can_speak: initial.can_speak && can_speak,
            },
        );
        Ok(())
    }
    /// Re-read shared financial availability after all decisions, before drawing.
    /// This cannot alter a decision or revive an already arbitrated lottery.
    pub fn refresh_candidate_budget(
        &mut self,
        id: &str,
        energy: u8,
        can_speak: bool,
    ) -> Result<(), Error> {
        if self.stage != Stage::Evaluating || self.evaluations.len() != self.selected.len() {
            return Err(Error::Conflict);
        }
        if energy > 100 {
            return Err(Error::InvalidInput);
        }
        let initial = self
            .snapshot
            .agents
            .iter()
            .find(|a| a.id == id)
            .ok_or(Error::InvalidInput)?;
        let evaluation = self.evaluations.get_mut(id).ok_or(Error::Conflict)?;
        evaluation.energy = energy;
        evaluation.can_speak = initial.can_speak && can_speak;
        Ok(())
    }
    fn candidates(&self) -> Result<Vec<Candidate>, Error> {
        if self.evaluations.len() != self.selected.len() {
            return Err(Error::Conflict);
        }
        Ok(self
            .evaluations
            .iter()
            .filter_map(|(id, e)| {
                e.decision.as_ref().map(|d| Candidate {
                    agent_id: id.clone(),
                    wants: d.wants,
                    desire: d.desire,
                    energy: e.energy,
                    can_reserve: e.can_speak,
                })
            })
            .collect())
    }
    pub fn total_weight(&self) -> Result<u64, Error> {
        turn::total_weight(&self.candidates()?)
    }
    /// Native preparation may count each viable immutable input before drawing.
    /// This does not choose a winner, consume randomness or publish anything.
    pub fn prospective_utterances(&self) -> Result<Vec<AgentContext>, Error> {
        if self.stage != Stage::Evaluating {
            return Err(Error::Conflict);
        }
        let mut contexts = Vec::new();
        for candidate in self.candidates()? {
            if turn::candidate_weight(&candidate)? == 0 {
                continue;
            }
            let evaluation = &self.evaluations[&candidate.agent_id];
            let mut context = self.context(&candidate.agent_id, evaluation.decision.clone())?;
            context.energy = evaluation.energy;
            contexts.push(context);
        }
        Ok(contexts)
    }
    pub fn arbitrate(&mut self, draw: u64) -> Result<(), Error> {
        if self.stage != Stage::Evaluating {
            return Err(Error::Conflict);
        }
        let candidates = self.candidates()?;
        self.winner = turn::arbitrate(&candidates, draw)?;
        for c in &candidates {
            if turn::candidate_weight(c)? > 0 {
                self.lottery.push(PrivateExperience {
                    agent_id: c.agent_id.clone(),
                    experience: Experience::OwnLottery {
                        won: self.winner.as_ref() == Some(&c.agent_id),
                    },
                });
            }
        }
        if self.winner.is_none() {
            self.outcome = Some(if !self.selected.is_empty() && candidates.is_empty() {
                Outcome::Failed
            } else {
                Outcome::Silent
            });
            self.stage = Stage::Complete;
        } else {
            self.stage = Stage::Arbitrated;
        }
        Ok(())
    }
    pub fn take_utterance(&mut self) -> Result<Option<AgentContext>, Error> {
        if self.outcome == Some(Outcome::Silent) {
            return Ok(None);
        }
        if self.stage != Stage::Arbitrated {
            return Err(Error::Conflict);
        }
        let id = self.winner.as_ref().ok_or(Error::Conflict)?;
        let own = self.evaluations.get(id).and_then(|e| e.decision.clone());
        let mut context = self.context(id, own)?;
        context.energy = self.evaluations[id].energy;
        self.stage = Stage::Generating;
        Ok(Some(context))
    }
    pub fn finish_utterance(&mut self, result: Result<String, Error>) -> Result<(), Error> {
        if self.stage != Stage::Generating {
            return Err(Error::Conflict);
        }
        let speaker = self
            .snapshot
            .agents
            .iter()
            .find(|a| Some(&a.id) == self.winner.as_ref())
            .ok_or(Error::Conflict)?;
        self.utterance = result.ok().and_then(|s| {
            // Validate the complete response first so a label cannot bypass limits.
            let text = turn::validated_utterance(&s).ok()?;
            let body = text
                .strip_prefix(&speaker.name)
                .filter(|_| !speaker.name.is_empty())
                .map(|tail| tail.trim_start_matches([' ', '\t', '\u{3000}']))
                .and_then(|tail| tail.strip_prefix([':', '：']))
                .unwrap_or(text);
            turn::validated_utterance(body).map(str::to_owned).ok()
        });
        self.outcome = Some(if self.utterance.is_some() {
            Outcome::Spoken
        } else {
            Outcome::Failed
        });
        self.stage = Stage::Complete;
        Ok(())
    }
    pub fn interrupt(&mut self) {
        if self.stage != Stage::Complete {
            self.interrupt_unpublished();
        }
    }
    /// A ready result is still unpublished until the store commits it. A terminal
    /// store receipt rejects any later attempt to replace an already committed result.
    pub fn interrupt_unpublished(&mut self) {
        self.stage = Stage::Complete;
        self.outcome = Some(Outcome::Interrupted);
        self.utterance = None;
    }
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }
    pub fn all_decisions_failed(&self) -> bool {
        !self.selected.is_empty()
            && self.evaluations.len() == self.selected.len()
            && self.evaluations.values().all(|e| e.decision.is_none())
    }
    pub fn utterance(&self) -> Option<(&str, &str)> {
        Some((self.winner.as_deref()?, self.utterance.as_deref()?))
    }
    /// Only validated results from a normal completed turn may cross publication.
    pub fn activity_updates(&self) -> Vec<(String, String)> {
        if !matches!(self.outcome, Some(Outcome::Spoken | Outcome::Silent)) {
            return vec![];
        }
        self.snapshot
            .agents
            .iter()
            .filter_map(|a| {
                let text = self
                    .evaluations
                    .get(&a.id)?
                    .decision
                    .as_ref()?
                    .current_activity
                    .as_ref()?;
                (a.current_activity.as_ref() != Some(text)).then(|| (a.id.clone(), text.clone()))
            })
            .collect()
    }
    pub fn private_experiences(&self) -> Vec<PrivateExperience> {
        let mut experiences: Vec<_> = self
            .evaluations
            .iter()
            .filter_map(|(id, e)| {
                e.decision.clone().map(|d| PrivateExperience {
                    agent_id: id.clone(),
                    experience: Experience::OwnDecision(d),
                })
            })
            .collect();
        experiences.extend(self.lottery.clone());
        experiences
    }
}
