//! Isolated P1 adapter: B1 research state to the shared typed turn domain.
//! Test builds only. No product store, reservation, settlement or dispatch.
use super::{research_seed, research_seed::State, Error};
use mederium_domain::resources::{
    activity::{Activity, ActivityKind},
    energy::{Energy, StaminaLevel},
};
use mederium_engine::{
    resource_turn::{
        participation, Ability, InferenceReadiness, Participation, ParticipationInput, Presence,
        Resident, Scene,
    },
    turn::Experience,
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SoulOwner {
    Known(Uuid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EffectiveProvenance {
    pub presence: Presence,
    pub ability: Ability,
    pub readiness: InferenceReadiness,
}

/// Typed effective state. Owner and provenance are separate from the visible soul.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct EffectiveResident {
    pub owner: SoulOwner,
    pub provenance: EffectiveProvenance,
    pub id: String,
    pub name: String,
    pub soul: String,
    pub activity: Option<Activity>,
    pub energy: Energy,
    pub experiences: Vec<Experience>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct EffectiveState {
    pub world: String,
    pub place: String,
    pub residents: Vec<EffectiveResident>,
}

/// The one shared qualification rule, fed only typed provenance, never a copied flag.
pub(super) fn qualify(provenance: EffectiveProvenance) -> Participation {
    participation(ParticipationInput {
        presence: provenance.presence,
        ability: provenance.ability,
        readiness: provenance.readiness,
    })
}

fn episode_text(episode: &research_seed::Experience) -> String {
    episode.text.clone()
}

pub(super) fn effective_from_state(state: &State) -> Result<EffectiveState, Error> {
    let mut definitions = BTreeMap::new();
    for agent in &state.definitions.agents {
        let id = Uuid::parse_str(&agent.id).map_err(|_| Error::InvalidInput)?;
        if definitions.insert(id, agent).is_some() {
            return Err(Error::InvalidInput);
        }
    }
    let residents: BTreeMap<_, _> = state
        .residents
        .iter()
        .map(|resident| (resident.agent_id, resident))
        .collect();
    if residents.len() != state.residents.len() || residents.len() != definitions.len() {
        return Err(Error::InvalidInput);
    }
    let participants: BTreeSet<_> = state.participant_order.iter().copied().collect();
    if participants.len() != state.participant_order.len()
        || !participants.iter().all(|id| definitions.contains_key(id))
    {
        return Err(Error::InvalidInput);
    }
    let mut effective = Vec::with_capacity(residents.len());
    for (owner, agent) in definitions {
        let resident = residents.get(&owner).ok_or(Error::InvalidInput)?;
        let ability = match resident.ability_origin.as_str() {
            "researchAssigned" => Ability::ResearchAssigned,
            _ => Ability::Unknown,
        };
        let activity = resident
            .activity
            .as_ref()
            .map(|active| {
                Activity::new(
                    active.text.clone(),
                    ActivityKind::parse(&active.kind.to_ascii_uppercase())
                        .map_err(|_| Error::InvalidInput)?,
                )
                .map_err(|_| Error::InvalidInput)
            })
            .transpose()?;
        let mut experiences = Vec::new();
        if let Some(long) = &resident.long {
            experiences.push(Experience::MemorySummary(long.text.clone()));
        }
        experiences.extend(resident.short.iter().map(|e| Experience::OwnReflection(episode_text(e))));
        experiences.extend(
            state
                .public_history
                .iter()
                .map(|event| Experience::Public(event.text.clone())),
        );
        effective.push(EffectiveResident {
            owner: SoulOwner::Known(owner),
            provenance: EffectiveProvenance {
                presence: if participants.contains(&owner) {
                    Presence::Present
                } else {
                    Presence::Absent
                },
                ability,
                readiness: InferenceReadiness::NotRequired,
            },
            id: agent.id.clone(),
            name: agent.name.clone(),
            soul: agent.markdown.clone(),
            activity,
            energy: Energy::restore(
                StaminaLevel::new(resident.stamina).map_err(|_| Error::InvalidInput)?,
                resident.vigor,
                0,
            )
            .map_err(|_| Error::InvalidInput)?,
            experiences,
        });
    }
    Ok(EffectiveState {
        world: state.definitions.world.markdown.clone(),
        place: state.definitions.place.markdown.clone(),
        residents: effective,
    })
}

pub(super) fn project_scene(effective: &EffectiveState) -> Result<Scene, Error> {
    let mut residents = Vec::new();
    for resident in &effective.residents {
        let eligibility = qualify(resident.provenance);
        if resident.provenance.presence != Presence::Present {
            continue;
        }
        debug_assert_eq!(
            matches!(resident.owner, SoulOwner::Known(id) if id.to_string() == resident.id),
            true
        );
        residents.push(Resident {
            id: resident.id.clone(),
            name: resident.name.clone(),
            soul: resident.soul.clone(),
            activity: resident.activity.clone(),
            energy: resident.energy,
            can_decide: eligibility.can_decide,
            can_speak: eligibility.can_speak,
            experiences: resident.experiences.clone(),
        });
    }
    if residents.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok(Scene {
        world: effective.world.clone(),
        place: effective.place.clone(),
        residents,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mederium_domain::resources::energy::Fatigue;
    use mederium_engine::{resource_turn::{Outcome, Turn}, turn::Experience};
    use uuid::Uuid;

    const GOOD: &[u8] =
        include_bytes!("../../../../scripts/experiment_harness/fixtures/research-seed-v1.json");
    const ENVELOPE: &str = include_str!(
        "../../../../scripts/experiment_harness/fixtures/research-envelope-v1.json"
    );

    fn fixture_state() -> State {
        let envelope: research_seed::Envelope = serde_json::from_str(ENVELOPE).unwrap();
        envelope.verified_state(GOOD).unwrap()
    }

    fn text(episode: &Experience) -> &str {
        match episode {
            Experience::Public(value)
            | Experience::OwnReflection(value)
            | Experience::MemorySummary(value) => value,
            _ => panic!("unexpected experience variant"),
        }
    }

    fn two_agent_state() -> State {
        let mut state = fixture_state();
        let second = Uuid::parse_str("00000000-0000-4000-8000-000000000005").unwrap();
        let mut agent = state.definitions.agents[0].clone();
        agent.id = second.to_string();
        agent.name = "別の合成住人".into();
        agent.markdown = "別の非公開SOUL".into();
        state.definitions.agents.push(agent);
        let mut resident = state.residents[0].clone();
        resident.agent_id = second;
        resident.activity = Some(research_seed::Active {
            text: "別の活動".into(),
            kind: "normal".into(),
        });
        resident.short = vec![research_seed::Experience {
            turn: 270,
            text: "別の本人経験".into(),
        }];
        if let Some(long) = &mut resident.long {
            long.text = "別の長期要約".into();
        }
        state.residents.push(resident);
        state.participant_order.push(second);
        state
    }

    #[test]
    fn p1_projects_typed_owner_soul_and_experience_order_through_shared_turn() {
        let state = fixture_state();
        let effective = effective_from_state(&state).unwrap();
        let resident = &effective.residents[0];
        let owner = Uuid::parse_str("00000000-0000-4000-8000-000000000003").unwrap();
        assert!(matches!(resident.owner, SoulOwner::Known(id) if id == owner));
        assert_eq!(resident.id, owner.to_string());
        assert_eq!(resident.soul, "合成住人の定義");
        assert!(!resident.soul.contains("researchAssigned"));
        assert!(!resident.soul.contains(&owner.to_string()));
        assert_eq!(resident.provenance.presence, Presence::Present);
        assert_eq!(resident.provenance.ability, Ability::ResearchAssigned);
        assert_eq!(resident.provenance.readiness, InferenceReadiness::NotRequired);
        assert_eq!(resident.energy.fatigue(), Fatigue::VeryTired);

        let scene = project_scene(&effective).unwrap();
        let turn = Turn::new(scene).unwrap();
        let contexts = turn.decision_contexts();
        assert_eq!(contexts.len(), 1);
        assert_eq!(
            contexts[0].experiences.iter().map(text).collect::<Vec<_>>(),
            vec!["合成の長期記憶", "合成の短期経験", "公開の合成発話"]
        );
        assert_eq!(contexts[0].soul, "合成住人の定義");
        assert_eq!(contexts[0].fatigue, Fatigue::VeryTired);
    }

    #[test]
    fn p1_negative_provenance_fails_closed_for_decide_and_speak() {
        let presences = [Presence::Present, Presence::Absent, Presence::Unknown];
        let abilities = [
            Ability::Assessed,
            Ability::ResearchAssigned,
            Ability::Unevaluated,
            Ability::Unknown,
        ];
        let readinesses = [
            InferenceReadiness::NotRequired,
            InferenceReadiness::Ready,
            InferenceReadiness::Unavailable,
            InferenceReadiness::Unknown,
        ];
        for presence in presences {
            for ability in abilities {
                for readiness in readinesses {
                    let allowed = presence == Presence::Present
                        && matches!(ability, Ability::Assessed | Ability::ResearchAssigned)
                        && matches!(
                            readiness,
                            InferenceReadiness::Ready | InferenceReadiness::NotRequired
                        );
                    let result = qualify(EffectiveProvenance { presence, ability, readiness });
                    assert_eq!(result.can_decide, allowed);
                    assert_eq!(result.can_speak, allowed);
                }
            }
        }
    }

    #[test]
    fn p1_absent_and_unevaluated_residents_get_no_selection_or_activity() {
        let mut state = fixture_state();
        state.participant_order.clear();
        let absent = effective_from_state(&state).unwrap();
        assert_eq!(absent.residents[0].provenance.presence, Presence::Absent);
        assert!(matches!(project_scene(&absent), Err(Error::InvalidInput)));
        assert!(!qualify(absent.residents[0].provenance).can_decide);

        let mut state = fixture_state();
        state.residents[0].ability_origin = "unevaluated".into();
        let unevaluated = effective_from_state(&state).unwrap();
        assert_eq!(unevaluated.residents[0].provenance.ability, Ability::Unknown);
        let scene = project_scene(&unevaluated).unwrap();
        let mut turn = Turn::new(scene).unwrap();
        assert!(turn.decision_contexts().is_empty());
        assert_eq!(turn.prospective_utterances().unwrap().len(), 0);
        turn.arbitrate(0).unwrap();
        assert_eq!(turn.outcome(), Some(Outcome::Silent));
    }

    #[test]
    fn p1_unknown_owner_or_missing_resident_is_rejected() {
        let mut state = fixture_state();
        state.residents[0].agent_id = Uuid::new_v4();
        assert!(matches!(effective_from_state(&state), Err(Error::InvalidInput)));

        let mut state = fixture_state();
        state.definitions.agents.clear();
        assert!(matches!(effective_from_state(&state), Err(Error::InvalidInput)));
    }

    #[test]
    fn p1_peer_self_text_is_not_projected_into_another_residents_context() {
        let state = two_agent_state();
        let effective = effective_from_state(&state).unwrap();
        let scene = project_scene(&effective).unwrap();
        let turn = Turn::new(scene).unwrap();
        let contexts = turn.decision_contexts();
        assert_eq!(contexts.len(), 2);
        let first = contexts.iter().find(|c| c.name == "合成住人").unwrap();
        let second = contexts.iter().find(|c| c.name == "別の合成住人").unwrap();
        assert_eq!(first.soul, "合成住人の定義");
        assert_eq!(second.soul, "別の非公開SOUL");
        assert!(first.experiences.iter().map(text).any(|t| t == "合成の短期経験"));
        assert!(!first.experiences.iter().map(text).any(|t| t == "別の本人経験"));
        assert!(second.experiences.iter().map(text).any(|t| t == "別の本人経験"));
        assert!(!second.experiences.iter().map(text).any(|t| t == "合成の短期経験"));
        let participant_names: Vec<_> = first.participants.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(participant_names, vec!["合成住人", "別の合成住人"]);
        assert!(first
            .participants
            .iter()
            .all(|p| p.name != "別の非公開SOUL"
                && p.current_activity.as_deref() != Some("別の非公開SOUL")));
    }
}

#[cfg(test)]
#[path = "prototype_p2.rs"]
mod p2;
