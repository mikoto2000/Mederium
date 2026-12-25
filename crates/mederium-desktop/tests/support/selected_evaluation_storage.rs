use super::*;

#[test]
fn selected_database_refuses_junction_and_keeps_fresh_paths_pinned() {
    let scratch = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let root = scratch.join("root");
    let outside = scratch.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let sentinel = outside.join("sentinel");
    fs::write(&sentinel, b"foreign data").unwrap();
    let trial = TrialStorage::new(&root, &uuid::Uuid::new_v4().to_string()).unwrap();
    let directory = trial.directory.join("generation-2");
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference = 'Stop'; New-Item -ItemType Junction -Path $env:MEDERIUM_SELECTED_JUNCTION -Target $env:MEDERIUM_SELECTED_JUNCTION_TARGET | Out-Null"])
        .env("MEDERIUM_SELECTED_JUNCTION", &directory)
        .env("MEDERIUM_SELECTED_JUNCTION_TARGET", &outside)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(TrialDatabase::pin_fresh(&directory).is_err());
    assert!(trial.allocate_database().is_err());
    assert!(!outside.join("mederium.db").exists());
    assert!(!outside.join("mederium.db-journal").exists());
    assert_eq!(fs::read(&sentinel).unwrap(), b"foreign data");
    fs::remove_dir(&directory).unwrap();

    let database = trial.allocate_database().unwrap();
    let moved = trial.directory.join("moved");
    assert!(fs::rename(&directory, &moved).is_err());
    assert!(fs::rename(&database.path, &moved).is_err());
    assert!(fs::rename(directory.join("mederium.db-journal"), &moved).is_err());
    assert!(trial.allocate_database().is_err());
    drop(database);
    fs::rename(&directory, &moved).unwrap();
    drop(trial);
    fs::remove_dir_all(scratch).unwrap();
}

#[test]
fn resume_opens_only_original_database_pair_without_creating_files() {
    let scratch = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&scratch).unwrap();
    let root = scratch.join("root");
    assert!(RootStorage::lock_existing(&root).is_err());
    assert!(!root.exists());

    let id = uuid::Uuid::new_v4().to_string();
    let trial = TrialStorage::new(&root, &id).unwrap();
    let database = trial.allocate_database().unwrap();
    let identity = database.identity().unwrap();
    let journal = database.path.with_file_name("mederium.db-journal");
    let path = database.path.clone();
    drop(database);
    drop(trial);

    let owner = RootStorage::lock_existing(&root).unwrap();
    assert!(owner.existing_trial("..").is_err());
    assert!(owner
        .existing_trial(&uuid::Uuid::new_v4().to_string())
        .is_err());
    let trial = owner.existing_trial(&id).unwrap();
    let database = TrialDatabase::pin_existing(&trial.directory, identity).unwrap();
    assert_eq!(database.identity().unwrap(), identity);
    drop(database);

    let original = journal.with_extension("preserved");
    fs::rename(&journal, &original).unwrap();
    assert!(TrialDatabase::pin_existing(&trial.directory, identity).is_err());
    assert!(!journal.exists());
    fs::write(&journal, b"replacement").unwrap();
    assert!(TrialDatabase::pin_existing(&trial.directory, identity).is_err());
    assert_eq!(fs::read(&journal).unwrap(), b"replacement");
    assert!(path.exists());

    drop(trial);
    drop(owner);
    fs::remove_dir_all(scratch).unwrap();
}
