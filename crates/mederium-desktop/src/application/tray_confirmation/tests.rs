use super::*;
use std::{cell::Cell, fs};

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
