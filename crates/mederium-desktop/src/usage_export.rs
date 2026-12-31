//! Native-only filename choice; no renderer path or file contents returned.
use mederium_domain::Error;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
static EXPORTING: AtomicBool = AtomicBool::new(false);
pub(crate) struct ExportGuard;
impl ExportGuard {
    pub(crate) fn acquire() -> Result<Self, Error> {
        EXPORTING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| Error::Conflict)
    }
}
impl Drop for ExportGuard {
    fn drop(&mut self) {
        EXPORTING.store(false, Ordering::Release);
    }
}
pub(crate) fn write_selected(path: Option<PathBuf>, bytes: &[u8]) -> Result<bool, Error> {
    let Some(path) = path else { return Ok(false) };
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|_| Error::Storage)?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| Error::Storage)?;
    Ok(true)
}
#[cfg(all(windows, feature = "app-shell"))]
pub(crate) fn choose_csv(owner: isize, name: &str, title: &str) -> Result<Option<PathBuf>, Error> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut filename = vec![0_u16; 32768];
    for (target, c) in filename.iter_mut().zip(name.encode_utf16()) {
        *target = c;
    }
    let filter: Vec<u16> = "CSV (*.csv)\0*.csv\0\0".encode_utf16().collect();
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    let extension: Vec<u16> = "csv\0".encode_utf16().collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFile: filename.as_mut_ptr(),
        nMaxFile: filename.len() as u32,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    // All UTF-16 buffers outlive the synchronous OS dialog; the owner belongs to
    // this application's main window and this function runs on its UI thread.
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err(Error::Storage)
        };
    }
    let length = filename
        .iter()
        .position(|c| *c == 0)
        .ok_or(Error::Storage)?;
    if length == 0 {
        return Err(Error::Storage);
    }
    Ok(Some(
        std::ffi::OsString::from_wide(&filename[..length]).into(),
    ))
}
#[cfg(all(not(windows), feature = "app-shell"))]
pub(crate) fn choose_csv(_: isize, _: &str, _: &str) -> Result<Option<PathBuf>, Error> {
    Err(Error::GateClosed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancel_writes_nothing_and_selected_file_preserves_native_csv_bytes() {
        assert!(!write_selected(None, b"unused").unwrap());
        let path =
            std::env::temp_dir().join(format!("mederium-usage-{}.csv", uuid::Uuid::new_v4()));
        let csv = "\u{feff}\"日本語\",\"' =1\"\r\n".as_bytes();
        assert!(write_selected(Some(path.clone()), csv).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), csv);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn export_lease_rejects_duplicate_and_releases_after_drop() {
        let first = ExportGuard::acquire().unwrap();
        assert!(matches!(ExportGuard::acquire(), Err(Error::Conflict)));
        drop(first);
        assert!(ExportGuard::acquire().is_ok());
    }
}
