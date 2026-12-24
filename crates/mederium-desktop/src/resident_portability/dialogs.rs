//! Windows file and passphrase prompts. The owning Tauri window calls these on its UI thread.
use super::{files::FileKind, Passphrase};
use mederium_domain::Error;
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::{ERROR_CANCELLED, ERROR_SUCCESS},
    Security::Credentials::*,
    UI::Controls::Dialogs::*,
};
use zeroize::Zeroizing;

#[derive(Clone, Copy)]
pub enum Selection {
    OpenPackage,
    Save(FileKind),
}

pub fn choose_file(owner: isize, selection: Selection) -> Result<Option<PathBuf>, Error> {
    let save = matches!(selection, Selection::Save(_));
    let (title, filename, filter, suffix) = match selection {
        Selection::OpenPackage => (
            "住人ファイルを選ぶ",
            "",
            "Mederiumの住人ファイル\0*.mederium-resident.zip;*.mederium-resident.age\0\0",
            "",
        ),
        Selection::Save(FileKind::Definition) => (
            "住人の定義を保存",
            "resident.mederium-resident.zip",
            "Mederiumの住人定義\0*.mederium-resident.zip\0\0",
            ".mederium-resident.zip",
        ),
        Selection::Save(FileKind::Memory) => (
            "合言葉で保護した住人ファイルを保存",
            "resident.mederium-resident.age",
            "保護された住人ファイル\0*.mederium-resident.age\0\0",
            ".mederium-resident.age",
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

pub fn request_passphrase(owner: isize, for_export: bool) -> Result<Option<Passphrase>, Error> {
    let prompt = if for_export {
        "16文字以上の、この転送専用の合言葉を入力してください。"
    } else {
        "この住人ファイルの書出し時に指定した合言葉を入力してください。"
    };
    let Some(value) = prompt_secret(owner, prompt)? else {
        return Ok(None);
    };
    if for_export {
        if value.chars().count() < 16 {
            return Err(Error::InvalidInput);
        }
        let Some(confirmation) = prompt_secret(owner, "同じ合言葉をもう一度入力してください。")?
        else {
            return Ok(None);
        };
        if value.as_str() != confirmation.as_str() {
            return Err(Error::InvalidInput);
        }
    }
    Passphrase::new(value).map(Some)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn prompt_secret(owner: isize, message: &str) -> Result<Option<Zeroizing<String>>, Error> {
    let caption = wide("Mederium 住人ファイルの合言葉");
    let message = wide(message);
    let target = wide(&format!("MederiumResidentFile-{}", uuid::Uuid::new_v4()));
    let mut name = [0_u16; CREDUI_MAX_USERNAME_LENGTH as usize + 1];
    const MAX_PASSWORD_UNITS: usize = 256;
    let mut secret = Zeroizing::new([0_u16; MAX_PASSWORD_UNITS + 1]);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwndParent: owner as _,
        pszMessageText: message.as_ptr(),
        pszCaptionText: caption.as_ptr(),
        hbmBanner: std::ptr::null_mut(),
    };
    // Generic modal password input with no saved credentials and no authentication.
    // The buffers are owned by this call and the password is zeroized on every exit.
    let result = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            target.as_ptr(),
            std::ptr::null(),
            0,
            name.as_mut_ptr(),
            name.len() as u32,
            secret.as_mut_ptr(),
            secret.len() as u32,
            std::ptr::null_mut(),
            CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_PASSWORD_ONLY_OK
                | CREDUI_FLAGS_EXCLUDE_CERTIFICATES,
        )
    };
    match result {
        ERROR_CANCELLED => Ok(None),
        ERROR_SUCCESS => {
            let size = secret
                .iter()
                .position(|unit| *unit == 0)
                .ok_or(Error::InvalidInput)?;
            String::from_utf16(&secret[..size])
                .map(Zeroizing::new)
                .map(Some)
                .map_err(super::invalid)
        }
        _ => Err(Error::Storage),
    }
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
