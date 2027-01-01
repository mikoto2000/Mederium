//! Read-only projection of confirmed public observation events and companion-owned state.

use crate::generation2::Generation2Store;
use mederium_domain::{
    companion::{validate_profile, REPORT_MAX_BYTES, REPORT_MAX_TURNS},
    configuration::{PlaceId, WorldId},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row as _, Sqlite, Transaction};

pub(crate) mod account;
pub(crate) mod generation;
mod reports;
pub use account::{BudgetView, Correction, UsagePage, UseView};
pub use generation::{Request, Review};
pub use reports::{Claim, ClaimKind, Entry, FrozenReport, Position};
pub use reports::{DiaryCandidate, HistoryRow};
#[cfg(test)]
mod tests;

const CANDIDATE_LIMIT: i64 = 5_000;
const SEARCH_RESULTS: usize = 20;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    pub world_id: String,
    pub place_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldNode {
    pub id: String,
    pub name: String,
    pub unread: i64,
    pub public_turns: i64,
    pub places: Vec<PlaceNode>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceNode {
    pub id: String,
    pub name: String,
    pub unread: i64,
    pub public_turns: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub soul: String,
    pub memory_bytes: usize,
    pub revision: i64,
    pub model_profile_id: Option<String>,
}

/// Standing pre-approval the user gave in settings: the companion may use the
/// selected model for public observation logs and may have cost. It is bound to
/// the recorded profile/model/connection revisions and can be revoked; a
/// mismatch makes the companion ask again instead of sending.
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approval {
    pub id: String,
    pub profile_revision: i64,
    pub model_profile_id: String,
    pub connection_id: String,
    pub connection_revision: i64,
    pub profile_model_revision: i64,
    pub approved_ms: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    pub id: String,
    pub approved: bool,
    pub active: bool,
    pub model_profile_id: String,
    pub connection_name: String,
    pub destination: String,
    pub model: String,
    pub cost_possible: bool,
    pub approved_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub world_id: String,
    pub place_id: String,
    pub position: i64,
    pub event_id: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicEvent {
    pub source: Source,
    pub kind: String,
    pub text: String,
    pub speaker: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceContext {
    pub event: PublicEvent,
    pub nearby: Vec<PublicEvent>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Search {
    pub keyword: String,
    pub from: Option<i64>,
    pub through: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub events: Vec<PublicEvent>,
    #[serde(skip)]
    recent: Vec<PublicEvent>,
    pub diaries: Vec<reports::DiaryMatch>,
    pub limited: bool,
    pub missing_turns: i64,
}

#[derive(Clone)]
struct Row {
    world_id: String,
    place_id: String,
    position: i64,
    turn_id: String,
    event_id: String,
    kind: String,
    text: String,
    speaker: Option<String>,
}

impl sqlx::FromRow<'_, sqlx::sqlite::SqliteRow> for Row {
    fn from_row(row: &sqlx::sqlite::SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            world_id: row.try_get("world_id")?,
            place_id: row.try_get("place_id")?,
            position: row.try_get("position")?,
            turn_id: row.try_get("turn_id")?,
            event_id: row.try_get("event_id")?,
            kind: row.try_get("kind")?,
            text: row.try_get("text")?,
            speaker: row.try_get("speaker")?,
        })
    }
}

impl Row {
    fn event(self) -> PublicEvent {
        PublicEvent {
            source: Source {
                world_id: self.world_id,
                place_id: self.place_id,
                position: self.position,
                event_id: self.event_id,
            },
            kind: self.kind,
            text: self.text,
            speaker: self.speaker,
        }
    }
}

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

async fn ensure_target(tx: &mut Transaction<'_, Sqlite>, target: &Target) -> Result<(), Error> {
    WorldId::parse(&target.world_id)?;
    if let Some(place) = &target.place_id {
        PlaceId::parse(place)?;
    }
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM worlds w WHERE w.id=?
         AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
         AND (?2 IS NULL OR EXISTS(SELECT 1 FROM places p WHERE p.world_id=w.id AND p.id=?2)))",
    )
    .bind(&target.world_id)
    .bind(&target.place_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !exists {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

fn check_range(from: Option<i64>, through: Option<i64>) -> Result<(), Error> {
    if from.is_some_and(|from| from < 1) || through.is_some_and(|end| end < from.unwrap_or(1)) {
        return Err(Error::InvalidInput);
    }
    Ok(())
}

async fn profile_in(tx: &mut Transaction<'_, Sqlite>) -> Result<Profile, Error> {
    let (name, soul, bytes, revision, model_profile_id): (String, String, i64, i64, Option<String>) = sqlx::query_as(
        "SELECT name,soul,memory_bytes,revision,model_profile_id FROM companion_profile WHERE singleton=1",
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(Profile {
        name,
        soul,
        memory_bytes: usize::try_from(bytes).map_err(|_| Error::Storage)?,
        revision,
        model_profile_id,
    })
}

pub(super) async fn prune_memos(
    tx: &mut Transaction<'_, Sqlite>,
    capacity: usize,
) -> Result<(), Error> {
    sqlx::query(
        "DELETE FROM companion_memos WHERE sequence IN (
           SELECT sequence FROM (
             SELECT sequence,SUM(bytes) OVER(ORDER BY sequence DESC) AS running_bytes
             FROM companion_memos
           ) WHERE running_bytes>?
         )",
    )
    .bind(capacity as i64)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

async fn missing_turns(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
    from: Option<i64>,
    through: Option<i64>,
) -> Result<i64, Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM observation_turn_origins o
         JOIN observation_turn_positions p ON p.turn_id=o.turn_id AND p.place_id=o.place_id
         JOIN simulation_turns t ON t.id=o.turn_id
         WHERE o.world_id=?1 AND (?2 IS NULL OR o.place_id=?2)
           AND p.position>=?3 AND p.position<=?4
           AND t.outcome IN ('spoken','silent')
           AND NOT EXISTS(SELECT 1 FROM companion_public_events e WHERE e.turn_id=o.turn_id)",
    )
    .bind(&target.world_id)
    .bind(&target.place_id)
    .bind(from.unwrap_or(1))
    .bind(through.unwrap_or(i64::MAX))
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}

impl Generation2Store {
    pub async fn companion_profile(&self) -> Result<Profile, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        profile_in(&mut tx).await
    }

    pub async fn save_companion_profile(&self, profile: Profile) -> Result<Profile, Error> {
        validate_profile(&profile.name, &profile.soul, profile.memory_bytes)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some(id) = &profile.model_profile_id {
            let active: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM active_model_profiles WHERE id=?)")
                    .bind(id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            if !active {
                return Err(Error::ModelContractMissing);
            }
        }
        let changed = sqlx::query(
            "UPDATE companion_profile SET name=?,soul=?,memory_bytes=?,model_profile_id=?,revision=revision+1
             WHERE singleton=1 AND revision=?",
        )
        .bind(profile.name.trim())
        .bind(&profile.soul)
        .bind(profile.memory_bytes as i64)
        .bind(&profile.model_profile_id)
        .bind(profile.revision)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if changed.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        prune_memos(&mut tx, profile.memory_bytes).await?;
        let saved = profile_in(&mut tx).await?;
        tx.commit().await.map_err(storage)?;
        Ok(saved)
    }

    /// Current standing approval, joined with the catalog so the settings page
    /// can show what was approved and whether it is still active.
    pub async fn companion_approval(&self) -> Result<Option<ApprovalView>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let row: Option<(String, i64, String, String, i64, i64, i64)> = sqlx::query_as(
            "SELECT a.id,a.profile_revision,a.model_profile_id,a.connection_id,
                    a.connection_revision,a.profile_model_revision,a.approved_ms
             FROM companion_approvals a ORDER BY a.approved_ms DESC LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let Some((
            id,
            profile_revision,
            model_profile_id,
            connection_id,
            connection_revision,
            profile_model_revision,
            approved_ms,
        )) = row
        else {
            return Ok(None);
        };
        let profile = profile_in(&mut tx).await?;
        let model = crate::resource_model::load_in(&mut tx, &model_profile_id).await?;
        let contract = model.profile().clone();
        let connection = model.connection().clone();
        let active = profile.revision == profile_revision
            && profile.model_profile_id.as_deref() == Some(model_profile_id.as_str())
            && connection.id == connection_id
            && connection.revision == connection_revision
            && contract.revision == profile_model_revision;
        Ok(Some(ApprovalView {
            id,
            approved: true,
            active,
            model_profile_id,
            connection_name: connection.name.clone(),
            destination: connection.url.clone(),
            model: contract.model_id.clone(),
            cost_possible: true,
            approved_ms,
        }))
    }

    /// Record the standing approval for the model currently selected in the
    /// companion profile. The caller must have shown the public/model/cost
    /// terms (the settings page does); Native records the exact revisions.
    pub async fn approve_companion(
        &self,
        expected_profile_revision: i64,
        model_profile_id: &str,
        now: i64,
    ) -> Result<ApprovalView, Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let profile = profile_in(&mut tx).await?;
        if profile.revision != expected_profile_revision {
            return Err(Error::Conflict);
        }
        if profile.model_profile_id.as_deref() != Some(model_profile_id) {
            return Err(Error::Conflict);
        }
        let model = crate::resource_model::load_in(&mut tx, model_profile_id).await?;
        let contract = model.profile().clone();
        let connection = model.connection().clone();
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("DELETE FROM companion_approvals")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query(
            "INSERT INTO companion_approvals(id,profile_revision,model_profile_id,connection_id,connection_revision,profile_model_revision,approved_ms)
             VALUES(?,?,?,?,?,?,?)",
        )
        .bind(&id)
        .bind(profile.revision)
        .bind(model_profile_id)
        .bind(&connection.id)
        .bind(connection.revision)
        .bind(contract.revision)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(ApprovalView {
            id,
            approved: true,
            active: true,
            model_profile_id: model_profile_id.to_string(),
            connection_name: connection.name,
            destination: connection.url,
            model: contract.model_id,
            cost_possible: true,
            approved_ms: now,
        })
    }

    pub async fn revoke_companion_approval(&self) -> Result<(), Error> {
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        sqlx::query("DELETE FROM companion_approvals")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(())
    }

    /// True when the standing approval covers the current profile, model and
    /// connection revisions. Any change makes it false so review asks again.
    pub async fn companion_approval_active(&self) -> Result<bool, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        Self::companion_approval_active_in(&mut tx).await
    }
    pub(crate) async fn companion_approval_active_in(
        tx: &mut Transaction<'_, Sqlite>,
    ) -> Result<bool, Error> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM companion_approvals a
             JOIN companion_profile p ON p.singleton=1 AND p.revision=a.profile_revision
               AND a.model_profile_id IS p.model_profile_id
             JOIN model_profiles m ON m.id=a.model_profile_id AND m.revision=a.profile_model_revision
             JOIN connections c ON c.id=a.connection_id AND c.revision=a.connection_revision
             WHERE m.connection_id=a.connection_id",
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
        Ok(count == 1)
    }

    pub async fn companion_tree(&self) -> Result<Vec<WorldNode>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let rows: Vec<(String, String, Option<String>, Option<String>, i64, i64)> = sqlx::query_as(
            "WITH counts AS (
                SELECT e.place_id,count(DISTINCT e.turn_id) AS public_turns,
                       count(DISTINCT CASE WHEN c.turn_id IS NULL THEN e.turn_id END) AS unread
                FROM companion_public_events e
                LEFT JOIN companion_reviewed c ON c.turn_id=e.turn_id
                GROUP BY e.place_id
             )
             SELECT w.id,w.data->>'name',p.id,p.data->>'name',coalesce(c.unread,0),coalesce(c.public_turns,0)
             FROM worlds w LEFT JOIN places p ON p.world_id=w.id LEFT JOIN counts c ON c.place_id=p.id
             WHERE NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)
             ORDER BY w.data->>'name',w.id,p.data->>'name',p.id",
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let mut worlds: Vec<WorldNode> = Vec::new();
        for (id, name, place, place_name, unread, public_turns) in rows {
            if worlds.last().is_none_or(|world| world.id != id) {
                worlds.push(WorldNode {
                    id,
                    name,
                    unread: 0,
                    public_turns: 0,
                    places: Vec::new(),
                });
            }
            if let (Some(id), Some(name)) = (place, place_name) {
                let world = worlds.last_mut().ok_or(Error::InvariantViolation)?;
                world.unread = world.unread.checked_add(unread).ok_or(Error::Overflow)?;
                world.public_turns = world
                    .public_turns
                    .checked_add(public_turns)
                    .ok_or(Error::Overflow)?;
                world.places.push(PlaceNode {
                    id,
                    name,
                    unread,
                    public_turns,
                });
            }
        }
        Ok(worlds)
    }

    pub async fn companion_search(
        &self,
        target: &Target,
        search: Search,
    ) -> Result<SearchResults, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        ensure_target(&mut tx, target).await?;
        search_in(&mut tx, target, &search).await
    }

    pub async fn companion_source(
        &self,
        target: &Target,
        source: Source,
    ) -> Result<Option<SourceContext>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        ensure_target(&mut tx, target).await?;
        if source.world_id != target.world_id
            || target
                .place_id
                .as_ref()
                .is_some_and(|place| place != &source.place_id)
        {
            return Ok(None);
        }
        let Some(event) = source_in(&mut tx, &source).await? else {
            return Ok(None);
        };
        let scoped = Target {
            world_id: source.world_id,
            place_id: Some(source.place_id),
        };
        let mut nearby = search_in(
            &mut tx,
            &scoped,
            &Search {
                keyword: String::new(),
                from: Some(source.position.saturating_sub(2).max(1)),
                through: Some(source.position.saturating_add(2)),
            },
        )
        .await?
        .events;
        nearby.retain(|other| other.source.event_id != source.event_id);
        Ok(Some(SourceContext { event, nearby }))
    }
}

