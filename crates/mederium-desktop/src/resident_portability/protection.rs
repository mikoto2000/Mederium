//! Use the age library's passphrase-only API. Content is fully authenticated before ZIP parsing.
use super::{
    archive, invalid, Definition, MemoryEntries, MemoryPackage, Source, ENCRYPTED_LIMIT,
    MEMORY_LIMIT,
};
use age::secrecy::{ExposeSecret, SecretString};
use mederium_domain::Error;
use std::io::{Read, Write};
use zeroize::Zeroizing;

const WORK_FACTOR: u8 = 18;
const MAX_PASSPHRASE_BYTES: usize = 1024;

pub struct Passphrase(SecretString);

impl Passphrase {
    pub fn new(value: Zeroizing<String>) -> Result<Self, Error> {
        if value.trim().is_empty() || value.len() > MAX_PASSPHRASE_BYTES {
            return Err(Error::InvalidInput);
        }
        Ok(Self(SecretString::from(value.as_str())))
    }
}

pub(super) fn encode_memory(
    id: &str,
    definition: &Definition,
    source: &Source,
    memory: &MemoryEntries,
    passphrase: Passphrase,
) -> Result<Vec<u8>, Error> {
    if passphrase.0.expose_secret().chars().count() < 16 {
        return Err(Error::InvalidInput);
    }
    let plaintext = archive::encode_memory_zip(id, definition, source, memory)?;
    let mut recipient = age::scrypt::Recipient::new(passphrase.0);
    recipient.set_work_factor(WORK_FACTOR);
    let encryptor =
        age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
            .map_err(invalid)?;
    let mut bytes = Vec::new();
    let mut writer = encryptor.wrap_output(&mut bytes).map_err(invalid)?;
    writer.write_all(&plaintext).map_err(invalid)?;
    writer.finish().map_err(invalid)?;
    if bytes.len() > ENCRYPTED_LIMIT {
        return Err(Error::InvalidInput);
    }
    Ok(bytes)
}

pub(crate) fn is_protected_resident_file(bytes: &[u8]) -> bool {
    bytes.starts_with(b"age-encryption.org/v1\n-> scrypt ")
}

pub(super) fn decode_memory(bytes: &[u8], passphrase: Passphrase) -> Result<MemoryPackage, Error> {
    if bytes.len() > ENCRYPTED_LIMIT || !is_protected_resident_file(bytes) {
        return Err(Error::InvalidInput);
    }
    if !bytes[..bytes.len().min(512)]
        .windows(5)
        .any(|part| part == b"\n--- ")
    {
        return Err(Error::InvalidInput);
    }
    let decryptor = age::Decryptor::new_buffered(bytes).map_err(invalid)?;
    if !decryptor.is_scrypt() {
        return Err(Error::InvalidInput);
    }
    let mut identity = age::scrypt::Identity::new(passphrase.0);
    identity.set_max_work_factor(WORK_FACTOR);
    let reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(invalid)?;
    let mut plaintext = Zeroizing::new(Vec::new());
    reader
        .take(MEMORY_LIMIT as u64 + 1)
        .read_to_end(&mut plaintext)
        .map_err(invalid)?;
    archive::decode_memory_zip(&plaintext)
}
