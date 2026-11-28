use std::sync::atomic::{AtomicUsize, Ordering};
static DENIED_NAVIGATIONS: AtomicUsize = AtomicUsize::new(0);
#[tauri::command]
fn status(limit: u32) -> Result<serde_json::Value, String> {
    if limit > 10 {
        return Err("invalid limit".into());
    }
    Ok(
        serde_json::json!({"configured":true,"deniedNavigations":DENIED_NAVIGATIONS.load(Ordering::SeqCst)}),
    )
}
#[tauri::command]
fn forbidden() -> bool {
    true
}
#[tauri::command]
fn report(app: tauri::AppHandle, results: Vec<bool>) {
    let ok = results.len() == 12 && results.iter().all(|v| *v);
    println!(
        "PHASE0_WEBVIEW checks={} all_pass={} results={:?}",
        results.len(),
        ok,
        results
    );
    app.exit(if ok { 0 } else { 1 });
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![status, report, forbidden])
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("probe-navigation")
                .on_navigation(|_, url| {
                    let allowed = (url.scheme() == "tauri"
                        && url.host_str() == Some("localhost")
                        && url.port().is_none())
                        || url.origin().ascii_serialization() == "http://tauri.localhost";
                    if !allowed {
                        DENIED_NAVIGATIONS.fetch_add(1, Ordering::SeqCst);
                    }
                    allowed
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(25));
                handle.exit(2);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("disposable WebView probe");
}
