use super::*;
use std::{cell::Cell, env, fs, process::Command};

#[test]
fn unchecked_confirmation_is_requested_each_time_without_a_write() {
    let data = tempfile::tempdir().unwrap();
    let preference = ConfirmationPreference::load(data.path());
    let prompts = Cell::new(0);
    let hides = Cell::new(0);
    for _ in 0..2 {
        stash(
            &preference,
            || {
                prompts.set(prompts.get() + 1);
                Decision::Stash
            },
            || {
                hides.set(hides.get() + 1);
                true
            },
        )
        .unwrap();
    }
    assert_eq!((prompts.get(), hides.get()), (2, 2));
    assert!(!preference.suppressed());
    assert!(data.path().read_dir().unwrap().next().is_none());
}

#[test]
fn cancel_and_failed_hide_never_write_the_preference() {
    let data = tempfile::tempdir().unwrap();
    let preference = ConfirmationPreference::load(data.path());
    stash(&preference, || Decision::Cancel, || panic!("canceled hide")).unwrap();
    stash(&preference, || Decision::StashAndSuppress, || false).unwrap();
    assert!(!preference.suppressed());
    assert!(data.path().read_dir().unwrap().next().is_none());
}

#[test]
fn checked_confirmation_is_saved_after_hide_and_reset_survives_reopening() {
    let data = tempfile::tempdir().unwrap();
    let preference = ConfirmationPreference::load(data.path());
    stash(
        &preference,
        || Decision::StashAndSuppress,
        || {
            assert!(!preference.suppressed());
            assert!(data.path().read_dir().unwrap().next().is_none());
            true
        },
    )
    .unwrap();
    assert!(preference.suppressed());
    let reopened = ConfirmationPreference::load(data.path());
    assert!(reopened.suppressed());
    let hidden = Cell::new(false);
    stash(
        &reopened,
        || panic!("unexpected prompt"),
        || {
            hidden.set(true);
            true
        },
    )
    .unwrap();
    assert!(hidden.get());
    reopened.restore().unwrap();
    assert!(!reopened.suppressed());
    assert!(!ConfirmationPreference::load(data.path()).suppressed());
}

#[test]
fn corrupt_unknown_version_and_unreadable_preferences_show_confirmation() {
    let data = tempfile::tempdir().unwrap();
    let path = data.path().join(FILE_NAME);
    for contents in [b"2:true\n".as_slice(), b"1:true\nextra", b"", b"other"] {
        fs::write(&path, contents).unwrap();
        assert!(!ConfirmationPreference::load(data.path()).suppressed());
    }
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(!ConfirmationPreference::load(data.path()).suppressed());
}

#[test]
fn failed_persistence_leaves_live_state_unchanged_and_can_be_retried() {
    let data = tempfile::tempdir().unwrap();
    let path = data.path().join(FILE_NAME);
    let preference = ConfirmationPreference::load(data.path());
    fs::create_dir(&path).unwrap();
    let opt_in = || stash(&preference, || Decision::StashAndSuppress, || true);
    assert!(opt_in().is_err());
    assert!(!preference.suppressed());
    assert_eq!(data.path().read_dir().unwrap().count(), 1);
    fs::remove_dir(&path).unwrap();
    opt_in().unwrap();
    assert!(preference.suppressed());
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(preference.restore().is_err());
    assert!(preference.suppressed());
    fs::remove_dir(&path).unwrap();
    preference.restore().unwrap();
    assert!(!preference.suppressed());
}

#[test]
fn confirmed_preference_is_used_by_a_fresh_process() {
    const FIXTURE: &str = "MEDERIUM_TEST_TRAY_RESTART_DIR";
    const PREFIX: &str = "mederium-tray-restart-";
    const SUCCESS: &str = "restarted preference restored";
    if let Some(root) = env::var_os(FIXTURE) {
        let root = PathBuf::from(root).canonicalize().unwrap();
        assert_eq!(
            root.parent(),
            Some(env::temp_dir().canonicalize().unwrap().as_path())
        );
        assert!(root
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(PREFIX));
        let preference = ConfirmationPreference::load(&root);
        assert!(preference.suppressed());
        let hidden = Cell::new(false);
        stash(
            &preference,
            || panic!("restarted process prompted"),
            || {
                hidden.set(true);
                true
            },
        )
        .unwrap();
        assert!(hidden.get());
        preference.restore().unwrap();
        println!("{SUCCESS}");
        return;
    }

    let data = tempfile::Builder::new().prefix(PREFIX).tempdir().unwrap();
    let preference = ConfirmationPreference::load(data.path());
    stash(&preference, || Decision::StashAndSuppress, || true).unwrap();
    let (_, module) = module_path!().split_once("::").unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("{module}::confirmed_preference_is_used_by_a_fresh_process"),
            "--nocapture",
        ])
        .env(FIXTURE, data.path())
        .output()
        .unwrap();
    let output = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success() && output.contains(SUCCESS),
        "{output}"
    );
    assert!(!ConfirmationPreference::load(data.path()).suppressed());
}
