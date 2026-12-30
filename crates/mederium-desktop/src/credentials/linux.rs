use super::{store_fingerprint, Error, StoreBinding, STORE_MARKER_ACCOUNT};
use secret_service::{
    blocking::{Collection, Item, SecretService},
    EncryptionType,
};
use std::collections::HashMap;
use zeroize::{Zeroize, Zeroizing};

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;

const COLLECTION_ROOT: &str = "/org/freedesktop/secrets/collection";
const PASSWORD_CONTENT_TYPE: &str = "text/plain";
type Attributes<'a> = HashMap<&'a str, &'a str>;

struct Slot<'a> {
    service: &'a str,
    account: String,
}

impl<'a> Slot<'a> {
    fn new(service: &'a str, connection: &str, generation: i64) -> Self {
        Self {
            service,
            account: format!("{connection}.{generation}"),
        }
    }

    fn attributes(&self) -> Attributes<'_> {
        HashMap::from([
            ("service", self.service),
            ("username", self.account.as_str()),
        ])
    }
}

// Keep the operations under test on a single collection handle.
trait CollectionAccess {
    type Item<'a>: ItemAccess
    where
        Self: 'a;

    fn path(&self) -> &str;
    fn check_unlocked(&self) -> Result<(), Error>;
    fn search(&self, attributes: Attributes<'_>) -> Result<Vec<Self::Item<'_>>, Error>;
    fn create(
        &self,
        label: &str,
        attributes: Attributes<'_>,
        secret: &[u8],
    ) -> Result<Self::Item<'_>, Error>;
}

trait ItemAccess {
    fn path(&self) -> &str;
    fn check_unlocked(&self) -> Result<(), Error>;
    fn read(&self) -> Result<Vec<u8>, Error>;
    fn write(&self, secret: &[u8]) -> Result<(), Error>;
    fn remove(&self) -> Result<(), Error>;
}

fn os_result<T>(result: Result<T, secret_service::Error>) -> Result<T, Error> {
    result.map_err(|_| Error::CredentialUnavailable)
}

impl CollectionAccess for Collection<'_> {
    type Item<'a>
        = Item<'a>
    where
        Self: 'a;

    fn path(&self) -> &str {
        self.collection_path.as_str()
    }

    fn check_unlocked(&self) -> Result<(), Error> {
        os_result(self.ensure_unlocked())
    }

    fn search(&self, attributes: Attributes<'_>) -> Result<Vec<Self::Item<'_>>, Error> {
        os_result(self.search_items(attributes))
    }

    fn create(
        &self,
        label: &str,
        attributes: Attributes<'_>,
        secret: &[u8],
    ) -> Result<Self::Item<'_>, Error> {
        os_result(self.create_item(label, attributes, secret, false, PASSWORD_CONTENT_TYPE))
    }
}

impl ItemAccess for Item<'_> {
    fn path(&self) -> &str {
        self.item_path.as_str()
    }

    fn check_unlocked(&self) -> Result<(), Error> {
        os_result(self.ensure_unlocked())
    }

    fn read(&self) -> Result<Vec<u8>, Error> {
        os_result(self.get_secret())
    }

    fn write(&self, secret: &[u8]) -> Result<(), Error> {
        os_result(self.set_secret(secret, PASSWORD_CONTENT_TYPE))
    }

    fn remove(&self) -> Result<(), Error> {
        os_result(self.delete())
    }
}

fn direct_child(parent: &str, path: &str) -> bool {
    path.strip_prefix(parent)
        .and_then(|suffix| suffix.strip_prefix('/'))
        .is_some_and(|component| !component.is_empty() && !component.contains('/'))
}

fn find_item<'a, C: CollectionAccess>(
    collection: &'a C,
    slot: &Slot<'_>,
) -> Result<Option<C::Item<'a>>, Error> {
    if !direct_child(COLLECTION_ROOT, collection.path()) {
        return Err(Error::CredentialUnavailable);
    }
    collection.check_unlocked()?;
    let mut items = collection.search(slot.attributes())?;
    // Treat an empty result as absence only while this same collection is accessible.
    collection.check_unlocked()?;
    match items.len() {
        0 => Ok(None),
        1 => {
            let item = items.pop().ok_or(Error::CredentialUnavailable)?;
            if !direct_child(collection.path(), item.path()) {
                return Err(Error::CredentialUnavailable);
            }
            Ok(Some(item))
        }
        _ => Err(Error::CredentialUnavailable),
    }
}

