pub(crate) async fn issue_357_migrate_legacy_zip(kind: &str, generated: &[u8]) {
    use crate::resident_portability::{decode_resident_file, files, ResidentFile};
    use crate::resident_transfer::{PackageCopy, ResidentIntake};

    let fixture = PathBuf::from(std::env::var_os("MEDERIUM_357_MIGRATION_FIXTURES").unwrap());
    let original = fixture.join(format!("{kind}.mederium-resident.zip"));
    assert!(files::publish(Some(&original), generated).unwrap());
    let bytes = files::read_selected(&original, files::FileKind::Memory).unwrap();
    assert_eq!(bytes, generated);
    let decoded = decode_resident_file(&bytes).unwrap();
    let definition;
    let (intake, soul, name, icon, memory, initial, assessment) = match &decoded {
        ResidentFile::Definition(_) => {
            definition = crate::resident_portability::decode_definition(&bytes)
                .unwrap()
                .into_shared()
                .unwrap();
            let d = &definition.definition;
            (
                ResidentIntake::Definition(&definition),
                &d.soul,
                &d.name,
                &d.icon_data_url,
                None,
                None,
                None,
            )
        }
        ResidentFile::Remembered(file) => {
            let r = &file.package.resident;
            (
                ResidentIntake::Remembered(&file.package),
                &r.definition.soul,
                &r.definition.name,
                &r.definition.icon_data_url,
                Some(&r.memory),
                None,
                Some(&r.assessment),
            )
        }
        ResidentFile::RememberedWithProvenance(package) => {
            let r = &package.base().resident;
            (
                ResidentIntake::WithInitial(package),
                &r.definition.soul,
                &r.definition.name,
                &r.definition.icon_data_url,
                Some(&r.memory),
                package.initial(),
                Some(&r.assessment),
            )
        }
    };
    let db = fixture.join(format!("{kind}-old-db"));
    std::fs::create_dir(&db).unwrap();
    let store = Arc::new(Generation2Store::open(&db).await.unwrap());
    let driver = ResourceDriver::new(store.clone(), FakeClock::default(), NoDraw)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let old_receipt = driver
        .accept_unaffiliated_resident(
            Uuid::new_v4(),
            intake,
            PackageCopy::Existing,
            &driver.operation_context(),
        )
        .await
        .unwrap();
    assert!(old_receipt.world_id.is_none() && old_receipt.place_id.is_none());
    if let Some(assessment) = assessment {
        let energy: i64 = sqlx::query_scalar("SELECT raw FROM resident_energy WHERE agent_id=?")
            .bind(&old_receipt.resident_id)
            .fetch_one(&store.resources().pool)
            .await
            .unwrap();
        assert_eq!(energy, assessment.raw_energy);
        assert_eq!(
            energy,
            match kind {
                "memory-v2" => 0,
                "initial-memory-v3" => -12,
                "assessment-v3" => -21,
                _ => panic!("Unexpected assessed fixture {kind}"),
            }
        );
    }
    let world_set = WorldSetFiles::new(driver.clone());
    let preview = world_set
        .preview_export(driver.operation_context())
        .await
        .unwrap();
    let public_preview = serde_json::to_value(&preview).unwrap();
    let items = public_preview["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    let key = items[0]["key"].as_str().unwrap().to_owned();
    let selected = migration_selection(key, memory.is_some());
    let review = world_set
        .review(preview.id, selected, false, true)
        .await
        .unwrap();
    let output = fixture.join(format!("{kind}.mederium-world-set.zip"));
    assert!(world_set
        .export(review.id, choose(output.clone()))
        .await
        .unwrap());
    let result = v3::decode(&std::fs::read(&output).unwrap())
        .unwrap()
        .package;
    assert!(result.worlds.is_empty() && result.places.is_empty());
    assert_eq!(result.residents.len(), 1);
    let (entry, body, transferred) = &result.residents[0];
    assert_eq!((&entry.name, &body.soul), (name, soul));
    assert_eq!(
        &body.icon.as_deref().map(|bytes| {
            use base64::{engine::general_purpose::STANDARD, Engine};
            format!("data:image/png;base64,{}", STANDARD.encode(bytes))
        }),
        icon
    );
    assert_eq!(
        transferred
            .as_ref()
            .map(|value| serde_json::to_value(&value.experience).unwrap()),
        memory.map(|value| serde_json::to_value(value).unwrap())
    );
    assert_eq!(
        transferred
            .as_ref()
            .and_then(|value| value.initial.as_ref())
            .map(|value| (value.seed.body(), value.seed.origin(), value.slot)),
        initial.map(|value| (value.seed.body(), value.seed.origin(), value.slot))
    );
    if let Some(assessment) = assessment {
        use crate::resident_transfer::TransferMemoryTraits;

        assert_eq!(
            serde_json::to_value(&entry.profile.stamina_origin).unwrap(),
            serde_json::to_value(&assessment.stamina_origin).unwrap()
        );
        assert!(
            matches!(&entry.profile.values.stamina, Stamina::Assessed { level, capacity, .. }
                if *level == assessment.stamina.value() && capacity == &assessment.energy_capacity.to_string())
        );
        match (&entry.profile.values.memory, &assessment.traits) {
            (MemoryCapacity::Provisional, TransferMemoryTraits::Provisional) => {
                assert!(entry.profile.trait_origin.is_none())
            }
            (
                MemoryCapacity::Assessed {
                    short,
                    long,
                    table_version,
                    ..
                },
                TransferMemoryTraits::Assessed { axes, origin },
            ) => {
                assert_eq!(
                    (short.level, short.basis),
                    (axes.short.level.get(), axes.short.basis)
                );
                assert_eq!(
                    (long.level, long.basis),
                    (axes.long.level.get(), axes.long.basis)
                );
                assert_eq!(short.capacity, assessment.short_capacity.get().to_string());
                assert_eq!(long.capacity, assessment.long_capacity.get().to_string());
                assert_eq!(table_version, &assessment.memory_table_version);
                assert_eq!(
                    serde_json::to_value(&entry.profile.trait_origin).unwrap(),
                    serde_json::to_value(origin).unwrap()
                );
            }
            _ => panic!("Memory trait assessment changed"),
        }
    } else {
        assert!(matches!(entry.profile.values.stamina, Stamina::Unassessed));
        assert!(matches!(
            entry.profile.values.memory,
            MemoryCapacity::Provisional
        ));
    }
    assert_no_migration_activity(&store).await;
    let saved_receipt = json!({"residentId": old_receipt.resident_id, "row": legacy_migration_receipt(&store, &old_receipt.resident_id).await});
    assert_eq!(std::fs::read(original).unwrap(), bytes);
    assert_eq!(store.world_set_sources().await.unwrap().len(), 1);
    std::fs::write(
        fixture.join(format!("{kind}-receipt.json")),
        saved_receipt.to_string(),
    )
    .unwrap();
    drop(world_set);
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
    println!("{kind}: old ZIP accepted, separate v3 saved, original bytes preserved");
}

pub(crate) async fn issue_357_migrate_assessment(
    mut fixture: crate::resident_transfer::initial_memory::Captured,
) {
    fixture.base.resident.assessment.raw_energy = -21;
    fixture.base.resident.memory = memory(857).experience;
    fixture.initial = None;
    let bytes = crate::resident_portability::initial_memory::encode(id(28), &fixture).unwrap();
    issue_357_migrate_legacy_zip("assessment-v3", &bytes).await;
}

#[tokio::test]
async fn issue_357_migration_definition() {
    let bytes = crate::resident_portability::encode_definition(
        &key(881),
        &crate::resident_portability::Definition {
            name: "移行試験 定義".into(),
            soul: "合成 SOUL".into(),
            icon_png: None,
        },
        &crate::resident_portability::DefinitionOrigin {
            source_store_id: key(882),
            source_world_id: key(883),
            source_place_id: None,
            source_resident_id: key(884),
        },
    )
    .unwrap();
    issue_357_migrate_legacy_zip("definition-v1", &bytes).await;
}
