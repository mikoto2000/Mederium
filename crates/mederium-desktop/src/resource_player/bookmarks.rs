use super::{
    history::{decimal_key, public_rows, require_selection, CURSOR_EXISTS},
    storage, OBSERVATION_PAGE_SIZE,
};
use crate::generation2::Generation2Store;
use mederium_domain::Error;
use serde::Serialize;
use sqlx::{sqlite::SqliteRow, Row};

const BOOKMARK_PAGE: &str = concat!(
    "WITH public_rows AS (",
    public_rows!(),
    ")
     SELECT e.sequence,e.position,e.kind,e.text,e.speaker,1 AS saved
     FROM observation_bookmarks b JOIN public_rows e ON e.sequence=b.event_sequence
     WHERE b.place_id=?2 AND b.event_sequence<=?3
     ORDER BY b.event_sequence DESC LIMIT ?4"
);

const TURN_RECORDS: &str = concat!(
    "WITH public_rows AS (",
    public_rows!(),
    ")
     SELECT e.sequence,e.position,e.kind,e.text,e.speaker,b.event_sequence IS NOT NULL AS saved
     FROM public_rows e LEFT JOIN observation_bookmarks b
       ON b.event_sequence=e.sequence AND b.place_id=?2
     WHERE e.position=?3 ORDER BY e.sequence"
);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationTurnRecord {
    pub sequence_key: String,
    pub turn_number: i64,
    pub kind: String,
    pub text: String,
    pub speaker: Option<String>,
    pub saved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservationBookmarkPage {
    pub records: Vec<ObservationTurnRecord>,
    pub next_before_sequence: Option<String>,
}

fn record(row: SqliteRow) -> Result<ObservationTurnRecord, Error> {
    Ok(ObservationTurnRecord {
        sequence_key: row
            .try_get::<i64, _>("sequence")
            .map_err(storage)?
            .to_string(),
        turn_number: row.try_get("position").map_err(storage)?,
        kind: row.try_get("kind").map_err(storage)?,
        text: row.try_get("text").map_err(storage)?,
        speaker: row.try_get("speaker").map_err(storage)?,
        saved: row.try_get("saved").map_err(storage)?,
    })
}

impl Generation2Store {
    pub async fn observation_bookmarks(
        &self,
        world_id: &str,
        place_id: &str,
        before_sequence: Option<&str>,
    ) -> Result<ObservationBookmarkPage, Error> {
        let through = before_sequence
            .map(decimal_key)
            .transpose()?
            .map_or(i64::MAX, |before| before - 1);
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        require_selection(&mut tx, world_id, place_id).await?;
        let mut records = sqlx::query(BOOKMARK_PAGE)
            .bind(world_id)
            .bind(place_id)
            .bind(through)
            .bind((OBSERVATION_PAGE_SIZE + 1) as i64)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?
            .into_iter()
            .map(record)
            .collect::<Result<Vec<_>, _>>()?;
        let next_before_sequence = if records.len() > OBSERVATION_PAGE_SIZE {
            records.truncate(OBSERVATION_PAGE_SIZE);
            records.last().map(|entry| entry.sequence_key.clone())
        } else {
            None
        };
        tx.commit().await.map_err(storage)?;
        Ok(ObservationBookmarkPage {
            records,
            next_before_sequence,
        })
    }

    pub async fn observation_turn_records(
        &self,
        world_id: &str,
        place_id: &str,
        turn_number: i64,
    ) -> Result<Vec<ObservationTurnRecord>, Error> {
        if turn_number <= 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        require_selection(&mut tx, world_id, place_id).await?;
        let records = sqlx::query(TURN_RECORDS)
            .bind(world_id)
            .bind(place_id)
            .bind(turn_number)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?
            .into_iter()
            .map(record)
            .collect::<Result<Vec<_>, _>>()?;
        tx.commit().await.map_err(storage)?;
        Ok(records)
    }

    pub async fn set_observation_bookmark(
        &self,
        world_id: &str,
        place_id: &str,
        sequence_key: &str,
        saved: bool,
    ) -> Result<(), Error> {
        let sequence = decimal_key(sequence_key)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        require_selection(&mut tx, world_id, place_id).await?;
        let eligible = sqlx::query_scalar::<_, bool>(CURSOR_EXISTS)
            .bind(world_id)
            .bind(place_id)
            .bind(sequence)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if !eligible {
            return Err(Error::Conflict);
        }
        if saved {
            sqlx::query(
                "INSERT INTO observation_bookmarks(event_sequence,place_id) VALUES(?,?)
                 ON CONFLICT(event_sequence) DO NOTHING",
            )
            .bind(sequence)
            .bind(place_id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        } else {
            sqlx::query("DELETE FROM observation_bookmarks WHERE event_sequence=? AND place_id=?")
                .bind(sequence)
                .bind(place_id)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)
    }
}
