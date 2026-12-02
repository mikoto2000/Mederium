//! Build-local data isolation; never selects or migrates an existing datastore.
use std::io;
#[cfg(all(debug_assertions, feature = "diagnostic-dev"))]
const DEVELOPMENT_APP: &str = "dev.mederium.simulation";
#[cfg(all(debug_assertions, not(feature = "diagnostic-dev")))]
const DEVELOPMENT_APP: &str = "dev.mederium.development";

pub(crate) fn root(worktree_id: &str) -> io::Result<Option<String>> {
    #[cfg(debug_assertions)]
    {
        if worktree_id.len() != 64 || !worktree_id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::Error::other("DevelopmentIdentityUnavailable"));
        }
        Ok(Some(format!(
            "$DATA/{DEVELOPMENT_APP}/worktrees/{worktree_id}"
        )))
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = worktree_id;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(debug_assertions)]
    fn invalid_identity_fails_instead_of_falling_back_to_legacy_data() {
        for invalid in ["", "../legacy", "$DATA/dev.mederium.desktop"] {
            assert!(root(invalid).is_err());
        }
        let id = "a".repeat(64);
        assert_eq!(
            root(&id).unwrap(),
            Some(format!("$DATA/{DEVELOPMENT_APP}/worktrees/{id}"))
        );
    }

    #[test]
    #[cfg(not(debug_assertions))]
    fn release_never_overrides_storage_or_requires_the_source_checkout() {
        assert_eq!(root("").unwrap(), None);
        assert_eq!(root(&"a".repeat(64)).unwrap(), None);
    }
}
