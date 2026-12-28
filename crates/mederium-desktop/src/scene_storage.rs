//! Shared allowlisted experience and publication receipts. No turn lottery,
//! financial account, runtime authority or transport is implemented here.
use mederium_domain::Error;
use mederium_engine::turn::Experience;
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
fn encoded(value: &impl Serialize) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|_| Error::InvalidInput)
}

pub(crate) fn experience_payload(e: &Experience) -> (&'static str, Value) {
    match e {
        Experience::Public(text) => ("Public", json!({"text":text})),
        Experience::OwnReflection(text) => ("SelfReflection", json!({"ownReflection":text})),
        Experience::MemorySummary(text) => ("MemorySummary", json!({"memorySummary":text})),
        Experience::OwnDecision(d) => (
            "SpeakingIntentDeclared",
            json!({"wantsToSpeak":d.wants,"speakingDesire":d.desire,"reason":d.reason,"currentActivity":d.current_activity}),
        ),
        Experience::OwnLottery { won } => (
            if *won {
                "SpeakingRightGranted"
            } else {
                "SpeakingRightDenied"
            },
            json!({"won":won}),
        ),
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedEvent {
    pub speaker_id: Option<String>,
    pub sequence: i64,
    /// Exact SQLite key for JavaScript row identity and pagination.
    pub sequence_key: String,
    pub turn_number: i64,
    pub kind: String,
    pub text: String,
    pub speaker: Option<String>,
}
#[derive(Serialize)]
pub struct ThemeNotice {
    pub id: String,
    pub text: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Membership {
    pub agent_id: String,
    pub present: bool,
    pub revision: i64,
}

pub(crate) fn publication_input(text: &str) -> Result<&str, Error> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 4000 || text.len() > 16384 {
        return Err(Error::InvalidInput);
    }
    Ok(text)
}

pub(crate) async fn apply_theme(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    text: &str,
) -> Result<(), Error> {
    let text = publication_input(text)?;
    if command.is_empty() {
        return Err(Error::InvalidInput);
    }
    let fingerprint = encoded(&json!({"theme":text}))?;
    if receipt_exists(tx, command, &fingerprint).await? {
        return Ok(());
    }
    // Themes enter the publication queue even while no turn can run.
    save_receipt(tx, command, &fingerprint).await?;
    sqlx::query(
        "INSERT INTO publication_pending(command_id,kind,text) VALUES(?,'ThemeIntroduced',?)",
    )
    .bind(command)
    .bind(text)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(())
}

pub(crate) async fn apply_scene(
    tx: &mut Transaction<'_, Sqlite>,
    command: &str,
    world_id: &str,
    place_id: &str,
    text: &str,
) -> Result<(), Error> {
    let text = publication_input(text)?;
    let fingerprint = encoded(&json!({"scene":text,"worldId":world_id,"placeId":place_id}))?;
    if receipt_exists(tx, command, &fingerprint).await? {
        return Ok(());
    }
    let owns_place: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM places p WHERE p.id=? AND p.world_id=?
         AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=p.world_id))",
    )
    .bind(place_id)
    .bind(world_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !owns_place {
        return Err(Error::Conflict);
    }
    save_receipt(tx, command, &fingerprint).await?;
    sqlx::query(
        "INSERT INTO management_receipt_scopes(command_id,world_id) VALUES(?,?)
         ON CONFLICT(command_id) DO UPDATE SET world_id=excluded.world_id",
    )
    .bind(command)
    .bind(world_id)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    let sequence: i64 = sqlx::query_scalar(
        "INSERT INTO publication_pending(command_id,kind,text) VALUES(?,'SceneIntroduced',?)
         RETURNING sequence",
    )
    .bind(command)
    .bind(text)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    sqlx::query("INSERT INTO publication_places(sequence,place_id) VALUES(?,?)")
        .bind(sequence)
        .bind(place_id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

pub(crate) async fn receipt_exists(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    fingerprint: &str,
) -> Result<bool, Error> {
    let existing: Option<String> =
        sqlx::query_scalar("SELECT fingerprint FROM management_receipts WHERE id=?")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    match existing {
        Some(old) if old == fingerprint => Ok(true),
        Some(_) => Err(Error::Conflict),
        None => Ok(false),
    }
}
pub(crate) async fn save_receipt(
    tx: &mut Transaction<'_, Sqlite>,
    id: &str,
    fingerprint: &str,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO management_receipts VALUES(?,?)")
        .bind(id)
        .bind(fingerprint)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