fn read(collection: &impl CollectionAccess, slot: &Slot<'_>) -> Result<Zeroizing<String>, Error> {
    let item = find_item(collection, slot)?.ok_or(Error::CredentialUnavailable)?;
    item.check_unlocked()?;
    let secret = String::from_utf8(item.read()?).map_err(|invalid| {
        invalid.into_bytes().zeroize();
        Error::CredentialUnavailable
    })?;
    Ok(Zeroizing::new(secret))
}

fn write(collection: &impl CollectionAccess, slot: &Slot<'_>, secret: &[u8]) -> Result<(), Error> {
    if let Some(item) = find_item(collection, slot)? {
        item.check_unlocked()?;
        return item.write(secret);
    }
    create_owned_item(collection, slot, secret)
}

fn create_owned_item(
    collection: &impl CollectionAccess,
    slot: &Slot<'_>,
    data: &[u8],
) -> Result<(), Error> {
    let label = format!("keyring:{}@{}", slot.account, slot.service);
    let created = collection.create(&label, slot.attributes(), data)?;
    if !direct_child(collection.path(), created.path()) {
        return Err(Error::CredentialUnavailable);
    }
    Ok(())
}

fn delete(collection: &impl CollectionAccess, slot: &Slot<'_>) -> Result<(), Error> {
    if let Some(item) = find_item(collection, slot)? {
        item.check_unlocked()?;
        item.remove()?;
        if find_item(collection, slot)?.is_some() {
            return Err(Error::CredentialUnavailable);
        }
    }
    Ok(())
}

fn with_default_collection<T>(
    operation: impl FnOnce(&Collection<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let service = os_result(SecretService::connect(EncryptionType::Dh))?;
    // Resolving the alias once gives every operation the same collection object
    // for its lookups, effects, and any deletion confirmation.
    let collection = os_result(service.get_default_collection())?;
    operation(&collection)
}

fn marker_slot(namespace: &str) -> Slot<'_> {
    Slot {
        service: namespace,
        account: STORE_MARKER_ACCOUNT.into(),
    }
}

fn fingerprint(collection: &impl CollectionAccess, namespace: &str) -> Result<StoreBinding, Error> {
    let marker = read(collection, &marker_slot(namespace))?;
    store_fingerprint(
        b"linux-secret-service-v1",
        collection.path().as_bytes(),
        marker.as_bytes(),
    )
}

pub(super) fn capture_store_binding(namespace: &str) -> Result<StoreBinding, Error> {
    with_default_collection(|collection| {
        let slot = marker_slot(namespace);
        if find_item(collection, &slot)?.is_none() {
            let marker = uuid::Uuid::new_v4().to_string();
            create_owned_item(collection, &slot, marker.as_bytes())?;
        }
        fingerprint(collection, namespace)
    })
}

fn with_bound_collection<T>(
    namespace: &str,
    binding: Option<&StoreBinding>,
    operation: impl FnOnce(&Collection<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let expected = binding.ok_or(Error::CredentialUnavailable)?;
    with_default_collection(|collection| {
        if fingerprint(collection, namespace)? != *expected {
            return Err(Error::CredentialUnavailable);
        }
        let result = operation(collection)?;
        // A provider change or loss of the marker cannot confirm a deletion.
        if fingerprint(collection, namespace)? != *expected {
            return Err(Error::CredentialUnavailable);
        }
        Ok(result)
    })
}

pub(super) fn native_read(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    binding: Option<&StoreBinding>,
) -> Result<Zeroizing<String>, Error> {
    with_bound_collection(namespace, binding, |collection| {
        read(collection, &Slot::new(namespace, connection, generation))
    })
}

pub(super) fn native_set(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    secret: &str,
    binding: Option<&StoreBinding>,
) -> Result<(), Error> {
    with_bound_collection(namespace, binding, |collection| {
        write(
            collection,
            &Slot::new(namespace, connection, generation),
            secret.as_bytes(),
        )
    })
}

pub(super) fn native_delete(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    binding: Option<&StoreBinding>,
) -> Result<(), Error> {
    with_bound_collection(namespace, binding, |collection| {
        delete(collection, &Slot::new(namespace, connection, generation))
    })
}
