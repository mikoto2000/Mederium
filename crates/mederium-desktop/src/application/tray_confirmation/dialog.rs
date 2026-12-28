use super::Decision;
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Controls::{
            TaskDialogIndirect, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TDCBF_CANCEL_BUTTON,
            TDCBF_OK_BUTTON, TDF_POSITION_RELATIVE_TO_WINDOW, TD_INFORMATION_ICON,
        },
        WindowsAndMessaging::IDOK,
    },
};

pub(in super::super) const PROMPT: &str =
    "ウィンドウを閉じても観察は続きます。終了するにはタスクトレイから「終了」を選んでください。\nタスクトレイに格納しますか？";

/// Call from the UI thread with the live, visible owner window.
pub(in super::super) fn ask(owner: HWND) -> Option<Decision> {
    let title = wide("Mederium");
    let prompt = wide(PROMPT);
    let verification = wide("今後この確認を表示しない");
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_POSITION_RELATIVE_TO_WINDOW,
        dwCommonButtons: TDCBF_OK_BUTTON | TDCBF_CANCEL_BUTTON,
        pszWindowTitle: title.as_ptr(),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: TD_INFORMATION_ICON,
        },
        pszContent: prompt.as_ptr(),
        pszVerificationText: verification.as_ptr(),
        #[cfg(all(test, feature = "compact-window-proof", feature = "custom-protocol"))]
        pfCallback: Some(crate::application::tray::close_proof::task_dialog_event),
        ..Default::default()
    };
    let mut button = 0;
    let mut checked = 0;
    // SAFETY: the caller supplies a live owner on this UI thread. The config,
    // NUL-terminated buffers and outputs live through the synchronous call.
    let result = unsafe { TaskDialogIndirect(&config, &mut button, null_mut(), &mut checked) };
    #[cfg(test)]
    if result < 0 {
        eprintln!("TaskDialogIndirect rejected the confirmation: {result:#010x}");
    }
    (result >= 0).then(|| decision(button, checked != 0))
}

fn decision(button: i32, checked: bool) -> Decision {
    match (button, checked) {
        (IDOK, true) => Decision::StashAndSuppress,
        (IDOK, false) => Decision::Stash,
        _ => Decision::Cancel,
    }
}

pub(in super::super) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::IDCANCEL;

    #[test]
    fn only_ok_uses_the_checkbox_result() {
        assert_eq!(decision(IDOK, false), Decision::Stash);
        assert_eq!(decision(IDOK, true), Decision::StashAndSuppress);
        assert_eq!(decision(IDCANCEL, true), Decision::Cancel);
        assert_eq!(decision(0, true), Decision::Cancel);
    }
}
