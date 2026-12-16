//! Immutable, bounded research-state container. Neither header nor payload is SQLite.
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};

pub(super) const VERSION: &str = "mederium-research-container-v1";
const MAGIC: &[u8] = b"Mederium research container v1\n";
pub(super) const MAX_PAYLOAD: usize = 2 * 1024 * 1024;
pub(super) const MAX_CONTAINER: usize = MAGIC.len() + 65 + MAX_PAYLOAD.div_ceil(3) * 4;

#[derive(Debug)]
pub(super) struct InvalidContainer;

pub(super) fn encode(payload: &[u8]) -> Result<Vec<u8>, InvalidContainer> {
    if payload.is_empty() || payload.len() > MAX_PAYLOAD {
        return Err(InvalidContainer);
    }
    let digest = format!("{:x}", Sha256::digest(payload));
    let mut bytes = MAGIC.to_vec();
    bytes.extend(digest.bytes());
    bytes.push(b'\n');
    bytes.extend(STANDARD.encode(payload).bytes());
    Ok(bytes)
}

pub(super) fn decode(bytes: &[u8]) -> Result<Vec<u8>, InvalidContainer> {
    if bytes.len() > MAX_CONTAINER {
        return Err(InvalidContainer);
    }
    let body = bytes.strip_prefix(MAGIC).ok_or(InvalidContainer)?;
    let separator = body.get(64).ok_or(InvalidContainer)?;
    if *separator != b'\n' {
        return Err(InvalidContainer);
    }
    let decoded = STANDARD.decode(&body[65..]).map_err(|_| InvalidContainer)?;
    if decoded.is_empty()
        || decoded.len() > MAX_PAYLOAD
        || format!("{:x}", Sha256::digest(&decoded)).as_bytes() != &body[..64]
    {
        return Err(InvalidContainer);
    }
    Ok(decoded)
}
