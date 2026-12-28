use super::*;
use std::{path::PathBuf, ptr};
use tauri::{RunEvent, Window, WindowBuilder};
use windows_sys::Win32::System::{
    StationsAndDesktops::{
        CreateDesktopW, GetThreadDesktop, SetThreadDesktop, DESKTOP_CREATEWINDOW,
        DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS,
    },
    Threading::GetCurrentThreadId,
};

mod comparison;

#[test]
#[ignore = "Owns windows on a private, inactive Windows desktop and requires a fixture directory"]
fn compact_owned_window_on_private_desktop() {
    let root = PathBuf::from(std::env::var_os("MEDERIUM_IMP033_WINDOW_FIXTURE").unwrap());
    assert!(root.is_absolute());
    let root = root.canonicalize().unwrap();
    assert!(root
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("mederium-imp033-"))
        .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok()));
    assert!(root.read_dir().unwrap().next().is_none());

    let desktop_name: Vec<u16> = format!("Mederium-IMP033-{}", uuid::Uuid::new_v4())
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: this test runs alone in its own executable, before Wry creates
    // any windows. The desktop is private and never made the input desktop.
    // The process keeps the handle until all Wry windows have exited.
    unsafe {
        let initial = GetThreadDesktop(GetCurrentThreadId());
        let desktop = CreateDesktopW(
            desktop_name.as_ptr(),
            ptr::null(),
            ptr::null(),
            0,
            DESKTOP_CREATEWINDOW | DESKTOP_READOBJECTS | DESKTOP_WRITEOBJECTS,
            ptr::null(),
        );
        assert!(!desktop.is_null(), "{}", std::io::Error::last_os_error());
        assert_ne!(desktop, initial);
        assert_ne!(
            SetThreadDesktop(desktop),
            0,
            "{}",
            std::io::Error::last_os_error()
        );
        assert_eq!(GetThreadDesktop(GetCurrentThreadId()), desktop);
    }

    let mut context = tauri::generate_context!();
    context.set_default_window_icon(Some(tauri::image::Image::new_owned(
        [95, 72, 49, 255].repeat(4),
        2,
        2,
    )));
    let config = context.config_mut();
    config.identifier = "dev.mederium.imp033.window-fixture".into();
    config.app.app_directories_override = Some(tauri::utils::config::AppDirectoriesOverride::Root(
        root.join("app").into(),
    ));
    config.app.windows[0].create = false;
    let app = tauri::Builder::default()
        .any_thread()
        .build(context)
        .unwrap();
    assert_eq!(
        app.run_return(move |app, event| {
            if let RunEvent::Ready = event {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let window = WindowBuilder::from_config(app, &app.config().app.windows[0])
                        .unwrap()
                        .build()
                        .unwrap();
                    exercise_window(&window);
                    window.unmaximize().unwrap();
                    tauri::async_runtime::block_on(comparison::exercise(&window));
                    window
                }));
                match result {
                    #[cfg(feature = "custom-protocol")]
                    Ok(window) => {
                        crate::application::tray::close_proof::start(window, root.clone())
                    }
                    #[cfg(not(feature = "custom-protocol"))]
                    Ok(_) => app.exit(0),
                    Err(_) => app.exit(1),
                }
            }
        }),
        0
    );
}

fn exercise_window(window: &Window) {
    let open = ObservationOpen::default();
    let hwnd = window.hwnd().unwrap();
    let monitor = window.current_monitor().unwrap().unwrap();
    let area = monitor.work_area();
    window
        .set_size(tauri::LogicalSize::new(860.0, 620.0))
        .unwrap();
    let normal_size = window.inner_size().unwrap();
    let normal_outer = window.outer_size().unwrap();
    assert!(normal_outer.width <= area.size.width);
    assert!(normal_outer.height <= area.size.height);
    let normal_position = tauri::PhysicalPosition::new(area.position.x - 24, area.position.y);
    window.set_position(normal_position).unwrap();
    assert_eq!(window.outer_position().unwrap(), normal_position);
    let fits = |x: i32, span: u32, start: i32, available: u32| {
        x >= start && i64::from(x) + i64::from(span) <= i64::from(start) + i64::from(available)
    };

    open.set_window_mode(window, WindowMode::Compact).unwrap();
    let compact_size = window
        .inner_size()
        .unwrap()
        .to_logical::<f64>(window.scale_factor().unwrap());
    assert!((compact_size.width - 420.0).abs() < 1.0, "{compact_size:?}");
    assert!(
        (compact_size.height - 340.0).abs() < 1.0,
        "{compact_size:?}"
    );
    assert_eq!(window.hwnd().unwrap(), hwnd);
    let compact_position = window.outer_position().unwrap();
    let compact_outer = window.outer_size().unwrap();
    assert!(fits(
        compact_position.x,
        compact_outer.width,
        area.position.x,
        area.size.width
    ));
    assert!(fits(
        compact_position.y,
        compact_outer.height,
        area.position.y,
        area.size.height
    ));
    println!("same HWND, compact logical content {compact_size:?}");

    window.hide().unwrap();
    assert!(!window.is_visible().unwrap());
    open.reveal_and_request(window, None, false);
    assert!(window.is_visible().unwrap());
    let request = open.request();
    assert_eq!(request.number, 1);
    assert!(request.target.is_none());
    assert!(matches!(request.window_mode, WindowMode::Compact));
    assert_eq!(window.hwnd().unwrap(), hwnd);
    println!("tray reveal handler preserved compact mode and the HWND");

    open.set_window_mode(window, WindowMode::Normal).unwrap();
    assert_eq!(window.inner_size().unwrap(), normal_size);
    assert_eq!(window.outer_position().unwrap(), normal_position);
    assert_eq!(window.hwnd().unwrap(), hwnd);
    println!("unchanged monitor restored the normal bounds 24 px left of the work area");

    window.maximize().unwrap();
    assert!(window.is_maximized().unwrap());
    open.set_window_mode(window, WindowMode::Compact).unwrap();
    assert!(!window.is_maximized().unwrap());
    window.hide().unwrap();
    let target = serde_json::json!({
        "worldId": "fixture-world",
        "placeId": "fixture-place",
        "runGeneration": "1"
    });
    open.reveal_and_request(
        window,
        Some(serde_json::from_value(target.clone()).unwrap()),
        true,
    );
    let request = open.request();
    assert_eq!(request.number, 2);
    assert_eq!(serde_json::to_value(request.target).unwrap(), target);
    assert!(matches!(request.window_mode, WindowMode::Normal));
    assert!(window.is_visible().unwrap());
    assert!(window.is_maximized().unwrap());
    assert_eq!(window.hwnd().unwrap(), hwnd);
    println!("stop notification restored the maximized window and retained its target");
}
