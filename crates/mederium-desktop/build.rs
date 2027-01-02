#[path = "src/worktree_identity.rs"]
mod worktree_identity;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "experiment-dev")]
    experiment_build_id();
    #[cfg(feature = "local-evaluation-cli")]
    evaluation_source_revision();
    // Headless native debug builds also need their own credential namespace.
    // Only the digest is embedded; no executable needs its source path later.
    println!("cargo:rerun-if-changed=src/worktree_identity.rs");
    let id = worktree_identity::id(std::path::Path::new(
        &std::env::var("CARGO_MANIFEST_DIR").expect("Cargo source directory"),
    ))
    .expect("Development worktree identity could not be configured");
    println!("cargo:rustc-env=MEDERIUM_WORKTREE_ID={id}");
    // Build scripts run on the host; these arguments belong only to Windows targets.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").expect("Cargo target OS");
    if target_os == "windows" {
        // Power notifications use Common Controls even without the Tauri feature.
        // Embed v6 in every Windows executable, including headless test exes.
        let manifest = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("windows-app.manifest");
        println!("cargo:rerun-if-changed={}", manifest.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
    #[cfg(any(feature = "app-shell", feature = "memory-dev"))]
    {
        #[cfg(feature = "memory-dev")]
        {
            // tauri-build resolves the default filename inside config_path's
            // parent. Pin its build-time merge to the same developer config
            // used by generate_context; this is never a runtime selector.
            println!("cargo:rerun-if-changed=tauri.memory-dev.conf.json");
            let config = include_str!("tauri.memory-dev.conf.json")
                .lines()
                .collect::<String>();
            std::env::set_var("TAURI_CONFIG", &config);
            // tauri-codegen also resolves the default basename; pin the same
            // merge in the compiler process, not only this build-script process.
            println!("cargo:rustc-env=TAURI_CONFIG={config}");
        }
        #[cfg(feature = "diagnostic-dev")]
        {
            println!("cargo:rerun-if-changed=tauri.diagnostic-dev.conf.json");
            let config = include_str!("tauri.diagnostic-dev.conf.json")
                .lines()
                .collect::<String>();
            std::env::set_var("TAURI_CONFIG", &config);
            println!("cargo:rustc-env=TAURI_CONFIG={config}");
        }
        println!("cargo:rerun-if-changed=icons/icon.png");
        let attributes = tauri_build::Attributes::new();
        let attributes = if target_os == "windows" {
            println!("cargo:rerun-if-changed=icons/icon.ico");
            attributes
                .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest())
        } else {
            attributes
        };
        let commands: &[&str] = if cfg!(feature = "memory-dev") {
            &["dev_memory_agents", "dev_memory_detail", "dev_memory_step"]
        } else {
            &[
                "snapshot",
                "set_observation_window_mode",
                "restore_tray_confirmation",
                "observation_history",
                "observation_companion",
                "sample_definitions",
                "load_samples",
                "apply_change",
                "garden_detail",
                "edit_garden_definition",
                "correct_garden_world",
                "save_garden_vigor",
                "create_observation_world",
                "create_observation_place",
                "select_observation_scope",
                "transfer_local_resident",
                "delete_profile",
                "save_default_resident_model",
                "delete_garden_target",
                "delete_resident",
                "correct_definition",
                "review_resident_registration",
                "register_resident",
                "save_managed_resident",
                "change_resident_membership",
                "export_resident_file",
                "preview_resident_file",
                "cancel_resident_file_preview",
                "accept_resident_file",
                "preview_world_set_export",
                "review_world_set_export",
                "export_reviewed_world_set",
                "preview_world_set_import",
                "review_world_set_import",
                "cancel_world_set_preview",
                "accept_world_set",
                "simulation_control",
                "care",
                "save_world_tokens",
                "save_world_vigor",
                "dismiss_budget_alert",
                "world_usage_chart",
                "query_usage",
                "query_usage_history",
                "export_usage_history",
                "query_usage_review",
                "export_usage",
                "adjustment_periods",
                "adjustment_detail",
                "preview_period_adjustment",
                "confirm_period_adjustment",
                "export_period_adjustments",
                "repair_known_usage",
                "renew_world_period",
                "save_token_model",
                "save_generation_timeout",
                "enable_native",
                "review_connection_route",
                "approve_connection_route",
                "list_connection_models",
                "assess_stamina",
                "assess_memory_traits",
                "review_stamina_retry",
                "approve_stamina_retry",
                "execute_stamina_retry",
                "review_model_format",
                "cancel_model_format_review",
                "execute_model_format",
                "review_connection_probe",
                "approve_connection_probe",
                "execute_connection_probe",
                "review_memory_recovery",
                "approve_memory_recovery",
                "execute_memory_recovery",
                "review_clock",
                "approve_clock",
                "review_usage",
                "approve_usage",
                "set_credential",
                "delete_credential",
            ]
        };
        let attributes = if cfg!(feature = "memory-dev") {
            attributes.config_path("tauri.memory-dev.conf.json")
        } else if cfg!(feature = "diagnostic-dev") {
            attributes.config_path("tauri.diagnostic-dev.conf.json")
        } else {
            attributes
        };
        tauri_build::try_build(
            attributes.app_manifest(tauri_build::AppManifest::new().commands(commands)),
        )
        .expect("Tauri application manifest");
    }
}

