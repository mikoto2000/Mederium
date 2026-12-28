use super::{storage, ObservationPage, OBSERVATION_PAGE_SIZE};
use crate::{generation2::Generation2Store, scene_storage::PublishedEvent};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqliteRow, Row, Sqlite, Transaction};

const CONTEXT_SIDE: i64 = 25;
const MAX_KEYWORD_LENGTH: usize = 256;

// The companion view supplies the public event boundary. Use the published
// activity sentence here so the actor's name at the time stays in the history.
macro_rules! public_rows {
    () => {
        "
    SELECT v.sequence,v.position,v.kind,
           CASE
             WHEN v.kind='ActivityChanged'
              AND json_type(CASE WHEN json_valid(e.payload) THEN e.payload END,'$.text')='text'
             THEN e.payload->>'text'
             ELSE v.text
           END AS text,
           CASE WHEN typeof(v.speaker)='text' THEN v.speaker END AS speaker,
           CASE WHEN v.kind NOT IN ('SilenceRecorded','SceneIntroduced')
                THEN e.subject_agent_id END AS subject
    FROM companion_public_events v JOIN simulation_events e ON e.sequence=v.sequence
    JOIN selected_observation_place s ON s.world_id=v.world_id AND s.id=v.place_id
    WHERE v.world_id=?1 AND v.place_id=?2"
    };
}
pub(super) use public_rows;

const SEARCH_PAGE: &str = concat!(
    "WITH public_rows AS (",
    public_rows!(),
    ")
    SELECT sequence,position,kind,text,speaker,subject FROM public_rows
    WHERE (?3 IS NULL OR sequence<?3)
      AND (?4 IS NULL OR instr(text,?4)>0 OR instr(speaker,?4)>0)
      AND (?5 IS NULL OR subject=?5)
      AND (?6 IS NULL OR position>=?6)
      AND (?7 IS NULL OR position<=?7)
    ORDER BY sequence DESC LIMIT ?8"
);

pub(super) const CURSOR_EXISTS: &str =
    concat!("SELECT EXISTS(", public_rows!(), " AND v.sequence=?3)");
const CONTEXT_BEFORE: &str = concat!(
    public_rows!(),
    " AND v.sequence<?3 ORDER BY v.sequence DESC LIMIT ?4"
);

const CONTEXT_FROM_TARGET: &str = concat!(
    public_rows!(),
    " AND v.sequence>=?3 ORDER BY v.sequence LIMIT ?4"
);

