#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Explicit optional Windows verification executable. Never a product IPC API.
use mederium_desktop::{
    catalog::ConnectionDto,
    credential_commands::CredentialMutation,
    driver::Driver,
    process_lock::DatastoreLock,
    runtime::{SystemClock, SystemRandom},
    storage::SqliteStore,
};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::Manager;

fn main() {
    if run().is_err() {
        eprintln!("Secret boundary proof failed; no raw error or payload is logged.");
        std::process::exit(1);
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(args.len() == 2 || args.len() == 3 && args[2] == "--hold-window")
        || args[0] != "--dummy-only"
    {
        return Err("Use --dummy-only with a new absolute evidence directory".into());
    }
    let hold_window = args.len() == 3;
    let directory = PathBuf::from(&args[1]);
    if !directory.is_absolute() || directory.exists() {
        return Err("Evidence directory must be new and absolute".into());
    }
    std::fs::create_dir_all(&directory)?;
    let connection = uuid::Uuid::new_v4().to_string();
    std::fs::write(
        directory.join("owned-connection.json"),
        serde_json::to_vec(&serde_json::json!({"connectionId":connection,"dummyOnly":true}))?,
    )?;
    let lock = DatastoreLock::acquire(&directory).map_err(|_| "Proof lock unavailable")?;
    let driver = Arc::new(
        tauri::async_runtime::block_on(async {
            let store = SqliteStore::open(&directory.join("proof.db")).await?;
            store
                .save_connection(ConnectionDto {
                    id: connection.clone(),
                    name: "G1 fictional connection".into(),
                    url: "https://fixture.invalid/v1".into(),
                    auth_mode: "bearer".into(),
                    revision: 0,
                })
                .await?;
            Driver::with_datastore_lock(
                store,
                Box::<SystemClock>::default(),
                Box::new(SystemRandom),
                lock,
            )
            .await
        })
        .map_err(|_| "Proof datastore unavailable")?,
    );
    let browser = Arc::new(AtomicBool::new(false));
    let seed = serde_json::json!({"connectionId":connection,"setCommand":uuid::Uuid::new_v4().to_string(),"deleteCommand":uuid::Uuid::new_v4().to_string(),"dummy":format!("DUMMY-PRODUCT-G1-{}",uuid::Uuid::new_v4())});
    let script = format!(
        "window.__MEDERIUM_SECRET_PROOF={};\n{}",
        serde_json::to_string(&seed)?,
        include_str!("proof.js")
    );
    let completed = Arc::new(AtomicBool::new(false));
    let setup_driver = driver.clone();
    let setup_directory = directory.clone();
    let setup_connection = connection.clone();
    mederium_desktop::secret_verification_builder(driver,browser.clone())
        .setup(move|app| {
            let once=Arc::new(AtomicBool::new(false));
            let report_driver=setup_driver.clone();
            let report_directory=setup_directory.clone();
            let report_connection=setup_connection.clone();
            let report_completed=completed.clone();
            let window=tauri::WebviewWindowBuilder::new(app,"main",tauri::WebviewUrl::App("index.html".into()))
                .title("Mederium G1 verification · dummy only")
                .inner_size(1180.0,800.0)
                .data_directory(setup_directory.join("browser"))
                .devtools(false)
                .on_page_load(move|window,payload| {
                    if payload.event()==tauri::webview::PageLoadEvent::Finished && !once.swap(true,Ordering::AcqRel) {
                        let _=window.eval(&script);
                    }
                })
                .on_document_title_changed(move|window,title| {
                    if !matches!(title.as_str(),"MEDERIUM_SECRET_PROOF_PASS"|"MEDERIUM_SECRET_PROOF_FAIL") || report_completed.swap(true,Ordering::AcqRel) {return;}
                    let passed=title=="MEDERIUM_SECRET_PROOF_PASS";
                    let driver=report_driver.clone();let directory=report_directory.clone();let connection=report_connection.clone();
                    tauri::async_runtime::spawn(async move {
                        let clean=cleanup(&driver,&connection).await;
                        let snapshot=driver.snapshot().await.ok();
                        let empty=snapshot.as_ref().and_then(|s|s.credential_states.iter().find(|c|c.connection_id==connection)).is_some_and(|c|c.metadata.state=="Empty"&&!c.metadata.cleanup_pending);
                        let result=serde_json::json!({"passed":passed&&clean&&empty,"dummyOnly":true,"realInferenceEnabled":false,"cleanupComplete":clean&&empty,"connectionId":connection,"runtime":"Wry","release":!cfg!(debug_assertions)});
                        let _=std::fs::write(directory.join("proof.json"),serde_json::to_vec_pretty(&result).unwrap_or_default());
                        let _=window.set_title(if passed&&clean&&empty {"Mederium G1 PASS · dummy only"}else{"Mederium G1 FAILED · dummy only"});
                        if !hold_window {window.app_handle().exit(if passed&&clean&&empty {0}else{1});}
                    });
                }).build()?;
            let hwnd=window.hwnd()?;
            // SAFETY: same native power adapter and owned UI window as product.
            unsafe {mederium_desktop::power::install(hwnd.0.cast(),setup_driver.clone())}.map_err(|_|"Power adapter unavailable")?;
            mederium_desktop::configure_secret_verification_webview(&window,browser.clone()).map_err(|_|"Browser settings unavailable")?;
            let close_driver=setup_driver.clone();let close_connection=setup_connection.clone();let handle=app.handle().clone();
            window.on_window_event(move|event| {
                if let tauri::WindowEvent::CloseRequested{api,..}=event {
                    api.prevent_close();
                    let driver=close_driver.clone();let connection=close_connection.clone();let handle=handle.clone();
                    tauri::async_runtime::spawn(async move {let _=cleanup(&driver,&connection).await;handle.exit(0);});
                }
            });
            let watchdog_driver=setup_driver.clone();let watchdog_connection=setup_connection.clone();let watchdog_directory=setup_directory.clone();let handle=app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(180)).await;
                let clean=cleanup(&watchdog_driver,&watchdog_connection).await;
                let passed=std::fs::read(watchdog_directory.join("proof.json")).ok().and_then(|bytes|serde_json::from_slice::<serde_json::Value>(&bytes).ok()).is_some_and(|result|result["passed"]==true);
                handle.exit(if clean&&passed{0}else{2});
            });
            Ok(())
        })
        .run(mederium_desktop::secret_verification_context())?;
    let result: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("proof.json"))?)?;
    if result["passed"] != true || result["cleanupComplete"] != true {
        return Err("Proof failed or dummy cleanup incomplete".into());
    }
    Ok(())
}
async fn cleanup(driver: &Arc<Driver>, connection: &str) -> bool {
    driver.wait_idle().await;
    let Ok(snapshot) = driver.snapshot().await else {
        return false;
    };
    let Some(state) = snapshot
        .credential_states
        .iter()
        .find(|c| c.connection_id == connection)
    else {
        return false;
    };
    if state.metadata.state == "Empty" && !state.metadata.cleanup_pending {
        return true;
    }
    driver
        .remove_credential(&CredentialMutation {
            command_id: uuid::Uuid::new_v4().to_string(),
            connection_id: connection.to_owned(),
            connection_revision: state.metadata.connection_revision,
            credential_revision: state.metadata.revision,
        })
        .await
        .is_ok_and(|receipt| !receipt.cleanup_pending)
}
