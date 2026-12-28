//! App-local preference for the Windows close-to-tray confirmation.
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[cfg(windows)]
#[path = "tray_confirmation/dialog.rs"]
pub(super) mod dialog;

const FILE_NAME: &str = "tray-confirmation";
const SUPPRESSED: &[u8] = b"1:true\n";
const SHOWN: &[u8] = b"1:false\n";

pub(super) struct ConfirmationPreference {
    path: PathBuf,
    suppressed: Mutex<bool>,
}

impl ConfirmationPreference {
    pub(super) fn load(directory: &Path) -> Self {
        let path = directory.join(FILE_NAME);
        let mut bytes = Vec::new();
        let suppressed = File::open(&path)
            .and_then(|file| {
                file.take(SUPPRESSED.len() as u64 + 1)
                    .read_to_end(&mut bytes)
            })
            .is_ok()
            && bytes == SUPPRESSED;
        Self {
            path,
            suppressed: Mutex::new(suppressed),
        }
    }

    pub(super) fn suppressed(&self) -> bool {
        *self.suppressed.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn restore(&self) -> io::Result<()> {
        self.save(false)
    }

    fn save(&self, suppress: bool) -> io::Result<()> {
        let mut current = self.suppressed.lock().unwrap_or_else(|p| p.into_inner());
        if *current == suppress {
            return Ok(());
        }
        let directory = self
            .path
            .parent()
            .ok_or_else(|| io::Error::other("MissingTrayConfirmationDirectory"))?;
        let mut staged = tempfile::Builder::new()
            .prefix(".tray-confirmation-")
            .tempfile_in(directory)?;
        staged.write_all(if suppress { SUPPRESSED } else { SHOWN })?;
        staged.as_file().sync_all()?;
        staged
            .persist(&self.path)
            .map_err(|failure| failure.error)?;
        *current = suppress;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Cancel,
    Stash,
    StashAndSuppress,
}

pub(super) fn stash(
    preference: &ConfirmationPreference,
    confirm: impl FnOnce() -> Decision,
    hide: impl FnOnce() -> bool,
) -> io::Result<()> {
    let decision = if preference.suppressed() {
        Decision::Stash
    } else {
        confirm()
    };
    if decision == Decision::Cancel || !hide() {
        return Ok(());
    }
    if decision == Decision::StashAndSuppress {
        preference.save(true)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tray_confirmation/tests.rs"]
mod tests;
