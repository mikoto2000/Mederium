//! Offline G2 recording fixture. No provider campaign or automatic inference.
use mederium_desktop::{
    catalog::sample_draft,
    generation2::Generation2Store,
    resource_driver::{ResourceControl, ResourceDriver},
    runtime::{SystemClock, SystemRandom},
};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc},
};

type Driver = ResourceDriver<SystemClock, SystemRandom>;
const KIND: &str = "generation2-offline-recording";
fn command(args: &[String]) -> Result<(&str, PathBuf), &'static str> {
    if args.len() != 2 || !matches!(args[0].as_str(), "--prepare-only" | "--view-only") {
        return Err("Only offline prepare/view are supported; legacy campaigns are retired");
    }
    let path = PathBuf::from(&args[1]);
    if !path.is_absolute() {
        return Err("Absolute fixture directory required");
    }
    Ok((&args[0], path))
}
async fn prepare(directory: &Path) -> Result<(), &'static str> {
    if directory.exists() {
        return Err("A new fixture directory is required");
    }
    let store = Arc::new(
        Generation2Store::open(directory)
            .await
            .map_err(|_| "G2 fixture unavailable")?,
    );
    let driver = Driver::new(store.clone(), SystemClock::default(), SystemRandom)
        .await
        .map_err(|_| "G2 actor unavailable")?;
    driver
        .register_samples(sample_draft())
        .await
        .map_err(|_| "Local sample registration failed")?;
    let status = driver.status().await;
    let snapshot = store
        .player_snapshot()
        .await
        .map_err(|_| "Public snapshot unavailable")?;
    let settings = store
        .player_settings()
        .await
        .map_err(|_| "Settings unavailable")?;
    let evidence = serde_json::json!({"kind":KIND,"generation":2,"offlineOnly":true,"paidCalls":0,"networkRequests":0,"lifecycle":status.lifecycle,"runIntent":status.run_intent,"operationContext":driver.operation_context(),"store":snapshot,"settings":settings});
    std::fs::write(
        directory.join("prepared-snapshot.json"),
        serde_json::to_vec_pretty(&evidence).map_err(|_| "Fixture encoding failed")?,
    )
    .map_err(|_| "Fixture write failed")?;
    std::fs::write(
        directory.join("fixture.json"),
        serde_json::to_vec(&serde_json::json!({"kind":KIND,"generation":2,"offlineOnly":true}))
            .map_err(|_| "Marker encoding failed")?,
    )
    .map_err(|_| "Marker write failed")?;
    drop(driver);
    Arc::try_unwrap(store)
        .map_err(|_| "Fixture is still busy")?
        .close()
        .await;
    Ok(())
}
fn view(directory: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let marker: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("fixture.json"))?)?;
    if marker["kind"] != KIND || marker["generation"] != 2 || marker["offlineOnly"] != true {
        return Err("Only an owned offline G2 fixture can be viewed".into());
    }
    let driver = tauri::async_runtime::block_on(async {
        Driver::new(
            Arc::new(Generation2Store::open(&directory).await?),
            SystemClock::default(),
            SystemRandom,
        )
        .await
    })
    .map_err(|_| "G2 fixture recovery failed")?;
    let browser = Arc::new(AtomicBool::new(false));
    let setup_driver = driver.clone();
    mederium_desktop::recording_verification_builder(driver, browser.clone())
        .setup(move |app| {
            let window = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("Mederium G2 · offline recording only")
            .inner_size(1180.0, 800.0)
            .data_directory(directory.join("browser"))
            .devtools(false)
            .build()?;
            mederium_desktop::configure_recording_verification_webview(&window, browser.clone())
                .map_err(|_| "Browser storage gate unavailable")?;
            let hwnd = window.hwnd()?;
            // SAFETY: the live window is owned by this UI thread and releases the
            // subscription in its native destruction callback.
            unsafe { mederium_desktop::power::install(hwnd.0.cast(), setup_driver.clone()) }
                .map_err(|_| "Power hook unavailable")?;
            let closing = setup_driver.clone();
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if closing.request_shutdown() {
                        let driver = closing.clone();
                        let handle = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = driver.control(ResourceControl::Stop, false).await;
                            let _ = tokio::time::timeout(
                                std::time::Duration::from_secs(5),
                                driver.wait_idle(),
                            )
                            .await;
                            handle.exit(0);
                        });
                    }
                }
            });
            Ok(())
        })
        .run(mederium_desktop::recording_verification_context())?;
    Ok(())
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (kind, directory) = command(&args)?;
    if kind == "--prepare-only" {
        tauri::async_runtime::block_on(prepare(&directory))?;
        println!("G2 offline fixture prepared; no DNS, HTTP, key access or inference.");
        Ok(())
    } else {
        view(directory)
    }
}
fn main() {
    if run().is_err() {
        eprintln!("G2 offline recording failed; no raw error or fixture is logged.");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obsolete_network_campaigns_are_rejected_before_opening_any_store() {
        for flag in ["--authorized-campaign", "--authorized-theme-case"] {
            assert!(command(&[flag.into(), "unused".into()]).is_err());
        }
        assert!(command(&["--prepare-only".into(), "relative".into()]).is_err());
    }
    #[tokio::test]
    async fn offline_fixture_uses_g2_and_never_evaluates_invites_or_grants_free_energy() {
        let directory =
            std::env::temp_dir().join(format!("mederium-g2-recording-{}", uuid::Uuid::new_v4()));
        prepare(&directory).await.unwrap();
        let snapshot: serde_json::Value = serde_json::from_slice(
            &std::fs::read(directory.join("prepared-snapshot.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(snapshot["generation"], 2);
        assert_eq!(snapshot["runIntent"], false);
        assert_eq!(snapshot["store"]["residents"].as_array().unwrap().len(), 3);
        assert!(snapshot["store"]["residents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["assessmentState"] == "Pending" && r["gauge"]["ratio"].is_null()));
        assert!(snapshot["store"]["memberships"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["present"] == false));
        assert_eq!(
            snapshot["store"]["accountingExecutions"],
            serde_json::json!([])
        );
        assert!(!directory.join("mederium.db").exists());
        assert!(prepare(&directory).await.is_err());
        for file in [
            "prepared-snapshot.json",
            "fixture.json",
            "generation-2/mederium.db",
            "generation-2/mederium.lock",
        ] {
            std::fs::remove_file(directory.join(file)).unwrap();
        }
        std::fs::remove_dir(directory.join("generation-2")).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}
