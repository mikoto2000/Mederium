use super::{storage, OBSERVATION_PAGE_SIZE};
use crate::generation2::Generation2Store;
use mederium_domain::Error;
use serde::Serialize;
use sqlx::{sqlite::SqliteRow, Row, Sqlite, Transaction};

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

fn record(row: SqliteRow) -> ObservationTurnRecord {
    ObservationTurnRecord {
        sequence_key: row.get::<i64, _>("sequence").to_string(),
        turn_number: row.get("position"),
        kind: row.get("kind"),
        text: row.get("text"),
        speaker: row.get("speaker"),
        saved: row.get("saved"),
    }
}

fn sequence(key: &str) -> Result<i64, Error> {
    let value = key.parse::<i64>().map_err(|_| Error::InvalidInput)?;
    if value <= 0 || value.to_string() != key {
        return Err(Error::InvalidInput);
    }
    Ok(value)
}

async fn require_selected_place(
    tx: &mut Transaction<'_, Sqlite>,
    world_id: &str,
    place_id: &str,
) -> Result<(), Error> {
    let selected = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM selected_observation_place WHERE world_id=? AND id=?)",
    )
    .bind(world_id)
    .bind(place_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !selected {
        return Err(Error::Conflict);
    }
    Ok(())
}

impl Generation2Store {
    pub async fn observation_bookmarks(
        &self,
        world_id: &str,
        place_id: &str,
        before_sequence: Option<&str>,
    ) -> Result<ObservationBookmarkPage, Error> {
        let through = before_sequence
            .map(sequence)
            .transpose()?
            .map_or(i64::MAX, |before| before - 1);
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        require_selected_place(&mut tx, world_id, place_id).await?;
        // Reuse the finalized public projection used by the companion. Only
        // the selected fields cross IPC, and reading here does not mark a turn reviewed.
        let mut records: Vec<_> = sqlx::query(
            "SELECT e.sequence,e.position,e.kind,e.text,e.speaker,1 AS saved
             FROM observation_bookmarks b JOIN companion_public_events e
               ON e.sequence=b.event_sequence AND e.place_id=b.place_id
             WHERE b.place_id=? AND b.event_sequence<=? AND e.world_id=?
             ORDER BY b.event_sequence DESC LIMIT ?",
        )
        .bind(place_id)
        .bind(through)
        .bind(world_id)
        .bind((OBSERVATION_PAGE_SIZE + 1) as i64)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?
        .into_iter()
        .map(record)
        .collect();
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
        require_selected_place(&mut tx, world_id, place_id).await?;
        let records = sqlx::query(
            "SELECT e.sequence,e.position,e.kind,e.text,e.speaker,b.event_sequence IS NOT NULL AS saved
             FROM companion_public_events e LEFT JOIN observation_bookmarks b
               ON b.event_sequence=e.sequence AND b.place_id=e.place_id
             WHERE e.world_id=? AND e.place_id=? AND e.position=?
             ORDER BY e.sequence",
        )
        .bind(world_id)
        .bind(place_id)
        .bind(turn_number)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?
        .into_iter()
        .map(record)
        .collect();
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
        let sequence = sequence(sequence_key)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        require_selected_place(&mut tx, world_id, place_id).await?;
        let eligible = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM companion_public_events WHERE sequence=? AND world_id=? AND place_id=?)",
        )
        .bind(sequence)
        .bind(world_id)
        .bind(place_id)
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
