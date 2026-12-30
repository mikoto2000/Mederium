use super::*;
use std::{
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const TEST_DIRECTORY: &str = "MEDERIUM_TEST_INTERRUPTED_RESIDENT_PUBLICATION";
const CONTENT: &[u8] = b"synthetic protected resident payload";

#[test]
#[ignore = "invoked in an isolated child process by the crash test"]
fn staging_child() {
    let path = std::env::var_os(TEST_DIRECTORY).expect("test directory");
    let directory = Path::new(&path);
    let staged = stage(directory, CONTENT).unwrap();
    std::fs::write(
        directory.join("staged"),
        staged.path().file_name().unwrap().as_encoded_bytes(),
    )
    .unwrap();
    thread::park_timeout(Duration::from_secs(30));
    assert!(staged.path().is_file());
}

#[test]
fn windows_process_exit_before_publication_does_not_publish_a_partial_file() {
    let root = tempfile::tempdir().unwrap();
    let named = root.path().join("resident.mederium-resident.age");
    let existing = root.path().join("existing.mederium-resident.age");
    std::fs::write(&existing, b"previous export").unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "resident_portability::files::windows_interruption::staging_child",
        ])
        .env(TEST_DIRECTORY, root.path())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let marker = root.path().join("staged");
    let deadline = Instant::now() + Duration::from_secs(10);
    let staged = loop {
        if let Ok(filename) = std::fs::read_to_string(&marker) {
            if !filename.is_empty() {
                break Some(root.path().join(filename));
            }
        }
        if Instant::now() >= deadline || child.try_wait().unwrap().is_some() {
            break None;
        }
        thread::sleep(Duration::from_millis(20));
    };
    let killed = child.kill();
    let exit = child.wait().unwrap();
    assert!(killed.is_ok() && !exit.success());
    let staged = staged.expect("the child must reach the synced staging boundary");
    assert_eq!(std::fs::read(&staged).unwrap(), CONTENT);
    assert!(!named.exists());
    assert_eq!(std::fs::read(&existing).unwrap(), b"previous export");
    cleanup_stale_staging(
        root.path(),
        std::time::SystemTime::now() + Duration::from_secs(STALE_STAGING_SECS + 1),
    );
    assert!(!staged.exists());
    assert_eq!(std::fs::read(&existing).unwrap(), b"previous export");
    assert!(publish(Some(&named), CONTENT).unwrap());
    assert_eq!(std::fs::read(&named).unwrap(), CONTENT);
}
