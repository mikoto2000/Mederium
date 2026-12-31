use super::*;
use mederium_domain::companion::prefix_that_fits;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum ClaimKind {
    Observed,
    Planned,
    Inferred,
    Missing,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Claim {
    pub kind: ClaimKind,
    pub text: String,
    pub sources: Vec<Source>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Position {
    pub place_id: String,
    pub position: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub operation_id: String,
    pub target: Target,
    pub saved_ms: i64,
    pub speaker: String,
    pub question: Option<String>,
    pub claims: Vec<Claim>,
    pub coverage: Vec<Position>,
    pub missing_turns: i64,
    pub remaining_turns: i64,
    pub version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrozenReport {
    pub target: Target,
    pub profile_revision: i64,
    pub missing_turns: i64,
    pub remaining_turns: i64,
    pub events: Vec<PublicEvent>,
    pub coverage: Vec<Position>,
    #[serde(skip)]
    pub(super) turn_ids: Vec<String>,
    #[serde(skip)]
    pub(super) mark_unread: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiaryCandidate {
    pub coverage: Vec<Position>,
    pub missing_turns: i64,
    pub remaining_turns: i64,
    pub confirmed_positions: Vec<DiaryConfirmedPosition>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiaryConfirmedPosition {
    pub place_id: String,
    pub through: i64,
    pub waiting_for_public_turn: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Answer {
    pub claims: Vec<Claim>,
    pub coverage: Vec<Position>,
}

impl Answer {
    pub(super) fn validated(
        &self,
        allowed: &[PublicEvent],
        coverage: &[Position],
    ) -> Result<(), Error> {
        if self.claims.is_empty() || self.claims.len() > 24 {
            return Err(Error::InvalidInput);
        }
        for claim in &self.claims {
            if claim.text.trim().is_empty()
                || claim.text.len() > 1800
                || claim.sources.len() > 12
                || (matches!(claim.kind, ClaimKind::Observed | ClaimKind::Planned)
                    && claim.sources.is_empty())
                || claim
                    .sources
                    .iter()
                    .any(|source| !allowed.iter().any(|event| &event.source == source))
            {
                return Err(Error::InvalidInput);
            }
        }
        let unique: HashSet<_> = self
            .coverage
            .iter()
            .map(|p| (&p.place_id, p.position))
            .collect();
        let supported: HashSet<_> = self
            .claims
            .iter()
            .filter(|claim| matches!(claim.kind, ClaimKind::Observed | ClaimKind::Planned))
            .flat_map(|claim| &claim.sources)
            .map(|source| (&source.place_id, source.position))
            .collect();
        if unique.len() != self.coverage.len()
            || self.coverage.iter().any(|p| {
                !coverage
                    .iter()
                    .any(|range| range.place_id == p.place_id && range.position == p.position)
            })
            || (self.coverage.is_empty() && !coverage.is_empty())
            || !unique.is_subset(&supported)
        {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }
}

fn decode_entry(body: String) -> Result<Entry, Error> {
    serde_json::from_str(&body).map_err(|_| Error::Storage)
}

#[derive(Clone, Copy)]
pub(super) struct SecondaryRange {
    from: i64,
    through: i64,
}

impl SecondaryRange {
    pub(super) fn from_bounds(from: Option<i64>, through: Option<i64>) -> Option<Self> {
        (from.is_some() || through.is_some()).then_some(Self {
            from: from.unwrap_or(1),
            through: through.unwrap_or(i64::MAX),
        })
    }

    pub(super) async fn project_claims(
        self,
        tx: &mut Transaction<'_, Sqlite>,
        target: &Target,
        claims: Vec<Claim>,
    ) -> Result<Vec<Claim>, Error> {
        let mut visible = Vec::new();
        'claims: for claim in claims {
            if claim.sources.is_empty() {
                continue;
            }
            for source in &claim.sources {
                if source.world_id != target.world_id
                    || target
                        .place_id
                        .as_ref()
                        .is_some_and(|place| place != &source.place_id)
                    || !(self.from..=self.through).contains(&source.position)
                    || source_in(tx, source).await?.is_none()
                {
                    // The prose may mix all of its sources. Keep it intact
                    // only when every cited event is inside the approved scope.
                    continue 'claims;
                }
            }
            visible.push(claim);
        }
        Ok(visible)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiaryMatch {
    pub operation_id: String,
    pub saved_ms: i64,
    pub speaker: String,
    pub claims: Vec<Claim>,
    pub coverage: Vec<Position>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing_turns: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_turns: Option<i64>,
}

pub(super) async fn matching_diaries(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
    keywords: &[&str],
    from: Option<i64>,
    through: Option<i64>,
) -> Result<(Vec<DiaryMatch>, bool), Error> {
    const PAGE: i64 = 128;
    const RESULTS: usize = 5;
    let range = SecondaryRange::from_bounds(from, through);
    let terms = serde_json::to_string(keywords).map_err(|_| Error::Storage)?;
    let mut cursor = i64::MAX;
    let mut scanned = 0;
    let mut matched = Vec::new();
    loop {
        // Bound the target index scan before inspecting JSON. Only text and
        // position candidates cross into Rust, where live sources are checked.
        let page = PAGE.min(CANDIDATE_LIMIT + 1 - scanned);
        let rows: Vec<(i64, Option<String>)> = sqlx::query_as(
            "WITH page AS MATERIALIZED (
                SELECT sequence,receipt FROM companion_history
                WHERE world_id=?1 AND place_id IS ?2 AND mode='Diary' AND sequence<?3
                ORDER BY sequence DESC LIMIT ?4
             )
             SELECT sequence, CASE WHEN EXISTS(
                SELECT 1 FROM json_each(receipt,'$.claims') AS claim
                WHERE EXISTS(SELECT 1 FROM json_each(?5) AS term WHERE instr(claim.value->>'text',term.value)>0)
                AND (?6 IS NULL OR (
                    json_array_length(claim.value,'$.sources')>0
                    AND NOT EXISTS(
                        SELECT 1 FROM json_each(claim.value,'$.sources') AS source
                        WHERE coalesce(source.value->>'position',0) NOT BETWEEN ?6 AND ?7
                    )
                ))
             ) THEN receipt END
             FROM page ORDER BY sequence DESC",
        )
        .bind(&target.world_id)
        .bind(&target.place_id)
        .bind(cursor)
        .bind(page)
        .bind(&terms)
        .bind(range.map(|range| range.from))
        .bind(range.map(|range| range.through))
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?;
        let exhausted = (rows.len() as i64) < page;
        for (sequence, candidate) in rows {
            if scanned == CANDIDATE_LIMIT {
                return Ok((matched, true));
            }
            scanned += 1;
            cursor = sequence;
            let Some(body) = candidate else { continue };
            let mut entry = decode_entry(body)?;
            if let Some(range) = range {
                entry.claims = range.project_claims(tx, target, entry.claims).await?;
                if !entry
                    .claims
                    .iter()
                    .any(|claim| keywords.iter().any(|term| claim.text.contains(*term)))
                {
                    continue;
                }
                entry.coverage.retain(|position| {
                    entry.claims.iter().any(|claim| {
                        claim.sources.iter().any(|source| {
                            source.place_id == position.place_id
                                && source.position == position.position
                        })
                    })
                });
            }
            if matched.len() == RESULTS {
                return Ok((matched, true));
            }
            // Diary-wide counts have no position-level provenance in an excerpt.
            matched.push(DiaryMatch {
                operation_id: entry.operation_id,
                saved_ms: entry.saved_ms,
                speaker: entry.speaker,
                claims: entry.claims,
                coverage: entry.coverage,
                missing_turns: range.is_none().then_some(entry.missing_turns),
                remaining_turns: range.is_none().then_some(entry.remaining_turns),
            });
        }
        if exhausted {
            return Ok((matched, false));
        }
    }
}

pub(crate) async fn history_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
    diary: bool,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<HistoryRow>, Error> {
    let entries: Vec<(i64, String)> = sqlx::query_as(
        "SELECT sequence,receipt FROM companion_history
         WHERE world_id=? AND place_id IS ? AND mode=? AND sequence<?
         ORDER BY sequence DESC LIMIT ?",
    )
    .bind(&target.world_id)
    .bind(&target.place_id)
    .bind(if diary { "Diary" } else { "Chat" })
    .bind(before.unwrap_or(i64::MAX))
    .bind(limit)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    entries
        .into_iter()
        .map(|(sequence, body)| {
            Ok(HistoryRow {
                cursor: sequence.to_string(),
                entry: decode_entry(body)?,
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub cursor: String,
    pub entry: Entry,
}

pub(crate) async fn freeze_report_in(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
    range: Option<(i64, i64)>,
) -> Result<FrozenReport, Error> {
    ensure_target(tx, target).await?;
    let (from, through) = range.map_or((None, None), |(from, through)| (Some(from), Some(through)));
    check_range(from, through)?;
    let candidates: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "WITH turns AS (
            SELECT e.turn_id,e.place_id,e.position,min(e.sequence) AS first
            FROM companion_public_events e
            WHERE e.world_id=?1 AND (?2 IS NULL OR e.place_id=?2) AND e.position>=?3 AND e.position<=?4
              AND (?5=0 OR NOT EXISTS(SELECT 1 FROM companion_reviewed c WHERE c.turn_id=e.turn_id))
            GROUP BY e.turn_id,e.place_id,e.position
         )
         SELECT turn_id,place_id,position,count(*) OVER() FROM turns
         ORDER BY first,place_id,position LIMIT ?6",
    )
    .bind(&target.world_id)
    .bind(&target.place_id)
    .bind(from.unwrap_or(1))
    .bind(through.unwrap_or(i64::MAX))
    .bind(range.is_none())
    .bind(REPORT_MAX_TURNS as i64)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let total = candidates.first().map_or(0, |row| row.3);
    let ids: Vec<_> = candidates.iter().map(|row| &row.0).collect();
    let mut events_by_turn: HashMap<String, Vec<PublicEvent>> = HashMap::new();
    let events: Vec<Row> = sqlx::query_as(
        "SELECT e.* FROM json_each(?) wanted
         JOIN companion_public_events e ON e.turn_id=wanted.value ORDER BY e.sequence",
    )
    .bind(serde_json::to_string(&ids).map_err(|_| Error::Storage)?)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    for row in events {
        events_by_turn
            .entry(row.turn_id.clone())
            .or_default()
            .push(row.event());
    }
    let sizes = candidates
        .iter()
        .map(|(id, _, _, _)| {
            serde_json::to_vec(&events_by_turn[id])
                .map(|data| data.len())
                .map_err(|_| Error::Storage)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let count = prefix_that_fits(sizes, REPORT_MAX_TURNS, REPORT_MAX_BYTES - 2);
    let mut report = FrozenReport {
        target: target.clone(),
        profile_revision: profile_in(tx).await?.revision,
        missing_turns: missing_turns(tx, target, from, through).await?,
        remaining_turns: total - count as i64,
        events: Vec::new(),
        coverage: Vec::new(),
        turn_ids: Vec::new(),
        mark_unread: range.is_none(),
    };
    for (id, place, position, _) in candidates.into_iter().take(count) {
        report.events.extend(
            events_by_turn
                .remove(&id)
                .ok_or(Error::InvariantViolation)?,
        );
        report.coverage.push(Position {
            place_id: place,
            position,
        });
        report.turn_ids.push(id);
    }
    Ok(report)
}

async fn diary_confirmed_positions(
    tx: &mut Transaction<'_, Sqlite>,
    target: &Target,
) -> Result<Vec<DiaryConfirmedPosition>, Error> {
    // Positions are unique and positive within a place. After the first gap,
    // the position is larger than its row number for every subsequent row.
    let rows: Vec<(String, i64, bool)> = sqlx::query_as(
        "WITH places_in_scope AS (
            SELECT id FROM places WHERE world_id=?1 AND (?2 IS NULL OR id=?2)
         ), ordered_confirmed AS (
            SELECT p.place_id,p.position,
                   row_number() OVER(PARTITION BY p.place_id ORDER BY p.position) AS ordinal
            FROM places_in_scope s
            JOIN observation_turn_positions p ON p.place_id=s.id
            JOIN companion_reviewed r ON r.turn_id=p.turn_id
            WHERE EXISTS(
                SELECT 1 FROM companion_public_events e
                WHERE e.turn_id=p.turn_id AND e.world_id=?1 AND e.place_id=p.place_id
            )
         ), prefix AS (
            SELECT place_id,max(position) AS last_position
            FROM ordered_confirmed WHERE position=ordinal GROUP BY place_id
         ), progress AS (
            SELECT s.id AS place_id,coalesce(prefix.last_position,0) AS last_position
            FROM places_in_scope s LEFT JOIN prefix ON prefix.place_id=s.id
         )
         SELECT g.place_id,g.last_position,
            EXISTS(
                SELECT 1 FROM observation_turn_positions p
                WHERE p.place_id=g.place_id AND p.position>g.last_position
            ) AND NOT EXISTS(
                SELECT 1 FROM observation_turn_positions p
                JOIN companion_public_events e ON e.turn_id=p.turn_id
                WHERE p.place_id=g.place_id AND p.position=g.last_position+1
                    AND e.world_id=?1 AND e.place_id=p.place_id
            )
         FROM progress g ORDER BY g.place_id",
    )
    .bind(&target.world_id)
    .bind(&target.place_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(rows
        .into_iter()
        .map(
            |(place_id, through, waiting_for_public_turn)| DiaryConfirmedPosition {
                place_id,
                through,
                waiting_for_public_turn,
            },
        )
        .collect())
}

impl Generation2Store {
    pub async fn companion_receipt(&self, id: &str) -> Result<Option<Entry>, Error> {
        let parsed = uuid::Uuid::parse_str(id).map_err(|_| Error::InvalidInput)?;
        if parsed.to_string() != id {
            return Err(Error::InvalidInput);
        }
        sqlx::query_scalar("SELECT receipt FROM companion_history WHERE operation_id=?")
            .bind(id)
            .fetch_optional(&self.resources().pool)
            .await
            .map_err(storage)?
            .map(decode_entry)
            .transpose()
    }

    pub async fn companion_history(
        &self,
        target: &Target,
        diary: bool,
        before: Option<String>,
    ) -> Result<Vec<HistoryRow>, Error> {
        let before = before
            .map(|value| value.parse::<i64>().map_err(|_| Error::InvalidInput))
            .transpose()?;
        if before.is_some_and(|value| value < 1) {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        ensure_target(&mut tx, target).await?;
        history_in(&mut tx, target, diary, before, 30).await
    }

    pub async fn companion_diary_candidate(
        &self,
        target: &Target,
    ) -> Result<DiaryCandidate, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        let report = freeze_report_in(&mut tx, target, None).await?;
        let confirmed_positions = diary_confirmed_positions(&mut tx, target).await?;
        Ok(DiaryCandidate {
            coverage: report.coverage,
            missing_turns: report.missing_turns,
            remaining_turns: report.remaining_turns,
            confirmed_positions,
        })
    }

    pub async fn preview_companion_report(
        &self,
        target: &Target,
        range: Option<(i64, i64)>,
    ) -> Result<FrozenReport, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        freeze_report_in(&mut tx, target, range).await
    }
}

pub(crate) async fn save_answer_in(
    tx: &mut Transaction<'_, Sqlite>,
    entry: &Entry,
    answer: &Answer,
    events: &[PublicEvent],
    report: Option<&FrozenReport>,
) -> Result<Entry, Error> {
    ensure_target(tx, &entry.target).await?;
    if let Some(body) =
        sqlx::query_scalar("SELECT receipt FROM companion_history WHERE operation_id=?")
            .bind(&entry.operation_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
    {
        let previous = decode_entry(body)?;
        if previous.target != entry.target || previous.question != entry.question {
            return Err(Error::Conflict);
        }
        return Ok(previous);
    }
    answer.validated(events, report.map_or(&[], |report| &report.coverage))?;
    let mut entry = entry.clone();
    entry.claims = answer.claims.clone();
    entry.coverage = answer.coverage.clone();
    if let Some(report) = report {
        entry.remaining_turns += (report.coverage.len() - entry.coverage.len()) as i64;
    }
    for claim in &entry.claims {
        for source in &claim.sources {
            if source_in(tx, source).await?.is_none() {
                return Err(Error::Conflict);
            }
        }
    }
    if let Some(report) = report {
        for event in &report.events {
            if entry
                .coverage
                .iter()
                .any(|p| p.place_id == event.source.place_id && p.position == event.source.position)
                && source_in(tx, &event.source).await?.is_none()
            {
                return Err(Error::Conflict);
            }
        }
    }
    let saved = sqlx::query(
        "INSERT INTO companion_history(operation_id,world_id,place_id,mode,receipt) VALUES(?,?,?,?,?)",
    )
    .bind(&entry.operation_id)
    .bind(&entry.target.world_id)
    .bind(&entry.target.place_id)
    .bind(if report.is_some() { "Diary" } else { "Chat" })
    .bind(serde_json::to_string(&entry).map_err(|_| Error::Storage)?)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    if let Some(report) = report {
        if report.mark_unread {
            for (position, id) in report.coverage.iter().zip(&report.turn_ids) {
                if entry
                    .coverage
                    .iter()
                    .any(|p| p.place_id == position.place_id && p.position == position.position)
                {
                    sqlx::query("INSERT OR IGNORE INTO companion_reviewed VALUES(?)")
                        .bind(id)
                        .execute(&mut **tx)
                        .await
                        .map_err(storage)?;
                }
            }
        }
        let capacity = profile_in(tx).await?.memory_bytes;
        if capacity > 0 {
            let memo: Vec<_> = entry
                .claims
                .iter()
                .filter(|c| !c.sources.is_empty())
                .take(3)
                .collect();
            if !memo.is_empty() {
                let body = serde_json::to_string(&memo).map_err(|_| Error::Storage)?;
                if body.len() <= capacity {
                    sqlx::query("INSERT INTO companion_memos VALUES(?,?,?)")
                        .bind(saved.last_insert_rowid())
                        .bind(&body)
                        .bind(body.len() as i64)
                        .execute(&mut **tx)
                        .await
                        .map_err(storage)?;
                }
            }
            prune_memos(tx, capacity).await?;
        }
    }
    Ok(entry)
}
