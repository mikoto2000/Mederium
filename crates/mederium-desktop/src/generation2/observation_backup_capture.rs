//! Issue #258 第2段階: 確定観察状態の停止境界の検証と捕捉。
//!
//! 設計は `docs/design/OBSERVATION_BACKUP.md` を参照する。対象世界の全場が
//! 停止または一時停止で実行意図を持たないことを一つの SQLite 読取
//! トランザクションで確認し、許可リストの型付きレコードだけを
//! 論理コンテナ（`crate::observation_backup`）へ渡す。暗号化・ファイル
//! 選択・受入・通常 UI はこの責務に含めない。

use super::*;
use crate::observation_backup::{self, BackupKind, MAX_BACKUP_BYTES, MAX_RECORDS};
use base64::{engine::general_purpose::STANDARD, Engine};
use mederium_domain::memory::MemoryUnits;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

/// 保存対象の固定。Native が確認した世界・選択場・運転世代の版を照合する。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Scope {
    pub world_id: String,
    pub world_revision: i64,
    pub place_id: String,
    pub place_revision: i64,
    pub run_generation: i64,
}

/// 内容の範囲・時点・件数・名前だけを示すプレビュー。本文やパスを含めない。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Preview {
    pub package_id: String,
    pub committed_at: String,
    pub world_name: String,
    pub place_names: Vec<String>,
    pub resident_names: Vec<String>,
    pub period_count: usize,
}

