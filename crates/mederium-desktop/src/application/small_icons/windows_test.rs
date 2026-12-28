use super::*;
use std::{io, mem, path::PathBuf, ptr};
use tauri::{RunEvent, WindowBuilder};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{DeleteObject, GetObjectW, BITMAP},
    System::{
        StationsAndDesktops::{
            CreateDesktopW, GetThreadDesktop, SetThreadDesktop, DESKTOP_CREATEWINDOW,
            DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS,
        },
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::{
        GetIconInfo, SendMessageW, HICON, ICONINFO, ICON_BIG, ICON_SMALL, WM_GETICON,
    },
};

#[test]
#[ignore = "Creates an owned native window on a private, inactive Windows desktop"]
fn authored_icons_on_owned_window() {
    let root = PathBuf::from(std::env::var_os("MEDERIUM_IMP101_WINDOW_FIXTURE").unwrap());
    assert!(root.is_absolute());
    let root = root.canonicalize().unwrap();
    assert!(root
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("mederium-imp101-"))
        .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok()));
    assert!(root.read_dir().unwrap().next().is_none());

    let name: Vec<u16> = format!("Mederium-IMP101-{}", uuid::Uuid::new_v4())
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: the test owns this desktop, enters it before creating any
    // windows, and never makes it the input desktop. Run it in its own process
    // so Win32 releases the desktop with the Wry event loop at process exit.
    unsafe {
        let initial = GetThreadDesktop(GetCurrentThreadId());
        let desktop = CreateDesktopW(
            name.as_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS,
            ptr::null(),
        );
        assert!(!desktop.is_null(), "{}", io::Error::last_os_error());
        assert_ne!(desktop, initial);
        assert_ne!(
            SetThreadDesktop(desktop),
            0,
            "{}",
            io::Error::last_os_error()
        );
        assert_eq!(GetThreadDesktop(GetCurrentThreadId()), desktop);
    }

    let mut context = tauri::generate_context!();
    context.set_default_window_icon(Some(Image::new_owned([95, 72, 49, 255].repeat(4), 2, 2)));
    let config = context.config_mut();
    config.identifier = "dev.mederium.imp101.icon-fixture".into();
    config.app.app_directories_override = Some(tauri::utils::config::AppDirectoriesOverride::Root(
        root.join("app").into(),
    ));
    config.app.windows.clear();

    let app = tauri::Builder::default()
        .any_thread()
        .build(context)
        .unwrap();
    let result = app.run_return(move |app, event| {
        if let RunEvent::Ready = event {
            let fixture = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let window = WindowBuilder::new(app, "main")
                    .visible(false)
                    .focused(false)
                    .build()
                    .unwrap();
                exercise(&window);
            }));
            app.exit(i32::from(fixture.is_err()));
        }
    });
    assert_eq!(result, 0);
}

fn exercise(window: &Window) {
    let handle = window.hwnd().unwrap();
    let hwnd = handle.0.cast();
    let previous_small = get_icon(hwnd, ICON_SMALL);
    let previous_big = get_icon(hwnd, ICON_BIG);
    install_window_icon(window);
    let small = get_icon(hwnd, ICON_SMALL);
    assert!(!small.is_null());
    assert_ne!(small, previous_small);
    let size = window_icon(window.scale_factor().unwrap()).width() as i32;
    assert_eq!(dimensions(small), (size, size));

    // Use the same native setter with controlled scale inputs. Actual
    // monitor migration is covered separately on the input desktop.
    for (scale, expected) in [(1.0, 16), (1.25, 20), (1.5, 24), (2.0, 32)] {
        apply_window_icon(window, scale);
        assert_eq!(window.hwnd().unwrap(), handle);
        let native = get_icon(hwnd, ICON_SMALL);
        assert!(!native.is_null());
        assert_eq!(dimensions(native), (expected, expected));
        println!("same HWND / scale {scale} / ICON_SMALL {expected}x{expected}");
    }
    assert_eq!(get_icon(hwnd, ICON_BIG), previous_big);
    println!(
        "ICON_BIG unchanged; explicit window icon present: {}",
        !previous_big.is_null()
    );

    let icon = get_icon(hwnd, ICON_SMALL);
    window.show().unwrap();
    assert!(window.is_visible().unwrap());
    window.hide().unwrap();
    assert!(!window.is_visible().unwrap());
    window.show().unwrap();
    assert!(window.is_visible().unwrap());
    assert_eq!(window.hwnd().unwrap(), handle);
    assert_eq!(get_icon(hwnd, ICON_SMALL), icon);
    println!("hide and reveal reused the native HWND and its icon");
}

fn get_icon(window: HWND, kind: u32) -> HICON {
    // SAFETY: all queries go to the live HWND owned by this fixture.
    unsafe { SendMessageW(window, WM_GETICON, kind as usize, 0) as HICON }
}

fn dimensions(icon: HICON) -> (i32, i32) {
    let mut info = ICONINFO::default();
    let mut bitmap = BITMAP::default();
    // SAFETY: GetIconInfo supplies owned bitmap copies. Check the color
    // bitmap's dimensions and release both copies without releasing the icon.
    unsafe {
        assert_ne!(GetIconInfo(icon, &mut info), 0);
        let bytes = GetObjectW(
            info.hbmColor,
            mem::size_of::<BITMAP>() as i32,
            ptr::from_mut(&mut bitmap).cast(),
        );
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
        assert_eq!(bytes, mem::size_of::<BITMAP>() as i32);
    }
    (bitmap.bmWidth, bitmap.bmHeight)
}
