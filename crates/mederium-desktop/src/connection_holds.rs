//! Durable connection quarantine. Lifecycle/configuration edits never clear it.
use crate::storage::SqliteStore;
use mederium_domain::{configuration::ConnectionId, Error};
use serde::Serialize;
use sqlx::{Row, Sqlite, Transaction};
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionHold {
    pub connection_id: String,
    pub revision: i64,
    pub active: bool,
    pub execution_id: String,
    pub reason: String,
}
pub(crate) enum HoldReason {
    RecoveredUnknown,
}
impl HoldReason {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::RecoveredUnknown => "RecoveredUnknown",
        }
    }
}

impl SqliteStore {
    pub async fn connection_hold(
        &self,
        connection_id: &str,
    ) -> Result<Option<ConnectionHold>, Error> {
        ConnectionId::parse(connection_id)?;
        let row = sqlx::query("SELECT revision,active,execution_id,reason FROM native_connection_holds WHERE connection_id=?")
            .bind(connection_id).fetch_optional(&self.pool).await.map_err(storage)?;
        Ok(row.map(|row| ConnectionHold {
            connection_id: connection_id.into(),
            revision: row.get(0),
            active: row.get(1),
            execution_id: row.get(2),
            reason: row.get(3),
        }))
    }
    pub(crate) async fn hold_connection_in(
        tx: &mut Transaction<'_, Sqlite>,
        execution_id: &str,
        reason: HoldReason,
    ) -> Result<(), Error> {
        let connection: String = sqlx::query_scalar("SELECT json_extract(snapshot_json,'$.connection.id') FROM native_execution_bindings WHERE execution_id=?")
            .bind(execution_id).fetch_one(&mut **tx).await.map_err(storage)?;
        ConnectionId::parse(&connection).map_err(|_| Error::InvariantViolation)?;
        let inserted = sqlx::query("INSERT INTO native_connection_hold_events VALUES(?,?,?) ON CONFLICT(execution_id) DO NOTHING")
            .bind(execution_id).bind(&connection).bind(reason.name()).execute(&mut **tx).await.map_err(storage)?;
        if inserted.rows_affected() == 0 {
            return Ok(());
        }
        sqlx::query("INSERT INTO native_connection_holds VALUES(?,1,1,?,?) ON CONFLICT(connection_id) DO UPDATE SET revision=native_connection_holds.revision+1,active=1,execution_id=excluded.execution_id,reason=excluded.reason")
            .bind(&connection).bind(execution_id).bind(reason.name()).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }
}