/// 検証済み論理コンテナと、再照合のための指紋・版。
pub(crate) struct Capture {
    pub bytes: Vec<u8>,
    pub digest: String,
    pub revisions: Vec<(String, i64)>,
    pub preview: Preview,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WorldRecord {
    pub id: String,
    pub name: String,
    pub markdown: String,
    pub interval_seconds: u32,
    pub revision: i64,
    pub selected_place_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlaceRecord {
    pub id: String,
    pub world_id: String,
    pub name: String,
    pub markdown: String,
    pub revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ResidentDefinitionRecord {
    pub id: String,
    pub world_id: String,
    pub name: String,
    pub soul: String,
    pub icon_png_base64: Option<String>,
    pub revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RetiredSpeakerRecord {
    pub id: String,
    pub world_id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlaceStateRecord {
    pub place_id: String,
    pub lifecycle: String,
    pub run_intent: bool,
    pub opened_once: bool,
    pub run_generation: i64,
    pub last_turn_position: i64,
    pub last_turn_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ActivityRecord {
    pub text: String,
    pub kind: String,
    pub turn_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StaminaRecord {
    pub level: u8,
    pub capacity: i64,
    pub policy_version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct EnergyRecord {
    pub capacity: i64,
    pub raw: i64,
    pub held: i64,
    pub revision: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemoryTraitsRecord {
    pub revision: i64,
    pub origin: String,
    pub short_capacity: i64,
    pub long_capacity: i64,
    pub short_level: Option<u8>,
    pub long_level: Option<u8>,
    pub short_basis: Option<String>,
    pub long_basis: Option<String>,
    pub soul_hash: Option<String>,
    pub evaluation_version: Option<String>,
    pub table_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ResidentStateRecord {
    pub resident_id: String,
    pub place_id: String,
    pub membership_present: bool,
    pub membership_revision: i64,
    pub activity: Option<ActivityRecord>,
    pub resource_state: String,
    pub resource_revision: i64,
    pub stamina: Option<StaminaRecord>,
    pub energy: Option<EnergyRecord>,
    pub memory_traits: Option<MemoryTraitsRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TurnRecord {
    pub turn_id: String,
    pub place_id: String,
    pub position: i64,
    pub number: i64,
    pub outcome: String,
    pub terminal_reason: Option<String>,
    pub participants: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PublicEventRecord {
    pub event_id: String,
    pub turn_id: String,
    pub place_id: String,
    pub position: i64,
    pub sequence: i64,
    pub kind: String,
    pub subject_agent_id: Option<String>,
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PublicationRecord {
    pub place_id: String,
    pub sequence: i64,
    pub kind: String,
    pub text: String,
    pub subject_agent_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ExperienceVisibility {
    ExperiencedPublic,
    SelfOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemoryOriginRecord {
    pub store_id: Uuid,
    pub world_id: Uuid,
    pub place_id: Uuid,
    pub resident_id: Uuid,
    pub turn_id: Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemoryEventOriginRecord {
    pub event_id: Uuid,
    pub sequence: i64,
    pub speaker: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemoryBlockRecord {
    pub position: i64,
    pub id: String,
    pub range_start: usize,
    pub range_end: usize,
    pub checksum: String,
    pub origin: MemoryOriginRecord,
    pub events: Vec<MemoryEventOriginRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MemoryHeadRecord {
    pub resident_id: String,
    pub head_present: bool,
    pub head_revision: i64,
    pub h1_revision: String,
    pub h1_selection: String,
    pub canonical: String,
    pub compacted_through: i64,
    pub high_water: i64,
    pub blocks: Vec<MemoryBlockRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExperienceEventRecord {
    pub event_id: Uuid,
    pub sequence: i64,
    pub speaker: Option<String>,
    pub visibility: ExperienceVisibility,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExperienceRecord {
    pub resident_id: String,
    pub position: i64,
    pub origin: MemoryOriginRecord,
    pub events: Vec<ExperienceEventRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AccountingSettingsRecord {
    pub world_id: String,
    pub revision: i64,
    pub mode: String,
    pub capacity: Option<i64>,
    pub cycle: String,
    pub timezone: String,
    pub current_period_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AccountingPeriodRecord {
    pub period_id: String,
    pub world_id: String,
    pub starts_ms: i64,
    pub ends_ms: Option<i64>,
    pub cycle: String,
    pub timezone: String,
    pub capacity: Option<i64>,
    pub consumed: i64,
    pub revision: i64,
    pub series_complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SettlementRecord {
    pub period_id: String,
    pub period_revision: i64,
    pub execution_id: String,
    pub usage_revision: i64,
    pub settled_ms: Option<i64>,
    pub delta: i64,
}

/// 停止境界と未確定の有無を一つの読取トランザクションで検証する。
/// 元の停止・選択・在席は変更しない。
async fn check_boundary_in(tx: &mut Transaction<'_, Sqlite>, scope: &Scope) -> Result<(), Error> {
    let world: Option<(i64, Option<i64>)> = sqlx::query_as(
        "SELECT revision,singleton FROM worlds WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=worlds.id)",
    )
    .bind(&scope.world_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let (revision, singleton) = world.ok_or(Error::Conflict)?;
    if revision != scope.world_revision {
        return Err(Error::Conflict);
    }
    let selected: Option<(String, i64)> = sqlx::query_as(
        "SELECT p.id,p.revision FROM world_selected_places s JOIN places p ON p.id=s.place_id AND p.world_id=s.world_id WHERE s.world_id=?1",
    )
    .bind(&scope.world_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if selected != Some((scope.place_id.clone(), scope.place_revision)) {
        return Err(Error::Conflict);
    }
    let generation: i64 = sqlx::query_scalar(
        "SELECT COALESCE((SELECT run_generation FROM observation_runtime_details WHERE place_id=?1),0)",
    )
    .bind(&scope.place_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if generation != scope.run_generation {
        return Err(Error::Conflict);
    }
    let not_stopped: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM places p LEFT JOIN place_checkpoints c ON c.place_id=p.id
           WHERE p.world_id=?1 AND (c.place_id IS NULL OR c.lifecycle NOT IN ('Stopped','Paused') OR c.run_intent<>0))
         OR (?2=1 AND EXISTS(SELECT 1 FROM checkpoint c WHERE c.singleton=1
           AND (c.lifecycle NOT IN ('Stopped','Paused') OR c.run_intent<>0)))",
    )
    .bind(&scope.world_id)
    .bind(singleton.unwrap_or(0))
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if not_stopped {
        return Err(Error::GateClosed);
    }
    let unresolved: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM simulation_turns t LEFT JOIN observation_turn_origins o ON o.turn_id=t.id WHERE o.turn_id IS NULL)
           OR EXISTS(SELECT 1 FROM simulation_turns t JOIN observation_turn_origins o ON o.turn_id=t.id WHERE o.world_id=?1 AND t.outcome IS NULL)
           OR EXISTS(SELECT 1 FROM observation_turn_origins o LEFT JOIN observation_turn_positions p ON p.turn_id=o.turn_id WHERE o.world_id=?1 AND p.turn_id IS NULL)
           OR EXISTS(SELECT 1 FROM publication_pending q LEFT JOIN publication_places p ON p.sequence=q.sequence WHERE p.sequence IS NULL)
           OR EXISTS(SELECT 1 FROM experienced_turns x JOIN agents a ON a.id=x.agent_id JOIN observation_turn_origins o ON o.turn_id=x.turn_id WHERE o.world_id=?1 AND a.world_id<>o.world_id)
           OR EXISTS(SELECT 1 FROM agent_experiences x JOIN agents a ON a.id=x.agent_id JOIN simulation_events e ON e.id=x.event_id JOIN observation_turn_origins o ON o.turn_id=e.turn_id WHERE o.world_id=?1 AND a.world_id<>o.world_id)",
    )
    .bind(&scope.world_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if unresolved {
        return Err(Error::GateClosed);
    }
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pending_commands p LEFT JOIN management_target_scopes s ON s.target=p.target WHERE p.status='Accepted' AND (s.target IS NULL OR s.world_id=?1))
           OR EXISTS(SELECT 1 FROM care_queue q WHERE q.world_id=?1 AND NOT EXISTS(SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id))
           OR EXISTS(SELECT 1 FROM memory_jobs j JOIN agents a ON a.id=j.agent_id WHERE a.world_id=?1 AND j.status NOT IN ('Committed','Superseded'))
           OR EXISTS(SELECT 1 FROM resource_memory_recovery_runs r JOIN resource_memory_recovery_reviews v ON v.id=r.review_id WHERE v.world_id=?1 AND r.state='Active')
           OR EXISTS(SELECT 1 FROM resource_residents r WHERE r.world_id=?1 AND (r.state='Evaluating' OR r.active_execution IS NOT NULL))
           OR EXISTS(SELECT 1 FROM memory_h1_reset_required h WHERE h.world_id=?1)
           OR EXISTS(SELECT 1 FROM observation_runtime_details r JOIN places p ON p.id=r.place_id WHERE p.world_id=?1 AND (r.recovery_turn_id IS NOT NULL OR r.stop_reason IS NOT NULL))",
    )
    .bind(&scope.world_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if pending {
        return Err(Error::GateClosed);
    }
    let uncertain: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM world_token_periods WHERE world_id=?1 AND held<>0)
           OR EXISTS(SELECT 1 FROM resident_energy e JOIN resource_residents r ON r.agent_id=e.agent_id WHERE r.world_id=?1 AND e.held<>0)
           OR EXISTS(SELECT 1 FROM resource_clock WHERE singleton=1 AND review IS NOT NULL)",
    )
    .bind(&scope.world_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if uncertain {
        return Err(Error::AccountingReviewRequired);
    }
    let unsettled: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_executions e
             LEFT JOIN resource_effective_usage u ON u.execution_id=e.id
             LEFT JOIN resource_header_facts h ON h.execution_id=e.id
             LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
             WHERE e.world_id=?1 AND e.scope='World'
               AND NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
               AND (u.total IS NULL
                 OR (h.execution_id IS NULL AND c.status IS NOT 'Response')
                 OR EXISTS(SELECT 1 FROM resource_required_accounts a
                    WHERE a.execution_id=e.id AND NOT EXISTS(
                      SELECT 1 FROM resource_account_versions v
                      WHERE v.execution_id=e.id AND v.account=a.account AND v.usage_revision=u.revision))))
           OR EXISTS(SELECT 1 FROM resource_metadata_context m
             JOIN resource_metadata_claims d ON d.count_id=m.count_id
             LEFT JOIN resource_metadata_completions c ON c.count_id=d.count_id
             LEFT JOIN resource_metadata_headers h ON h.count_id=d.count_id
             WHERE m.world_id=?1 AND m.scope='World'
               AND (c.status IS NULL OR (c.status<>'NotDispatched' AND h.count_id IS NULL)))
           OR EXISTS(SELECT 1 FROM resource_model_list_claims m
             LEFT JOIN resource_model_list_outcomes o ON o.request_id=m.id
             WHERE m.world_id=?1 AND m.period_id IS NOT NULL AND (o.status IS NULL OR o.status='Unknown'))",
    )
    .bind(&scope.world_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if unsettled {
        return Err(Error::AccountingReviewRequired);
    }
    Ok(())
}

struct Files {
    files: Vec<(BackupKind, &'static str, Vec<u8>)>,
    records: u64,
    bytes: u64,
}

impl Files {
    fn new() -> Self {
        Self {
            files: Vec::new(),
            records: 0,
            bytes: 0,
        }
    }

    fn add<T: Serialize>(
        &mut self,
        kind: BackupKind,
        path: &'static str,
        records: &[T],
    ) -> Result<(), Error> {
        if records.is_empty() {
            return Ok(());
        }
        let mut body = Vec::new();
        for record in records {
            serde_json::to_writer(&mut body, record).map_err(|_| Error::Storage)?;
            body.push(b'\n');
        }
        self.records = self
            .records
            .checked_add(records.len() as u64)
            .ok_or(Error::Overflow)?;
        self.bytes = self
            .bytes
            .checked_add(body.len() as u64)
            .ok_or(Error::Overflow)?;
        if self.records > u64::from(MAX_RECORDS) || self.bytes > MAX_BACKUP_BYTES as u64 {
            return Err(Error::InvalidInput);
        }
        self.files.push((kind, path, body));
        Ok(())
    }

    fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        for (_, path, body) in &self.files {
            hasher.update(path.as_bytes());
            hasher.update([0u8]);
            hasher.update(body);
            hasher.update([0u8]);
        }
        format!("{:x}", hasher.finalize())
    }
}

struct Snapshot {
    files: Files,
    revisions: Vec<(String, i64)>,
    world_name: String,
    place_names: Vec<String>,
    resident_names: Vec<String>,
    period_count: usize,
}

fn hex_bytes(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn memory_origin(origin: &crate::resident_transfer::ExperienceOrigin) -> MemoryOriginRecord {
    MemoryOriginRecord {
        store_id: origin.store_id,
        world_id: origin.world_id,
        place_id: origin.place_id,
        resident_id: origin.resident_id,
        turn_id: origin.turn_id,
    }
}

fn terminal_reason(terminal: Option<&str>) -> Result<Option<String>, Error> {
    let Some(text) = terminal else {
        return Ok(None);
    };
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| Error::Storage)?;
    match value.get("reason") {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(reason)) if !reason.is_empty() && reason.len() <= 128 => {
            Ok(Some(reason.clone()))
        }
        _ => Err(Error::Storage),
    }
}

async fn capture_snapshot_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
    store_id: Uuid,
) -> Result<Snapshot, Error> {
    let world_text: String = sqlx::query_scalar("SELECT data FROM worlds WHERE id=?1")
        .bind(&scope.world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let world: WorldDto = serde_json::from_str(&world_text).map_err(|_| Error::Storage)?;
    if world.id != scope.world_id || world.revision != scope.world_revision {
        return Err(Error::Conflict);
    }
    let selected_place_id: String =
        sqlx::query_scalar("SELECT place_id FROM world_selected_places WHERE world_id=?1")
            .bind(&scope.world_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    if selected_place_id != scope.place_id {
        return Err(Error::Conflict);
    }

    let mut files = Files::new();
    let mut revisions = vec![(world.id.clone(), world.revision)];

    let world_record = vec![WorldRecord {
        id: world.id.clone(),
        name: world.name.clone(),
        markdown: world.markdown.clone(),
        interval_seconds: world.interval_seconds,
        revision: world.revision,
        selected_place_id,
    }];
    files.add(
        BackupKind::Definition,
        "definition/world.jsonl",
        &world_record,
    )?;

    let place_data: Vec<String> =
        sqlx::query_scalar("SELECT data FROM places WHERE world_id=?1 ORDER BY id")
            .bind(&scope.world_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(storage)?;
    let mut places = Vec::with_capacity(place_data.len());
    for data in place_data {
        let place: PlaceDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
        if place.world_id != scope.world_id {
            return Err(Error::Storage);
        }
        revisions.push((place.id.clone(), place.revision));
        places.push(place);
    }
    let place_names: Vec<String> = places.iter().map(|place| place.name.clone()).collect();
    let place_records: Vec<PlaceRecord> = places
        .iter()
        .map(|place| PlaceRecord {
            id: place.id.clone(),
            world_id: place.world_id.clone(),
            name: place.name.clone(),
            markdown: place.markdown.clone(),
            revision: place.revision,
        })
        .collect();
    files.add(
        BackupKind::Definition,
        "definition/places.jsonl",
        &place_records,
    )?;

    let retired: BTreeSet<String> = sqlx::query_scalar(
        "SELECT r.agent_id FROM resident_retirements r JOIN agents a ON a.id=r.agent_id WHERE a.world_id=?1",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?
    .into_iter()
    .collect();
    let agent_rows: Vec<(String, i64, String)> = sqlx::query_as(
        "SELECT a.id,a.revision,a.data FROM agents a WHERE a.world_id=?1 ORDER BY a.id",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut resident_definitions = Vec::new();
    let mut retired_speakers = Vec::new();
    let mut resident_names = Vec::new();
    for (id, revision, data) in agent_rows {
        let agent: AgentDto = serde_json::from_str(&data).map_err(|_| Error::Storage)?;
        if agent.id != id || agent.world_id != scope.world_id || agent.revision != revision {
            return Err(Error::Storage);
        }
        revisions.push((id.clone(), revision));
        if retired.contains(&id) {
            retired_speakers.push(RetiredSpeakerRecord {
                id: agent.id.clone(),
                world_id: agent.world_id.clone(),
                name: agent.name.clone(),
            });
            continue;
        }
        let definition = crate::resident_portability::Definition::from_agent(&agent)?;
        let icon_png_base64 = definition
            .icon_png
            .as_deref()
            .map(crate::resident_portability::normalize_definition_icon)
            .transpose()?
            .map(|png| STANDARD.encode(png));
        resident_names.push(agent.name.clone());
        resident_definitions.push(ResidentDefinitionRecord {
            id: agent.id.clone(),
            world_id: agent.world_id.clone(),
            name: agent.name.clone(),
            soul: agent.markdown.clone(),
            icon_png_base64,
            revision: agent.revision,
        });
    }
    files.add(
        BackupKind::Definition,
        "definition/residents.jsonl",
        &resident_definitions,
    )?;
    files.add(
        BackupKind::Definition,
        "definition/retired.jsonl",
        &retired_speakers,
    )?;

    let mut resident_states = Vec::new();
    for definition in &resident_definitions {
        let id = &definition.id;
        let placement: Option<String> =
            sqlx::query_scalar("SELECT place_id FROM resident_placements WHERE agent_id=?1")
                .bind(id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        let place_id = placement.ok_or(Error::InvariantViolation)?;
        let membership: Option<(i64, i64)> =
            sqlx::query_as("SELECT present,revision FROM memberships WHERE agent_id=?1")
                .bind(id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        let (present, membership_revision) = membership.ok_or(Error::InvariantViolation)?;
        revisions.push((format!("membership:{id}"), membership_revision));
        let activity = sqlx::query(
            "SELECT c.text,c.turn_id,k.kind FROM current_activities c LEFT JOIN current_activity_kinds k ON k.agent_id=c.agent_id WHERE c.agent_id=?1",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .map(|row| -> Result<ActivityRecord, Error> {
            let kind: Option<String> = row.try_get("kind").map_err(|_| Error::Storage)?;
            Ok(ActivityRecord {
                text: row.get("text"),
                kind: kind.ok_or(Error::InvariantViolation)?,
                turn_id: row.get("turn_id"),
            })
        })
        .transpose()?;
        let resource: Option<(String, i64)> = sqlx::query_as(
            "SELECT state,revision FROM resource_residents WHERE agent_id=?1 AND world_id=?2",
        )
        .bind(id)
        .bind(&scope.world_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let (resource_state, resource_revision) = resource.ok_or(Error::InvariantViolation)?;
        if resource_state == "Evaluating" {
            return Err(Error::GateClosed);
        }
        revisions.push((format!("resource:{id}"), resource_revision));
        let stamina: Option<StaminaRecord> = sqlx::query(
            "SELECT stamina_level,capacity,policy_version FROM resident_assessments WHERE agent_id=?1",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .map(|row| -> Result<StaminaRecord, Error> {
            Ok(StaminaRecord {
                level: u8::try_from(row.get::<i64, _>("stamina_level"))
                    .map_err(|_| Error::Storage)?,
                capacity: row.get("capacity"),
                policy_version: u32::try_from(row.get::<i64, _>("policy_version"))
                    .map_err(|_| Error::Storage)?,
            })
        })
        .transpose()?;
        let energy: Option<EnergyRecord> =
            sqlx::query("SELECT capacity,raw,held,revision FROM resident_energy WHERE agent_id=?1")
                .bind(id)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?
                .map(|row| -> Result<EnergyRecord, Error> {
                    Ok(EnergyRecord {
                        capacity: row.get("capacity"),
                        raw: row.get("raw"),
                        held: row.get("held"),
                        revision: row.get("revision"),
                    })
                })
                .transpose()?;
        if let Some(energy) = &energy {
            revisions.push((format!("energy:{id}"), energy.revision));
            if energy.held != 0 {
                return Err(Error::AccountingReviewRequired);
            }
        }
        let memory_traits: Option<MemoryTraitsRecord> = sqlx::query(
            "SELECT revision,origin,short_capacity,long_capacity,short_level,long_level,short_basis,long_basis,soul_hash,evaluation_version,table_version FROM resident_memory_traits WHERE agent_id=?1",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .map(|row| -> Result<MemoryTraitsRecord, Error> {
            let level = |value: Option<i64>| -> Result<Option<u8>, Error> {
                value
                    .map(|value| u8::try_from(value).map_err(|_| Error::Storage))
                    .transpose()
            };
            Ok(MemoryTraitsRecord {
                revision: row.get("revision"),
                origin: row.get("origin"),
                short_capacity: row.get("short_capacity"),
                long_capacity: row.get("long_capacity"),
                short_level: level(row.get("short_level"))?,
                long_level: level(row.get("long_level"))?,
                short_basis: row.get("short_basis"),
                long_basis: row.get("long_basis"),
                soul_hash: row.get("soul_hash"),
                evaluation_version: row.get("evaluation_version"),
                table_version: row.get("table_version"),
            })
        })
        .transpose()?;
        if let Some(traits) = &memory_traits {
            revisions.push((format!("traits:{id}"), traits.revision));
        }
        resident_states.push(ResidentStateRecord {
            resident_id: id.clone(),
            place_id,
            membership_present: present != 0,
            membership_revision,
            activity,
            resource_state,
            resource_revision,
            stamina,
            energy,
            memory_traits,
        });
    }
    files.add(
        BackupKind::Observation,
        "observation/residents.jsonl",
        &resident_states,
    )?;

    let place_states: Vec<PlaceStateRecord> = sqlx::query(
        "SELECT p.id AS place_id,c.lifecycle,c.run_intent,c.opened_once,
                COALESCE(r.run_generation,0) AS run_generation,
                COALESCE((SELECT max(position) FROM observation_turn_positions tp WHERE tp.place_id=p.id),0) AS last_turn_position,
                (SELECT tp.turn_id FROM observation_turn_positions tp WHERE tp.place_id=p.id ORDER BY tp.position DESC LIMIT 1) AS last_turn_id
         FROM places p JOIN place_checkpoints c ON c.place_id=p.id
         LEFT JOIN observation_runtime_details r ON r.place_id=p.id
         WHERE p.world_id=?1 ORDER BY p.id",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?
    .into_iter()
    .map(|row| PlaceStateRecord {
        place_id: row.get("place_id"),
        lifecycle: row.get("lifecycle"),
        run_intent: row.get::<i64, _>("run_intent") != 0,
        opened_once: row.get::<i64, _>("opened_once") != 0,
        run_generation: row.get("run_generation"),
        last_turn_position: row.get("last_turn_position"),
        last_turn_id: row.get("last_turn_id"),
    })
    .collect();
    for state in &place_states {
        revisions.push((
            format!("generation:{}", state.place_id),
            state.run_generation,
        ));
    }
    files.add(
        BackupKind::Observation,
        "observation/states.jsonl",
        &place_states,
    )?;

    let turn_rows = sqlx::query(
        "SELECT t.id AS turn_id,o.place_id,p.position,t.number,t.outcome,t.terminal_result,t.participant_ids
         FROM observation_turn_origins o
         JOIN simulation_turns t ON t.id=o.turn_id
         JOIN observation_turn_positions p ON p.turn_id=o.turn_id
         WHERE o.world_id=?1 AND t.outcome IS NOT NULL
         ORDER BY p.place_id,p.position",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut turns = Vec::with_capacity(turn_rows.len());
    for row in turn_rows {
        let participants_text: String = row.get("participant_ids");
        let participants: Vec<String> =
            serde_json::from_str(&participants_text).map_err(|_| Error::Storage)?;
        let terminal: Option<String> = row.get("terminal_result");
        turns.push(TurnRecord {
            turn_id: row.get("turn_id"),
            place_id: row.get("place_id"),
            position: row.get("position"),
            number: row.get("number"),
            outcome: row.get("outcome"),
            terminal_reason: terminal_reason(terminal.as_deref())?,
            participants,
        });
    }
    files.add(
        BackupKind::Observation,
        "observation/history-turns.jsonl",
        &turns,
    )?;

    let event_rows = sqlx::query(
        "SELECT e.id AS event_id,e.turn_id,e.sequence,e.subject_agent_id,e.kind,e.payload,o.place_id,p.position
         FROM simulation_events e
         JOIN simulation_turns t ON t.id=e.turn_id
         JOIN observation_turn_origins o ON o.turn_id=t.id
         JOIN observation_turn_positions p ON p.turn_id=o.turn_id
         WHERE o.world_id=?1 AND t.outcome IS NOT NULL AND e.visibility='Place'
           AND e.kind IN ('ThemeIntroduced','AgentJoined','AgentLeft','UtterancePublished','SilenceRecorded','ActivityChanged')
         ORDER BY p.place_id,p.position,e.sequence",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut events = Vec::with_capacity(event_rows.len());
    for row in event_rows {
        let kind: String = row.get("kind");
        let payload_text: String = row.get("payload");
        // Same allowlist projection the ordinary engine uses; rejects new shapes.
        crate::memory::snapshot::project("Place", &kind, &payload_text)?;
        let payload: serde_json::Value =
            serde_json::from_str(&payload_text).map_err(|_| Error::Storage)?;
        events.push(PublicEventRecord {
            event_id: row.get("event_id"),
            turn_id: row.get("turn_id"),
            place_id: row.get("place_id"),
            position: row.get("position"),
            sequence: row.get("sequence"),
            kind,
            subject_agent_id: row.get("subject_agent_id"),
            payload,
        });
    }
    files.add(
        BackupKind::Observation,
        "observation/history-events.jsonl",
        &events,
    )?;

    let publication_rows = sqlx::query(
        "SELECT q.sequence,q.kind,q.text,q.subject_agent_id,pp.place_id
         FROM publication_pending q
         JOIN publication_places pp ON pp.sequence=q.sequence
         JOIN places l ON l.id=pp.place_id AND l.world_id=?1
         ORDER BY pp.place_id,q.sequence",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let publications: Vec<PublicationRecord> = publication_rows
        .into_iter()
        .map(|row| PublicationRecord {
            place_id: row.get("place_id"),
            sequence: row.get("sequence"),
            kind: row.get("kind"),
            text: row.get("text"),
            subject_agent_id: row.get("subject_agent_id"),
        })
        .collect();
    files.add(
        BackupKind::Observation,
        "observation/publications.jsonl",
        &publications,
    )?;

    let world_uuid = Uuid::parse_str(&scope.world_id).map_err(|_| Error::Storage)?;
    let mut memory_heads = Vec::new();
    let mut experiences = Vec::new();
    for state in &resident_states {
        let resident_id = Uuid::parse_str(&state.resident_id).map_err(|_| Error::Storage)?;
        let place_id = Uuid::parse_str(&state.place_id).map_err(|_| Error::Storage)?;
        let origin = crate::resident_transfer::ResidentOrigin {
            store_id,
            world_id: world_uuid,
            place_id: Some(place_id),
            resident_id,
        };
        let (head_revision, snapshot) =
            crate::memory::transfer_snapshot::capture_in(tx, &state.resident_id, &origin).await?;
        // Validate the backup snapshot with the committed engine head checks.
        let capacity = match &state.memory_traits {
            Some(traits) => {
                MemoryUnits::new(u64::try_from(traits.long_capacity).map_err(|_| Error::Storage)?)
            }
            None => MemoryUnits::new(u64::MAX / 4),
        };
        snapshot.validate(capacity)?;
        let head_present: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM memory_heads WHERE agent_id=?1)")
                .bind(&state.resident_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        revisions.push((format!("memory:{}", state.resident_id), head_revision));
        memory_heads.push(MemoryHeadRecord {
            resident_id: state.resident_id.clone(),
            head_present,
            head_revision,
            h1_revision: snapshot.revision.clone(),
            h1_selection: snapshot.selection.clone(),
            canonical: snapshot.canonical.clone(),
            compacted_through: snapshot.compacted_through,
            high_water: snapshot.high_water,
            blocks: snapshot
                .blocks
                .iter()
                .map(|block| MemoryBlockRecord {
                    position: block.position,
                    id: block.id.clone(),
                    range_start: block.byte_range.start,
                    range_end: block.byte_range.end,
                    checksum: hex_bytes(&block.checksum),
                    origin: memory_origin(&block.origin),
                    events: block
                        .events
                        .iter()
                        .map(|event| MemoryEventOriginRecord {
                            event_id: event.event_id,
                            sequence: event.sequence,
                            speaker: event.speaker.clone(),
                        })
                        .collect(),
                })
                .collect(),
        });
        for turn in &snapshot.recent {
            experiences.push(ExperienceRecord {
                resident_id: state.resident_id.clone(),
                position: turn.position,
                origin: memory_origin(&turn.origin),
                events: turn
                    .events
                    .iter()
                    .map(|event| ExperienceEventRecord {
                        event_id: event.origin.event_id,
                        sequence: event.origin.sequence,
                        speaker: event.origin.speaker.clone(),
                        visibility: match event.visibility {
                            crate::resident_transfer::Projection::ExperiencedPublic => {
                                ExperienceVisibility::ExperiencedPublic
                            }
                            crate::resident_transfer::Projection::SelfOnly => {
                                ExperienceVisibility::SelfOnly
                            }
                        },
                        text: event.text.clone(),
                    })
                    .collect(),
            });
        }
    }
    files.add(
        BackupKind::ResidentMemory,
        "memory/heads.jsonl",
        &memory_heads,
    )?;
    files.add(
        BackupKind::ResidentMemory,
        "memory/experiences.jsonl",
        &experiences,
    )?;

    let settings: Option<(i64, String, Option<i64>, String, String, String)> = sqlx::query_as(
        "SELECT revision,mode,capacity,cycle,timezone,current_period FROM world_token_settings WHERE world_id=?1",
    )
    .bind(&scope.world_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let mut accounting_settings = Vec::new();
    if let Some((revision, mode, capacity, cycle, timezone, current_period)) = &settings {
        revisions.push((format!("settings:{}", scope.world_id), *revision));
        accounting_settings.push(AccountingSettingsRecord {
            world_id: scope.world_id.clone(),
            revision: *revision,
            mode: mode.clone(),
            capacity: *capacity,
            cycle: cycle.clone(),
            timezone: timezone.clone(),
            current_period_id: current_period.clone(),
        });
    }
    files.add(
        BackupKind::ReferenceAccounting,
        "accounting/settings.jsonl",
        &accounting_settings,
    )?;

    let period_rows = sqlx::query(
        "SELECT id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,revision
         FROM world_token_periods WHERE world_id=?1 ORDER BY starts_ms,id",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut periods = Vec::with_capacity(period_rows.len());
    let mut period_starts = BTreeMap::new();
    for row in period_rows {
        let id: String = row.get("id");
        let starts_ms: i64 = row.get("starts_ms");
        let revision: i64 = row.get("revision");
        revisions.push((format!("period:{id}"), revision));
        period_starts.insert(id.clone(), starts_ms);
        periods.push((
            AccountingPeriodRecord {
                period_id: id.clone(),
                world_id: scope.world_id.clone(),
                starts_ms,
                ends_ms: row.get("ends_ms"),
                cycle: row.get("cycle"),
                timezone: row.get("timezone"),
                capacity: row.get("capacity"),
                consumed: row.get("consumed"),
                revision,
                series_complete: false,
            },
            id,
        ));
    }
    let settlement_rows = sqlx::query(
        "SELECT st.period_id,st.period_revision,st.execution_id,st.usage_revision,st.settled_ms,st.delta
         FROM resource_world_settlement_times st
         JOIN world_token_periods p ON p.id=st.period_id AND p.world_id=?1
         ORDER BY p.starts_ms,st.period_id,st.period_revision",
    )
    .bind(&scope.world_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut settlements = Vec::with_capacity(settlement_rows.len());
    let mut by_period: BTreeMap<String, Vec<(i64, i64, Option<i64>, i64)>> = BTreeMap::new();
    for row in settlement_rows {
        let period_id: String = row.get("period_id");
        let record = SettlementRecord {
            period_id: period_id.clone(),
            period_revision: row.get("period_revision"),
            execution_id: row.get("execution_id"),
            usage_revision: row.get("usage_revision"),
            settled_ms: row.get("settled_ms"),
            delta: row.get("delta"),
        };
        by_period.entry(period_id).or_default().push((
            record.period_revision,
            record.usage_revision,
            record.settled_ms,
            record.delta,
        ));
        settlements.push(record);
    }
    let mut period_records = Vec::with_capacity(periods.len());
    for (mut period, id) in periods {
        let series = by_period.remove(&id).unwrap_or_default();
        let sum: i128 = series
            .iter()
            .map(|(_, _, _, delta)| i128::from(*delta))
            .sum();
        // Recorded deltas must agree with the confirmed period total. Older
        // data with missing timestamps stays explicit as an incomplete series.
        if !series.is_empty() && sum != i128::from(period.consumed) {
            return Err(Error::Conflict);
        }
        if series.is_empty() && period.consumed != 0 {
            // Legacy periods may only know the total.
            period.series_complete = false;
        } else {
            let mut all_timed = !series.is_empty() || period.consumed == 0;
            let mut previous: Option<i64> = None;
            let mut previous_revision = 1i64;
            for (revision, _, time, _) in &series {
                if *revision <= previous_revision {
                    return Err(Error::Conflict);
                }
                previous_revision = *revision;
                let Some(time) = time else {
                    all_timed = false;
                    continue;
                };
                if let Some(prior) = previous {
                    if *time < prior {
                        return Err(Error::Conflict);
                    }
                }
                if let Some(starts) = period_starts.get(&period.period_id) {
                    if *time < *starts {
                        return Err(Error::Conflict);
                    }
                }
                previous = Some(*time);
            }
            period.series_complete = all_timed && sum == i128::from(period.consumed);
        }
        period_records.push(period);
    }
    files.add(
        BackupKind::ReferenceAccounting,
        "accounting/periods.jsonl",
        &period_records,
    )?;
    files.add(
        BackupKind::ReferenceAccounting,
        "accounting/settlements.jsonl",
        &settlements,
    )?;

    Ok(Snapshot {
        files,
        revisions,
        world_name: world.name,
        place_names,
        resident_names,
        period_count: period_records.len(),
    })
}

impl Generation2Store {
    /// 対象世界の停止境界を検証し、一つの読取スナップショットから
    /// 型付き論理レコードを捕捉して論理コンテナを組み立てる。
    /// ファイル選択や書込みは行わず、元の停止・選択・在席を変更しない。
    pub(crate) async fn capture_observation_backup(
        &self,
        scope: &Scope,
        package_id: Uuid,
        committed_at: &str,
    ) -> Result<Capture, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        check_boundary_in(&mut tx, scope).await?;
        let source: String =
            sqlx::query_scalar("SELECT id FROM resource_store_identity WHERE singleton=1")
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let store_id = Uuid::parse_str(&source).map_err(|_| Error::Storage)?;
        let snapshot = capture_snapshot_in(&mut tx, scope, store_id).await?;
        tx.commit().await.map_err(storage)?;
        let Snapshot {
            files,
            revisions,
            world_name,
            place_names,
            resident_names,
            period_count,
        } = snapshot;
        let digest = files.digest();
        let borrowed: Vec<(BackupKind, &str, &[u8])> = files
            .files
            .iter()
            .map(|(kind, path, body)| (*kind, *path, body.as_slice()))
            .collect();
        let manifest = observation_backup::manifest_for(
            &package_id.to_string(),
            &source,
            committed_at,
            &borrowed,
        )?;
        let payloads: BTreeMap<String, Vec<u8>> = files
            .files
            .iter()
            .map(|(_, path, body)| ((*path).to_owned(), body.clone()))
            .collect();
        let bytes = observation_backup::build_backup(&manifest, &payloads)?;
        Ok(Capture {
            bytes,
            digest,
            revisions,
            preview: Preview {
                package_id: package_id.to_string(),
                committed_at: committed_at.to_owned(),
                world_name,
                place_names,
                resident_names,
                period_count,
            },
        })
    }
}

#[cfg(test)]
mod tests;
