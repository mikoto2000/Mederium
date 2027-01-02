//! Shared definition validation and local file I/O. Legacy codecs serve only synthetic regression fixtures.

#[cfg(test)]
mod archive;
#[cfg(test)]
pub(crate) use archive::initial_memory;
mod definition;
pub use definition::Definition;
#[cfg(test)]
mod compatibility_tests;
#[cfg(windows)]
pub mod dialogs;
pub mod files;
#[cfg(test)]
mod h1;
#[cfg(test)]
pub mod preview;
#[cfg(test)]
mod remembered;
#[cfg(test)]
mod traits;

#[cfg(test)]
use archive::MemoryEntries;
#[cfg(test)]
pub use archive::{
    decode_definition, encode_definition, DefinitionOrigin, DefinitionPackage, Source,
};
#[cfg(any(test, all(windows, feature = "app-shell")))]
pub(crate) use definition::{normalize_icon as normalize_definition_icon, validate_definition};
#[cfg(test)]
pub use remembered::{decode_remembered, encode_captured_remembered, RememberedFile};

#[cfg(test)]
use mederium_domain::Error;
#[cfg(test)]
use sha2::{Digest, Sha256};

#[cfg(test)]
const DEFINITION_LIMIT: usize = 2 * 1024 * 1024;
#[cfg(test)]
const MEMORY_LIMIT: usize = 12 * 1024 * 1024;

/// Resident files use a plain ZIP for both scopes. A legacy passphrase-protected
/// file is identified by this binary header only; it is never decrypted, converted
/// or removed.
#[cfg(test)]
const LEGACY_PROTECTED_HEADER: &[u8] = b"age-encryption.org/v1\n-> scrypt ";

#[cfg(test)]
pub fn is_legacy_protected_resident_file(bytes: &[u8]) -> bool {
    bytes.starts_with(LEGACY_PROTECTED_HEADER)
}

/// Validated content of a selected resident file.
#[cfg(test)]
pub enum ResidentFile {
    Definition(DefinitionPackage),
    Remembered(Box<RememberedFile>),
    RememberedWithProvenance(Box<crate::resident_transfer::initial_memory::Package>),
}

/// Why a selected resident file cannot be used by this version.
#[cfg(test)]
#[derive(Debug, PartialEq, Eq)]
pub enum RejectedResidentFile {
    /// A legacy passphrase-protected file or an unsupported resident
    /// `(scope, formatVersion)` pair. The selected file is left unchanged.
    Unsupported,
    /// Corrupt, oversized, ambiguous or structurally invalid content.
    Invalid,
}

/// Dispatch by the manifest `format / formatVersion / scope` pair. No other
/// schema is tried as a fallback.
#[cfg(test)]
pub fn decode_resident_file(bytes: &[u8]) -> Result<ResidentFile, RejectedResidentFile> {
    if is_legacy_protected_resident_file(bytes) {
        return Err(RejectedResidentFile::Unsupported);
    }
    match archive::format_pair(bytes).map_err(|_| RejectedResidentFile::Invalid)? {
        archive::FormatPair::DefinitionV1 => decode_definition(bytes)
            .map(ResidentFile::Definition)
            .map_err(|_| RejectedResidentFile::Invalid),
        archive::FormatPair::MemoryV2 => decode_remembered(bytes)
            .map(|file| ResidentFile::Remembered(Box::new(file)))
            .map_err(|_| RejectedResidentFile::Invalid),
        archive::FormatPair::MemoryV3 => initial_memory::decode(bytes)
            .map(|package| ResidentFile::RememberedWithProvenance(Box::new(package)))
            .map_err(|_| RejectedResidentFile::Invalid),
        archive::FormatPair::Unsupported => Err(RejectedResidentFile::Unsupported),
    }
}

#[cfg(test)]
fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
pub(super) fn valid_uuid(value: &str) -> bool {
    mederium_domain::configuration::AgentId::parse(value).is_ok()
}

#[cfg(test)]
fn valid_revision(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

#[cfg(test)]
fn format_sha256(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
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

#[cfg(test)]
fn wire_decimal<T: std::str::FromStr + std::fmt::Display>(text: &str) -> Result<T, Error> {
    let value: T = text.parse().map_err(invalid)?;
    if value.to_string() != text {
        return Err(Error::InvalidInput);
    }
    Ok(value)
}

#[cfg(test)]
fn invalid<E>(_: E) -> Error {
    Error::InvalidInput
}

#[cfg(test)]
mod tests;
