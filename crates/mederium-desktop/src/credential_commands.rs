//! Credential operation metadata only. Secrets never enter a durable command.
use crate::{
    credential_lease::CredentialLease,
    credentials::{CredentialVault, Generation2CredentialVault},
    route_policy::RouteSnapshot,
    storage::SqliteStore,
};
use mederium_domain::{configuration::ConnectionId, Error};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tokio::sync::Mutex;
use zeroize::Zeroizing;

// The process datastore lock prevents a second application owner. This lock
// also serializes all OS effects across independent pools in the same process.
static CREDENTIAL_OPERATIONS: Mutex<()> = Mutex::const_new(());
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CredentialMutation {
    pub command_id: String,
    pub connection_id: String,
    pub connection_revision: i64,
    pub credential_revision: i64,
}
/// Frozen native metadata only, never a secret-bearing prompt or UI response.
#[derive(Clone, Debug)]
pub struct DispatchCredentialRef {
    pub connection_id: String,
    pub connection_revision: i64,
    pub credential_revision: i64,
    pub consent_revision: i64,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialReceipt {
    pub revision: i64,
    pub replayed: bool,
    pub cleanup_pending: bool,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialState {
    pub revision: i64,
    pub connection_revision: i64,
    pub state: String,
    pub cleanup_pending: bool,
}

trait CredentialBackend {
    fn read(&self, connection: &str, generation: i64) -> Result<Zeroizing<String>, Error>;
    fn store(&self, connection: &str, generation: i64, secret: &str) -> Result<(), Error>;
    fn delete(&self, connection: &str, generation: i64) -> Result<(), Error>;
}
impl CredentialBackend for CredentialVault {
    fn read(&self, connection: &str, generation: i64) -> Result<Zeroizing<String>, Error> {
        self.read_for_dispatch(connection, generation)
    }
    fn store(&self, connection: &str, generation: i64, secret: &str) -> Result<(), Error> {
        self.set(connection, generation, Zeroizing::new(secret.into()))
    }
    fn delete(&self, connection: &str, generation: i64) -> Result<(), Error> {
        CredentialVault::delete(self, connection, generation)
    }
}
impl CredentialBackend for Generation2CredentialVault {
    fn read(&self, connection: &str, generation: i64) -> Result<Zeroizing<String>, Error> {
        self.read_for_dispatch(connection, generation)
    }
    fn store(&self, connection: &str, generation: i64, secret: &str) -> Result<(), Error> {
        self.set(connection, generation, Zeroizing::new(secret.into()))
    }
    fn delete(&self, connection: &str, generation: i64) -> Result<(), Error> {
        Generation2CredentialVault::delete(self, connection, generation)
    }
}
impl SqliteStore {
    pub(crate) async fn dispatch_credential(
        &self,
        reference: &DispatchCredentialRef,
        route: &RouteSnapshot,
    ) -> Result<CredentialLease, Error> {
        self.lease_with(reference, route, &CredentialVault).await
    }
    async fn lease_with<B: CredentialBackend>(
        &self,
        reference: &DispatchCredentialRef,
        route: &RouteSnapshot,
        backend: &B,
    ) -> Result<CredentialLease, Error> {
        ConnectionId::parse(&reference.connection_id)?;
        if reference.connection_revision <= 0
            || reference.credential_revision <= 0
            || reference.consent_revision <= 0
        {
            return Err(Error::InvalidInput);
        }
        let _operation = CREDENTIAL_OPERATIONS.lock().await;
        let row=sqlx::query("SELECT c.revision,json_extract(c.data,'$.url'),json_extract(c.data,'$.authMode'),s.config_revision,s.revision,s.generation,s.state FROM connections c JOIN credential_states s ON s.connection_id=c.id WHERE c.id=?")
            .bind(&reference.connection_id).fetch_optional(&self.pool).await.map_err(storage)?.ok_or(Error::CredentialUnavailable)?;
        if row.get::<i64, _>(0) != reference.connection_revision
            || row.get::<i64, _>(3) != reference.connection_revision
            || row.get::<i64, _>(4) != reference.credential_revision
        {
            return Err(Error::Conflict);
        }
        if row.get::<String, _>(1) != route.base_url() || row.get::<String, _>(2) != "bearer" {
            return Err(Error::GateClosed);
        }
        if row.get::<String, _>(6) != "Stored" {
            return Err(Error::CredentialUnavailable);
        }
        let generation: Option<i64> = row.get(5);
        let secret = backend.read(
            &reference.connection_id,
            generation.ok_or(Error::CredentialUnavailable)?,
        )?;
        // Config edits are actor-serialized. Recheck after the OS call as a
        // defensive CAS for independent native storage users as well.
        let unchanged:i64=sqlx::query_scalar("SELECT count(*) FROM connections c JOIN credential_states s ON s.connection_id=c.id WHERE c.id=? AND c.revision=? AND s.config_revision=? AND s.revision=? AND s.generation=? AND s.state='Stored'")
            .bind(&reference.connection_id).bind(reference.connection_revision).bind(reference.connection_revision)
            .bind(reference.credential_revision).bind(generation).fetch_one(&self.pool).await.map_err(storage)?;
        if unchanged != 1 {
            return Err(Error::Conflict);
        }
        CredentialLease::new(secret, route.clone(), reference.consent_revision)
    }
    pub async fn store_credential(
        &self,
        command: &CredentialMutation,
        secret: Zeroizing<String>,
    ) -> Result<CredentialReceipt, Error> {
        self.mutate_credential(command, Some(secret.as_str()), &CredentialVault)
            .await
    }
    pub async fn remove_credential(
        &self,
        command: &CredentialMutation,
    ) -> Result<CredentialReceipt, Error> {
        self.mutate_credential(command, None, &CredentialVault)
            .await
    }
    async fn mutate_credential<B: CredentialBackend>(
        &self,
        command: &CredentialMutation,
        secret: Option<&str>,
        backend: &B,
    ) -> Result<CredentialReceipt, Error> {
        // The Alpha entry is removed in C4 after the application switches to G2.
        // G2 never auto-detects, opens or falls back to its tables.
        self.mutate_credential_checked(command,secret,backend,
            "SELECT count(*) FROM executions WHERE transport_status IN ('NotSent','SendIntentRecorded')").await
    }
    async fn mutate_credential_checked<B: CredentialBackend>(
        &self,
        command: &CredentialMutation,
        secret: Option<&str>,
        backend: &B,
        active_sql: &'static str,
    ) -> Result<CredentialReceipt, Error> {
        ConnectionId::parse(&command.command_id)?;
        ConnectionId::parse(&command.connection_id)?;
        if command.connection_revision <= 0 || command.credential_revision < 0 {
            return Err(Error::InvalidInput);
        }
        let _operation = CREDENTIAL_OPERATIONS.lock().await;
        let kind = if secret.is_some() { "Set" } else { "Delete" };
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior=sqlx::query("SELECT connection_id,config_revision,expected_revision,result_revision,kind,state FROM credential_operations WHERE command_id=?")
            .bind(&command.command_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        if let Some(prior) = prior {
            if prior.get::<String, _>(0) != command.connection_id
                || prior.get::<i64, _>(1) != command.connection_revision
                || prior.get::<i64, _>(2) != command.credential_revision
                || prior.get::<String, _>(4) != kind
            {
                return Err(Error::Conflict);
            }
            // Never compare, hash or replay the incoming secret. A prepared or
            // failed OS operation needs an explicit new command/generation.
            let state: String = prior.get(5);
            return if matches!(state.as_str(), "Applied" | "CleanupPending") {
                Ok(CredentialReceipt {
                    revision: prior.get(3),
                    replayed: true,
                    cleanup_pending: state == "CleanupPending",
                })
            } else {
                Err(Error::CredentialUnavailable)
            };
        }
        crate::storage::ensure_stopped_in(&mut tx).await?;
        let active: i64 = sqlx::query_scalar(active_sql)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        if active != 0 {
            return Err(Error::Conflict);
        }
        let connection: Option<(i64, String)> = sqlx::query_as(
            "SELECT revision,json_extract(data,'$.authMode') FROM connections WHERE id=?",
        )
        .bind(&command.connection_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let (config_revision, auth) = connection.ok_or(Error::InvalidInput)?;
        if config_revision != command.connection_revision {
            return Err(Error::Conflict);
        }
        if let Some(secret) = secret {
            if auth != "bearer"
                || secret.is_empty()
                || secret.len() > 16384
                || !secret.bytes().all(|b| b.is_ascii_graphic())
                || secret == command.command_id
                || secret == command.connection_id
            {
                return Err(Error::InvalidInput);
            }
        }
        let old_revision: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM credential_states WHERE connection_id=?")
                .bind(&command.connection_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        if old_revision.unwrap_or(0) != command.credential_revision {
            return Err(Error::Conflict);
        }
        let result_revision = command
            .credential_revision
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        let old_generations:Vec<i64>=sqlx::query_scalar("SELECT generation FROM credential_operations WHERE connection_id=? AND kind='Set' ORDER BY generation")
            .bind(&command.connection_id).fetch_all(&mut *tx).await.map_err(storage)?;
        let generation = if secret.is_some() {
            Some(
                old_generations
                    .last()
                    .copied()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or(Error::Overflow)?,
            )
        } else {
            None
        };
        sqlx::query("INSERT INTO credential_operations VALUES(?,?,?,?,?,?,?,'Prepared')")
            .bind(&command.command_id)
            .bind(&command.connection_id)
            .bind(config_revision)
            .bind(command.credential_revision)
            .bind(result_revision)
            .bind(kind)
            .bind(generation)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO credential_states VALUES(?,?,?,?,'Indeterminate') ON CONFLICT(connection_id) DO UPDATE SET config_revision=excluded.config_revision,revision=excluded.revision,generation=excluded.generation,state='Indeterminate'")
            .bind(&command.connection_id).bind(config_revision).bind(result_revision).bind(generation)
            .execute(&mut *tx).await.map_err(storage)?;
        // Persist disabled state before touching the OS. A crash cannot expose
        // an unconfirmed replacement or silently fall back to the prior key.
        tx.commit().await.map_err(storage)?;
        let os_result = (|| {
            if let Some(secret) = secret {
                backend.store(
                    &command.connection_id,
                    generation.ok_or(Error::InvalidInput)?,
                    secret,
                )?;
            }
            if secret.is_none() {
                for generation in &old_generations {
                    backend.delete(&command.connection_id, *generation)?;
                }
            }
            Ok::<_, Error>(())
        })();
        if os_result.is_err() {
            sqlx::query("UPDATE credential_operations SET state='Failed' WHERE command_id=? AND state='Prepared'")
                .bind(&command.command_id).execute(&self.pool).await.map_err(storage)?;
            return Err(Error::CredentialUnavailable);
        }
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let current_connection: i64 =
            sqlx::query_scalar("SELECT revision FROM connections WHERE id=?")
                .bind(&command.connection_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if current_connection != config_revision {
            return Err(Error::Conflict);
        }
        let updated=sqlx::query("UPDATE credential_states SET state=? WHERE connection_id=? AND revision=? AND config_revision=? AND state='Indeterminate'")
            .bind(if secret.is_some(){"Stored"}else{"Empty"}).bind(&command.connection_id)
            .bind(result_revision).bind(config_revision).execute(&mut *tx).await.map_err(storage)?;
        if updated.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        let mut cleanup_pending = secret.is_some() && !old_generations.is_empty();
        sqlx::query(
            "UPDATE credential_operations SET state=? WHERE command_id=? AND state='Prepared'",
        )
        .bind(if cleanup_pending {
            "CleanupPending"
        } else {
            "Applied"
        })
        .bind(&command.command_id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if secret.is_none() {
            sqlx::query("UPDATE credential_operations SET state='Applied' WHERE connection_id=? AND state='CleanupPending'")
                .bind(&command.connection_id).execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        // Only remove prior entries after the replacement and its binding are
        // durable. Cleanup has a persisted pending state before OS deletion.
        // A failed cleanup does not misreport the confirmed new key as absent.
        if cleanup_pending {
            let cleaned = old_generations
                .iter()
                .try_for_each(|generation| backend.delete(&command.connection_id, *generation));
            if cleaned.is_ok() {
                cleanup_pending=sqlx::query("UPDATE credential_operations SET state='Applied' WHERE connection_id=? AND state='CleanupPending'")
                    .bind(&command.connection_id).execute(&self.pool).await.is_err();
            }
        }
        Ok(CredentialReceipt {
            revision: result_revision,
            replayed: false,
            cleanup_pending,
        })
    }
    pub async fn credential_state(&self, connection: &str) -> Result<CredentialState, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let state = credential_state_in(&mut tx, connection).await?;
        tx.commit().await.map_err(storage)?;
        Ok(state)
    }
}

/// Metadata only, usable in an existing consistent read transaction. This
/// never instantiates a vault or reads a secret.
pub(crate) async fn credential_state_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    connection: &str,
) -> Result<CredentialState, Error> {
    ConnectionId::parse(connection)?;
    let row=sqlx::query("SELECT c.revision,s.config_revision,s.revision,s.state,EXISTS(SELECT 1 FROM credential_operations o WHERE o.connection_id=c.id AND o.state='CleanupPending') FROM connections c LEFT JOIN credential_states s ON s.connection_id=c.id WHERE c.id=?")
            .bind(connection).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(Error::InvalidInput)?;
    let connection_revision: i64 = row.get(0);
    let bound: Option<i64> = row.get(1);
    let revision: Option<i64> = row.get(2);
    let state: Option<String> = row.get(3);
    let mut state = state.unwrap_or("Empty".into());
    if state == "Stored" && bound != Some(connection_revision) {
        state = "RequiresRebind".into();
    }
    Ok(CredentialState {
        revision: revision.unwrap_or(0),
        connection_revision,
        state,
        cleanup_pending: row.get(4),
    })
}

impl crate::generation2::Generation2Store {
    pub(crate) async fn dispatch_credential(
        &self,
        reference: &DispatchCredentialRef,
        route: &RouteSnapshot,
    ) -> Result<CredentialLease, Error> {
        self.native_catalog()
            .lease_with(reference, route, &Generation2CredentialVault)
            .await
    }

    pub async fn store_credential(
        &self,
        command: &CredentialMutation,
        secret: Zeroizing<String>,
    ) -> Result<CredentialReceipt, Error> {
        self.mutate_credential_with(command, Some(secret.as_str()), &Generation2CredentialVault)
            .await
    }
    pub async fn remove_credential(
        &self,
        command: &CredentialMutation,
    ) -> Result<CredentialReceipt, Error> {
        self.mutate_credential_with(command, None, &Generation2CredentialVault)
            .await
    }
    pub async fn credential_state(&self, connection: &str) -> Result<CredentialState, Error> {
        self.native_catalog().credential_state(connection).await
    }
    async fn mutate_credential_with<B: CredentialBackend>(
        &self,
        command: &CredentialMutation,
        secret: Option<&str>,
        backend: &B,
    ) -> Result<CredentialReceipt, Error> {
        // Fixed native G2 fence. A completed Unknown remains held, but is not
        // an in-flight HTTP operation; changing a key cannot settle that hold.
        self.native_catalog().mutate_credential_checked(command,secret,backend,
            "SELECT (SELECT count(*) FROM resource_executions e WHERE NOT EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AND NOT EXISTS(SELECT 1 FROM resource_communication_facts f WHERE f.execution_id=e.id)) + (SELECT count(*) FROM resource_metadata_claims c WHERE NOT EXISTS(SELECT 1 FROM resource_metadata_completions f WHERE f.count_id=c.count_id))"
        ).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ConnectionDto;
    use std::{collections::BTreeMap, sync::Mutex};
    #[derive(Default)]
    struct Contents {
        writes: usize,
        reads: usize,
        fail: bool,
        fail_delete: bool,
        keys: BTreeMap<(String, i64), Zeroizing<String>>,
    }
    #[derive(Default)]
    struct Fake(Mutex<Contents>);
    impl CredentialBackend for Fake {
        fn read(&self, c: &str, g: i64) -> Result<Zeroizing<String>, Error> {
            let mut data = self.0.lock().unwrap();
            data.reads += 1;
            data.keys
                .get(&(c.into(), g))
                .map(|value| Zeroizing::new(value.to_string()))
                .ok_or(Error::CredentialUnavailable)
        }
        fn store(&self, c: &str, g: i64, s: &str) -> Result<(), Error> {
            let mut data = self.0.lock().unwrap();
            data.writes += 1;
            if data.fail {
                return Err(Error::CredentialUnavailable);
            }
            data.keys.insert((c.into(), g), Zeroizing::new(s.into()));
            Ok(())
        }
        fn delete(&self, c: &str, g: i64) -> Result<(), Error> {
            let mut data = self.0.lock().unwrap();
            if data.fail_delete {
                return Err(Error::CredentialUnavailable);
            }
            data.keys.remove(&(c.into(), g));
            Ok(())
        }
    }
    async fn fixture() -> (SqliteStore, CredentialMutation, Fake) {
        let s = SqliteStore::memory().await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        s.save_connection(ConnectionDto {
            id: id.clone(),
            name: "fixture".into(),
            url: "https://api.example/v1".into(),
            auth_mode: "bearer".into(),
            revision: 0,
        })
        .await
        .unwrap();
        (
            s,
            CredentialMutation {
                command_id: uuid::Uuid::new_v4().to_string(),
                connection_id: id,
                connection_revision: 1,
                credential_revision: 0,
            },
            Fake::default(),
        )
    }
    fn next(previous: &CredentialMutation, revision: i64) -> CredentialMutation {
        CredentialMutation {
            command_id: uuid::Uuid::new_v4().to_string(),
            credential_revision: revision,
            ..previous.clone()
        }
    }
    #[tokio::test]
    async fn applied_receipt_never_compares_or_rewrites_a_different_secret() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        let replay = s
            .mutate_credential(&c, Some("DUMMY-TWO"), &b)
            .await
            .unwrap();
        assert!(replay.replayed);
        assert_eq!(b.0.lock().unwrap().writes, 1);
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().state,
            "Stored"
        );
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT command_id||connection_id||kind||state FROM credential_operations",
        )
        .fetch_all(&s.pool)
        .await
        .unwrap();
        let states: Vec<String> =
            sqlx::query_scalar("SELECT connection_id||state FROM credential_states")
                .fetch_all(&s.pool)
                .await
                .unwrap();
        assert!(!format!("{rows:?}{states:?}").contains("DUMMY"));
    }
    #[tokio::test]
    async fn failed_store_stays_disabled_and_fresh_id_allocates_a_new_generation() {
        let (s, c, b) = fixture().await;
        b.0.lock().unwrap().fail = true;
        assert_eq!(
            s.mutate_credential(&c, Some("DUMMY-ONE"), &b).await.err(),
            Some(Error::CredentialUnavailable)
        );
        let state = s.credential_state(&c.connection_id).await.unwrap();
        assert_eq!(state.state, "Indeterminate");
        assert_eq!(state.revision, 1);
        b.0.lock().unwrap().fail = false;
        assert!(s
            .mutate_credential(&c, Some("DUMMY-TWO"), &b)
            .await
            .is_err());
        assert_eq!(b.0.lock().unwrap().writes, 1);
        s.mutate_credential(&next(&c, 1), Some("DUMMY-TWO"), &b)
            .await
            .unwrap();
        let data = b.0.lock().unwrap();
        assert_eq!(data.writes, 2);
        assert!(data.keys.contains_key(&(c.connection_id, 2)));
    }
    #[tokio::test]
    async fn old_delete_receipt_does_not_delete_a_later_key() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        let delete = next(&c, 1);
        s.mutate_credential(&delete, None, &b).await.unwrap();
        s.mutate_credential(&next(&c, 2), Some("DUMMY-TWO"), &b)
            .await
            .unwrap();
        assert!(
            s.mutate_credential(&delete, None, &b)
                .await
                .unwrap()
                .replayed
        );
        assert_eq!(b.0.lock().unwrap().keys.len(), 1);
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().revision,
            3
        );
    }
    #[tokio::test]
    async fn os_success_before_db_failure_stays_indeterminate_and_cannot_replay_write() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        let replacement = next(&c, 1);
        // Schema first, then fail only the transition that would enable use.
        sqlx::raw_sql("CREATE TRIGGER fail_enable BEFORE UPDATE ON credential_states WHEN NEW.state='Stored' BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
        assert_eq!(
            s.mutate_credential(&replacement, Some("DUMMY-TWO"), &b)
                .await
                .err(),
            Some(Error::Storage)
        );
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().state,
            "Indeterminate"
        );
        assert!(b
            .0
            .lock()
            .unwrap()
            .keys
            .contains_key(&(c.connection_id.clone(), 1)));
        sqlx::raw_sql("DROP TRIGGER fail_enable")
            .execute(&s.pool)
            .await
            .unwrap();
        assert!(s
            .mutate_credential(&replacement, Some("DUMMY-THREE"), &b)
            .await
            .is_err());
        assert_eq!(b.0.lock().unwrap().writes, 2);
        s.mutate_credential(&next(&c, 2), Some("DUMMY-THREE"), &b)
            .await
            .unwrap();
        assert_eq!(b.0.lock().unwrap().keys.len(), 1);
    }
    #[tokio::test]
    async fn running_world_and_stale_metadata_never_reach_the_os_backend() {
        let (s, c, b) = fixture().await;
        s.save_lifecycle(mederium_domain::turn::Lifecycle::Running, true)
            .await
            .unwrap();
        assert_eq!(
            s.mutate_credential(&c, Some("DUMMY-ONE"), &b).await.err(),
            Some(Error::Conflict)
        );
        s.save_lifecycle(mederium_domain::turn::Lifecycle::Paused, false)
            .await
            .unwrap();
        let mut stale = c.clone();
        stale.connection_revision = 2;
        assert_eq!(
            s.mutate_credential(&stale, Some("DUMMY-ONE"), &b)
                .await
                .err(),
            Some(Error::Conflict)
        );
        assert_eq!(b.0.lock().unwrap().writes, 0);
    }

    #[tokio::test]
    async fn changing_connection_config_invalidates_the_stored_binding_without_replaying_it() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        s.save_connection(ConnectionDto {
            id: c.connection_id.clone(),
            name: "fixture".into(),
            url: "https://api.example/v2".into(),
            auth_mode: "bearer".into(),
            revision: 1,
        })
        .await
        .unwrap();
        let view = s.credential_state(&c.connection_id).await.unwrap();
        assert_eq!(view.state, "RequiresRebind");
        assert_eq!(view.connection_revision, 2);
        assert!(
            s.mutate_credential(&c, Some("DUMMY-TWO"), &b)
                .await
                .unwrap()
                .replayed
        );
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().state,
            "RequiresRebind"
        );
        let mut changed = c.clone();
        changed.connection_revision = 2;
        assert_eq!(
            s.mutate_credential(&changed, Some("DUMMY-TWO"), &b)
                .await
                .err(),
            Some(Error::Conflict)
        );
        assert_eq!(b.0.lock().unwrap().writes, 1);
    }

    #[tokio::test]
    async fn invalid_secret_is_rejected_without_durable_metadata_or_os_effects() {
        let (s, c, b) = fixture().await;
        for invalid in [
            "",
            "DUMMY\r\nINJECTION",
            "DUMMY non-ascii:あ",
            c.command_id.as_str(),
            c.connection_id.as_str(),
        ] {
            assert_eq!(
                s.mutate_credential(&c, Some(invalid), &b).await.err(),
                Some(Error::InvalidInput)
            );
        }
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().revision,
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM credential_operations")
                .fetch_one(&s.pool)
                .await
                .unwrap(),
            0
        );
        assert_eq!(b.0.lock().unwrap().writes, 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn fresh_operation_waits_for_the_prior_os_effect_and_its_commit() {
        use std::sync::Arc;
        struct Delayed {
            base: Fake,
            entered: tokio::sync::Notify,
        }
        impl CredentialBackend for Delayed {
            fn read(&self, c: &str, g: i64) -> Result<Zeroizing<String>, Error> {
                self.base.read(c, g)
            }
            fn store(&self, c: &str, g: i64, s: &str) -> Result<(), Error> {
                if g == 1 {
                    self.entered.notify_one();
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                self.base.store(c, g, s)
            }
            fn delete(&self, c: &str, g: i64) -> Result<(), Error> {
                self.base.delete(c, g)
            }
        }
        let (s, c, _) = fixture().await;
        let s = Arc::new(s);
        let backend = Arc::new(Delayed {
            base: Fake::default(),
            entered: tokio::sync::Notify::new(),
        });
        let store = s.clone();
        let os = backend.clone();
        let first_command = c.clone();
        let first = tokio::spawn(async move {
            store
                .mutate_credential(&first_command, Some("DUMMY-ONE"), os.as_ref())
                .await
        });
        backend.entered.notified().await;
        let second = s
            .mutate_credential(&next(&c, 1), Some("DUMMY-TWO"), backend.as_ref())
            .await;
        assert!(first.await.unwrap().is_ok());
        assert!(second.is_ok());
        let data = backend.base.0.lock().unwrap();
        assert_eq!(data.keys.len(), 1);
        assert!(data.keys.contains_key(&(c.connection_id, 2)));
    }

    #[tokio::test]
    async fn replacement_store_failure_preserves_the_prior_os_entry_but_keeps_use_disabled() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        b.0.lock().unwrap().fail = true;
        assert_eq!(
            s.mutate_credential(&next(&c, 1), Some("DUMMY-TWO"), &b)
                .await
                .err(),
            Some(Error::CredentialUnavailable)
        );
        assert!(b
            .0
            .lock()
            .unwrap()
            .keys
            .contains_key(&(c.connection_id.clone(), 1)));
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().state,
            "Indeterminate"
        );
        b.0.lock().unwrap().fail = false;
        s.mutate_credential(&next(&c, 2), Some("DUMMY-THREE"), &b)
            .await
            .unwrap();
        let data = b.0.lock().unwrap();
        assert_eq!(data.keys.len(), 1);
        assert!(data.keys.contains_key(&(c.connection_id, 3)));
    }

    #[tokio::test]
    async fn old_entry_cleanup_failure_is_explicit_without_rewriting_the_new_key() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        b.0.lock().unwrap().fail_delete = true;
        let replacement = next(&c, 1);
        let result = s
            .mutate_credential(&replacement, Some("DUMMY-TWO"), &b)
            .await
            .unwrap();
        assert!(result.cleanup_pending);
        let view = s.credential_state(&c.connection_id).await.unwrap();
        assert_eq!(view.state, "Stored");
        assert!(view.cleanup_pending);
        assert_eq!(b.0.lock().unwrap().keys.len(), 2);
        assert!(
            s.mutate_credential(&replacement, Some("DUMMY-THREE"), &b)
                .await
                .unwrap()
                .replayed
        );
        assert_eq!(b.0.lock().unwrap().writes, 2);
        b.0.lock().unwrap().fail_delete = false;
        s.mutate_credential(&next(&c, 2), None, &b).await.unwrap();
        let view = s.credential_state(&c.connection_id).await.unwrap();
        assert_eq!(view.state, "Empty");
        assert!(!view.cleanup_pending);
        assert!(b.0.lock().unwrap().keys.is_empty());
    }

    #[tokio::test]
    async fn private_lease_checks_metadata_and_url_before_reading_the_os() {
        let (s, c, b) = fixture().await;
        s.mutate_credential(&c, Some("DUMMY-ONE"), &b)
            .await
            .unwrap();
        let r = RouteSnapshot::new(
            "https://api.example/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "fixture",
            None,
        )
        .unwrap();
        let reference = DispatchCredentialRef {
            connection_id: c.connection_id.clone(),
            connection_revision: 1,
            credential_revision: 1,
            consent_revision: 3,
        };
        let lease = s
            .lease_with(&reference, &r, &b)
            .await
            .unwrap_or_else(|_| panic!("fixture lease rejected"));
        assert!(lease.authorization(&r, 3).unwrap().is_sensitive());
        assert_eq!(b.0.lock().unwrap().reads, 1);
        let wrong = RouteSnapshot::new(
            "https://api.example/v2",
            &["8.8.8.8:443".parse().unwrap()],
            "fixture",
            None,
        )
        .unwrap();
        assert!(s.lease_with(&reference, &wrong, &b).await.is_err());
        let mut stale = reference.clone();
        stale.credential_revision = 2;
        assert!(s.lease_with(&stale, &r, &b).await.is_err());
        assert_eq!(b.0.lock().unwrap().reads, 1);
    }

    #[tokio::test]
    async fn non_simulation_inflight_execution_blocks_key_mutation() {
        let (s, c, b) = fixture().await;
        sqlx::query("INSERT INTO executions(id,transport_status) VALUES('connection-test','SendIntentRecorded')").execute(&s.pool).await.unwrap();
        assert_eq!(
            s.mutate_credential(&c, Some("DUMMY-ONE"), &b).await.err(),
            Some(Error::Conflict)
        );
        assert_eq!(b.0.lock().unwrap().writes, 0);
        sqlx::query("UPDATE executions SET transport_status='Interrupted'")
            .execute(&s.pool)
            .await
            .unwrap();
        assert!(s.mutate_credential(&c, Some("DUMMY-ONE"), &b).await.is_ok());
    }

    #[tokio::test]
    #[cfg(windows)]
    #[ignore = "Own random UUID dummy only; explicit OS credential validation"]
    async fn windows_dummy_credential_metadata_and_private_lease() {
        let (s, c, _) = fixture().await;
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                for generation in [1, 2] {
                    let _ = CredentialVault.delete(&self.0, generation);
                }
            }
        }
        let _cleanup = Cleanup(c.connection_id.clone());
        const DUMMY: &str = "MEDERIUM-PRODUCT-DUMMY-NOT-A-REAL-API-KEY";
        s.store_credential(&c, Zeroizing::new(DUMMY.into()))
            .await
            .unwrap();
        let route = RouteSnapshot::new(
            "https://api.example/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "fixture-no-network",
            None,
        )
        .unwrap();
        let reference = DispatchCredentialRef {
            connection_id: c.connection_id.clone(),
            connection_revision: 1,
            credential_revision: 1,
            consent_revision: 1,
        };
        let lease = s
            .dispatch_credential(&reference, &route)
            .await
            .unwrap_or_else(|_| panic!("dummy OS lease failed"));
        let header = lease.authorization(&route, 1).unwrap();
        assert!(header.is_sensitive());
        assert!(header.as_bytes() == format!("Bearer {DUMMY}").as_bytes());
        assert!(
            !serde_json::to_string(&s.credential_state(&c.connection_id).await.unwrap())
                .unwrap()
                .contains(DUMMY)
        );
        drop(header);
        drop(lease);
        s.store_credential(
            &next(&c, 1),
            Zeroizing::new("MEDERIUM-PRODUCT-SECOND-DUMMY-NOT-A-KEY".into()),
        )
        .await
        .unwrap();
        assert!(s.dispatch_credential(&reference, &route).await.is_err());
        s.remove_credential(&next(&c, 2)).await.unwrap();
        assert_eq!(
            s.credential_state(&c.connection_id).await.unwrap().state,
            "Empty"
        );
        let updated = DispatchCredentialRef {
            credential_revision: 3,
            ..reference
        };
        assert!(s.dispatch_credential(&updated, &route).await.is_err());
    }
    #[tokio::test]
    async fn generation2_credentials_store_lease_and_delete_without_legacy_execution_tables_or_plaintext(
    ) {
        let product = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        product
            .save_connection(ConnectionDto {
                id: id.clone(),
                name: "G2 fixture".into(),
                url: "https://api.example/v1".into(),
                auth_mode: "bearer".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let command = CredentialMutation {
            command_id: uuid::Uuid::new_v4().to_string(),
            connection_id: id.clone(),
            connection_revision: 1,
            credential_revision: 0,
        };
        let backend = Fake::default();
        let saved = product
            .mutate_credential_with(&command, Some("DUMMY-G2-ONLY"), &backend)
            .await
            .unwrap();
        assert_eq!(saved.revision, 1);
        let route = RouteSnapshot::new(
            "https://api.example/v1",
            &["8.8.8.8:443".parse().unwrap()],
            "offline",
            None,
        )
        .unwrap();
        let lease = product
            .native_catalog()
            .lease_with(
                &DispatchCredentialRef {
                    connection_id: id.clone(),
                    connection_revision: 1,
                    credential_revision: 1,
                    consent_revision: 1,
                },
                &route,
                &backend,
            )
            .await
            .unwrap();
        assert!(lease.authorization(&route, 1).unwrap().is_sensitive());
        assert_eq!(backend.0.lock().unwrap().reads, 1);
        let metadata: Vec<String> = sqlx::query_scalar(
            "SELECT command_id||connection_id||kind||state FROM credential_operations",
        )
        .fetch_all(&product.resources().pool)
        .await
        .unwrap();
        let state = serde_json::to_string(
            &product
                .native_catalog()
                .credential_state(&id)
                .await
                .unwrap(),
        )
        .unwrap();
        assert!(!format!("{metadata:?}{state}").contains("DUMMY-G2-ONLY"));
        product
            .mutate_credential_with(&next(&command, 1), None, &backend)
            .await
            .unwrap();
        assert!(backend.0.lock().unwrap().keys.is_empty());
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM sqlite_master WHERE name IN ('executions','budget_accounts')"
            )
            .fetch_one(&product.resources().pool)
            .await
            .unwrap(),
            0
        );
        product.close().await;
    }
    #[tokio::test]
    async fn generation2_inflight_resource_blocks_key_changes_but_terminal_unknown_keeps_its_hold()
    {
        use crate::resource_ledger::*;
        use mederium_domain::{
            budget::ClockReading,
            resources::usage::{BoundEvidence, ReservationBound},
        };
        let product = crate::generation2::Generation2Store::memory()
            .await
            .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        product
            .save_connection(ConnectionDto {
                id: id.clone(),
                name: "G2 fixture".into(),
                url: "https://api.example/v1".into(),
                auth_mode: "bearer".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let command = CredentialMutation {
            command_id: uuid::Uuid::new_v4().to_string(),
            connection_id: id.clone(),
            connection_revision: 1,
            credential_revision: 0,
        };
        let backend = Fake::default();
        let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
            connection_id: id,
            connection_name: "fixture".into(),
            profile_id: uuid::Uuid::new_v4().to_string(),
            model_id: "fixed-2026-01-01".into(),
            model_name: "Fixed".into(),
            connection_revision: 1,
            profile_revision: 1,
            contract_revision: 1,
            route_revision: 1,
            credential_revision: None,
            agent_revision: None,
            memory_revision: None,
            prompt_version: "connection-test-v2".into(),
            payload_sha256: "a".repeat(64),
            safety_sha256: "b".repeat(64),
        })
        .unwrap();
        let ledger = product.resources();
        let mut clock = ledger.clock_session().await.unwrap();
        let now = ClockReading {
            utc_ms: 1000,
            monotonic_ms: 0,
        };
        ledger.observe_clock(&mut clock, now).await.unwrap();
        let review = ledger
            .review_token_probe(
                &uuid::Uuid::new_v4().to_string(),
                &uuid::Uuid::new_v4().to_string(),
                ReservationBound::new(37, 16, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
                &identity,
                &clock,
                now,
            )
            .await
            .unwrap();
        let approved = ledger
            .approve_token_probe(
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                &identity,
                &clock,
                now,
            )
            .await
            .unwrap();
        let reserved = approved.request.unwrap();
        assert_eq!(
            product
                .mutate_credential_with(&command, Some("DUMMY-G2"), &backend)
                .await
                .err(),
            Some(Error::Conflict)
        );
        assert_eq!(backend.0.lock().unwrap().writes, 0);
        let claim = ledger
            .claim_token_probe(&reserved, &identity, &clock, now)
            .await
            .unwrap();
        ledger
            .record_outcome(
                &claim,
                NativeOutcome {
                    communication: CommunicationFact::Interrupted,
                    result: ResultFact::Missing,
                    usage: ResourceUsage::Normalized(
                        mederium_domain::resources::usage::NormalizedUsage::resolve(
                            mederium_domain::resources::usage::Report::Missing,
                            None,
                            None,
                        )
                        .unwrap(),
                    ),
                },
            )
            .await
            .unwrap();
        assert_eq!(
            ledger
                .settle_token_probe(reserved.execution_id())
                .await
                .err(),
            Some(Error::AccountingReviewRequired)
        );
        product
            .mutate_credential_with(&command, Some("DUMMY-G2"), &backend)
            .await
            .unwrap();
        assert_eq!(backend.0.lock().unwrap().writes, 1);
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT held FROM resource_probe_holds WHERE execution_id=?"
            )
            .bind(reserved.execution_id())
            .fetch_one(&ledger.pool)
            .await
            .unwrap(),
            53
        );
        product.close().await;
    }
}
