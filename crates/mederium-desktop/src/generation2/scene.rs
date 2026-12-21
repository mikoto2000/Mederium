//! Native frozen scene construction. Never receives a renderer scene/energy.
use super::*;
use mederium_domain::resources::{
    activity::{Activity, ActivityKind},
    energy::{Energy, StaminaLevel},
    recovery::Vigor,
};
use mederium_engine::{
    resource_turn::{Resident, Scene},
    turn::Experience,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::BTreeMap;
pub(super) fn hash(value: &impl Serialize) -> Result<String, Error> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).map_err(|_| Error::Storage)?)
    ))
}
#[derive(Clone, PartialEq, Serialize)]
pub(super) struct Publication {
    pub sequence: i64,
    pub command: String,
    pub kind: String,
    pub text: String,
    pub subject: Option<String>,
}
pub(super) struct NativeScene {
    pub world_id: String,
    pub scene: Scene,
    pub fingerprint: String,
    pub static_fingerprint: String,
    pub budget_revision: i64,
    pub agents: BTreeMap<String, (i64, i64)>,
    pub publications: Vec<Publication>,
    pub experience_turn_ends: BTreeMap<String, Vec<(i64, usize)>>,
    pub vigor: Vigor,
    pub mode: String,
}
pub(super) fn publication_text(p: &Publication) -> Result<String, Error> {
    match p.kind.as_str() {
        "ThemeIntroduced" => Ok(format!("テーマ: {}", p.text)),
        "AgentJoined" => Ok(format!("{}が場に加わった。", p.text)),
        "AgentLeft" => Ok(format!("{}が場を離れた。", p.text)),
        _ => Err(Error::Storage),
    }
}
pub(super) async fn load_in(tx: &mut Transaction<'_, Sqlite>) -> Result<NativeScene, Error> {
    let world: WorldDto = serde_json::from_str(
        &sqlx::query_scalar::<_, String>("SELECT data FROM worlds WHERE singleton=1")
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::GateClosed)?,
    )
    .map_err(|_| Error::Storage)?;
    let place: PlaceDto = serde_json::from_str(
        &sqlx::query_scalar::<_, String>("SELECT data FROM places WHERE world_id=?")
            .bind(&world.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::GateClosed)?,
    )
    .map_err(|_| Error::Storage)?;
    let budget=sqlx::query("SELECT s.revision,s.current_period,s.mode,s.capacity,p.consumed,p.held FROM world_token_settings s JOIN world_token_periods p ON p.id=s.current_period AND p.world_id=s.world_id WHERE s.world_id=?").bind(&world.id).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::GateClosed)?;
    let budget_revision: i64 = budget.get("revision");
    let mode: (String, i64) =
        sqlx::query_as("SELECT mode,revision FROM inference_mode WHERE singleton=1")
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if !matches!(mode.0.as_str(), "Disabled" | "Native") {
        return Err(Error::Storage);
    }
    let vigor: Option<(String, i64)> =
        sqlx::query_as("SELECT value,revision FROM world_vigor WHERE world_id=?")
            .bind(&world.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    let vigor = vigor.unwrap_or(("Moderate".into(), 0));
    let vigor_value = match vigor.0.as_str() {
        "Calm" => Vigor::Calm,
        "Moderate" => Vigor::Moderate,
        "Lively" => Vigor::Lively,
        _ => return Err(Error::Storage),
    };
    let publications:Vec<Publication>=sqlx::query("SELECT sequence,command_id,kind,text,subject_agent_id FROM publication_pending ORDER BY sequence").fetch_all(&mut **tx).await.map_err(storage)?.into_iter().map(|r|Publication{sequence:r.get(0),command:r.get(1),kind:r.get(2),text:r.get(3),subject:r.get(4)}).collect();
    let rows=sqlx::query("SELECT a.data,m.revision AS membership_revision,s.stamina_level,e.capacity,e.raw,e.held,e.revision AS energy_revision,COALESCE(h.revision,0) AS memory_revision,c.text,k.kind FROM agents a JOIN memberships m ON m.agent_id=a.id AND m.present=1 JOIN resource_residents r ON r.agent_id=a.id AND r.world_id=a.world_id AND r.state='Assessed' JOIN resident_assessments s ON s.agent_id=a.id JOIN resident_energy e ON e.agent_id=a.id LEFT JOIN memory_heads h ON h.agent_id=a.id LEFT JOIN current_activities c ON c.agent_id=a.id LEFT JOIN current_activity_kinds k ON k.agent_id=a.id WHERE a.world_id=? ORDER BY a.id").bind(&world.id).fetch_all(&mut **tx).await.map_err(storage)?;
    if rows.is_empty() {
        return Err(Error::GateClosed);
    }
    let mut residents = Vec::new();
    let mut agents = BTreeMap::new();
    let mut experience_turn_ends = BTreeMap::new();
    let mut static_agents = Vec::new();
    let mut balances = Vec::new();
    for r in rows {
        let agent: AgentDto =
            serde_json::from_str(&r.get::<String, _>("data")).map_err(|_| Error::Storage)?;
        let level = StaminaLevel::new(
            r.get::<i64, _>("stamina_level")
                .try_into()
                .map_err(|_| Error::Storage)?,
        )
        .map_err(|_| Error::Storage)?;
        let energy =
            Energy::restore_assessed(level, r.get("capacity"), r.get("raw"), r.get("held"))
                .map_err(|_| Error::Storage)?;
        let text: Option<String> = r.get("text");
        let kind: Option<String> = r.get("kind");
        let activity = match (text, kind) {
            (Some(text), Some(kind)) => Some(
                Activity::new(
                    text,
                    ActivityKind::parse(&kind).map_err(|_| Error::Storage)?,
                )
                .map_err(|_| Error::Storage)?,
            ),
            (None, None) => None,
            _ => return Err(Error::InvariantViolation),
        };
        let memory = SqliteStore::active_memory_in(tx, &agent.id).await?;
        experience_turn_ends.insert(agent.id.clone(), memory.experience_turn_ends);
        let mut experiences = memory.experiences;
        if !memory.summary.is_empty() {
            experiences.insert(0, Experience::MemorySummary(memory.summary));
        }
        for publication in &publications {
            experiences.push(Experience::Public(publication_text(publication)?));
        }
        let memory_revision: i64 = r.get("memory_revision");
        let readiness = if mode.0 == "Native" {
            if crate::resource_binding::decision_eligible_in(tx, &agent.id).await? {
                mederium_engine::resource_turn::InferenceReadiness::Ready
            } else {
                mederium_engine::resource_turn::InferenceReadiness::Unavailable
            }
        } else {
            mederium_engine::resource_turn::InferenceReadiness::NotRequired
        };
        let eligible = mederium_engine::resource_turn::participation(
            mederium_engine::resource_turn::ParticipationInput {
                presence: mederium_engine::resource_turn::Presence::Present,
                ability: mederium_engine::resource_turn::Ability::Assessed,
                readiness,
            },
        );
        agents.insert(agent.id.clone(), (agent.revision, memory_revision));
        static_agents.push(json!({"id":agent.id,"revision":agent.revision,"name":agent.name,"soulHash":hash(&agent.markdown)?,"profile":agent.model_profile_id,"membership":r.get::<i64,_>("membership_revision"),"memory":memory_revision,"activity":activity.as_ref().map(|a|(a.text(),a.kind().value())),"level":level.value(),"capacity":energy.capacity(),"eligible":eligible.can_decide&&eligible.can_speak}));
        balances.push(json!({"id":agent.id,"raw":energy.raw(),"held":energy.held(),"revision":r.get::<i64,_>("energy_revision")}));
        residents.push(Resident {
            id: agent.id,
            name: agent.name,
            soul: agent.markdown,
            activity,
            energy,
            can_decide: eligible.can_decide,
            can_speak: eligible.can_speak,
            experiences,
        });
    }
    let connections: Vec<(String, i64)> =
        sqlx::query_as("SELECT id,revision FROM connections ORDER BY id")
            .fetch_all(&mut **tx)
            .await
            .map_err(storage)?;
    let profiles: Vec<(String, i64)> =
        sqlx::query_as("SELECT id,revision FROM active_model_profiles ORDER BY id")
            .fetch_all(&mut **tx)
            .await
            .map_err(storage)?;
    let token_contracts:Vec<(String,i64)>=sqlx::query_as("SELECT profile_id,max(revision) FROM resource_token_model_versions WHERE profile_id IN (SELECT id FROM active_model_profiles) GROUP BY profile_id ORDER BY profile_id").fetch_all(&mut **tx).await.map_err(storage)?;
    let routes:Vec<(String,i64)>=sqlx::query_as("SELECT connection_id,max(revision) FROM connection_route_approvals GROUP BY connection_id ORDER BY connection_id").fetch_all(&mut **tx).await.map_err(storage)?;
    let credentials: Vec<(String, i64)> = sqlx::query_as(
        "SELECT connection_id,revision FROM credential_states ORDER BY connection_id",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let static_value: Value = json!({"world":world,"place":place,"agents":static_agents,"connections":connections,"profiles":profiles,"tokenContracts":token_contracts,"routes":routes,"credentials":credentials,"mode":mode,"vigor":vigor,"budgetRevision":budget_revision});
    let static_fingerprint = hash(&static_value)?;
    let fingerprint = hash(
        &json!({"static":static_fingerprint,"balances":balances,"publications":publications,"budget":{"period":budget.get::<String,_>("current_period"),"mode":budget.get::<String,_>("mode"),"capacity":budget.get::<Option<i64>,_>("capacity"),"consumed":budget.get::<i64,_>("consumed"),"held":budget.get::<i64,_>("held")}}),
    )?;
    Ok(NativeScene {
        world_id: world.id,
        scene: Scene {
            world: world.markdown,
            place: place.markdown,
            residents,
        },
        fingerprint,
        static_fingerprint,
        budget_revision,
        agents,
        publications,
        experience_turn_ends,
        vigor: vigor_value,
        mode: mode.0,
    })
}