async fn source_in(
    tx: &mut Transaction<'_, Sqlite>,
    source: &Source,
) -> Result<Option<PublicEvent>, Error> {
    sqlx::query_as::<_, Row>(
        "SELECT * FROM companion_public_events WHERE world_id=? AND place_id=? AND position=? AND event_id=?",
    )
    .bind(&source.world_id)
    .bind(&source.place_id)
    .bind(source.position)
    .bind(&source.event_id)
    .fetch_optional(&mut **tx)
    .await
    .map(|row| row.map(Row::event))
    .map_err(storage)
}

async fn search_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
    search: &Search,
) -> Result<SearchResults, Error> {
    check_range(search.from, search.through)?;
    let keyword = search.keyword.trim();
    if keyword.len() > 256 || keyword.contains('\0') {
        return Err(Error::InvalidInput);
    }
    search_keywords_in(tx, target, search, &[keyword]).await
}

async fn search_keywords_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
    search: &Search,
    keywords: &[&str],
) -> Result<SearchResults, Error> {
    check_range(search.from, search.through)?;
    let matches =
        |row: &Row| keywords.is_empty() || keywords.iter().any(|word| row.text.contains(*word));
    // Scope and bound the candidates before matching. The nearest two turns
    // are included only from the same place and within the requested interval.
    let candidates: Vec<Row> = sqlx::query_as(
        "SELECT * FROM companion_public_events
         WHERE world_id=?1 AND (?2 IS NULL OR place_id=?2) AND position>=?3 AND position<=?4
         ORDER BY sequence DESC LIMIT ?5",
    )
    .bind(&target.world_id)
    .bind(&target.place_id)
    .bind(search.from.unwrap_or(1))
    .bind(search.through.unwrap_or(i64::MAX))
    .bind(CANDIDATE_LIMIT + 1)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut limited = candidates.len() as i64 > CANDIDATE_LIMIT;
    let candidates = &candidates[..candidates.len().min(CANDIDATE_LIMIT as usize)];
    let recent = candidates.iter().take(6).cloned().map(Row::event).collect();
    let matched: Vec<_> = candidates
        .iter()
        .filter(|row| matches(row))
        .take(SEARCH_RESULTS + 1)
        .collect();
    let mut neighbors: Vec<_> = matched.iter().copied().take(SEARCH_RESULTS).collect();
    limited |= matched.len() > SEARCH_RESULTS;
    if keywords.iter().any(|word| !word.is_empty()) {
        for row in candidates {
            if !matches(row)
                && matched.iter().any(|hit| {
                    hit.place_id == row.place_id && hit.position.abs_diff(row.position) <= 2
                })
            {
                neighbors.push(row);
            }
            if neighbors.len() > SEARCH_RESULTS {
                limited = true;
                break;
            }
        }
    }
    neighbors.truncate(SEARCH_RESULTS);
    neighbors.sort_by_key(|row| (row.place_id.as_str(), row.position));
    let mut events = Vec::new();
    let mut bytes = 0;
    for row in neighbors {
        let event = row.clone().event();
        bytes += serde_json::to_vec(&event)
            .map_err(|_| Error::Storage)?
            .len()
            + 1;
        if bytes > REPORT_MAX_BYTES {
            limited = true;
            break;
        }
        events.push(event);
    }
    let (diaries, diaries_limited) = if keywords.iter().all(|word| word.is_empty()) {
        (Vec::new(), false)
    } else {
        reports::matching_diaries(tx, target, keywords, search.from, search.through).await?
    };
    Ok(SearchResults {
        events,
        recent,
        diaries,
        limited: limited || diaries_limited,
        missing_turns: missing_turns(tx, target, search.from, search.through).await?,
    })
}
