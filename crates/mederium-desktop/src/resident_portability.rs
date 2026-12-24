//! Bounded resident file transport. Semantic snapshot validation and all store mutations
//! belong to the resident transfer service.

mod archive;
#[cfg(test)]
mod compatibility_tests;
#[cfg(windows)]
pub mod dialogs;
pub mod files;
mod h1;
pub mod preview;
mod protection;
mod remembered;
mod traits;

pub use archive::{
    decode_definition, encode_definition, Definition, DefinitionOrigin, DefinitionPackage, Source,
};
use archive::{MemoryEntries, MemoryPackage};
#[cfg(feature = "app-shell")]
pub(crate) use protection::is_protected_resident_file;
pub use protection::Passphrase;
pub use remembered::{decode_remembered, encode_captured_remembered, RememberedFile};

use mederium_domain::Error;
use sha2::{Digest, Sha256};

const DEFINITION_LIMIT: usize = 2 * 1024 * 1024;
const MEMORY_LIMIT: usize = 12 * 1024 * 1024;
const ENCRYPTED_LIMIT: usize = 16 * 1024 * 1024;

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(super) fn valid_uuid(value: &str) -> bool {
    mederium_domain::configuration::AgentId::parse(value).is_ok()
}

fn valid_revision(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn format_sha256(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn parse_sha256(text: &str) -> Result<[u8; 32], Error> {
    if !valid_sha256(text) {
        return Err(Error::InvalidInput);
    }
    let mut digest = [0u8; 32];
    for (byte, pair) in digest.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *byte =
            u8::from_str_radix(std::str::from_utf8(pair).map_err(invalid)?, 16).map_err(invalid)?;
    }
    Ok(digest)
}

fn wire_decimal<T: std::str::FromStr + std::fmt::Display>(text: &str) -> Result<T, Error> {
    let value: T = text.parse().map_err(invalid)?;
    if value.to_string() != text {
        return Err(Error::InvalidInput);
    }
    Ok(value)
}

fn invalid<E>(_: E) -> Error {
    Error::InvalidInput
}

#[cfg(test)]
mod tests;
