#[path = "src/worktree_identity.rs"]
mod worktree_identity;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "experiment-dev")]
    experiment_build_id();
    #[cfg(feature = "app-shell")]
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
        let attributes = tauri_build::Attributes::new();
        let attributes = if target_os == "windows" {
            let icon =
                std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("mederium.ico");
            let side = 32u32;
            let mut image = Vec::new();
            image.extend_from_slice(&40u32.to_le_bytes());
            image.extend_from_slice(&side.to_le_bytes());
            image.extend_from_slice(&(side * 2).to_le_bytes());
            image.extend_from_slice(&1u16.to_le_bytes());
            image.extend_from_slice(&32u16.to_le_bytes());
            image.extend_from_slice(&[0; 24]);
            for y in 0..side {
                for x in 0..side {
                    let marked = (6..26).contains(&y)
                        && ((6..10).contains(&x)
                            || (22..26).contains(&x)
                            || (y > 14 && x.abs_diff(16) < 3));
                    image.extend_from_slice(if marked {
                        &[230, 237, 240, 255]
                    } else {
                        &[74, 89, 53, 255]
                    });
                }
            }
            image.extend_from_slice(&[0; 128]);
            let mut bytes = vec![0, 0, 1, 0, 1, 0, 32, 32, 0, 0, 1, 0, 32, 0];
            bytes.extend_from_slice(&(image.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&22u32.to_le_bytes());
            bytes.extend(image);
            std::fs::write(&icon, bytes).expect("application icon");
            attributes.windows_attributes(
                tauri_build::WindowsAttributes::new_without_app_manifest().window_icon_path(icon),
            )
        } else {
            attributes
        };
        let commands: &[&str] = if cfg!(feature = "memory-dev") {
            &["dev_memory_agents", "dev_memory_detail", "dev_memory_step"]
        } else {
            &[
                "snapshot",
                "observation_history",
                "local_evaluation_status",
                "start_local_evaluation",
                "stop_local_evaluation",
                "preview_selected_evaluation",
                "start_selected_evaluation",
                "selected_evaluation_status",
                "stop_selected_evaluation",
                "preview_comparison_evaluation",
                "start_comparison_evaluation",
                "comparison_evaluation_status",
                "stop_comparison_evaluation",
                "sample_definitions",
                "load_samples",
                "apply_change",
                "delete_profile",
                "delete_world",
                "correct_definition",
                "register_resident",
                "simulation_control",
                "care",
                "save_world_tokens",
                "save_world_vigor",
                "dismiss_budget_alert",
                "query_usage",
                "export_usage",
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

#[cfg(feature = "app-shell")]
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
