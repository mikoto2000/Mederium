//! Used at build time; the executable never needs access to the build host's source path.
use sha2::{Digest, Sha256};
use std::{io, path::Path};

pub(crate) fn id(manifest_dir: &Path) -> io::Result<String> {
    let source = manifest_dir.canonicalize()?;
    if !source.is_dir() {
        return Err(io::Error::other("DevelopmentSourceUnavailable"));
    }
    Ok(format!(
        "{:x}",
        Sha256::digest(source.as_os_str().as_encoded_bytes())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worktrees_have_distinct_stable_ids_even_with_the_same_leaf_name() {
        let fixture =
            std::env::temp_dir().join(format!("mederium-worktrees-{}", uuid::Uuid::new_v4()));
        let first = fixture.join("a/project/crates/desktop");
        let second = fixture.join("b/project/crates/desktop");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        let a = id(&first).unwrap();
        assert_ne!(a, id(&second).unwrap());
        assert_eq!(a, id(&first).unwrap());
        assert_eq!(a, id(&first.join(".")).unwrap());
        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        std::fs::remove_dir_all(fixture).unwrap();
    }

    #[test]
    fn missing_source_cannot_generate_a_legacy_or_shared_identity() {
        let missing =
            std::env::temp_dir().join(format!("mederium-missing-{}", uuid::Uuid::new_v4()));
        assert!(id(&missing).is_err());
    }
}
