//! Observer projections are an allowlist. Private resource state is never serialized.
pub(crate) mod administration;
mod management;
pub use administration::{PlayerAccountingExecution, PlayerCredentialState, PlayerMemoryNotice};
pub use management::{PlayerChange, PlayerTarget};
mod settings;
mod usage;
use mederium_domain::resources::energy::Energy;
use serde::Serialize;
pub use settings::{PlayerSettingsSnapshot, PlayerWorldConfiguration};
pub use usage::PlayerUsageEvidence;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyGauge {
    ratio: Option<f64>,
    label: &'static str,
}
impl EnergyGauge {
    pub fn new(energy: Option<Energy>) -> Self {
        match energy {
            Some(energy) => Self {
                ratio: Some(energy.available() as f64 / energy.capacity() as f64),
                label: energy.fatigue().label(),
            },
            None => Self {
                ratio: None,
                label: "準備待ち",
            },
        }
    }
}

use crate::{
    catalog::{AgentDto, ConnectionDto, PlaceDto, ProfileDto, WorldDto},
    generation2::Generation2Store,
    scene_storage::{Membership, PublishedEvent},
};
use mederium_domain::{resources::energy::StaminaLevel, Error};
use serde::Deserialize;
use sqlx::{Row, Sqlite, Transaction};

const OBSERVATION_PAGE_SIZE: usize = 50;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationPage {
    pub events: Vec<PublishedEvent>,
    pub has_older: bool,
}

