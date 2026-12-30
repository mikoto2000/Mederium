use super::*;
use crate::{catalog::ConnectionDto, generation2::Generation2Store};
use std::{collections::BTreeSet, sync::Mutex};

const A: [u8; 32] = [1; 32];
const B: [u8; 32] = [2; 32];

struct FakeStore<'a> {
    default: [u8; 32],
    items: &'a Mutex<BTreeSet<([u8; 32], i64)>>,
    deletes: &'a Mutex<Vec<([u8; 32], i64)>>,
}

impl CredentialBackend for FakeStore<'_> {
    fn requires_store_binding(&self) -> bool {
        true
    }

    fn prepare_store_binding(&self) -> Result<StoreBinding, Error> {
        Ok(self.default)
    }

    fn read(
        &self,
        _: &str,
        generation: i64,
        binding: Option<&StoreBinding>,
    ) -> Result<Zeroizing<String>, Error> {
        if binding != Some(&self.default)
            || !self
                .items
                .lock()
                .unwrap()
                .contains(&(self.default, generation))
        {
            return Err(Error::CredentialUnavailable);
        }
        Ok(Zeroizing::new("synthetic-credential".into()))
    }

    fn store(
        &self,
        _: &str,
        generation: i64,
        _: &str,
        binding: Option<&StoreBinding>,
    ) -> Result<(), Error> {
        if binding != Some(&self.default) {
            return Err(Error::CredentialUnavailable);
        }
        self.items
            .lock()
            .unwrap()
            .insert((self.default, generation));
        Ok(())
    }

    fn delete(
        &self,
        _: &str,
        generation: i64,
        binding: Option<&StoreBinding>,
    ) -> Result<(), Error> {
        if binding != Some(&self.default) {
            return Err(Error::CredentialUnavailable);
        }
        self.deletes
            .lock()
            .unwrap()
            .push((self.default, generation));
        self.items
            .lock()
            .unwrap()
            .remove(&(self.default, generation));
        Ok(())
    }
}

fn command(connection: &str, revision: i64) -> CredentialMutation {
    CredentialMutation {
        command_id: uuid::Uuid::new_v4().to_string(),
        connection_id: connection.into(),
        connection_revision: 1,
        credential_revision: revision,
    }
}

async fn setup(store: &Generation2Store) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    store
        .save_connection(ConnectionDto {
            id: id.clone(),
            name: "Store-binding fixture".into(),
            url: "https://api.example/v1".into(),
            auth_mode: "bearer".into(),
            revision: 0,
        })
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn credential_default_change_after_reopen_cannot_report_empty() {
    let directory = tempfile::tempdir().unwrap();
    let items = Mutex::new(BTreeSet::new());
    let deletes = Mutex::new(Vec::new());
    let store = Generation2Store::open(directory.path()).await.unwrap();
    let id = setup(&store).await;
    let a = FakeStore {
        default: A,
        items: &items,
        deletes: &deletes,
    };
    store
        .mutate_credential_with(&command(&id, 0), Some("dummy"), &a)
        .await
        .unwrap();
    store.close().await;

    let store = Generation2Store::open(directory.path()).await.unwrap();
    let b = FakeStore {
        default: B,
        items: &items,
        deletes: &deletes,
    };
    let reference = DispatchCredentialRef {
        connection_id: id.clone(),
        connection_revision: 1,
        credential_revision: 1,
        consent_revision: 1,
    };
    let route = RouteSnapshot::new(
        "https://api.example/v1",
        &["8.8.8.8:443".parse().unwrap()],
        "fixture-no-network",
        None,
    )
    .unwrap();
    assert!(store
        .native_catalog()
        .lease_with(&reference, &route, &a)
        .await
        .is_ok());
    assert_eq!(
        store
            .native_catalog()
            .lease_with(&reference, &route, &b)
            .await
            .err(),
        Some(Error::CredentialUnavailable)
    );
    let result = store
        .mutate_credential_with(&command(&id, 1), None, &b)
        .await;
    assert_eq!(result.err(), Some(Error::CredentialUnavailable));
    assert_eq!(
        store.credential_state(&id).await.unwrap().state,
        "Indeterminate"
    );
    assert!(items.lock().unwrap().contains(&(A, 1)));
    assert!(deletes.lock().unwrap().is_empty());

    let revision = store.credential_state(&id).await.unwrap().revision;
    store
        .mutate_credential_with(&command(&id, revision), None, &a)
        .await
        .unwrap();
    assert_eq!(store.credential_state(&id).await.unwrap().state, "Empty");
    assert!(items.lock().unwrap().is_empty());
    store.close().await;
}

