//! Issue #258 第2段階: 観察状態バックアップの受入（冪等照合・受入 receipt・復元本体）。
//!
//! 設計は `docs/design/OBSERVATION_BACKUP.md` を参照する。検証済みの
//! 論理コンテナの manifest から照合値を作り、受入済みアーカイブを照合して
//! 既存 receipt を返すか、停止境界を再確認したうえで単一トランザクションで
//! 世界・場・住人・履歴・記憶・参考会計を新しい世界へ復元する。
//! 受入の入口（Native・IPC・UI）もこの責務に含めない。

use super::*;
use super::observation_backup_capture::{
    AccountingPeriodRecord, AccountingSettingsRecord, ExperienceRecord, ExperienceVisibility,
    MemoryHeadRecord, PlaceRecord, PlaceStateRecord, PublicEventRecord, PublicationRecord,
    ResidentDefinitionRecord, ResidentStateRecord, RetiredSpeakerRecord, SettlementRecord,
    TurnRecord, WorldRecord,
};
use crate::observation_backup::{BackupKind, BackupManifest};
use crate::resident_transfer::{
    EventOrigin, ExperienceOrigin, ExperienceTurn, H1Snapshot, ProjectedEvent, Projection,
    RetainedBlock,
};
use mederium_domain::memory::MemoryUnits;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, Transaction};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

/// 受入済みアーカイブの receipt。識別子と照合値だけを保持し、本文を含まない。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Receipt {
    pub package_id: String,
    pub world_id: String,
    pub selected_place_id: String,
    pub world_name: Option<String>,
    pub deleted: bool,
}

/// 受入開始時の冪等判定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PriorAcceptance {
    /// 未受入。受入本体へ進める。
    New,
    /// 受入済み。既存 receipt をそのまま返す。
    Existing(Receipt),
}

/// 検証済み manifest の論理内容の指紋。
/// manifest の正準 JSON（packageId・source・committedAt・宣言順のファイル一覧と
/// 各ファイルの bytes・records・sha256）を SHA-256 で束ねる。
pub(crate) fn fingerprint(manifest: &BackupManifest) -> Result<String, Error> {
    let bytes = serde_json::to_vec(manifest).map_err(|_| Error::InvalidInput)?;
    let digest = Sha256::digest(&bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    use std::fmt::Write as _;
    for byte in digest {
        write!(text, "{byte:02x}").map_err(|_| Error::InvariantViolation)?;
    }
    Ok(text)
}

impl Generation2Store {
    /// 操作と検証済み manifest の組で受入状態を照合する。
    /// 同じ操作の再送、再起動、同一ファイルの再取込では既存 receipt を返す。
    /// 同じ package ID で元ストアか内容指紋が違う場合は競合として拒否する。
    pub(crate) async fn observation_backup_prior_acceptance(
        &self,
        operation: Uuid,
        manifest: &BackupManifest,
    ) -> Result<PriorAcceptance, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let decision = observation_backup_prior_acceptance_in(&mut tx, operation, manifest).await?;
        tx.commit().await.map_err(storage)?;
        Ok(decision)
    }
}

/// 受入を開始できる停止境界と確認済みスコープを再照合する。
/// 受入本体の書込みトランザクション内では同じ検査をこの関数で行う。
pub(crate) async fn check_acceptance_boundary(
    tx: &mut Transaction<'_, Sqlite>,
    scope: Option<&world_set_storage::Scope>,
) -> Result<(), Error> {
    world_set_storage::check_boundary(tx, scope).await
}

impl Generation2Store {
    /// 操作 ID だけで既存 receipt を引く。応答喪失後の再送で使う。
    pub(crate) async fn observation_backup_operation_receipt(
        &self,
        operation: Uuid,
    ) -> Result<Option<Receipt>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let found = receipt(&mut tx, &operation.to_string()).await?;
        tx.commit().await.map_err(storage)?;
        Ok(found)
    }

    /// 復元先に同名の世界（退役を除く）が既にあるかを確認する。
    pub(crate) async fn observation_backup_same_world_name(
        &self,
        name: &str,
    ) -> Result<bool, Error> {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM worlds w WHERE w.data->>'name'=? AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id))",
        )
        .bind(name)
        .fetch_one(&self.resources().pool)
        .await
        .map_err(storage)
    }

    /// 受入（プレビュー以降・確定前）に停止境界と確認済みスコープが保たれているかを確認する。
    /// 受入先の全体 checkpoint が Stopped・run_intent=0 で、未確定ターンと Accepted な
    /// 管理コマンドが無く、選択中世界の版が確認済みスコープと一致するときだけ通る。
    pub(crate) async fn observation_backup_acceptance_boundary(
        &self,
        scope: Option<&world_set_storage::Scope>,
    ) -> Result<(), Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        check_acceptance_boundary(&mut tx, scope).await?;
        tx.commit().await.map_err(storage)?;
        Ok(())
    }
}

