fn migration_response_contains(response: &serde_json::Value, text: &str) -> bool {
    use serde_json::Value;

    match response {
        Value::String(value) => value.contains(text),
        Value::Array(items) => items
            .iter()
            .any(|item| migration_response_contains(item, text)),
        Value::Object(fields) => fields
            .values()
            .any(|value| migration_response_contains(value, text)),
        _ => false,
    }
}

#[test]
fn migration_response_detects_escaped_path_and_soul() {
    let response = serde_json::from_str(
        r#"{"items":[{"path":"C:\\synthetic\\resident.zip","soul":"first line\nsecond line"}]}"#,
    )
    .unwrap();

    assert!(migration_response_contains(
        &response,
        r"C:\synthetic\resident.zip"
    ));
    assert!(migration_response_contains(
        &response,
        "first line\nsecond line"
    ));
    assert!(!migration_response_contains(&response, "unrelated text"));
}

#[tokio::test]
async fn issue_357_current_migration() {
    let fixture = PathBuf::from(std::env::var_os("MEDERIUM_357_MIGRATION_FIXTURES").unwrap());
    for kind in [
        "definition-v1",
        "memory-v2",
        "initial-memory-v3",
        "assessment-v3",
    ] {
        let original = fixture.join(format!("{kind}.mederium-resident.zip"));
        let old_bytes = std::fs::read(&original).unwrap();
        let renamed = fixture.join(format!("{kind}-renamed.mederium-world-set.zip"));
        std::fs::write(&renamed, &old_bytes).unwrap();
        let root = tempfile::tempdir().unwrap();
        let store = Arc::new(Generation2Store::open(root.path()).await.unwrap());
        let driver = ResourceDriver::new(store.clone(), FakeClock::default(), NoDraw)
            .await
            .unwrap();
        driver.control(ResourceControl::Stop, false).await.unwrap();
        let world_set = WorldSetFiles::new(driver.clone());
        let before_rejection = persisted_bundle(&store).await;
        for path in [original.clone(), renamed.clone()] {
            assert!(matches!(
                world_set
                    .preview_import(driver.operation_context(), choose(path))
                    .await,
                Err(FileError::Format("LegacyResidentZip"))
            ));
            assert_eq!(persisted_bundle(&store).await, before_rejection);
        }

        let migrated = fixture.join(format!("{kind}.mederium-world-set.zip"));
        let migrated_bytes = std::fs::read(&migrated).unwrap();
        let source = v3::decode(&migrated_bytes).unwrap().package;
        assert!(source.worlds.is_empty() && source.places.is_empty());
        assert_eq!(source.residents.len(), 1);
        let (entry, body, memory) = &source.residents[0];
        assert_eq!(memory.is_some(), kind != "definition-v1");
        let selection = |key: String| migration_selection(key, memory.is_some());
        let preview = world_set
            .preview_import(driver.operation_context(), choose(migrated.clone()))
            .await
            .unwrap()
            .unwrap();
        let migrated_path = migrated.to_string_lossy();
        let preview_json = serde_json::to_value(&preview).unwrap();
        assert!(
            !migration_response_contains(&preview_json, &body.soul)
                && !migration_response_contains(&preview_json, &migrated_path)
        );
        let confirm = world_set
            .review(preview.id, selection(entry.key.clone()), false, false)
            .await
            .unwrap();
        let review_json = serde_json::to_value(&confirm).unwrap();
        assert!(
            !migration_response_contains(&review_json, &body.soul)
                && !migration_response_contains(&review_json, &migrated_path)
        );
        let accepted = world_set.accept(confirm.id).await.unwrap();
        assert_eq!(accepted.items.len(), 1);
        let item = &accepted.items[0];
        let old_receipt: serde_json::Value = serde_json::from_slice(
            &std::fs::read(fixture.join(format!("{kind}-receipt.json"))).unwrap(),
        )
        .unwrap();
        assert_ne!(item.id, entry.key);
        assert!(item.world_id.is_none() && !item.deleted);
        if let Stamina::Assessed { capacity, .. } = &entry.profile.values.stamina {
            let energy: (i64, i64, i64) =
                sqlx::query_as("SELECT capacity,raw,held FROM resident_energy WHERE agent_id=?")
                    .bind(&item.id)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
            let limit = capacity.parse::<i64>().unwrap();
            assert_eq!(energy, (limit, limit, 0));
        }
        let inventory = store.world_set_sources().await.unwrap();
        let reexported = store
            .capture_world_set_v3(
                id(810),
                &inventory,
                &selection(inventory[0].item.key.clone()),
            )
            .await
            .unwrap();
        let (new_entry, new_body, new_memory) = &reexported.residents[0];
        assert_eq!(
            (&new_entry.name, &new_body.soul, &new_body.icon),
            (&entry.name, &body.soul, &body.icon)
        );
        assert_eq!(
            serde_json::to_value(&new_entry.profile).unwrap(),
            serde_json::to_value(&entry.profile).unwrap()
        );
        let normalize = |memory: &Option<Memory>| {
            memory
                .as_ref()
                .map(|memory| serde_json::to_value((&memory.experience, &memory.initial)).unwrap())
        };
        assert_eq!(normalize(new_memory), normalize(memory));
        assert_no_migration_activity(&store).await;
        assert_eq!(std::fs::read(original).unwrap(), old_bytes);
        assert_eq!(std::fs::read(renamed).unwrap(), old_bytes);
        assert_eq!(std::fs::read(migrated).unwrap(), migrated_bytes);

        let old_db = Generation2Store::open(&fixture.join(format!("{kind}-old-db")))
            .await
            .unwrap();
        let old_id = old_receipt["residentId"].as_str().unwrap();
        let old_inventory = old_db.world_set_sources().await.unwrap();
        assert_eq!(old_inventory.len(), 1);
        assert!(old_db
            .resources()
            .resource_resident(old_id)
            .await
            .unwrap()
            .is_some());
        assert_ne!(item.id, old_id);
        assert_eq!(
            legacy_migration_receipt(&old_db, old_id).await,
            old_receipt["row"].as_str().unwrap()
        );
        old_db.close().await;
        println!("{kind}: renamed and original rejected, v3 round trip matched, old store and receipt preserved");
    }
}
