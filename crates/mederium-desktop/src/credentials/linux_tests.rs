use super::*;
use std::cell::{Cell, RefCell};

const TARGET: &str = "/org/freedesktop/secrets/collection/fixture_default";
const OTHER: &str = "/org/freedesktop/secrets/collection/fixture_default_other";
const SERVICE: &str = "Mederium.Synthetic.Generation2";
const CONNECTION: &str = "11111111-1111-4111-8111-111111111111";
const FIRST: &[u8] = b"synthetic-first";
const SECOND: &[u8] = b"synthetic-second";

struct Entry {
    path: String,
    secret: Vec<u8>,
}

#[derive(Default)]
struct FakeCollection {
    entries: RefCell<Vec<Entry>>,
    effects: RefCell<Vec<(&'static str, String)>>,
    searches: Cell<usize>,
    checks: Cell<usize>,
    fail_search: Option<usize>,
    fail_check: Option<usize>,
    deny_item_access: bool,
    lock_item: bool,
    include_outside_result: bool,
    acknowledge_delete_without_removing: bool,
}

impl FakeCollection {
    fn with_entry(self, collection: &str, id: &str, secret: &[u8]) -> Self {
        self.entries.borrow_mut().push(Entry {
            path: format!("{collection}/{id}"),
            secret: secret.to_vec(),
        });
        self
    }

    fn assert_effects_are_scoped(&self, expected: &[&'static str]) {
        let effects = self.effects.borrow();
        assert_eq!(
            effects.iter().map(|(op, _)| *op).collect::<Vec<_>>(),
            expected
        );
        assert!(effects
            .iter()
            .all(|(_, path)| { path == TARGET || path.starts_with(&format!("{TARGET}/")) }));
    }
}

struct FakeItem<'a> {
    collection: &'a FakeCollection,
    path: String,
}

impl FakeItem<'_> {
    fn record(&self, operation: &'static str) -> Result<(), Error> {
        self.collection
            .effects
            .borrow_mut()
            .push((operation, self.path.clone()));
        if operation != "check item" && self.collection.deny_item_access {
            return Err(Error::CredentialUnavailable);
        }
        Ok(())
    }
}

impl ItemAccess for FakeItem<'_> {
    fn path(&self) -> &str {
        &self.path
    }

    fn check_unlocked(&self) -> Result<(), Error> {
        self.record("check item")?;
        if self.collection.lock_item {
            return Err(Error::CredentialUnavailable);
        }
        Ok(())
    }

    fn read(&self) -> Result<Vec<u8>, Error> {
        self.record("read")?;
        Ok(self
            .collection
            .entries
            .borrow()
            .iter()
            .find(|item| item.path == self.path)
            .unwrap()
            .secret
            .clone())
    }

    fn write(&self, secret: &[u8]) -> Result<(), Error> {
        self.record("write")?;
        self.collection
            .entries
            .borrow_mut()
            .iter_mut()
            .find(|item| item.path == self.path)
            .unwrap()
            .secret = secret.to_vec();
        Ok(())
    }

    fn remove(&self) -> Result<(), Error> {
        self.record("delete")?;
        if !self.collection.acknowledge_delete_without_removing {
            self.collection
                .entries
                .borrow_mut()
                .retain(|item| item.path != self.path);
        }
        Ok(())
    }
}

fn assert_slot(attributes: &Attributes<'_>) {
    assert_eq!(
        *attributes,
        HashMap::from([
            ("service", SERVICE),
            ("username", "11111111-1111-4111-8111-111111111111.7")
        ])
    );
}

impl CollectionAccess for FakeCollection {
    type Item<'a> = FakeItem<'a>;

    fn path(&self) -> &str {
        TARGET
    }

    fn check_unlocked(&self) -> Result<(), Error> {
        let count = self.checks.get() + 1;
        self.checks.set(count);
        if self.fail_check == Some(count) {
            return Err(Error::CredentialUnavailable);
        }
        Ok(())
    }

    fn search(&self, attributes: Attributes<'_>) -> Result<Vec<Self::Item<'_>>, Error> {
        assert_slot(&attributes);
        let count = self.searches.get() + 1;
        self.searches.set(count);
        if self.fail_search == Some(count) {
            return Err(Error::CredentialUnavailable);
        }
        let prefix = format!("{TARGET}/");
        Ok(self
            .entries
            .borrow()
            .iter()
            .filter(|entry| self.include_outside_result || entry.path.starts_with(&prefix))
            .map(|entry| FakeItem {
                collection: self,
                path: entry.path.clone(),
            })
            .collect())
    }

    fn create(
        &self,
        _: &str,
        attributes: Attributes<'_>,
        secret: &[u8],
    ) -> Result<Self::Item<'_>, Error> {
        assert_slot(&attributes);
        self.effects.borrow_mut().push(("create", TARGET.into()));
        let path = format!("{TARGET}/created");
        self.entries.borrow_mut().push(Entry {
            path: path.clone(),
            secret: secret.to_vec(),
        });
        Ok(FakeItem {
            collection: self,
            path,
        })
    }
}

