#[path = "src/worktree_identity.rs"]
mod worktree_identity;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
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
                "list_connection_models",
                "review_memory_recovery",
                "approve_memory_recovery",
                "save_model_contract",
                "save_connection_test_budget",
                "review_connection_test",
                "approve_connection_test",
                "cancel_connection_test",
                "review_connection_route",
                "approve_connection_route",
                "save_budget_timezone",
                "confirm_budget_clock",
                "save_global_budget",
                "save_money_policy",
                "save_activity_budget",
                "grant_activity_budget",
                "save_world",
                "save_place",
                "save_agent",
                "save_connection",
                "save_profile",
                "sample_definitions",
                "load_samples",
                "set_credential",
                "delete_credential",
                "simulation_control",
                "reconcile_execution",
                "accounting_execution",
                "set_member",
                "introduce_theme",
            ]
        };
        let attributes = if cfg!(feature = "memory-dev") {
            attributes.config_path("tauri.memory-dev.conf.json")
        } else {
            attributes
        };
        tauri_build::try_build(
            attributes.app_manifest(tauri_build::AppManifest::new().commands(commands)),
        )
        .expect("Tauri application manifest");
    }
}
