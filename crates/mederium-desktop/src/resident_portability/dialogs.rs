//! Windows file prompts. The owning Tauri window calls these on its UI thread.
use mederium_domain::Error;
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
};
use windows_sys::Win32::UI::Controls::Dialogs::*;

#[derive(Clone, Copy)]
pub enum Selection {
    OpenPackage,
    OpenWorldSet,
    SaveWorldSet,
    OpenObservationBackup,
    SaveObservationBackup,
    Save,
}

/// Both resident scopes are saved as `.mederium-resident.zip`. The open dialog
/// also shows the legacy `.mederium-resident.age` name to reach its notice.
pub fn choose_file(owner: isize, selection: Selection) -> Result<Option<PathBuf>, Error> {
    let save = matches!(
        selection,
        Selection::Save | Selection::SaveWorldSet | Selection::SaveObservationBackup
    );
    let (title, filename, filter, suffix) = match selection {
        Selection::OpenPackage => (
            "住人ファイルを選ぶ",
            "",
            "Mederiumの住人ファイル\0*.mederium-resident.zip;*.mederium-resident.age\0\0",
            "",
        ),
        Selection::OpenWorldSet => (
            "ワールドセットを選ぶ",
            "",
            "Mederiumのワールドセット\0*.mederium-world-set.zip\0ZIPファイル\0*.zip\0\0",
            "",
        ),
        Selection::SaveWorldSet => (
            "ワールドセットを保存",
            "world.mederium-world-set.zip",
            "Mederiumのワールドセット\0*.mederium-world-set.zip\0\0",
            ".mederium-world-set.zip",
        ),
        Selection::OpenObservationBackup => (
            "観察状態のバックアップを選ぶ",
            "",
            "Mederiumの観察状態バックアップ\0*.mederium-observation-backup.zip\0ZIPファイル\0*.zip\0\0",
            "",
        ),
        Selection::SaveObservationBackup => (
            "観察状態のバックアップを保存",
            "observation-backup.mederium-observation-backup.zip",
            "Mederiumの観察状態バックアップ\0*.mederium-observation-backup.zip\0\0",
            ".mederium-observation-backup.zip",
        ),
        Selection::Save => (
            "住人ファイルを保存",
            "resident.mederium-resident.zip",
            "Mederiumの住人ファイル\0*.mederium-resident.zip\0\0",
            ".mederium-resident.zip",
        ),
    };
    let mut path = vec![0_u16; 32768];
    for (slot, codepoint) in path.iter_mut().zip(filename.encode_utf16()) {
        *slot = codepoint;
    }
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let title = wide(title);
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | if save { 0 } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    // The live window owns the modal prompt. All buffers outlive its synchronous call.
    let status = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if status == 0 {
        // The common dialog uses zero extended error for an ordinary user cancellation.
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err(Error::Storage)
        };
    }
    let length = path
        .iter()
        .position(|unit| *unit == 0)
        .ok_or(Error::Storage)?;
    if length == 0 {
        return Err(Error::Storage);
    }
    let mut path = OsString::from_wide(&path[..length]);
    if save
        && !path
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(suffix)
    {
        path.push(OsStr::new(suffix));
    }
    Ok(Some(path.into()))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_text_is_nul_terminated_utf16() {
        let input = "住人の合言葉";
        let units = wide(input);
        assert_eq!(units.last(), Some(&0));
        assert_eq!(
            String::from_utf16(&units[..units.len() - 1]).unwrap(),
            input
        );
    }
}