async fn observation_backup_prior_acceptance_in(
    tx: &mut Transaction<'_, Sqlite>,
    operation: Uuid,
    manifest: &BackupManifest,
) -> Result<PriorAcceptance, Error> {
    let fingerprint = fingerprint(manifest)?;
    let operation_id = operation.to_string();

    // 同じ操作の再送: package ID・元ストア・内容指紋が前回と一致するときだけ既存 receipt を返す。
    let by_operation: Option<(String, String, String)> = sqlx::query_as(
        "SELECT package_id,source,fingerprint FROM observation_backup_receipts WHERE operation_id=?",
    )
    .bind(&operation_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some((package_id, source, stored)) = by_operation {
        if package_id != manifest.package_id || source != manifest.source || stored != fingerprint {
            return Err(Error::Conflict);
        }
        return Ok(PriorAcceptance::Existing(
            receipt(tx, &operation_id)
                .await?
                .ok_or(Error::InvariantViolation)?,
        ));
    }

    // 初回受入の再取込: 同じ package ID の受入が既にあれば、元ストアと内容指紋を照合する。
    let by_package: Option<(String, String, String)> = sqlx::query_as(
        "SELECT operation_id,source,fingerprint FROM observation_backup_receipts WHERE package_id=?",
    )
    .bind(&manifest.package_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some((existing_operation, source, stored)) = by_package {
        if source != manifest.source || stored != fingerprint {
            return Err(Error::Conflict);
        }
        return Ok(PriorAcceptance::Existing(
            receipt(tx, &existing_operation)
                .await?
                .ok_or(Error::InvariantViolation)?,
        ));
    }

    Ok(PriorAcceptance::New)
}

async fn receipt(
    tx: &mut Transaction<'_, Sqlite>,
    operation: &str,
) -> Result<Option<Receipt>, Error> {
    let row: Option<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT r.package_id,r.world_id,r.selected_place_id,w.data->>'name'
         FROM observation_backup_receipts r LEFT JOIN worlds w ON w.id=r.world_id
         WHERE r.operation_id=?",
    )
    .bind(operation)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(row.map(
        |(package_id, world_id, selected_place_id, world_name)| Receipt {
            package_id,
            world_id,
            selected_place_id,
            deleted: world_name.is_none(),
            world_name,
        },
    ))
}

/// 捕捉した確定ターンを、復元先の新しい世界・場・住人 ID に対応付けて書き込む。
/// 元の `number` 順（観察順序）を保ち、新しいローカル `number` を割り当てる。
/// 場内 `position` は既存の最大位置から連番になることを検証し、snapshot には
/// 観察元の復元に必要な `worldId` と `placeId` だけを保存する。
pub(crate) async fn restore_turns_in(
    tx: &mut Transaction<'_, Sqlite>,
    turns: &[TurnRecord],
    world_id: &str,
    places: &HashMap<String, String>,
    people: &HashMap<String, String>,
    mut new_id: impl FnMut() -> Uuid,
) -> Result<HashMap<String, String>, Error> {
    let mut ordered: Vec<&TurnRecord> = turns.iter().collect();
    ordered.sort_by_key(|turn| turn.number);

    let mut seen_turn_ids: HashSet<&str> = HashSet::new();
    let mut seen_numbers: HashSet<i64> = HashSet::new();
    let mut next_position: HashMap<&str, i64> = HashMap::new();
    for turn in &ordered {
        if turn.turn_id.is_empty()
            || turn.number <= 0
            || !seen_turn_ids.insert(turn.turn_id.as_str())
            || !seen_numbers.insert(turn.number)
        {
            return Err(Error::Conflict);
        }
        let Some(place_id) = places.get(&turn.place_id) else {
            return Err(Error::Conflict);
        };
        let expected = match next_position.get(turn.place_id.as_str()) {
            Some(position) => *position,
            None => {
                let first: i64 = sqlx::query_scalar(
                    "SELECT COALESCE((SELECT max(position) FROM observation_turn_positions WHERE place_id=?),0)+1",
                )
                .bind(place_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
                next_position.insert(turn.place_id.as_str(), first);
                first
            }
        };
        if turn.position != expected {
            return Err(Error::Conflict);
        }
        next_position.insert(turn.place_id.as_str(), expected + 1);
        if !matches!(
            turn.outcome.as_str(),
            "spoken" | "silent" | "failed" | "interrupted"
        ) {
            return Err(Error::Conflict);
        }
        for participant in &turn.participants {
            if !people.contains_key(participant) {
                return Err(Error::Conflict);
            }
        }
    }

    let base: i64 = sqlx::query_scalar("SELECT COALESCE(max(number),0) FROM simulation_turns")
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let mut ids = HashMap::new();
    for (index, turn) in ordered.iter().enumerate() {
        let step = i64::try_from(index).map_err(|_| Error::Overflow)? + 1;
        let new_turn_id = new_id().to_string();
        let new_number = base.checked_add(step).ok_or(Error::Overflow)?;
        let place_id = places.get(&turn.place_id).ok_or(Error::Conflict)?;
        let snapshot = serde_json::json!({
            "worldId": world_id,
            "placeId": place_id,
        })
        .to_string();
        let participants = turn
            .participants
            .iter()
            .map(|participant| people.get(participant).cloned().ok_or(Error::Conflict))
            .collect::<Result<Vec<_>, _>>()?;
        let terminal_result = match &turn.terminal_reason {
            Some(reason) => serde_json::json!({
                "outcome": turn.outcome,
                "reason": reason,
            }),
            None => serde_json::json!({"outcome": turn.outcome}),
        }
        .to_string();
        sqlx::query(
            "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome,terminal_result) VALUES(?,?,?,?,?,?)",
        )
        .bind(&new_turn_id)
        .bind(new_number)
        .bind(&snapshot)
        .bind(serde_json::to_string(&participants).map_err(|_| Error::Storage)?)
        .bind(&turn.outcome)
        .bind(&terminal_result)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        ids.insert(turn.turn_id.clone(), new_turn_id);
    }
    Ok(ids)
}

/// 場の停止状態・運転世代・最終確定位置を復元する。
/// 開いたことのある場は一時停止、未開始の場は停止とし、全場の run_intent を 0 にする。
/// 最後の確定位置とターン ID は復元済みのターン位置と一致することを検証する。
pub(crate) async fn restore_place_states_in(
    tx: &mut Transaction<'_, Sqlite>,
    states: &[PlaceStateRecord],
    places: &HashMap<String, String>,
    turn_ids: &HashMap<String, String>,
) -> Result<(), Error> {
    let mut seen: HashSet<&str> = HashSet::new();
    for state in states {
        if state.place_id.is_empty()
            || !places.contains_key(&state.place_id)
            || !seen.insert(state.place_id.as_str())
            || !matches!(state.lifecycle.as_str(), "Stopped" | "Paused")
            || state.run_intent
            || state.run_generation < 0
            || state.last_turn_position < 0
        {
            return Err(Error::Conflict);
        }
        if let Some(last_turn_id) = &state.last_turn_id {
            if !turn_ids.contains_key(last_turn_id) {
                return Err(Error::Conflict);
            }
        }
    }
    if seen.len() != places.len() {
        return Err(Error::Conflict);
    }

    for state in states {
        let place_id = places.get(&state.place_id).ok_or(Error::Conflict)?;
        let last_position: i64 = sqlx::query_scalar(
            "SELECT COALESCE((SELECT max(position) FROM observation_turn_positions WHERE place_id=?),0)",
        )
        .bind(place_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if last_position != state.last_turn_position {
            return Err(Error::Conflict);
        }
        let actual_last: Option<String> = sqlx::query_scalar(
            "SELECT turn_id FROM observation_turn_positions WHERE place_id=? ORDER BY position DESC LIMIT 1",
        )
        .bind(place_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let expected_last = match &state.last_turn_id {
            Some(old) => Some(turn_ids.get(old).cloned().ok_or(Error::Conflict)?),
            None => None,
        };
        if actual_last != expected_last {
            return Err(Error::Conflict);
        }
    }

    for state in states {
        let place_id = places.get(&state.place_id).ok_or(Error::Conflict)?;
        sqlx::query(
            "INSERT INTO observation_runtime_details(place_id,run_generation,stop_reason,recovery_turn_id) VALUES(?,?,NULL,NULL)",
        )
        .bind(place_id)
        .bind(state.run_generation)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        let lifecycle = if state.opened_once { "Paused" } else { "Stopped" };
        let changed = sqlx::query(
            "UPDATE place_checkpoints SET lifecycle=?,run_intent=0,opened_once=? WHERE place_id=?",
        )
        .bind(lifecycle)
        .bind(i64::from(state.opened_once))
        .bind(place_id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?
        .rows_affected();
        if changed != 1 {
            return Err(Error::InvariantViolation);
        }
    }
    Ok(())
}

/// 住人の在席・配置・現在行動・資源状態・評価・記憶特性・元気を復元する。
/// 評価や記憶特性には受入 receipt に結び付く profile origin を作り、元の実行を模造しない。
pub(crate) async fn restore_resident_states_in(
    tx: &mut Transaction<'_, Sqlite>,
    states: &[ResidentStateRecord],
    residents: &HashMap<String, String>,
    places: &HashMap<String, String>,
    turn_ids: &HashMap<String, String>,
    world_id: &str,
    operation: Uuid,
) -> Result<(), Error> {
    if states.len() != residents.len() {
        return Err(Error::Conflict);
    }

    let mut seen: HashSet<&str> = HashSet::new();
    for state in states {
        if state.resident_id.is_empty()
            || !residents.contains_key(&state.resident_id)
            || !places.contains_key(&state.place_id)
            || !seen.insert(state.resident_id.as_str())
            || state.membership_revision <= 0
            || state.resource_revision <= 0
            || !matches!(state.resource_state.as_str(), "Pending" | "Assessed")
        {
            return Err(Error::Conflict);
        }
        if let Some(activity) = &state.activity {
            if !turn_ids.contains_key(&activity.turn_id)
                || !matches!(activity.kind.as_str(), "NORMAL" | "REST" | "MAINTENANCE")
                || activity.text.is_empty()
                || activity.text.chars().count() > 64
                || activity.text.len() > 256
            {
                return Err(Error::Conflict);
            }
        }
        if let Some(stamina) = &state.stamina {
            if !(1..=5).contains(&stamina.level)
                || stamina.capacity <= 0
                || stamina.policy_version != 1
            {
                return Err(Error::Conflict);
            }
        }
        if let Some(energy) = &state.energy {
            let Some(stamina) = &state.stamina else {
                return Err(Error::Conflict);
            };
            if energy.capacity != stamina.capacity
                || energy.held != 0
                || energy.revision <= 0
                || energy.raw > energy.capacity
            {
                return Err(Error::Conflict);
            }
        }
        if let Some(traits) = &state.memory_traits {
            if traits.revision <= 0
                || traits.short_capacity <= 0
                || traits.long_capacity <= 0
                || traits.table_version.is_empty()
            {
                return Err(Error::Conflict);
            }
            match traits.origin.as_str() {
                "Provisional" => {
                    if traits.short_level.is_some()
                        || traits.long_level.is_some()
                        || traits.short_basis.is_some()
                        || traits.long_basis.is_some()
                        || traits.soul_hash.is_some()
                        || traits.evaluation_version.is_some()
                    {
                        return Err(Error::Conflict);
                    }
                }
                "Assessed" => {
                    let (
                        Some(short_level),
                        Some(long_level),
                        Some(short_basis),
                        Some(long_basis),
                        Some(soul_hash),
                        Some(_evaluation_version),
                    ) = (
                        traits.short_level,
                        traits.long_level,
                        traits.short_basis.as_deref(),
                        traits.long_basis.as_deref(),
                        traits.soul_hash.as_deref(),
                        traits.evaluation_version.as_deref(),
                    )
                    else {
                        return Err(Error::Conflict);
                    };
                    if !(1..=5).contains(&short_level)
                        || !(1..=5).contains(&long_level)
                        || !matches!(
                            short_basis,
                            "Supported" | "InsufficientEvidence" | "Indeterminate"
                        )
                        || !matches!(
                            long_basis,
                            "Supported" | "InsufficientEvidence" | "Indeterminate"
                        )
                        || (short_basis != "Supported" && short_level != 3)
                        || (long_basis != "Supported" && long_level != 3)
                        || soul_hash.len() != 64
                        || !soul_hash
                            .bytes()
                            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
                    {
                        return Err(Error::Conflict);
                    }
                    let agent_id = residents
                        .get(&state.resident_id)
                        .ok_or(Error::Conflict)?;
                    let actual: String = sqlx::query_scalar(
                        "SELECT soul_sha256 FROM resource_residents WHERE agent_id=? AND world_id=?",
                    )
                    .bind(agent_id)
                    .bind(world_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(storage)?;
                    if soul_hash != actual.as_str() {
                        return Err(Error::Conflict);
                    }
                }
                _ => return Err(Error::Conflict),
            }
        }
    }
    if seen.len() != residents.len() {
        return Err(Error::Conflict);
    }

    let operation_id = operation.to_string();
    for state in states {
        let agent_id = residents
            .get(&state.resident_id)
            .ok_or(Error::Conflict)?;
        let place_id = places.get(&state.place_id).ok_or(Error::Conflict)?;

        let changed = sqlx::query(
            "UPDATE memberships SET present=?,revision=? WHERE agent_id=?",
        )
        .bind(i64::from(state.membership_present))
        .bind(state.membership_revision)
        .bind(agent_id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?
        .rows_affected();
        if changed != 1 {
            return Err(Error::InvariantViolation);
        }

        let changed = sqlx::query("UPDATE resident_placements SET place_id=? WHERE agent_id=?")
            .bind(place_id)
            .bind(agent_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?
            .rows_affected();
        if changed != 1 {
            return Err(Error::InvariantViolation);
        }

        if let Some(activity) = &state.activity {
            let turn_id = turn_ids
                .get(&activity.turn_id)
                .ok_or(Error::Conflict)?;
            sqlx::query(
                "INSERT INTO current_activities(agent_id,text,turn_id) VALUES(?,?,?)",
            )
            .bind(agent_id)
            .bind(&activity.text)
            .bind(turn_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
            sqlx::query(
                "INSERT INTO current_activity_kinds(agent_id,kind,turn_id) VALUES(?,?,?)",
            )
            .bind(agent_id)
            .bind(&activity.kind)
            .bind(turn_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }

        let stamina_assessed = state.stamina.is_some();
        let traits_assessed = state
            .memory_traits
            .as_ref()
            .is_some_and(|traits| traits.origin == "Assessed");
        if stamina_assessed || traits_assessed {
            let soul_hash: String = sqlx::query_scalar(
                "SELECT soul_sha256 FROM resource_residents WHERE agent_id=? AND world_id=?",
            )
            .bind(agent_id)
            .bind(world_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
            sqlx::query(
                "INSERT INTO observation_backup_profile_origins(agent_id,operation_id,world_id,soul_sha256,stamina_assessed,traits_assessed) VALUES(?,?,?,?,?,?)",
            )
            .bind(agent_id)
            .bind(&operation_id)
            .bind(world_id)
            .bind(&soul_hash)
            .bind(i64::from(stamina_assessed))
            .bind(i64::from(traits_assessed))
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }

        if let Some(stamina) = &state.stamina {
            sqlx::query(
                "INSERT INTO resident_assessments(agent_id,execution_id,stamina_level,capacity,policy_version,reason) VALUES(?,NULL,?,?,?,NULL)",
            )
            .bind(agent_id)
            .bind(i64::from(stamina.level))
            .bind(stamina.capacity)
            .bind(i64::from(stamina.policy_version))
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }

        if let Some(energy) = &state.energy {
            sqlx::query(
                "INSERT INTO resident_energy(agent_id,capacity,raw,held,revision) VALUES(?,?,?,?,?)",
            )
            .bind(agent_id)
            .bind(energy.capacity)
            .bind(energy.raw)
            .bind(energy.held)
            .bind(energy.revision)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }

        if let Some(traits) = &state.memory_traits {
            sqlx::query(
                "INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,short_level,long_level,short_basis,long_basis,soul_hash,evaluation_version,table_version,execution_id) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,NULL)",
            )
            .bind(agent_id)
            .bind(traits.revision)
            .bind(&traits.origin)
            .bind(traits.short_capacity)
            .bind(traits.long_capacity)
            .bind(traits.short_level.map(i64::from))
            .bind(traits.long_level.map(i64::from))
            .bind(traits.short_basis.as_deref())
            .bind(traits.long_basis.as_deref())
            .bind(traits.soul_hash.as_deref())
            .bind(traits.evaluation_version.as_deref())
            .bind(&traits.table_version)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }

        let changed = sqlx::query(
            "UPDATE resource_residents SET state=?,revision=? WHERE agent_id=? AND world_id=?",
        )
        .bind(&state.resource_state)
        .bind(state.resource_revision)
        .bind(agent_id)
        .bind(world_id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?
        .rows_affected();
        if changed != 1 {
            return Err(Error::InvariantViolation);
        }
    }
    Ok(())
}

/// 捕捉した住人記憶（H1ヘッド要約・memory ブロック・最近の経験・カーソル）を復元する。
/// 捕捉した `H1Snapshot` は住人転送の記憶と同じ形で保存し（`remembered_in` が読む）、
/// 経験は `portable:` 行として既存の記憶・経験経路から見える。`memory_heads` は
/// 捕捉した `head_present` のときだけ作り、`revision` には捕捉した `head_revision` を入れる。
pub(crate) async fn restore_resident_memory_in(
    tx: &mut Transaction<'_, Sqlite>,
    heads: &[MemoryHeadRecord],
    experiences: &[ExperienceRecord],
    residents: &HashMap<String, String>,
    world_id: &str,
    operation: Uuid,
) -> Result<(), Error> {
    if heads.len() != residents.len() {
        return Err(Error::Conflict);
    }
    let mut seen_residents: HashSet<&str> = HashSet::new();
    for head in heads {
        if head.resident_id.is_empty()
            || !residents.contains_key(&head.resident_id)
            || !seen_residents.insert(head.resident_id.as_str())
            || head.head_revision < 0
        {
            return Err(Error::Conflict);
        }
    }
    if seen_residents.len() != residents.len() {
        return Err(Error::Conflict);
    }
    let mut grouped: HashMap<&str, Vec<&ExperienceRecord>> = HashMap::new();
    for experience in experiences {
        if !seen_residents.contains(experience.resident_id.as_str()) {
            return Err(Error::Conflict);
        }
        grouped
            .entry(experience.resident_id.as_str())
            .or_default()
            .push(experience);
    }

    let operation_id = operation.to_string();
    for head in heads {
        let agent_id = residents
            .get(&head.resident_id)
            .ok_or(Error::Conflict)?
            .clone();
        if !head.head_present
            && (head.head_revision != 0
                || head.compacted_through != 0
                || !head.canonical.is_empty()
                || !head.blocks.is_empty())
        {
            return Err(Error::Conflict);
        }
        let mut blocks = Vec::with_capacity(head.blocks.len());
        for block in &head.blocks {
            blocks.push(RetainedBlock {
                position: block.position,
                id: block.id.clone(),
                byte_range: block.range_start..block.range_end,
                checksum: decode_checksum(&block.checksum)?,
                origin: ExperienceOrigin {
                    store_id: block.origin.store_id,
                    world_id: block.origin.world_id,
                    place_id: block.origin.place_id,
                    resident_id: block.origin.resident_id,
                    turn_id: block.origin.turn_id,
                },
                events: block
                    .events
                    .iter()
                    .map(|event| EventOrigin {
                        event_id: event.event_id,
                        sequence: event.sequence,
                        speaker: event.speaker.clone(),
                    })
                    .collect(),
            });
        }
        let mut recent_records: Vec<&ExperienceRecord> = grouped
            .get(head.resident_id.as_str())
            .cloned()
            .unwrap_or_default();
        recent_records.sort_by_key(|experience| experience.position);
        let recent = recent_records
            .into_iter()
            .map(|experience| ExperienceTurn {
                position: experience.position,
                origin: ExperienceOrigin {
                    store_id: experience.origin.store_id,
                    world_id: experience.origin.world_id,
                    place_id: experience.origin.place_id,
                    resident_id: experience.origin.resident_id,
                    turn_id: experience.origin.turn_id,
                },
                events: experience
                    .events
                    .iter()
                    .map(|event| ProjectedEvent {
                        origin: EventOrigin {
                            event_id: event.event_id,
                            sequence: event.sequence,
                            speaker: event.speaker.clone(),
                        },
                        visibility: match event.visibility {
                            ExperienceVisibility::ExperiencedPublic => {
                                Projection::ExperiencedPublic
                            }
                            ExperienceVisibility::SelfOnly => Projection::SelfOnly,
                        },
                        text: event.text.clone(),
                    })
                    .collect(),
            })
            .collect();
        let snapshot = H1Snapshot {
            revision: head.h1_revision.clone(),
            selection: head.h1_selection.clone(),
            canonical: head.canonical.clone(),
            blocks,
            compacted_through: head.compacted_through,
            high_water: head.high_water,
            recent,
        };
        let long_capacity: Option<i64> = sqlx::query_scalar(
            "SELECT long_capacity FROM resident_memory_traits WHERE agent_id=?",
        )
        .bind(&agent_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        let long_capacity = match long_capacity {
            Some(value) => MemoryUnits::new(u64::try_from(value).map_err(|_| Error::Conflict)?),
            None => MemoryUnits::new(u64::MAX / 4),
        };
        snapshot
            .validate(long_capacity)
            .map_err(|_| Error::Conflict)?;
        let memory_snapshot = serde_json::to_string(&snapshot).map_err(|_| Error::Storage)?;
        sqlx::query(
            "INSERT INTO observation_backup_remembered_memory(agent_id,operation_id,world_id,memory_snapshot) VALUES(?,?,?,?)",
        )
        .bind(&agent_id)
        .bind(&operation_id)
        .bind(world_id)
        .bind(&memory_snapshot)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        sqlx::query("INSERT INTO resident_memory_cursors(agent_id,high_water) VALUES(?,?)")
            .bind(&agent_id)
            .bind(head.high_water)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        if head.head_present {
            sqlx::query(
                "INSERT INTO memory_heads(agent_id,revision,summary_source_id,compacted_through) VALUES(?,?,NULL,?)",
            )
            .bind(&agent_id)
            .bind(head.head_revision)
            .bind(head.compacted_through)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }
    }
    Ok(())
}

/// 捕捉した参考会計（期間・確定合計・出典付き差分）を、復元世界が所有する
/// 読取専用の参考履歴として保存する。現行予算・予約・精算・明細・CSV・復旧の
/// 入力にはしない。期間 ID は新しいローカル ID を割り当て、元の期間 ID は
/// 出典としてだけ保持する。
pub(crate) async fn restore_reference_accounting_in(
    tx: &mut Transaction<'_, Sqlite>,
    settings: &[AccountingSettingsRecord],
    periods: &[AccountingPeriodRecord],
    settlements: &[SettlementRecord],
    world_id: &str,
    operation: Uuid,
    mut new_id: impl FnMut() -> Uuid,
) -> Result<(), Error> {
    if settings.len() > 1 {
        return Err(Error::Conflict);
    }
    let operation_id = operation.to_string();
    let receipt_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM observation_backup_receipts WHERE operation_id=? AND world_id=?)",
    )
    .bind(&operation_id)
    .bind(world_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !receipt_exists {
        return Err(Error::Conflict);
    }
    let Some(setting) = settings.first() else {
        if periods.is_empty() && settlements.is_empty() {
            return Ok(());
        }
        return Err(Error::Conflict);
    };
    if setting.revision <= 0
        || !matches!(setting.mode.as_str(), "Capped" | "Uncapped")
        || !matches!(setting.cycle.as_str(), "Daily" | "Monthly" | "Manual")
        || setting.timezone.is_empty()
        || setting.current_period_id.is_empty()
        || (setting.mode == "Capped") != setting.capacity.is_some()
        || setting.capacity.is_some_and(|capacity| capacity <= 0)
    {
        return Err(Error::Conflict);
    }

    let mut by_source: HashMap<&str, &AccountingPeriodRecord> = HashMap::new();
    let mut starts: HashSet<i64> = HashSet::new();
    for period in periods {
        if period.period_id.is_empty()
            || period.world_id != setting.world_id
            || !matches!(period.cycle.as_str(), "Daily" | "Monthly" | "Manual")
            || period.timezone.is_empty()
            || period.consumed < 0
            || period.revision <= 0
            || period.capacity.is_some_and(|capacity| capacity <= 0)
            || !starts.insert(period.starts_ms)
            || by_source
                .insert(period.period_id.as_str(), period)
                .is_some()
            || (period.cycle == "Manual") != period.ends_ms.is_none()
            || period.ends_ms.is_some_and(|ends| ends <= period.starts_ms)
        {
            return Err(Error::Conflict);
        }
    }
    if !by_source.contains_key(setting.current_period_id.as_str()) {
        return Err(Error::Conflict);
    }

    let mut per_period: HashMap<&str, Vec<&SettlementRecord>> = HashMap::new();
    let mut seen_settlements: HashSet<(String, i64)> = HashSet::new();
    let mut seen_revisions: HashSet<(&str, i64)> = HashSet::new();
    for settlement in settlements {
        let Some(period) = by_source.get(settlement.period_id.as_str()) else {
            return Err(Error::Conflict);
        };
        if settlement.period_revision <= 1
            || settlement.period_revision > period.revision
            || settlement.usage_revision <= 0
            || settlement.execution_id.is_empty()
            || settlement.execution_id.len() > 128
            || settlement.settled_ms.is_some_and(|time| time < period.starts_ms)
            || !seen_settlements
                .insert((settlement.execution_id.clone(), settlement.usage_revision))
            || !seen_revisions.insert((settlement.period_id.as_str(), settlement.period_revision))
        {
            return Err(Error::Conflict);
        }
        per_period
            .entry(settlement.period_id.as_str())
            .or_default()
            .push(settlement);
    }

    for period in periods {
        let mut ordered: Vec<&SettlementRecord> = per_period
            .get(period.period_id.as_str())
            .cloned()
            .unwrap_or_default();
        ordered.sort_by_key(|settlement| settlement.period_revision);
        let mut previous_revision = 1i64;
        let mut total: i128 = 0;
        let mut all_timed = true;
        let mut previous_time: Option<i64> = None;
        for settlement in &ordered {
            if settlement.period_revision <= previous_revision {
                return Err(Error::Conflict);
            }
            previous_revision = settlement.period_revision;
            total = total
                .checked_add(i128::from(settlement.delta))
                .ok_or(Error::Overflow)?;
            match settlement.settled_ms {
                Some(time) => {
                    if previous_time.is_some_and(|prior| time < prior) {
                        return Err(Error::Conflict);
                    }
                    previous_time = Some(time);
                }
                None => all_timed = false,
            }
        }
        if !ordered.is_empty() && total != i128::from(period.consumed) {
            return Err(Error::Conflict);
        }
        if ordered.is_empty() && period.consumed != 0 {
            if period.series_complete {
                return Err(Error::Conflict);
            }
        } else if period.series_complete {
            if !all_timed {
                return Err(Error::Conflict);
            }
            let mut running: i128 = 0;
            for settlement in &ordered {
                running = running
                    .checked_add(i128::from(settlement.delta))
                    .ok_or(Error::Overflow)?;
                if running < 0 {
                    return Err(Error::Conflict);
                }
            }
            if running != i128::from(period.consumed) {
                return Err(Error::Conflict);
            }
        }
    }

    let mut allocated: HashSet<String> = HashSet::new();
    let mut period_keys: HashMap<&str, String> = HashMap::new();
    for period in periods {
        let mut local = None;
        for _ in 0..32 {
            let candidate = new_id().to_string();
            if allocated.insert(candidate.clone()) {
                local = Some(candidate);
                break;
            }
        }
        let local = local.ok_or(Error::Overflow)?;
        period_keys.insert(period.period_id.as_str(), local);
    }
    let current_period_id = period_keys
        .get(setting.current_period_id.as_str())
        .cloned()
        .ok_or(Error::InvariantViolation)?;

    sqlx::query(
        "INSERT INTO observation_backup_reference_settings(world_id,operation_id,source_world_id,revision,mode,capacity,cycle,timezone,current_period_id) VALUES(?,?,?,?,?,?,?,?,?)",
    )
    .bind(world_id)
    .bind(&operation_id)
    .bind(&setting.world_id)
    .bind(setting.revision)
    .bind(&setting.mode)
    .bind(setting.capacity)
    .bind(&setting.cycle)
    .bind(&setting.timezone)
    .bind(&current_period_id)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;

    for period in periods {
        let local = period_keys
            .get(period.period_id.as_str())
            .ok_or(Error::InvariantViolation)?;
        sqlx::query(
            "INSERT INTO observation_backup_reference_periods(world_id,period_id,source_world_id,source_period_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,revision,series_complete) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(world_id)
        .bind(local)
        .bind(&setting.world_id)
        .bind(&period.period_id)
        .bind(period.starts_ms)
        .bind(period.ends_ms)
        .bind(&period.cycle)
        .bind(&period.timezone)
        .bind(period.capacity)
        .bind(period.consumed)
        .bind(period.revision)
        .bind(i64::from(period.series_complete))
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }

    for settlement in settlements {
        let local = period_keys
            .get(settlement.period_id.as_str())
            .ok_or(Error::Conflict)?;
        sqlx::query(
            "INSERT INTO observation_backup_reference_settlements(world_id,period_id,period_revision,execution_id,usage_revision,settled_ms,delta) VALUES(?,?,?,?,?,?,?)",
        )
        .bind(world_id)
        .bind(local)
        .bind(settlement.period_revision)
        .bind(&settlement.execution_id)
        .bind(settlement.usage_revision)
        .bind(settlement.settled_ms)
        .bind(settlement.delta)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    }
    Ok(())
}

fn decode_checksum(value: &str) -> Result<[u8; 32], Error> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(Error::Conflict);
    }
    let mut bytes = [0u8; 32];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let high = (pair[0] as char).to_digit(16).ok_or(Error::Conflict)?;
        let low = (pair[1] as char).to_digit(16).ok_or(Error::Conflict)?;
        bytes[index] = ((high << 4) | low) as u8;
    }
    Ok(bytes)
}

/// 復元した定義の旧ID→新ローカルID対応。対応表は受入処理のメモリ内だけに置く。
pub(crate) struct RestoredDefinitions {
    pub world_id: String,
    pub world_name: String,
    pub selected_place_id: String,
    pub places: HashMap<String, String>,
    pub residents: HashMap<String, String>,
    pub retired_speakers: HashMap<String, String>,
}

/// バックアップの定義レコードから新しい世界・場・住人を作る。
/// 元のIDは再利用せず、既存IDや退役IDと衝突しないローカルIDを割り当てる。
/// 退役話者は履歴専用の参照なので、招待可能な住人（agents）としては作らない。
pub(crate) async fn restore_definitions_in(
    tx: &mut Transaction<'_, Sqlite>,
    world: &WorldRecord,
    places: &[PlaceRecord],
    residents: &[ResidentDefinitionRecord],
    retired_speakers: &[RetiredSpeakerRecord],
    name: Option<&str>,
    mut new_id: impl FnMut() -> Uuid + Send,
) -> Result<RestoredDefinitions, Error> {
    if world.id.is_empty()
        || world.selected_place_id.is_empty()
        || places.is_empty()
        || world.revision <= 0
    {
        return Err(Error::InvalidInput);
    }
    let source_world = world.id.as_str();
    let mut allocated: HashSet<String> = HashSet::from([world.id.clone()]);
    let mut source_places: HashSet<&str> = HashSet::new();
    for place in places {
        if place.id.is_empty()
            || place.revision <= 0
            || place.world_id != source_world
            || !source_places.insert(place.id.as_str())
            || !allocated.insert(place.id.clone())
        {
            return Err(Error::Conflict);
        }
    }
    if !source_places.contains(world.selected_place_id.as_str()) {
        return Err(Error::Conflict);
    }
    let mut source_residents: HashSet<&str> = HashSet::new();
    for resident in residents {
        if resident.id.is_empty()
            || resident.revision <= 0
            || resident.world_id != source_world
            || !source_residents.insert(resident.id.as_str())
            || !allocated.insert(resident.id.clone())
        {
            return Err(Error::Conflict);
        }
    }
    let mut source_retired: HashSet<&str> = HashSet::new();
    for speaker in retired_speakers {
        if speaker.id.is_empty()
            || speaker.name.is_empty()
            || speaker.world_id != source_world
            || !source_retired.insert(speaker.id.as_str())
            || !allocated.insert(speaker.id.clone())
        {
            return Err(Error::Conflict);
        }
    }

    let world_id = world_set_storage::fresh_id(tx, &mut new_id, &mut allocated).await?;
    let normalized = catalog::normalize_world(WorldDto {
        id: world_id.clone(),
        name: name.unwrap_or(&world.name).to_owned(),
        markdown: world.markdown.clone(),
        revision: 0,
        interval_seconds: world.interval_seconds,
    })?;
    let world_name = normalized.name.clone();
    let mut data = serde_json::to_value(&normalized).map_err(|_| Error::Storage)?;
    data["revision"] = 1.into();
    sqlx::query("INSERT INTO worlds(id,revision,singleton,data) VALUES(?,1,NULL,?)")
        .bind(&world_id)
        .bind(data.to_string())
        .execute(&mut **tx)
        .await
        .map_err(storage)?;

    let mut place_map = HashMap::new();
    for place in places {
        let id = world_set_storage::fresh_id(tx, &mut new_id, &mut allocated).await?;
        let normalized = catalog::normalize_place(PlaceDto {
            id: id.clone(),
            world_id: world_id.clone(),
            name: place.name.clone(),
            markdown: place.markdown.clone(),
            revision: 0,
        })?;
        catalog::write_record(tx, Table::Place, &normalized).await?;
        place_map.insert(place.id.clone(), id);
    }
    let selected_place_id = place_map
        .get(&world.selected_place_id)
        .cloned()
        .ok_or(Error::InvariantViolation)?;
    let updated = sqlx::query("UPDATE world_selected_places SET place_id=? WHERE world_id=?")
        .bind(&selected_place_id)
        .bind(&world_id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?
        .rows_affected();
    if updated != 1 {
        return Err(Error::InvariantViolation);
    }

    let mut resident_map = HashMap::new();
    for resident in residents {
        let id = world_set_storage::fresh_id(tx, &mut new_id, &mut allocated).await?;
        let icon_data_url = resident
            .icon_png_base64
            .as_ref()
            .map(|encoded| format!("data:image/png;base64,{encoded}"));
        let agent = catalog::normalize_agent(AgentDto {
            icon_data_url,
            id: id.clone(),
            world_id: world_id.clone(),
            name: resident.name.clone(),
            markdown: resident.soul.clone(),
            revision: 0,
            model_profile_id: None,
        })?;
        catalog::write_record(tx, Table::Agent, &agent).await?;
        super::management::register_agent(tx, &agent).await?;
        resident_map.insert(resident.id.clone(), id);
    }

    // 履歴専用話者はローカルIDだけを対応付け、agents には入れない。
    let mut retired_map = HashMap::new();
    for speaker in retired_speakers {
        let id = world_set_storage::fresh_id(tx, &mut new_id, &mut allocated).await?;
        retired_map.insert(speaker.id.clone(), id);
    }

    Ok(RestoredDefinitions {
        world_id,
        world_name,
        selected_place_id,
        places: place_map,
        residents: resident_map,
        retired_speakers: retired_map,
    })
}

fn mapped_acceptance_subject(
    source: &Option<String>,
    residents: &HashMap<String, String>,
    retired_speakers: &HashMap<String, String>,
) -> Result<Option<String>, Error> {
    match source {
        None => Ok(None),
        Some(id) => {
            if let Some(mapped) = residents.get(id) {
                Ok(Some(mapped.clone()))
            } else if retired_speakers.contains_key(id) {
                Ok(None)
            } else {
                Err(Error::Conflict)
            }
        }
    }
}

async fn fresh_acceptance_id(
    tx: &mut Transaction<'_, Sqlite>,
    new_id: &mut impl FnMut() -> Uuid,
    allocated: &mut HashSet<String>,
) -> Result<String, Error> {
    for _ in 0..32 {
        let id = new_id().to_string();
        if !allocated.insert(id.clone()) {
            continue;
        }
        let used: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_events WHERE id=?) OR EXISTS(SELECT 1 FROM management_receipts WHERE id=?) OR EXISTS(SELECT 1 FROM publication_pending WHERE command_id=?)",
        )
        .bind(&id)
        .bind(&id)
        .bind(&id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        if !used {
            return Ok(id);
        }
        allocated.remove(&id);
    }
    Err(Error::InvariantViolation)
}

/// 公開イベントを新しいローカル ID とターン位置へ対応付けて復元する。
/// 可視性は Place のみを扱い、project で表示・記憶投影の形状を捕捉時と同じ規則で検証する。
pub(crate) async fn restore_public_events_in(
    tx: &mut Transaction<'_, Sqlite>,
    events: &[PublicEventRecord],
    places: &HashMap<String, String>,
    turn_ids: &HashMap<String, String>,
    residents: &HashMap<String, String>,
    retired_speakers: &HashMap<String, String>,
    mut new_id: impl FnMut() -> Uuid,
) -> Result<HashMap<String, String>, Error> {
    let mut seen_ids: HashSet<&str> = HashSet::new();
    let mut seen_sequences: HashSet<i64> = HashSet::new();
    let mut utterance_turns: HashSet<&str> = HashSet::new();
    let mut turn_cache: HashMap<String, (String, i64)> = HashMap::new();

    for event in events {
        if event.event_id.is_empty()
            || !seen_ids.insert(event.event_id.as_str())
            || event.sequence <= 0
            || !seen_sequences.insert(event.sequence)
            || event.position <= 0
            || !matches!(
                event.kind.as_str(),
                "ThemeIntroduced"
                    | "AgentJoined"
                    | "AgentLeft"
                    | "UtterancePublished"
                    | "SilenceRecorded"
                    | "ActivityChanged"
            )
        {
            return Err(Error::Conflict);
        }
        let new_place = places.get(&event.place_id).ok_or(Error::Conflict)?;
        let new_turn = turn_ids.get(&event.turn_id).ok_or(Error::Conflict)?;
        if !turn_cache.contains_key(new_turn) {
            let row: Option<(String, i64)> = sqlx::query_as(
                "SELECT o.place_id,p.position FROM observation_turn_origins o JOIN observation_turn_positions p ON p.turn_id=o.turn_id WHERE o.turn_id=?",
            )
            .bind(new_turn)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
            let row = row.ok_or(Error::Conflict)?;
            turn_cache.insert(new_turn.clone(), row);
        }
        let (turn_place, turn_position) = turn_cache.get(new_turn).ok_or(Error::Conflict)?;
        if turn_place != new_place || *turn_position != event.position {
            return Err(Error::Conflict);
        }
        if event.kind == "UtterancePublished"
            && !utterance_turns.insert(event.turn_id.as_str())
        {
            return Err(Error::Conflict);
        }
        let payload_text =
            serde_json::to_string(&event.payload).map_err(|_| Error::InvalidInput)?;
        if crate::memory::snapshot::project("Place", &event.kind, &payload_text).is_err() {
            return Err(Error::Conflict);
        }
        mapped_acceptance_subject(&event.subject_agent_id, residents, retired_speakers)?;
    }

    let mut ordered: Vec<&PublicEventRecord> = events.iter().collect();
    ordered.sort_by(|left, right| {
        left.place_id
            .cmp(&right.place_id)
            .then(left.position.cmp(&right.position))
            .then(left.sequence.cmp(&right.sequence))
    });

    let mut allocated: HashSet<String> = places
        .iter()
        .chain(turn_ids.iter())
        .chain(residents.iter())
        .chain(retired_speakers.iter())
        .flat_map(|(key, value)| [key.clone(), value.clone()])
        .collect();
    allocated.extend(events.iter().map(|event| event.event_id.clone()));

    let mut event_ids = HashMap::new();
    for event in ordered {
        let new_event_id = fresh_acceptance_id(tx, &mut new_id, &mut allocated).await?;
        let new_turn = turn_ids.get(&event.turn_id).ok_or(Error::Conflict)?;
        let subject =
            mapped_acceptance_subject(&event.subject_agent_id, residents, retired_speakers)?;
        let payload_text =
            serde_json::to_string(&event.payload).map_err(|_| Error::InvalidInput)?;
        sqlx::query(
            "INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?, 'Place', ?,?)",
        )
        .bind(&new_event_id)
        .bind(new_turn)
        .bind(subject.as_deref())
        .bind(&event.kind)
        .bind(&payload_text)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
        event_ids.insert(event.event_id.clone(), new_event_id);
    }
    Ok(event_ids)
}

/// 適用済みの公開待ちを、新しいローカル受付と捕捉済みの場へ復元する。
/// 既存トリガーが選択中世界へ付ける scope / 配置を、復元先 world と場へ明示的に付け替える。
pub(crate) async fn restore_publications_in(
    tx: &mut Transaction<'_, Sqlite>,
    publications: &[PublicationRecord],
    places: &HashMap<String, String>,
    residents: &HashMap<String, String>,
    retired_speakers: &HashMap<String, String>,
    world_id: &str,
    operation: Uuid,
    mut new_id: impl FnMut() -> Uuid,
) -> Result<HashMap<i64, i64>, Error> {
    let mut seen_sequences: HashSet<i64> = HashSet::new();
    for publication in publications {
        if publication.sequence <= 0
            || !seen_sequences.insert(publication.sequence)
            || !matches!(
                publication.kind.as_str(),
                "ThemeIntroduced" | "AgentJoined" | "AgentLeft"
            )
            || !places.contains_key(&publication.place_id)
        {
            return Err(Error::Conflict);
        }
        mapped_acceptance_subject(&publication.subject_agent_id, residents, retired_speakers)?;
    }
    let world_exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM worlds WHERE id=?)")
        .bind(world_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if !world_exists {
        return Err(Error::Conflict);
    }

    let mut ordered: Vec<&PublicationRecord> = publications.iter().collect();
    ordered.sort_by(|left, right| {
        left.place_id
            .cmp(&right.place_id)
            .then(left.sequence.cmp(&right.sequence))
    });

    let mut allocated: HashSet<String> = places
        .iter()
        .chain(residents.iter())
        .chain(retired_speakers.iter())
        .flat_map(|(key, value)| [key.clone(), value.clone()])
        .collect();
    allocated.insert(world_id.to_owned());
    allocated.insert(operation.to_string());

    let operation_id = operation.to_string();
    let mut sequences = HashMap::new();
    for publication in ordered {
        let new_command_id = fresh_acceptance_id(tx, &mut new_id, &mut allocated).await?;
        let new_place = places
            .get(&publication.place_id)
            .ok_or(Error::Conflict)?;
        let subject =
            mapped_acceptance_subject(&publication.subject_agent_id, residents, retired_speakers)?;
        let fingerprint_material = serde_json::json!({
            "observationBackup": true,
            "operation": &operation_id,
            "worldId": world_id,
            "kind": &publication.kind,
            "text": &publication.text,
            "placeId": new_place,
            "subjectAgentId": subject.as_deref(),
        });
        let fingerprint_bytes =
            serde_json::to_vec(&fingerprint_material).map_err(|_| Error::InvalidInput)?;
        let fingerprint = format!("{:x}", Sha256::digest(&fingerprint_bytes));

        sqlx::query("INSERT INTO management_receipts(id,fingerprint) VALUES(?,?)")
            .bind(&new_command_id)
            .bind(&fingerprint)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("DELETE FROM management_receipt_scopes WHERE command_id=?")
            .bind(&new_command_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO management_receipt_scopes(command_id,world_id) VALUES(?,?)")
            .bind(&new_command_id)
            .bind(world_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;

        sqlx::query(
            "INSERT INTO publication_pending(command_id,kind,text,subject_agent_id) VALUES(?,?,?,?)",
        )
        .bind(&new_command_id)
        .bind(&publication.kind)
        .bind(&publication.text)
        .bind(subject.as_deref())
        .execute(&mut **tx)
        .await
        .map_err(storage)?;

        let new_sequence: i64 =
            sqlx::query_scalar("SELECT sequence FROM publication_pending WHERE command_id=?")
                .bind(&new_command_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        sqlx::query("DELETE FROM publication_places WHERE sequence=?")
            .bind(new_sequence)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO publication_places(sequence,place_id) VALUES(?,?)")
            .bind(new_sequence)
            .bind(new_place)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        sequences.insert(publication.sequence, new_sequence);
    }
    Ok(sequences)
}

/// 捕捉側が書き出す論理ファイルと種別の閉じた一覧。
const BACKUP_FILES: [(&str, BackupKind); 14] = [
    ("definition/world.jsonl", BackupKind::Definition),
    ("definition/places.jsonl", BackupKind::Definition),
    ("definition/residents.jsonl", BackupKind::Definition),
    ("definition/retired.jsonl", BackupKind::Definition),
    ("observation/residents.jsonl", BackupKind::Observation),
    ("observation/states.jsonl", BackupKind::Observation),
    ("observation/history-turns.jsonl", BackupKind::Observation),
    ("observation/history-events.jsonl", BackupKind::Observation),
    ("observation/publications.jsonl", BackupKind::Observation),
    ("memory/heads.jsonl", BackupKind::ResidentMemory),
    ("memory/experiences.jsonl", BackupKind::ResidentMemory),
    ("accounting/settings.jsonl", BackupKind::ReferenceAccounting),
    ("accounting/periods.jsonl", BackupKind::ReferenceAccounting),
    ("accounting/settlements.jsonl", BackupKind::ReferenceAccounting),
];

/// manifest と payload が相互に一致し、既知の論理ファイルだけを含むことを確認する。
fn verify_manifest_payloads(
    manifest: &BackupManifest,
    payloads: &BTreeMap<String, Vec<u8>>,
) -> Result<(), Error> {
    if manifest.files.len() != payloads.len() {
        return Err(Error::InvalidInput);
    }
    for entry in &manifest.files {
        let Some((_, kind)) = BACKUP_FILES
            .iter()
            .find(|(path, _)| *path == entry.path.as_str())
        else {
            return Err(Error::InvalidInput);
        };
        if *kind != entry.kind {
            return Err(Error::InvalidInput);
        }
        let body = payloads.get(&entry.path).ok_or(Error::InvalidInput)?;
        if body.len() as u64 != entry.bytes
            || format!("{:x}", Sha256::digest(body)) != entry.sha256
        {
            return Err(Error::InvalidInput);
        }
        let count = std::str::from_utf8(body)
            .map_err(|_| Error::InvalidInput)?
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count();
        if u32::try_from(count).map_err(|_| Error::InvalidInput)? != entry.records {
            return Err(Error::InvalidInput);
        }
    }
    Ok(())
}

/// プレビューに出す内容の範囲だけ。本文・パス・鍵は含めない。
pub(crate) struct BackupContents {
    pub world_name: String,
    pub place_names: Vec<String>,
    pub resident_names: Vec<String>,
    pub period_count: usize,
}

/// 検証済み payload から名前と件数だけを取り出す。本文は返さない。
pub(crate) fn preview_contents(
    payloads: &BTreeMap<String, Vec<u8>>,
) -> Result<BackupContents, Error> {
    let worlds: Vec<WorldRecord> = decode_backup_file(payloads, "definition/world.jsonl")?;
    if worlds.len() != 1 {
        return Err(Error::InvalidInput);
    }
    let places: Vec<PlaceRecord> = decode_backup_file(payloads, "definition/places.jsonl")?;
    if places.is_empty() {
        return Err(Error::InvalidInput);
    }
    let residents: Vec<ResidentDefinitionRecord> =
        decode_backup_file(payloads, "definition/residents.jsonl")?;
    let periods: Vec<AccountingPeriodRecord> =
        decode_backup_file(payloads, "accounting/periods.jsonl")?;
    Ok(BackupContents {
        world_name: worlds[0].name.clone(),
        place_names: places.iter().map(|place| place.name.clone()).collect(),
        resident_names: residents
            .iter()
            .map(|resident| resident.name.clone())
            .collect(),
        period_count: periods.len(),
    })
}

/// 論理ファイルの JSON 行を型付きレコードへ復号する。捕捉側は空のファイルを
/// 書き出さないため、存在しないファイルは空の列として扱う。
fn decode_backup_file<T: serde::de::DeserializeOwned>(
    payloads: &BTreeMap<String, Vec<u8>>,
    path: &str,
) -> Result<Vec<T>, Error> {
    let Some(body) = payloads.get(path) else {
        return Ok(Vec::new());
    };
    let text = std::str::from_utf8(body).map_err(|_| Error::InvalidInput)?;
    let mut records = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        records.push(serde_json::from_str::<T>(line).map_err(|_| Error::InvalidInput)?);
    }
    Ok(records)
}

impl Generation2Store {
    /// 検証済みアーカイブを一件の書込みトランザクションで新しい世界へ受け入れる。
    /// 同じ操作の再送、再起動、同一ファイルの再取込では既存 receipt を返す。
    /// 受入先の停止境界と確認済みスコープは同じトランザクション内で再照合し、
    /// 認可閉包（期限・運転文脈）は書込みの前後で再実行してから commit する。
    pub(crate) async fn accept_observation_backup(
        &self,
        manifest: &BackupManifest,
        payloads: &BTreeMap<String, Vec<u8>>,
        operation: Uuid,
        scope: Option<&world_set_storage::Scope>,
        name: Option<&str>,
        mut new_id: impl FnMut() -> Uuid + Send,
        authorize: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<Receipt, Error> {
        verify_manifest_payloads(manifest, payloads)?;

        let world_records: Vec<WorldRecord> =
            decode_backup_file(payloads, "definition/world.jsonl")?;
        if world_records.len() != 1 {
            return Err(Error::InvalidInput);
        }
        let world = &world_records[0];
        let places: Vec<PlaceRecord> = decode_backup_file(payloads, "definition/places.jsonl")?;
        if places.is_empty() {
            return Err(Error::InvalidInput);
        }
        let resident_definitions: Vec<ResidentDefinitionRecord> =
            decode_backup_file(payloads, "definition/residents.jsonl")?;
        let retired_speakers: Vec<RetiredSpeakerRecord> =
            decode_backup_file(payloads, "definition/retired.jsonl")?;
        let resident_states: Vec<ResidentStateRecord> =
            decode_backup_file(payloads, "observation/residents.jsonl")?;
        let place_states: Vec<PlaceStateRecord> =
            decode_backup_file(payloads, "observation/states.jsonl")?;
        let turns: Vec<TurnRecord> =
            decode_backup_file(payloads, "observation/history-turns.jsonl")?;
        let events: Vec<PublicEventRecord> =
            decode_backup_file(payloads, "observation/history-events.jsonl")?;
        let publications: Vec<PublicationRecord> =
            decode_backup_file(payloads, "observation/publications.jsonl")?;
        let memory_heads: Vec<MemoryHeadRecord> =
            decode_backup_file(payloads, "memory/heads.jsonl")?;
        let experiences: Vec<ExperienceRecord> =
            decode_backup_file(payloads, "memory/experiences.jsonl")?;
        let accounting_settings: Vec<AccountingSettingsRecord> =
            decode_backup_file(payloads, "accounting/settings.jsonl")?;
        let accounting_periods: Vec<AccountingPeriodRecord> =
            decode_backup_file(payloads, "accounting/periods.jsonl")?;
        let accounting_settlements: Vec<SettlementRecord> =
            decode_backup_file(payloads, "accounting/settlements.jsonl")?;

        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;

        // 既受入の再送・再取込は、境界やスコープが満たされなくても既存 receipt を返す。
        if let PriorAcceptance::Existing(receipt) =
            observation_backup_prior_acceptance_in(&mut tx, operation, manifest).await?
        {
            return Ok(receipt);
        }
        check_acceptance_boundary(&mut tx, scope).await?;
        authorize()?;

        let definitions = restore_definitions_in(
            &mut tx,
            world,
            &places,
            &resident_definitions,
            &retired_speakers,
            name,
            &mut new_id,
        )
        .await?;

        // receipt は profile origin・記憶・参考会計の外部キー先になる。
        let operation_id = operation.to_string();
        let fingerprint = fingerprint(manifest)?;
        sqlx::query(
            "INSERT INTO observation_backup_receipts(operation_id,package_id,source,fingerprint,world_id,selected_place_id) VALUES(?,?,?,?,?,?)",
        )
        .bind(&operation_id)
        .bind(&manifest.package_id)
        .bind(&manifest.source)
        .bind(&fingerprint)
        .bind(&definitions.world_id)
        .bind(&definitions.selected_place_id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;

        // ターンの参加者には現役住人だけでなく履歴専用話者も記録され得る。
        let mut people: HashMap<String, String> = definitions.residents.clone();
        for (source, local) in &definitions.retired_speakers {
            people.insert(source.clone(), local.clone());
        }

        let turn_ids = restore_turns_in(
            &mut tx,
            &turns,
            &definitions.world_id,
            &definitions.places,
            &people,
            &mut new_id,
        )
        .await?;
        restore_place_states_in(&mut tx, &place_states, &definitions.places, &turn_ids).await?;
        restore_resident_states_in(
            &mut tx,
            &resident_states,
            &definitions.residents,
            &definitions.places,
            &turn_ids,
            &definitions.world_id,
            operation,
        )
        .await?;
        let _event_ids = restore_public_events_in(
            &mut tx,
            &events,
            &definitions.places,
            &turn_ids,
            &definitions.residents,
            &definitions.retired_speakers,
            &mut new_id,
        )
        .await?;
        restore_publications_in(
            &mut tx,
            &publications,
            &definitions.places,
            &definitions.residents,
            &definitions.retired_speakers,
            &definitions.world_id,
            operation,
            &mut new_id,
        )
        .await?;
        restore_resident_memory_in(
            &mut tx,
            &memory_heads,
            &experiences,
            &definitions.residents,
            &definitions.world_id,
            operation,
        )
        .await?;
        restore_reference_accounting_in(
            &mut tx,
            &accounting_settings,
            &accounting_periods,
            &accounting_settlements,
            &definitions.world_id,
            operation,
            &mut new_id,
        )
        .await?;

        // commit 直前に期限・運転文脈を再確認する。書込み中に境界が変わっていたら破棄する。
        authorize()?;
        tx.commit().await.map_err(storage)?;
        Ok(Receipt {
            package_id: manifest.package_id.clone(),
            world_id: definitions.world_id,
            selected_place_id: definitions.selected_place_id,
            world_name: Some(definitions.world_name),
            deleted: false,
        })
    }
}

#[cfg(test)]
mod tests;