#[cfg(feature = "local-evaluation-cli")]
fn evaluation_source_revision() {
    use std::{path::Path, process::Command};

    fn git(args: &[&str]) -> Option<String> {
        let output = Command::new("git").args(args).output().ok()?;
        output.status.success().then_some(())?;
        String::from_utf8(output.stdout)
            .ok()
            .map(|text| text.trim().to_owned())
    }

    println!("cargo:rerun-if-env-changed=MEDERIUM_SOURCE_SHA");
    for spec in [
        Some("HEAD".to_owned()),
        git(&["symbolic-ref", "-q", "HEAD"]),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", &spec]) {
            if Path::new(&path).is_file() {
                println!("cargo:rerun-if-changed={path}");
            }
        }
    }
    let revision = std::env::var("MEDERIUM_SOURCE_SHA")
        .ok()
        .or_else(|| git(&["rev-parse", "--verify", "HEAD"]))
        .filter(|sha| sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()))
        .unwrap_or_default();
    println!("cargo:rustc-env=MEDERIUM_EVALUATION_REVISION={revision}");
}

#[cfg(feature = "experiment-dev")]
fn experiment_build_id() {
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn add(files: &mut Vec<PathBuf>, path: &Path) {
        if path.is_dir() {
            for entry in fs::read_dir(path).expect("build source directory") {
                add(files, &entry.expect("build source entry").path());
            }
        } else {
            files.push(path.to_owned());
        }
    }

    let base = Path::new("../..");
    let mut files = Vec::new();
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "crates/mederium-domain/src",
        "crates/mederium-engine/src",
        "crates/mederium-desktop/src",
        "crates/mederium-desktop/schema",
        "crates/mederium-desktop/build.rs",
        "crates/mederium-desktop/Cargo.toml",
        "examples/worlds/default",
        "examples/agents",
    ] {
        println!("cargo:rerun-if-changed={}", base.join(path).display());
        add(&mut files, &base.join(path));
    }
    files.sort();
    let mut digest = Sha256::new();
    for file in files {
        let bytes = fs::read(&file).expect("build source file");
        digest.update(file.to_string_lossy().replace('\\', "/").as_bytes());
        digest.update([0]);
        digest.update(bytes.len().to_le_bytes());
        digest.update(bytes);
    }
    let target = std::env::var("TARGET").expect("build target");
    digest.update(target.as_bytes());
    let mut features: Vec<_> = std::env::vars_os()
        .filter_map(|(name, _)| {
            name.to_str()
                .and_then(|name| name.strip_prefix("CARGO_FEATURE_"))
                .map(|name| name.to_ascii_lowercase().replace('_', "-"))
        })
        .collect();
    features.sort_unstable();
    println!(
        "cargo:rustc-env=MEDERIUM_EXPERIMENT_FEATURES={}",
        features.join(",")
    );

    println!(
        "cargo:rustc-env=MEDERIUM_EXPERIMENT_BUILD={:x}",
        digest.finalize()
    );
}
