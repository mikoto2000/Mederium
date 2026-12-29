use super::{storage, Generation2Store};
use crate::{
    catalog::{self, ConnectionDto, ProfileDto, Table},
    inference_mode::InferenceMode,
    resource_ledger::{
        ResourceLedger, DEFAULT_GENERATION_TIMEOUT_SECONDS, GENERATION_TIMEOUT_RANGE,
    },
    resource_model::{self, TokenModelReceipt, TokenModelSetting},
    storage::SqliteStore,
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Sqlite, Transaction};

const OPERATION: &str = "ApplyLocalEvaluationSettings";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LocalEvaluationSettings {
    kind: String,
    format_version: u8,
    command_id: String,
    connection: ConnectionDto,
    profile: ProfileDto,
    token_model: TokenModelSetting,
    generation_timeout_seconds: u16,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LocalEvaluationSettingsReceipt {
    connection_id: String,
    connection_revision: i64,
    profile_id: String,
    profile_revision: i64,
    contract_revision: i64,
}

struct CatalogChange {
    revised: i64,
    data: Option<Value>,
}

impl CatalogChange {
    async fn read(
        tx: &mut Transaction<'_, Sqlite>,
        query: &'static str,
        id: &str,
        value: &impl Serialize,
    ) -> Result<Self, Error> {
        let existing: Option<String> = sqlx::query_scalar(query)
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
        let data = serde_json::to_value(value).map_err(|_| Error::InvalidInput)?;
        let expected = data["revision"].as_i64().ok_or(Error::InvalidInput)?;
        let current = if let Some(existing) = existing {
            let mut existing: Value =
                serde_json::from_str(&existing).map_err(|_| Error::Storage)?;
            let current = existing["revision"].as_i64().ok_or(Error::Storage)?;
            existing["revision"] = expected.into();
            if existing == data {
                return Ok(Self {
                    revised: current,
                    data: None,
                });
            }
            current
        } else {
            0
        };
        if expected != current {
            return Err(Error::Conflict);
        }
        Ok(Self {
            revised: current.checked_add(1).ok_or(Error::Overflow)?,
            data: Some(data),
        })
    }

    async fn save(&self, tx: &mut Transaction<'_, Sqlite>, table: Table) -> Result<(), Error> {
        if let Some(data) = &self.data {
            catalog::write_catalog_record(tx, table, data.clone(), self.revised).await?;
        }
        Ok(())
    }
}

impl Generation2Store {
    /// The caller owns the dedicated, paused CLI catalog. The command receipt
    /// and all revisions become visible together.
    pub(crate) async fn apply_local_evaluation_settings(
        &self,
        mut settings: LocalEvaluationSettings,
    ) -> Result<LocalEvaluationSettingsReceipt, Error> {
        let canonical_id = |id: &str| {
            uuid::Uuid::parse_str(id).is_ok_and(|value| !value.is_nil() && value.to_string() == id)
        };
        if settings.kind != "localEvaluationSettings"
            || settings.format_version != 1
            || !GENERATION_TIMEOUT_RANGE.contains(&settings.generation_timeout_seconds)
            || !canonical_id(&settings.command_id)
            || !canonical_id(&settings.connection.id)
            || !canonical_id(&settings.profile.id)
            || settings.profile.connection_id != settings.connection.id
            || settings.token_model.profile_id != settings.profile.id
            || !settings.profile.count_towards_world_budget
        {
            return Err(Error::InvalidInput);
        }
        settings.connection = catalog::normalize_connection(settings.connection)?;
        settings.profile = catalog::normalize_profile(settings.profile)?;
        let semantic = serde_json::to_string(&settings).map_err(|_| Error::InvalidInput)?;
        let mut tx = self
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(&settings.command_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        let legacy = match prior {
            Some((operation, request, receipt)) if operation == "SaveTokenModel" => {
                Some((request, receipt))
            }
            Some((operation, request, receipt))
                if operation == OPERATION && request == semantic =>
            {
                return serde_json::from_str(&receipt).map_err(|_| Error::Storage);
            }
            Some(_) => return Err(Error::Conflict),
            None => None,
        };

        let connection = CatalogChange::read(
            &mut tx,
            "SELECT data FROM connections WHERE id=?",
            &settings.connection.id,
            &settings.connection,
        )
        .await?;
        let profile = CatalogChange::read(
            &mut tx,
            "SELECT data FROM active_model_profiles WHERE id=?",
            &settings.profile.id,
            &settings.profile,
        )
        .await?;
        let mut model = settings.token_model;
        model.connection_revision = connection.revised;
        model.profile_revision = profile.revised;
        resource_model::validate(&model)?;
        let disabled_revision: Option<i64> = sqlx::query_scalar(
            "SELECT revision FROM inference_mode WHERE singleton=1 AND mode='Disabled'",
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let receipt = |contract: TokenModelReceipt| LocalEvaluationSettingsReceipt {
            connection_id: settings.connection.id.clone(),
            connection_revision: connection.revised,
            profile_id: settings.profile.id.clone(),
            profile_revision: profile.revised,
            contract_revision: contract.revision,
        };

        // Previous CLI builds stored only the model receipt under this command.
        // Reuse it only when the remaining settings already match the request.
        if let Some((request, previous)) = legacy {
            let old_semantic = serde_json::to_string(&model).map_err(|_| Error::InvalidInput)?;
            let timeout: Option<u16> = sqlx::query_scalar(
                "SELECT seconds FROM resource_generation_timeouts WHERE connection_id=?",
            )
            .bind(&settings.connection.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            if request != old_semantic
                || connection.data.is_some()
                || profile.data.is_some()
                || disabled_revision.is_some()
                || timeout.unwrap_or(DEFAULT_GENERATION_TIMEOUT_SECONDS)
                    != settings.generation_timeout_seconds
            {
                return Err(Error::Conflict);
            }
            let contract = serde_json::from_str(&previous).map_err(|_| Error::Storage)?;
            return Ok(receipt(contract));
        }

        connection.save(&mut tx, Table::Connection).await?;
        profile.save(&mut tx, Table::Profile).await?;
        let contract = Self::save_token_model_in(&mut tx, model, None).await?;
        ResourceLedger::set_generation_timeout_in(
            &mut tx,
            &settings.connection.id,
            connection.revised,
            None,
            settings.generation_timeout_seconds,
        )
        .await?;
        if let Some(revision) = disabled_revision {
            SqliteStore::set_inference_mode_in(
                &mut tx,
                &settings.command_id,
                revision,
                InferenceMode::Native,
            )
            .await?;
        }
        let receipt = receipt(contract);
        sqlx::query("INSERT INTO resource_commands VALUES(?,?,?,?)")
            .bind(&settings.command_id)
            .bind(OPERATION)
            .bind(semantic)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
}
