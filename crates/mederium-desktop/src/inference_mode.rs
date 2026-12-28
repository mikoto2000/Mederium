//! Explicit selection only. Persisting a mode never grants a dispatch permit.
use crate::storage::SqliteStore;
use mederium_domain::Error;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum InferenceMode {
    Disabled,
    Native,
}
impl InferenceMode {
    fn name(self) -> &'static str {
        match self {
            Self::Disabled => "Disabled",
            Self::Native => "Native",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InferenceModeSetting {
    pub mode: InferenceMode,
    pub revision: i64,
}
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
impl SqliteStore {
    pub async fn inference_mode(&self) -> Result<InferenceModeSetting, Error> {
        let (mode, revision): (String, i64) =
            sqlx::query_as("SELECT mode,revision FROM inference_mode WHERE singleton=1")
                .fetch_one(&self.pool)
                .await
                .map_err(storage)?;
        Ok(InferenceModeSetting {
            mode: match mode.as_str() {
                "Disabled" => InferenceMode::Disabled,
                "Native" => InferenceMode::Native,
                _ => return Err(Error::Storage),
            },
            revision,
        })
    }
    /// Native actor checks operation ownership before entering this transaction.
    /// Old receipts are metadata only and never restore mode or run intent.
    pub async fn set_inference_mode(
        &self,
        command: &str,
        expected: i64,
        mode: InferenceMode,
    ) -> Result<(), Error> {
        if command.is_empty() || command.len() > 100 || expected < 0 {
            return Err(Error::InvalidInput);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        Self::set_inference_mode_in(&mut tx, command, expected, mode).await?;
        tx.commit().await.map_err(storage)
    }

    pub(crate) async fn set_inference_mode_in(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        command: &str,
        expected: i64,
        mode: InferenceMode,
    ) -> Result<(), Error> {
        let receipt: Option<(i64, String)> = sqlx::query_as(
            "SELECT expected_revision,mode FROM inference_mode_commands WHERE command_id=?",
        )
        .bind(command)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        if let Some((revision, saved)) = receipt {
            return if revision == expected && saved == mode.name() {
                Ok(())
            } else {
                Err(Error::Conflict)
            };
        }
        let (lifecycle, intent): (String, bool) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        let active: i64 =
            sqlx::query_scalar("SELECT count(*) FROM simulation_turns WHERE outcome IS NULL")
                .fetch_one(&mut **tx)
                .await
                .map_err(storage)?;
        if intent || active != 0 || !matches!(lifecycle.as_str(), "Stopped" | "Paused") {
            return Err(Error::Conflict);
        }
        let revision = expected.checked_add(1).ok_or(Error::Overflow)?;
        let changed = sqlx::query(
            "UPDATE inference_mode SET mode=?,revision=? WHERE singleton=1 AND revision=?",
        )
        .bind(mode.name())
        .bind(revision)
        .bind(expected)
        .execute(&mut **tx)
        .await
        .map_err(storage)?
        .rows_affected();
        if changed != 1 {
            return Err(Error::Conflict);
        }
        sqlx::query("INSERT INTO inference_mode_commands VALUES(?,?,?)")
            .bind(command)
            .bind(expected)
            .bind(mode.name())
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/support/inference_mode_contracts.rs"]
mod product_contracts;