/// Both the latest page and older pages use the same selected place and visibility rules.
async fn observation_page_in(
    tx: &mut Transaction<'_, Sqlite>,
    through_sequence: i64,
) -> Result<ObservationPage, Error> {
    // Filter before counting the page. Keep this allowlist shared by initial
    // snapshots and older pages, including the terminal outcome for silence.
    let mut rows = sqlx::query(
        "SELECT e.sequence,p.position AS number,e.kind,e.payload,e.subject_agent_id
         FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
         JOIN observation_turn_positions p ON p.turn_id=t.id
         JOIN selected_observation_place s ON s.id=p.place_id
         WHERE e.sequence <= ? AND e.visibility='Place'
           AND (e.kind IN ('UtterancePublished','ThemeIntroduced','AgentJoined','AgentLeft')
                OR (e.kind='SceneIntroduced' AND t.outcome IN ('spoken','silent'))
                OR (e.kind='SilenceRecorded' AND t.outcome='silent'))
         ORDER BY e.sequence DESC LIMIT ?",
    )
    .bind(through_sequence)
    .bind((OBSERVATION_PAGE_SIZE + 1) as i64)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;

    let has_older = rows.len() > OBSERVATION_PAGE_SIZE;
    rows.truncate(OBSERVATION_PAGE_SIZE);
    let events = rows
        .into_iter()
        .rev()
        .map(|r| {
            let kind: String = r.get("kind");
            let sequence: i64 = r.get("sequence");
            let (text, speaker, speaker_id) = if kind == "SilenceRecorded" {
                ("場は静かだった。".into(), None, None)
            } else {
                let payload: serde_json::Value = decode(r.get("payload"))?;
                (
                    payload["text"].as_str().ok_or(Error::Storage)?.into(),
                    payload["speaker"].as_str().map(str::to_owned),
                    r.get("subject_agent_id"),
                )
            };
            Ok(PublishedEvent {
                sequence,
                sequence_key: sequence.to_string(),
                turn_number: r.get("number"),
                kind,
                speaker_id,
                text,
                speaker,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(ObservationPage { events, has_older })
}

/// Current token capability metadata. Retired financial fields cannot cross IPC.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlayerProfile {
    pub id: String,
    pub connection_id: String,
    pub model_id: String,
    pub context_limit: u32,
    pub max_output: u32,
    #[serde(default = "crate::catalog::count_towards_world_budget_by_default")]
    pub count_towards_world_budget: bool,
    pub verification: String,
    pub source: String,
    pub confirmed_at: String,
    pub revision: i64,
}
impl From<ProfileDto> for PlayerProfile {
    fn from(p: ProfileDto) -> Self {
        Self {
            id: p.id,
            connection_id: p.connection_id,
            model_id: p.model_id,
            context_limit: p.context_limit,
            max_output: p.max_output,
            count_towards_world_budget: p.count_towards_world_budget,
            verification: p.verification,
            source: p.source,
            confirmed_at: p.confirmed_at,
            revision: p.revision,
        }
    }
}
impl From<PlayerProfile> for ProfileDto {
    fn from(p: PlayerProfile) -> Self {
        Self {
            id: p.id,
            connection_id: p.connection_id,
            model_id: p.model_id,
            context_limit: p.context_limit,
            max_output: p.max_output,
            count_towards_world_budget: p.count_towards_world_budget,
            verification: p.verification,
            source: p.source,
            confirmed_at: p.confirmed_at,
            revision: p.revision,
        }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCatalog {
    pub world: Option<WorldDto>,
    pub place: Option<PlaceDto>,
    pub agents: Vec<AgentDto>,
    pub connections: Vec<ConnectionDto>,
    pub profiles: Vec<PlayerProfile>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerResident {
    pub id: String,
    pub place_id: Option<String>,
    pub gauge: EnergyGauge,
    pub assessment_state: String,
    pub activity: Option<String>,
    pub can_assess: bool,
    pub assessment_execution_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assessment_block_reason: Option<&'static str>,
    pub memory_traits: Option<PlayerMemoryTraits>,
    pub memory_assessment_state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_assessment_execution_id: Option<String>,
    pub memory_assessment_revision: Option<String>,
    pub memory_unknown_execution_id: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerMemoryTraits {
    pub origin: String,
    pub short_capacity: i64,
    pub long_capacity: i64,
    pub short_level: Option<i64>,
    pub long_level: Option<i64>,
    pub short_basis: Option<String>,
    pub long_basis: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResidentPreparation {
    pub agent_id: String,
    name: String,
    reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_check_profile_id: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupResidentPreparation {
    agent_id: String,
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPreparation {
    profile_id: String,
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDiscovery {
    connection_id: String,
    connection_revision: i64,
    approval_revision: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStoreSnapshot {
    pub managed_residents: Vec<crate::generation2::ManagedResident>,
    pub observation_worlds:
        Vec<crate::generation2::observation_coordinator::ObservationWorldOption>,
    pub model_preparation: Vec<ModelPreparation>,
    pub connection_discovery: Vec<ConnectionDiscovery>,
    pub setup_residents: Vec<SetupResidentPreparation>,
    pub observation_settlement_execution_id: Option<String>,
    pub credential_states: Vec<PlayerCredentialState>,
    pub memory_notices: Vec<PlayerMemoryNotice>,
    pub accounting_executions: Vec<PlayerAccountingExecution>,
    pub generation_timeouts: std::collections::BTreeMap<String, u16>,
    pub recovery_response_check_connection_ids: Vec<String>,
    pub catalog: PlayerCatalog,
    pub official_responses_connection_ids: Vec<String>,
    pub editing_catalog: PlayerCatalog,
    pub editing_memberships: Vec<Membership>,
    pub targets: Vec<PlayerTarget>,
    pub pending: Vec<crate::resource_management::PendingView>,
    pub themes: Vec<crate::scene_storage::ThemeNotice>,
    pub themes_omitted: bool,
    pub residents: Vec<PlayerResident>,
    pub memberships: Vec<Membership>,
    pub resident_preparation: Vec<ResidentPreparation>,
    pub timeline: Vec<PublishedEvent>,
    pub timeline_has_older: bool,
    pub legacy_data_present: bool,
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn decode<T: serde::de::DeserializeOwned>(s: String) -> Result<T, Error> {
    serde_json::from_str(&s).map_err(|_| Error::Storage)
}
impl Generation2Store {
    pub async fn observation_history(
        &self,
        world_id: &str,
        place_id: &str,
        before_sequence: &str,
    ) -> Result<ObservationPage, Error> {
        let before = before_sequence
            .parse::<i64>()
            .map_err(|_| Error::InvalidInput)?;
        if before <= 0 || before.to_string() != before_sequence {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let same_place: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                     SELECT 1 FROM selected_observation_place p WHERE p.world_id=? AND p.id=?
                 )",
        )
        .bind(world_id)
        .bind(place_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if !same_place {
            return Err(Error::Conflict);
        }
        let page = observation_page_in(&mut tx, before - 1).await?;
        tx.commit().await.map_err(storage)?;
        Ok(page)
    }

    /// A read transaction supplies one consistent observer projection. No clock,
    /// recovery, credentials or HTTP are touched by snapshot polling.
    pub async fn player_snapshot(&self) -> Result<PlayerStoreSnapshot, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let observation_worlds =
            crate::generation2::observation_coordinator::options_in(&mut tx).await?;
        let managed_residents = crate::generation2::resident_membership::list_in(&mut tx).await?;
        let world: Option<WorldDto> =
            sqlx::query_scalar("SELECT data FROM worlds WHERE singleton=1")
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .map(decode)
                .transpose()?;
        let place: Option<PlaceDto> =
            sqlx::query_scalar("SELECT data FROM selected_observation_place WHERE world_id=?")
                .bind(world.as_ref().map(|value| value.id.as_str()))
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .map(decode)
                .transpose()?;
        let agents = sqlx::query_scalar::<_, String>("SELECT a.data FROM agents a JOIN worlds w ON w.id=a.world_id AND w.singleton=1 WHERE NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=a.id) ORDER BY a.id")
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?
            .into_iter()
            .map(decode)
            .collect::<Result<Vec<AgentDto>, _>>()?;
        let connections =
            sqlx::query_scalar::<_, String>("SELECT data FROM connections ORDER BY id")
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?
                .into_iter()
                .map(decode)
                .collect::<Result<Vec<ConnectionDto>, _>>()?;
        let profiles: Vec<PlayerProfile> =
            sqlx::query_scalar::<_, String>("SELECT data FROM active_model_profiles ORDER BY id")
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?
                .into_iter()
                .map(|s| decode::<ProfileDto>(s).map(Into::into))
                .collect::<Result<Vec<_>, _>>()?;
        let rows = sqlx::query(
            "SELECT r.agent_id,l.place_id,r.state,s.stamina_level,e.capacity,e.raw,e.held,c.text,
                (SELECT a.execution_id FROM stamina_attempts a
                 JOIN resource_executions x ON x.id=a.execution_id
                 WHERE a.agent_id=r.agent_id AND x.world_id=r.world_id
                 ORDER BY x.created_ms DESC,x.rowid DESC LIMIT 1) AS last_attempt,
                EXISTS(SELECT 1 FROM stamina_attempts a
                 JOIN resource_executions x ON x.id=a.execution_id
                 JOIN stamina_completions d ON d.execution_id=x.id AND d.successful=0
                 JOIN resource_communication_facts f ON f.execution_id=x.id AND f.status='Interrupted'
                 WHERE a.agent_id=r.agent_id AND x.world_id<>r.world_id) AS prior_interruption
             FROM resource_residents r
             LEFT JOIN resident_assessments s ON s.agent_id=r.agent_id
             LEFT JOIN resident_energy e ON e.agent_id=r.agent_id
             LEFT JOIN resident_placements l ON l.agent_id=r.agent_id
             LEFT JOIN current_activities c ON c.agent_id=r.agent_id
                AND EXISTS(SELECT 1 FROM selected_resident_placements p WHERE p.agent_id=r.agent_id)
             JOIN worlds w ON w.id=r.world_id AND w.singleton=1
             WHERE NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=r.agent_id)
             ORDER BY r.agent_id",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let mut residents = Vec::new();
        for row in rows {
            let state: String = row.get("state");
            let energy = if state == "Assessed" {
                Some(Energy::restore_assessed(
                    StaminaLevel::new(
                        row.get::<i64, _>("stamina_level")
                            .try_into()
                            .map_err(|_| Error::Storage)?,
                    )?,
                    row.get("capacity"),
                    row.get("raw"),
                    row.get("held"),
                )?)
            } else {
                None
            };
            let last_attempt: Option<String> = row.get("last_attempt");
            let agent_id: String = row.get("agent_id");
            let can_assess = state == "Pending"
                && last_attempt.is_none()
                && crate::resource_ledger::ResourceLedger::initial_stamina_available_in(
                    &mut tx, &agent_id, None,
                )
                .await?;
            let assessment_execution_id = if state == "Pending" {
                last_attempt
            } else {
                None
            };
            let assessment_block_reason = (state == "Pending"
                && assessment_execution_id.is_none()
                && !can_assess
                && row.get::<bool, _>("prior_interruption"))
            .then_some("InterruptedInPreviousWorld");
            let memory_traits = sqlx::query(
                "SELECT origin,short_capacity,long_capacity,short_level,long_level,short_basis,long_basis
                 FROM resident_memory_traits WHERE agent_id=?",
            ).bind(&agent_id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let memory_traits = memory_traits.map(|row| PlayerMemoryTraits {
                origin: row.get(0),
                short_capacity: row.get(1),
                long_capacity: row.get(2),
                short_level: row.get(3),
                long_level: row.get(4),
                short_basis: row.get(5),
                long_basis: row.get(6),
            });
            let latest_memory: Option<(Option<String>, Option<i64>, bool, bool, String)> = sqlx::query_as(
                "SELECT r.status,u.total,v.execution_id IS NOT NULL,t.execution_id IS NOT NULL,e.id
                 FROM resource_executions e
                 LEFT JOIN resource_result_facts r ON r.execution_id=e.id
                 LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
                 LEFT JOIN resource_account_versions v ON v.execution_id=e.id AND v.usage_revision=u.revision AND v.account='World'
                 LEFT JOIN resident_memory_traits t ON t.agent_id=e.agent_id AND t.execution_id=e.id
                 WHERE e.agent_id=? AND e.purpose='MemoryTraits'
                 AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
                 ORDER BY e.rowid DESC LIMIT 1",
            )
            .bind(&agent_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            let memory_unknown_execution_id: Option<String> = sqlx::query_scalar(
                "SELECT e.id FROM resource_executions e
                 JOIN resource_communication_facts c ON c.execution_id=e.id
                 LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
                 WHERE e.agent_id=? AND e.purpose='MemoryTraits' AND u.total IS NULL
                 ORDER BY e.created_ms DESC,e.rowid DESC LIMIT 1",
            )
            .bind(&agent_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            let memory_assessment_state = match latest_memory.as_ref() {
                Some((_, _, _, true, _)) => "Assessed",
                Some((_, None, _, _, _)) => "ReviewRequired",
                Some((_, Some(_), false, _, _)) => "SettlementRequired",
                Some((Some(status), Some(_), true, _, _)) if status == "Valid" => {
                    "SettledUnapplied"
                }
                Some(_) => "Failed",
                None if memory_traits
                    .as_ref()
                    .is_some_and(|traits| traits.origin == "Assessed") =>
                {
                    "Assessed"
                }
                None if memory_traits.is_some() => "Provisional",
                None => "Pending",
            };
            let memory_assessment_revision =
                crate::resource_binding::memory_trait_confirmation_for_player_in(
                    &mut tx,
                    self.resources().owner_instance(),
                    &agent_id,
                    memory_unknown_execution_id.as_deref(),
                )
                .await?;
            residents.push(PlayerResident {
                id: agent_id,
                place_id: row.get("place_id"),
                memory_traits,
                memory_assessment_state,
                memory_assessment_execution_id: latest_memory.map(|(_, _, _, _, id)| id),
                memory_assessment_revision,
                memory_unknown_execution_id,
                gauge: EnergyGauge::new(energy),
                assessment_state: state,
                activity: row.get("text"),
                can_assess,
                assessment_execution_id,
                assessment_block_reason,
            });
        }
        let memberships: Vec<Membership> = sqlx::query(
            "SELECT m.agent_id,m.present,m.revision FROM memberships m
                         JOIN agents a ON a.id=m.agent_id
                         JOIN worlds w ON w.id=a.world_id AND w.singleton=1
                         LEFT JOIN selected_observation_place p ON p.world_id=w.id
                         LEFT JOIN resident_placements l ON l.agent_id=m.agent_id
                         WHERE (p.id IS NULL AND l.place_id IS NULL) OR l.place_id=p.id
                         ORDER BY m.agent_id",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?
        .into_iter()
        .map(|r| Membership {
            agent_id: r.get(0),
            present: r.get(1),
            revision: r.get(2),
        })
        .collect();
        let mut resident_preparation = Vec::new();
        let native_mode: bool =
            sqlx::query_scalar("SELECT mode='Native' FROM inference_mode WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let mut model_preparation = Vec::with_capacity(profiles.len());
        for profile in &profiles {
            model_preparation.push(ModelPreparation {
                status: crate::resource_binding::model_preparation_in(
                    &mut tx,
                    &profile.id,
                    native_mode,
                )
                .await?,
                profile_id: profile.id.clone(),
            });
        }
        let default_model = crate::resource_model::default_resident_model_in(&mut tx).await?;
        let mut setup_residents = Vec::new();
        for agent in &agents {
            let resident = residents.iter().find(|resident| resident.id == agent.id);
            let assessed = resident.is_some_and(|resident| resident.assessment_state == "Assessed");
            let effective_profile = agent
                .model_profile_id
                .clone()
                .or_else(|| default_model.clone());
            let reason = if effective_profile.is_none() {
                Some("ResidentModelMissing")
            } else if !assessed {
                Some("ResidentAssessmentMissing")
            } else if native_mode && resident.is_some_and(|r| r.memory_traits.is_none()) {
                Some("ResidentMemoryAssessmentMissing")
            } else if native_mode {
                match crate::resource_binding::decision_preparation_error_in(&mut tx, &agent.id)
                    .await
                {
                    Ok(None) => None,
                    Ok(Some(Error::CredentialUnavailable)) => Some("ResidentCredentialMissing"),
                    Ok(Some(
                        Error::GateClosed | Error::RouteApprovalRequired | Error::SendingDisabled,
                    )) => Some("ResidentConnectionUnready"),
                    Ok(Some(_)) => Some("ResidentModelUnconfirmed"),
                    Err(Error::AccountingReviewRequired) => Some("ResidentRecoveryRequired"),
                    Err(error) => return Err(error),
                }
            } else {
                None
            };
            if let Some(reason) = reason {
                let profile = profiles
                    .iter()
                    .find(|profile| Some(profile.id.as_str()) == effective_profile.as_deref());
                let response_check_profile_id = if reason == "ResidentRecoveryRequired" {
                    profile.map(|profile| profile.id.clone())
                } else if native_mode
                    && resident.is_some_and(|resident| resident.assessment_execution_id.is_some())
                {
                    if let Some(profile) = profile {
                        match crate::resource_ledger::ResourceLedger::connection_ready_in(
                            &mut tx,
                            &profile.connection_id,
                        )
                        .await
                        {
                            Err(Error::GateClosed) => Some(profile.id.clone()),
                            Err(error) => return Err(error),
                            Ok(_) => None,
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };
                if memberships
                    .iter()
                    .any(|m| m.present && m.agent_id == agent.id)
                {
                    resident_preparation.push(ResidentPreparation {
                        agent_id: agent.id.clone(),
                        name: agent.name.clone(),
                        reason,
                        response_check_profile_id,
                    });
                }
                setup_residents.push(SetupResidentPreparation {
                    agent_id: agent.id.clone(),
                    status: reason,
                });
            }
        }
        let observation_page = observation_page_in(&mut tx, i64::MAX).await?;
        let generation_timeouts = sqlx::query_as::<_, (String, u16)>(
            "SELECT connection_id,seconds FROM resource_generation_timeouts",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?
        .into_iter()
        .collect();
        let catalog = PlayerCatalog {
            world,
            place,
            agents,
            connections,
            profiles,
        };
        let management = management::project_in(&mut tx, &catalog, &memberships).await?;
        let observation_settlement_execution_id = match &catalog.world {
            Some(world) => {
                crate::resource_ledger::ResourceLedger::postpaid_settlement_execution_in(
                    &mut tx, &world.id,
                )
                .await?
            }
            None => None,
        };
        let recovery_targets: Vec<&str> = observation_settlement_execution_id
            .iter()
            .map(String::as_str)
            .chain(residents.iter().flat_map(|resident| {
                [
                    resident.assessment_execution_id.as_deref(),
                    resident
                        .memory_assessment_execution_id
                        .as_deref()
                        .filter(|_| resident.memory_assessment_state == "SettlementRequired"),
                ]
                .into_iter()
                .flatten()
            }))
            .collect();
        let administration =
            administration::project_in(&mut tx, &catalog, &recovery_targets).await?;
        let mut connection_discovery = Vec::with_capacity(catalog.connections.len());
        for connection in &catalog.connections {
            let approval_revision =
                match crate::storage::SqliteStore::approved_route_with_revision_in(
                    &mut tx,
                    &connection.id,
                    connection.revision,
                )
                .await
                {
                    Ok((_, revision)) => Some(revision),
                    Err(Error::Storage) => return Err(Error::Storage),
                    Err(_) => None,
                };
            connection_discovery.push(ConnectionDiscovery {
                connection_id: connection.id.clone(),
                connection_revision: connection.revision,
                approval_revision,
            });
        }
        tx.commit().await.map_err(storage)?;
        Ok(PlayerStoreSnapshot {
            managed_residents,
            connection_discovery,
            observation_worlds,
            credential_states: administration.credential_states,
            memory_notices: administration.memory_notices,
            accounting_executions: administration.accounting_executions,
            generation_timeouts,
            recovery_response_check_connection_ids: administration
                .recovery_response_check_connection_ids,
            official_responses_connection_ids: catalog
                .connections
                .iter()
                .filter(|connection| {
                    crate::resource_model::supports_official_input_count(connection)
                })
                .map(|connection| connection.id.clone())
                .collect(),
            catalog,
            editing_catalog: management.editing_catalog,
            editing_memberships: management.editing_memberships,
            targets: management.targets,
            pending: management.pending,
            themes: management.themes,
            themes_omitted: management.themes_omitted,
            residents,
            memberships,
            resident_preparation,
            setup_residents,
            observation_settlement_execution_id,
            model_preparation,
            timeline: observation_page.events,
            timeline_has_older: observation_page.has_older,
            legacy_data_present: self.legacy_data_present(),
        })
    }
}
