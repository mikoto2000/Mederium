use super::{store_fingerprint, Error, StoreBinding, STORE_MARKER_ACCOUNT};
use core_foundation::base::TCFType;
use security_framework::{
    base::Error as KeychainError,
    item::{ItemClass, ItemSearchOptions},
    os::macos::keychain::{SecKeychain, SecPreferencesDomain},
};
use security_framework_sys::base::SecKeychainRef;
use std::ffi::c_char;
use zeroize::Zeroizing;

const ITEM_NOT_FOUND: i32 = -25300;

// Security.framework does not expose this function through the Rust wrapper.
// Use it on the same user-domain keychain handle used for each scoped operation.
#[link(name = "Security", kind = "framework")]
extern "C" {
    fn SecKeychainGetPath(keychain: SecKeychainRef, length: *mut u32, path: *mut c_char) -> i32;
}

fn os_result<T>(result: Result<T, KeychainError>) -> Result<T, Error> {
    result.map_err(|_| Error::CredentialUnavailable)
}

fn keychain_path(keychain: &SecKeychain) -> Result<Vec<u8>, Error> {
    let mut path = [0u8; 4096];
    let mut length = path.len() as u32;
    // The borrowed reference is live, and length describes the writable buffer.
    let status = unsafe {
        SecKeychainGetPath(
            keychain.as_concrete_TypeRef(),
            &mut length,
            path.as_mut_ptr().cast(),
        )
    };
    let length = length as usize;
    if status != 0 || length >= path.len() || path[length] != 0 || path[0] != b'/' {
        return Err(Error::CredentialUnavailable);
    }
    Ok(path[..length].to_vec())
}

fn fingerprint(keychain: &SecKeychain, namespace: &str) -> Result<StoreBinding, Error> {
    let (marker, _) = os_result(keychain.find_generic_password(namespace, STORE_MARKER_ACCOUNT))?;
    store_fingerprint(b"macos-keychain-v1", &keychain_path(keychain)?, &marker)
}

pub(super) fn capture_store_binding(namespace: &str) -> Result<StoreBinding, Error> {
    let keychain = os_result(SecKeychain::default_for_domain(SecPreferencesDomain::User))?;
    keychain_path(&keychain)?;
    match keychain.find_generic_password(namespace, STORE_MARKER_ACCOUNT) {
        Ok(_) => {}
        Err(err) if err.code() == ITEM_NOT_FOUND => {
            let marker = uuid::Uuid::new_v4().to_string();
            os_result(keychain.add_generic_password(
                namespace,
                STORE_MARKER_ACCOUNT,
                marker.as_bytes(),
            ))?;
        }
        Err(_) => return Err(Error::CredentialUnavailable),
    }
    fingerprint(&keychain, namespace)
}

fn with_bound_keychain<T>(
    namespace: &str,
    binding: Option<&StoreBinding>,
    operation: impl FnOnce(&SecKeychain) -> Result<T, Error>,
) -> Result<T, Error> {
    let expected = binding.ok_or(Error::CredentialUnavailable)?;
    let keychain = os_result(SecKeychain::default_for_domain(SecPreferencesDomain::User))?;
    if fingerprint(&keychain, namespace)? != *expected {
        return Err(Error::CredentialUnavailable);
    }
    let result = operation(&keychain)?;
    if fingerprint(&keychain, namespace)? != *expected {
        return Err(Error::CredentialUnavailable);
    }
    Ok(result)
}

fn account(connection: &str, generation: i64) -> String {
    format!("{connection}.{generation}")
}

pub(super) fn native_read(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    binding: Option<&StoreBinding>,
) -> Result<Zeroizing<String>, Error> {
    with_bound_keychain(namespace, binding, |keychain| {
        let (secret, _) =
            os_result(keychain.find_generic_password(namespace, &account(connection, generation)))?;
        let text = std::str::from_utf8(&secret).map_err(|_| Error::CredentialUnavailable)?;
        Ok(Zeroizing::new(text.into()))
    })
}

pub(super) fn native_set(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    secret: &str,
    binding: Option<&StoreBinding>,
) -> Result<(), Error> {
    with_bound_keychain(namespace, binding, |keychain| {
        let account = account(connection, generation);
        match keychain.find_generic_password(namespace, &account) {
            Ok((_, mut item)) => os_result(item.set_password(secret.as_bytes())),
            Err(err) if err.code() == ITEM_NOT_FOUND => {
                os_result(keychain.add_generic_password(namespace, &account, secret.as_bytes()))
            }
            Err(_) => Err(Error::CredentialUnavailable),
        }
    })
}

pub(super) fn native_delete(
    namespace: &'static str,
    connection: &str,
    generation: i64,
    binding: Option<&StoreBinding>,
) -> Result<(), Error> {
    with_bound_keychain(namespace, binding, |keychain| {
        let mut options = ItemSearchOptions::new();
        options
            .keychains(std::slice::from_ref(keychain))
            .class(ItemClass::generic_password())
            .service(namespace)
            .account(&account(connection, generation));
        match options.delete() {
            Ok(()) => {}
            Err(err) if err.code() == ITEM_NOT_FOUND => {}
            Err(_) => return Err(Error::CredentialUnavailable),
        }
        match options.load_refs(true).search() {
            Err(err) if err.code() == ITEM_NOT_FOUND => Ok(()),
            _ => Err(Error::CredentialUnavailable),
        }
    })
}

#[test]
fn credential_accounts_keep_generation_and_connection_separate() {
    let first = "11111111-1111-4111-8111-111111111111";
    let second = "22222222-2222-4222-8222-222222222222";
    assert_eq!(account(first, 7), format!("{first}.7"));
    assert_ne!(account(first, 7), account(first, 8));
    assert_ne!(account(first, 7), account(second, 7));
}
