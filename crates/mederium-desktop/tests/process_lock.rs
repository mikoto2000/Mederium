use mederium_desktop::process_lock::DatastoreLock;
use std::process::Command;

#[test]
fn lock_worker() {
    if let Some(path) = std::env::var_os("MEDERIUM_TEST_LOCK_DIR") {
        std::process::exit(
            if DatastoreLock::acquire(std::path::Path::new(&path)).is_ok() {
                0
            } else {
                23
            },
        );
    }
}
#[test]
fn a_second_process_is_denied_and_os_releases_lock_after_owner_drops() {
    let dir = std::env::temp_dir().join(format!("mederium-lock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lock = DatastoreLock::acquire(&dir).unwrap();
    let spawn = || {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "lock_worker"])
            .env("MEDERIUM_TEST_LOCK_DIR", &dir)
            .status()
            .unwrap()
            .code()
            .unwrap()
    };
    assert_eq!(spawn(), 23);
    drop(lock);
    assert_eq!(spawn(), 0);
    std::fs::remove_file(dir.join("mederium.lock")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
