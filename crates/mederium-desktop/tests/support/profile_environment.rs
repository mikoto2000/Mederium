//! Test-only process helpers, excluded from product sources and builds.
use crate::profile::{measure_sync, Ids, Operation, ProfileRun};
use std::io::Write;

#[test]
fn environment_defaults_and_explicit_overrides_follow_the_build_profile() {
    for (value, enabled) in [
        (None, cfg!(debug_assertions)),
        (Some("0"), false),
        (Some("1"), true),
    ] {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "profile_environment::environment_probe",
                "--ignored",
            ])
            .env("MEDERIUM_PROFILE_PROOF_DIR", &dir)
            .env_remove("MEDERIUM_PROFILE");
        if let Some(value) = value {
            child.env("MEDERIUM_PROFILE", value);
        }
        assert!(child.status().unwrap().success());
        assert_eq!(dir.exists(), enabled);
        if enabled {
            let text = std::fs::read_to_string(dir.join("profile-0.jsonl")).unwrap();
            assert!(text.contains("spanEnd"));
            assert!(text.contains("runEnd"));
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

#[test]
#[ignore = "isolated subprocess for profile startup test"]
fn environment_probe() {
    if std::env::var_os("MEDERIUM_PROFILE_PROOF_BARRIER").is_some() {
        let mut ready = [0u8];
        std::io::Read::read_exact(&mut std::io::stdin(), &mut ready).unwrap();
    }
    let dir = std::path::PathBuf::from(std::env::var_os("MEDERIUM_PROFILE_PROOF_DIR").unwrap());
    let run = ProfileRun::from_environment(&dir);
    measure_sync(Operation::Snapshot, Ids::default(), || Ok::<_, ()>(())).unwrap();
    run.finish();
}

#[test]
fn an_unwritable_warning_stream_does_not_abort_startup() {
    let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::write(&path, b"existing file must be preserved").unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "profile_environment::environment_probe",
            "--ignored",
            "--nocapture",
        ])
        .env("MEDERIUM_PROFILE_PROOF_DIR", &path)
        .env("MEDERIUM_PROFILE", "1")
        .env("MEDERIUM_PROFILE_PROOF_BARRIER", "1")
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stderr.take());
    child.stdin.take().unwrap().write_all(b"1").unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"existing file must be preserved"
    );
    std::fs::remove_file(path).unwrap();
}