#[test]
fn credential_crud_and_identical_attributes_outside_the_default_collection() {
    let collection = FakeCollection::default().with_entry(OTHER, "other", FIRST);
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    assert_eq!(read(&collection, &slot), Err(Error::CredentialUnavailable));
    assert_eq!(delete(&collection, &slot), Ok(()));
    collection.assert_effects_are_scoped(&[]);
    assert_eq!(write(&collection, &slot, FIRST), Ok(()));
    assert_eq!(read(&collection, &slot).unwrap().as_bytes(), FIRST);
    assert_eq!(write(&collection, &slot, SECOND), Ok(()));
    assert_eq!(read(&collection, &slot).unwrap().as_bytes(), SECOND);
    assert_eq!(delete(&collection, &slot), Ok(()));
    assert_eq!(delete(&collection, &slot), Ok(()));
    assert_eq!(read(&collection, &slot), Err(Error::CredentialUnavailable));
    collection.assert_effects_are_scoped(&[
        "create",
        "check item",
        "read",
        "check item",
        "write",
        "check item",
        "read",
        "check item",
        "delete",
    ]);
    let entries = collection.entries.borrow();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, format!("{OTHER}/other"));
    assert_eq!(entries[0].secret, FIRST);
}

#[test]
fn credential_lookup_rejects_an_unscoped_reply_or_duplicate_before_item_access() {
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    for collection in [
        FakeCollection {
            include_outside_result: true,
            ..Default::default()
        }
        .with_entry(OTHER, "other", FIRST),
        FakeCollection::default()
            .with_entry(TARGET, "one", FIRST)
            .with_entry(TARGET, "two", SECOND),
    ] {
        assert_eq!(read(&collection, &slot), Err(Error::CredentialUnavailable));
        assert_eq!(
            write(&collection, &slot, FIRST),
            Err(Error::CredentialUnavailable)
        );
        assert_eq!(
            delete(&collection, &slot),
            Err(Error::CredentialUnavailable)
        );
        collection.assert_effects_are_scoped(&[]);
    }
}

#[test]
fn credential_delete_fails_when_collection_availability_or_absence_is_uncertain() {
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    for (fail_check, fail_search, expected_searches) in
        [(Some(1), None, 0), (None, Some(1), 1), (Some(2), None, 1)]
    {
        let collection = FakeCollection {
            fail_check,
            fail_search,
            ..Default::default()
        };
        assert_eq!(
            delete(&collection, &slot),
            Err(Error::CredentialUnavailable)
        );
        assert_eq!(collection.searches.get(), expected_searches);
        collection.assert_effects_are_scoped(&[]);
    }
}

#[test]
fn credential_delete_needs_a_confirmed_absence_after_the_item_operation() {
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    for (fail_search, acknowledge_delete_without_removing) in [(Some(2), false), (None, true)] {
        let collection = FakeCollection {
            fail_search,
            acknowledge_delete_without_removing,
            ..Default::default()
        }
        .with_entry(TARGET, "item", FIRST);
        assert_eq!(
            delete(&collection, &slot),
            Err(Error::CredentialUnavailable)
        );
        collection.assert_effects_are_scoped(&["check item", "delete"]);
    }
}

#[test]
fn credential_locked_item_is_rejected_before_reading_or_mutating() {
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    let collection = FakeCollection {
        lock_item: true,
        ..Default::default()
    }
    .with_entry(TARGET, "item", FIRST);
    assert_eq!(read(&collection, &slot), Err(Error::CredentialUnavailable));
    assert_eq!(
        write(&collection, &slot, SECOND),
        Err(Error::CredentialUnavailable)
    );
    assert_eq!(
        delete(&collection, &slot),
        Err(Error::CredentialUnavailable)
    );
    collection.assert_effects_are_scoped(&["check item", "check item", "check item"]);
}

#[test]
fn credential_item_acl_errors_do_not_become_missing_or_successful_effects() {
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    let collection = FakeCollection {
        deny_item_access: true,
        ..Default::default()
    }
    .with_entry(TARGET, "item", FIRST);
    assert_eq!(read(&collection, &slot), Err(Error::CredentialUnavailable));
    assert_eq!(
        write(&collection, &slot, SECOND),
        Err(Error::CredentialUnavailable)
    );
    assert_eq!(
        delete(&collection, &slot),
        Err(Error::CredentialUnavailable)
    );
    collection.assert_effects_are_scoped(&[
        "check item",
        "read",
        "check item",
        "write",
        "check item",
        "delete",
    ]);
    assert_eq!(collection.entries.borrow()[0].secret, FIRST);
    assert_eq!(collection.searches.get(), 3);
}

#[test]
fn credential_session_errors_are_not_confirmed_absence() {
    use secret_service::Error as ServiceError;
    for error in [
        ServiceError::Locked,
        ServiceError::NoResult,
        ServiceError::Prompt,
        ServiceError::PromptDisconnected,
        ServiceError::Unavailable,
    ] {
        assert_eq!(
            os_result::<()>(Err(error)),
            Err(Error::CredentialUnavailable)
        );
    }
}

#[test]
fn credential_attributes_isolate_generation_connection_and_build() {
    let slot = Slot::new(SERVICE, CONNECTION, 7);
    assert_slot(&slot.attributes());
    for different in [
        Slot::new(SERVICE, CONNECTION, 8),
        Slot::new(SERVICE, "22222222-2222-4222-8222-222222222222", 7),
        Slot::new("Mederium.Other.Generation2", CONNECTION, 7),
    ] {
        assert_ne!(slot.attributes(), different.attributes());
    }
}
