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
    Transport,
    ProviderRejected,
    RecoveredUnknown,
    CredentialUnavailable,
    SecurityRejected,
}
impl HoldReason {
    pub(crate) fn for_transport(kind: crate::transport::TransportFailure) -> Option<Self> {
        use crate::transport::TransportFailure;
        match kind {
            TransportFailure::Cancelled
            | TransportFailure::DispatchInvalidated
            | TransportFailure::ProgressPersistence => None,
            TransportFailure::CredentialUnavailable => Some(Self::CredentialUnavailable),
            TransportFailure::PeerMismatch | TransportFailure::InputCredentialEcho => {
                Some(Self::SecurityRejected)
            }
            _ => Some(Self::Transport),
        }
    }
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Transport => "Transport",
            Self::ProviderRejected => "ProviderRejected",
            Self::RecoveredUnknown => "RecoveredUnknown",
            Self::CredentialUnavailable => "CredentialUnavailable",
            Self::SecurityRejected => "SecurityRejected",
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
    pub(crate) async fn connection_hold_revision_in(
        tx: &mut Transaction<'_, Sqlite>,
        connection_id: &str,
    ) -> Result<i64, Error> {
        let row: Option<(i64, bool)> = sqlx::query_as(
            "SELECT revision,active FROM native_connection_holds WHERE connection_id=?",
        )
        .bind(connection_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?;
        match row {
            Some((_, true)) => Err(Error::GateClosed),
            Some((revision, false)) => Ok(revision),
            None => Ok(0),
        }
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

#[cfg(test)]
mod tests {
    use crate as mederium_desktop;
    include!("../tests/support/inference_fixture.rs");
    use crate::response_contract::{parse_chat_response, ResultFailure};
    #[tokio::test]
    async fn failed_hold_write_rolls_back_final_response_fee_and_quantities() {
        let (store, world, profile_id, profile, _, route, activity) = binding_fixture().await;
        let before = freeze(&store).await;
        let owner = InferenceOwner::ConnectionTest {
            world_id: world,
            profile_id,
        };
        let request = test_request();
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_hold BEFORE INSERT ON native_connection_holds BEGIN SELECT RAISE(ABORT,'fixture'); END;").execute(&store.pool).await.unwrap();
        let mut response = parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        response.result = Err(ResultFailure::HttpStatus);
        assert_eq!(
            store.record_native_response(&claim, 503, &response).await,
            Err(Error::Storage)
        );
        assert!(store
            .connection_hold(&profile.connection_id)
            .await
            .unwrap()
            .is_none());
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 0, 1));
        for account in before.into_iter().skip(1) {
            assert_eq!(
                store.balance(&account.account_id).await.unwrap(),
                (10, 0, 3)
            );
        }
        for query in [
            "SELECT count(*) FROM native_connection_hold_events",
            "SELECT count(*) FROM native_final_receipts",
            "SELECT count(*) FROM native_header_receipts",
            "SELECT count(*) FROM execution_money_entries",
        ] {
            let count: i64 = sqlx::query_scalar(query)
                .fetch_one(&store.pool)
                .await
                .unwrap();
            assert_eq!(count, 0);
        }
        sqlx::raw_sql("DROP TRIGGER fail_hold")
            .execute(&store.pool)
            .await
            .unwrap();
        store
            .record_native_response(&claim, 503, &response)
            .await
            .unwrap();
        assert_eq!(store.balance(&activity).await.unwrap(), (10, 1, 0));
        assert_eq!(
            store
                .execution_money_total(&request.execution_id)
                .await
                .unwrap(),
            Some(3)
        );
        assert!(
            store
                .connection_hold(&profile.connection_id)
                .await
                .unwrap()
                .unwrap()
                .active
        );
    }
}