const RESIDENT_OPTIONS: &str = concat!(
    "WITH public_rows AS (",
    public_rows!(),
    ")
    SELECT known.id,COALESCE(a.data->>'name',max(known.speaker),known.id) AS name
    FROM (
        SELECT subject AS id,max(speaker) AS speaker
        FROM public_rows WHERE subject IS NOT NULL GROUP BY subject
        UNION
        SELECT l.agent_id,NULL FROM resident_placements l
        JOIN memberships m ON m.agent_id=l.agent_id AND m.present=1
        JOIN agents a ON a.id=l.agent_id AND a.world_id=?1
        WHERE l.place_id=?2
          AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=l.agent_id)
    ) known
    LEFT JOIN agents a ON a.id=known.id AND a.world_id=?1
    GROUP BY known.id
    ORDER BY name,known.id"
);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservationSearchCriteria {
    pub keyword: Option<String>,
    pub agent_id: Option<String>,
    pub first_turn: Option<String>,
    pub last_turn: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservationHistoryDestination {
    pub world_id: String,
    pub place_id: String,
    pub sequence_key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationSearchResident {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationSearchPage {
    pub events: Vec<PublishedEvent>,
    pub has_older: bool,
    pub residents: Vec<ObservationSearchResident>,
}

pub(super) fn decimal_key(value: &str) -> Result<i64, Error> {
    let key = value.parse::<i64>().map_err(|_| Error::InvalidInput)?;
    if key <= 0 || key.to_string() != value {
        return Err(Error::InvalidInput);
    }
    Ok(key)
}

pub(super) async fn require_selection(
    tx: &mut Transaction<'_, Sqlite>,
    world: &str,
    place: &str,
) -> Result<(), Error> {
    let selected: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM selected_observation_place WHERE world_id=? AND id=?)",
    )
    .bind(world)
    .bind(place)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !selected {
        return Err(Error::Conflict);
    }
    Ok(())
}

fn project(row: SqliteRow) -> Result<PublishedEvent, Error> {
    let sequence: i64 = row.try_get("sequence").map_err(storage)?;
    Ok(PublishedEvent {
        sequence,
        sequence_key: sequence.to_string(),
        turn_number: row.try_get("position").map_err(storage)?,
        kind: row.try_get("kind").map_err(storage)?,
        text: row.try_get("text").map_err(storage)?,
        speaker: row.try_get("speaker").map_err(storage)?,
        speaker_id: row.try_get("subject").map_err(storage)?,
    })
}

impl Generation2Store {
    pub async fn search_observation_history(
        &self,
        world_id: &str,
        place_id: &str,
        criteria: Option<ObservationSearchCriteria>,
        before_sequence: Option<&str>,
    ) -> Result<ObservationSearchPage, Error> {
        let before = before_sequence.map(decimal_key).transpose()?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        require_selection(&mut tx, world_id, place_id).await?;

        let mut page = ObservationSearchPage {
            events: Vec::new(),
            has_older: false,
            residents: Vec::new(),
        };
        if let Some(criteria) = criteria {
            let keyword = criteria
                .keyword
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let agent = criteria.agent_id.as_deref().filter(|s| !s.is_empty());
            let first = criteria
                .first_turn
                .as_deref()
                .map(decimal_key)
                .transpose()?;
            let last = criteria.last_turn.as_deref().map(decimal_key).transpose()?;
            if keyword.is_some_and(|s| s.chars().count() > MAX_KEYWORD_LENGTH)
                || matches!((first, last), (Some(start), Some(end)) if start > end)
            {
                return Err(Error::InvalidInput);
            }
            if let Some(key) = before {
                let found: bool = sqlx::query_scalar(CURSOR_EXISTS)
                    .bind(world_id)
                    .bind(place_id)
                    .bind(key)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
                if !found {
                    return Err(Error::Conflict);
                }
            }
            if keyword.is_some() || agent.is_some() || first.is_some() || last.is_some() {
                let mut rows = sqlx::query(SEARCH_PAGE)
                    .bind(world_id)
                    .bind(place_id)
                    .bind(before)
                    .bind(keyword)
                    .bind(agent)
                    .bind(first)
                    .bind(last)
                    .bind((OBSERVATION_PAGE_SIZE + 1) as i64)
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(storage)?;
                page.has_older = rows.len() > OBSERVATION_PAGE_SIZE;
                rows.truncate(OBSERVATION_PAGE_SIZE);
                page.events = rows.into_iter().map(project).collect::<Result<_, _>>()?;
            }
        } else {
            if before.is_some() {
                return Err(Error::InvalidInput);
            }
            page.residents = sqlx::query_as::<_, (String, String)>(RESIDENT_OPTIONS)
                .bind(world_id)
                .bind(place_id)
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?
                .into_iter()
                .map(|(id, name)| ObservationSearchResident { id, name })
                .collect();
        }
        tx.commit().await.map_err(storage)?;
        Ok(page)
    }

    pub async fn observation_context(
        &self,
        destination: ObservationHistoryDestination,
    ) -> Result<ObservationPage, Error> {
        let ObservationHistoryDestination {
            world_id,
            place_id,
            sequence_key,
        } = destination;
        let key = decimal_key(&sequence_key)?;
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        require_selection(&mut tx, &world_id, &place_id).await?;
        let following = sqlx::query(CONTEXT_FROM_TARGET)
            .bind(&world_id)
            .bind(&place_id)
            .bind(key)
            .bind(CONTEXT_SIDE + 1)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
        if following.first().map(|r| r.get::<i64, _>("sequence")) != Some(key) {
            return Err(Error::Conflict);
        }
        let mut preceding = sqlx::query(CONTEXT_BEFORE)
            .bind(&world_id)
            .bind(&place_id)
            .bind(key)
            .bind(CONTEXT_SIDE + 1)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
        let has_older = preceding.len() > CONTEXT_SIDE as usize;
        preceding.truncate(CONTEXT_SIDE as usize);
        let events = preceding
            .into_iter()
            .rev()
            .chain(following)
            .map(project)
            .collect::<Result<_, _>>()?;
        tx.commit().await.map_err(storage)?;
        Ok(ObservationPage { events, has_older })
    }
}