#[tokio::test]
async fn credential_legacy_unbound_generation_cannot_be_cleaned_by_scoped_backends() {
    let items = Mutex::new(BTreeSet::new());
    let deletes = Mutex::new(Vec::new());
    let store = Generation2Store::memory().await.unwrap();
    let id = setup(&store).await;
    let a = FakeStore {
        default: A,
        items: &items,
        deletes: &deletes,
    };
    let registered = command(&id, 0);
    store
        .mutate_credential_with(&registered, Some("dummy-a"), &a)
        .await
        .unwrap();
    // Model a credential written before the store-binding migration.
    sqlx::query("DELETE FROM credential_store_bindings WHERE command_id=?")
        .bind(&registered.command_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();

    assert_eq!(
        store
            .mutate_credential_with(&command(&id, 1), None, &a)
            .await
            .err(),
        Some(Error::CredentialUnavailable)
    );
    assert_eq!(
        store.credential_state(&id).await.unwrap().state,
        "Indeterminate"
    );
    assert!(items.lock().unwrap().contains(&(A, 1)));
    assert!(deletes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn credential_rotation_after_reopen_keeps_cleanup_pending_until_each_store_is_confirmed() {
    let directory = tempfile::tempdir().unwrap();
    let items = Mutex::new(BTreeSet::new());
    let deletes = Mutex::new(Vec::new());
    let store = Generation2Store::open(directory.path()).await.unwrap();
    let id = setup(&store).await;
    let a = FakeStore {
        default: A,
        items: &items,
        deletes: &deletes,
    };
    store
        .mutate_credential_with(&command(&id, 0), Some("dummy-a"), &a)
        .await
        .unwrap();
    store.close().await;

    let store = Generation2Store::open(directory.path()).await.unwrap();
    let b = FakeStore {
        default: B,
        items: &items,
        deletes: &deletes,
    };
    let receipt = store
        .mutate_credential_with(&command(&id, 1), Some("dummy-b"), &b)
        .await
        .unwrap();
    assert!(receipt.cleanup_pending);
    let state = store.credential_state(&id).await.unwrap();
    assert_eq!(state.state, "Stored");
    assert!(state.cleanup_pending);
    assert_eq!(*items.lock().unwrap(), BTreeSet::from([(A, 1), (B, 2)]));
    assert!(deletes.lock().unwrap().is_empty());

    assert!(store
        .mutate_credential_with(&command(&id, 2), None, &a)
        .await
        .is_err());
    assert_eq!(*items.lock().unwrap(), BTreeSet::from([(B, 2)]));
    assert!(store.credential_state(&id).await.unwrap().cleanup_pending);
    store.close().await;

    let store = Generation2Store::open(directory.path()).await.unwrap();
    let revision = store.credential_state(&id).await.unwrap().revision;
    store
        .mutate_credential_with(&command(&id, revision), None, &b)
        .await
        .unwrap();
    let state = store.credential_state(&id).await.unwrap();
    assert_eq!(state.state, "Empty");
    assert!(!state.cleanup_pending);
    assert_eq!(*deletes.lock().unwrap(), [(A, 1), (B, 2)]);
    store.close().await;
}
