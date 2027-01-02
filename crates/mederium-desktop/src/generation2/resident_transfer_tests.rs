use super::*;
use crate::{
    catalog::sample_draft,
    resident_transfer::{DefinitionPackage, DestinationGuard, PackageCopy, ResidentOrigin},
};
use uuid::Uuid;

fn package() -> DefinitionPackage {
    DefinitionPackage {
        origin: ResidentOrigin {
            store_id: Uuid::new_v4(),
            world_id: Uuid::new_v4(),
            place_id: Some(Uuid::new_v4()),
            resident_id: Uuid::new_v4(),
        },
        package_id: Uuid::new_v4(),
        fingerprint: [7; 32],
        definition: crate::resident_transfer::ResidentDefinition {
            name: "移す住人".into(),
            soul: "本人のSOUL\r\n第二段落".into(),
            icon_data_url: None,
        },
    }
}

async fn seed(store: &Generation2Store) -> DestinationGuard {
    store.register_samples(sample_draft()).await.unwrap();
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    DestinationGuard {
        world_id: world.id,
        world_revision: world.revision,
        place_id: place.id,
        place_revision: place.revision,
    }
}

async fn stop(store: &Generation2Store) {
    sqlx::query("UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn accepts_package_without_assessment_and_reuses_receipt_after_world_deletion() {
    let store = Generation2Store::memory().await.unwrap();
    let destination = seed(&store).await;
    let mut package = package();
    let command = Uuid::new_v4();
    assert_eq!(
        store
            .accept_definition_package(
                command,
                &package,
                &destination,
                PackageCopy::Existing,
                || Ok(())
            )
            .await,
        Err(Error::GateClosed)
    );
    stop(&store).await;
    let mut stale = destination.clone();
    stale.place_revision += 1;
    assert_eq!(
        store
            .accept_definition_package(command, &package, &stale, PackageCopy::Existing, || Ok(()))
            .await,
        Err(Error::Conflict)
    );
    let receipt = store
        .accept_definition_package(
            command,
            &package,
            &destination,
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_ne!(receipt.resident_id, package.origin.resident_id.to_string());
    let residents = store.catalog().await.unwrap().agents;
    let resident = residents
        .iter()
        .find(|r| r.id == receipt.resident_id)
        .unwrap();
    assert_eq!(resident.world_id, destination.world_id);
    assert_eq!(resident.name, package.definition.name);
    assert_eq!(resident.markdown, package.definition.soul);
    assert!(resident.model_profile_id.is_none());
    let state = store
        .resources()
        .resource_resident(&receipt.resident_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        state.state,
        crate::resource_ledger::ResidentAssessmentState::Pending
    );
    assert!(state.energy.is_none());
    let present: bool = sqlx::query_scalar("SELECT present FROM memberships WHERE agent_id=?")
        .bind(&receipt.resident_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert!(!present);
    let alias = Uuid::new_v4();
    assert_eq!(
        store
            .accept_definition_package(
                alias,
                &package,
                &destination,
                PackageCopy::Existing,
                || Err(Error::GateClosed)
            )
            .await
            .unwrap(),
        receipt
    );
    package.definition.soul.push('!');
    assert_eq!(
        store
            .accept_definition_package(alias, &package, &destination, PackageCopy::Existing, || Ok(
                ()
            ))
            .await,
        Err(Error::Conflict)
    );
    package.definition.soul.pop();
    let copy = store
        .accept_definition_package(
            Uuid::new_v4(),
            &package,
            &destination,
            PackageCopy::Additional(receipt.acceptance_id),
            || Ok(()),
        )
        .await
        .unwrap();
    assert_ne!(copy.resident_id, receipt.resident_id);

    store
        .delete_world(&destination.world_id, destination.world_revision, || Ok(()))
        .await
        .unwrap();
    let deleted = store
        .accept_definition_package(
            command,
            &package,
            &destination,
            PackageCopy::Existing,
            || Err(Error::GateClosed),
        )
        .await
        .unwrap();
    assert!(!deleted.deleted);
    assert_eq!(deleted.world_id, receipt.world_id);
    assert_eq!(deleted.resident_id, receipt.resident_id);
    assert!(store.catalog().await.unwrap().agents.is_empty());
}

#[tokio::test]
async fn accepting_definition_rolls_back_all_registration_writes_on_receipt_failure() {
    let store = Generation2Store::memory().await.unwrap();
    let destination = seed(&store).await;
    stop(&store).await;
    let package = package();
    sqlx::query("CREATE TRIGGER fixture_reject_acceptance BEFORE INSERT ON resident_transfer_acceptances BEGIN SELECT RAISE(ABORT,'fixture'); END")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let command = Uuid::new_v4();
    assert_eq!(
        store
            .accept_definition_package(
                command,
                &package,
                &destination,
                PackageCopy::Existing,
                || Ok(())
            )
            .await,
        Err(Error::Storage)
    );
    assert_eq!(store.catalog().await.unwrap().agents.len(), 3);
    sqlx::query("DROP TRIGGER fixture_reject_acceptance")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .accept_definition_package(
            command,
            &package,
            &destination,
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(store.catalog().await.unwrap().agents.len(), 4);
}

#[tokio::test]
async fn schema_52_store_keeps_its_identity_and_replays_acceptance_after_reopen() {
    use crate::resource_ledger::SCHEMAS;
    use sqlx::{sqlite::SqliteConnectOptions, Connection, SqliteConnection};

    let directory = std::env::temp_dir().join(format!("mederium-transfer-{}", Uuid::new_v4()));
    let generation = directory.join("generation-2");
    std::fs::create_dir_all(&generation).unwrap();
    let path = generation.join("mederium.db");
    let mut old = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(false),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TABLE resource_schema(generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT")
        .execute(&mut old).await.unwrap();
    for (index, &source) in SCHEMAS[..52].iter().enumerate() {
        sqlx::raw_sql(source).execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
            .bind(index as i64 + 1)
            .bind(source)
            .execute(&mut old)
            .await
            .unwrap();
    }
    let old_id = Uuid::new_v4();
    sqlx::query("INSERT INTO resource_store_identity VALUES(1,?)")
        .bind(old_id.to_string())
        .execute(&mut old)
        .await
        .unwrap();
    old.close().await.unwrap();

    let store = Generation2Store::open(&directory).await.unwrap();
    let destination = seed(&store).await;
    stop(&store).await;
    let command = Uuid::new_v4();
    let package = package();
    let receipt = store
        .accept_definition_package(
            command,
            &package,
            &destination,
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(receipt.store_id, old_id);
    store.close().await;
    let reopened = Generation2Store::open(&directory).await.unwrap();
    assert_eq!(reopened.lifecycle().await.unwrap(), "Stopped");
    assert_eq!(
        reopened
            .accept_definition_package(
                command,
                &package,
                &destination,
                PackageCopy::Existing,
                || Err(Error::GateClosed)
            )
            .await
            .unwrap(),
        receipt
    );
    let (executions, periods, turns): (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM world_token_periods),
                (SELECT count(*) FROM simulation_turns)",
    )
    .fetch_one(&reopened.resources().pool)
    .await
    .unwrap();
    assert_eq!((executions, periods, turns), (0, 0, 0));
    reopened.close().await;

    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(generation.join("mederium.lock")).unwrap();
    std::fs::remove_dir(generation).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[tokio::test]
async fn captures_only_the_confirmed_residents_h1_and_owned_short_experience() {
    let (store, _signal, _clock) = crate::resource_binding::tests::assessed_fixture().await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let agent = &catalog.agents[0];
    let guard = crate::resident_transfer::SourceGuard {
        scope: DestinationGuard {
            world_id: world.id.clone(),
            world_revision: world.revision,
            place_id: place.id.clone(),
            place_revision: place.revision,
        },
        resident_id: agent.id.clone(),
        resident_revision: agent.revision,
    };
    assert!(matches!(
        store.capture_remembered(&guard).await,
        Err(Error::GateClosed)
    ));
    stop(&store).await;
    let turn = Uuid::new_v4().to_string();
    let event = Uuid::new_v4().to_string();
    let unexperienced = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,1001,?,'[]','spoken')")
        .bind(&turn).bind(serde_json::json!({"worldId":world.id,"placeId":place.id}).to_string())
        .execute(&store.resources().pool).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent.id)
        .bind(&turn)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    for (id, kind, text) in [
        (&event, "SceneIntroduced", "当人が体験した情景"),
        (&unexperienced, "ThemeIntroduced", "当人が未体験の内容"),
    ] {
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,'Place',?,?)")
            .bind(id).bind(&turn).bind(kind).bind(serde_json::json!({"text":text}).to_string())
            .execute(&store.resources().pool).await.unwrap();
    }
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&agent.id)
        .bind(&event)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=-12,revision=revision+1 WHERE agent_id=?")
        .bind(&agent.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();

    let captured = store.capture_remembered(&guard).await.unwrap();
    assert_eq!(captured.origin.resident_id.to_string(), agent.id);
    assert_eq!(captured.resident.definition.soul, agent.markdown);
    assert_eq!(captured.resident.assessment.raw_energy, -12);
    assert_eq!(captured.resident.memory.high_water, 1001);
    assert_eq!(captured.resident.memory.recent.len(), 1);
    let experience = &captured.resident.memory.recent[0];
    assert_eq!(experience.origin.turn_id.to_string(), turn);
    assert_eq!(experience.events.len(), 1);
    assert_eq!(experience.events[0].text, "当人が体験した情景");
    assert_eq!(experience.events[0].origin.event_id.to_string(), event);
    assert!(captured.resident.validate_assessment_and_memory().is_ok());
    let same = store.capture_remembered(&guard).await.unwrap();
    assert_eq!(same.state_stamp, captured.state_stamp);
    sqlx::query("UPDATE resident_energy SET revision=revision+1 WHERE agent_id=?")
        .bind(&agent.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_ne!(
        store.capture_remembered(&guard).await.unwrap().state_stamp,
        captured.state_stamp
    );
}

#[tokio::test]
async fn remembered_acceptance_persists_an_owned_head_short_memory_and_exact_energy() {
    use crate::resident_transfer::{
        EventOrigin, ExperienceOrigin, ExperienceTurn, ProjectedEvent, Projection,
        RememberedPackage, RetainedBlock,
    };
    use sha2::{Digest, Sha256};
    let (source, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    stop(&source).await;
    let catalog = source.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let agent = &catalog.agents[0];
    let mut remembered = source
        .capture_remembered(&crate::resident_transfer::SourceGuard {
            scope: DestinationGuard {
                world_id: world.id,
                place_id: place.id,
                world_revision: world.revision,
                place_revision: place.revision,
            },
            resident_id: agent.id.clone(),
            resident_revision: agent.revision,
        })
        .await
        .unwrap();
    remembered.resident.assessment.raw_energy = -12;
    let origin = &remembered.origin;
    let historic = || ExperienceOrigin {
        store_id: origin.store_id,
        world_id: origin.world_id,
        place_id: origin.place_id.unwrap(),
        resident_id: origin.resident_id,
        turn_id: Uuid::new_v4(),
    };
    let event = || EventOrigin {
        event_id: Uuid::new_v4(),
        sequence: 1,
        speaker: None,
    };
    let summary = "元の確定長期記憶";
    remembered.resident.memory.canonical = format!("[E1501] {summary}");
    remembered.resident.memory.compacted_through = 1501;
    remembered.resident.memory.high_water = 1502;
    remembered.resident.memory.blocks = vec![RetainedBlock {
        position: 1501,
        id: "E1501".into(),
        byte_range: 8..8 + summary.len(),
        checksum: Sha256::digest(summary.as_bytes()).into(),
        origin: historic(),
        events: vec![event()],
    }];
    remembered.resident.memory.recent = vec![ExperienceTurn {
        position: 1502,
        origin: historic(),
        events: vec![ProjectedEvent {
            origin: event(),
            visibility: Projection::SelfOnly,
            text: "当人の短期経験".into(),
        }],
    }];
    let package = RememberedPackage {
        package_id: Uuid::new_v4(),
        fingerprint: [9; 32],
        origin: remembered.origin,
        resident: remembered.resident,
    };
    let directory = std::env::temp_dir().join(format!("mederium-remembered-{}", Uuid::new_v4()));
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture_on(
        Generation2Store::open(&directory).await.unwrap(),
    )
    .await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let model = catalog.agents[0].model_profile_id.clone();
    let destination = DestinationGuard {
        world_id: world.id,
        world_revision: world.revision,
        place_id: place.id,
        place_revision: place.revision,
    };
    stop(&store).await;
    let before_executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    let operation = Uuid::new_v4();
    sqlx::query("CREATE TRIGGER fixture_refuse_cursor BEFORE INSERT ON resident_memory_cursors BEGIN SELECT RAISE(ABORT,'fixture'); END")
        .execute(&store.resources().pool).await.unwrap();
    assert_eq!(
        store
            .accept_remembered_package(
                operation,
                &package,
                &destination,
                PackageCopy::Existing,
                || Ok(())
            )
            .await,
        Err(Error::Storage)
    );
    let (receipt_count, transfer_count): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resident_transfer_acceptances), (SELECT count(*) FROM resident_remembered_transfers)",
    ).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!((receipt_count, transfer_count), (0, 0));
    sqlx::query("DROP TRIGGER fixture_refuse_cursor")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let receipt = store
        .accept_remembered_package(
            operation,
            &package,
            &destination,
            PackageCopy::Existing,
            || Ok(()),
        )
        .await
        .unwrap();
    store.close().await;
    let store = Generation2Store::open(&directory).await.unwrap();
    let replay = store
        .accept_remembered_package(
            operation,
            &package,
            &destination,
            PackageCopy::Existing,
            || Err(Error::GateClosed),
        )
        .await
        .unwrap();
    assert_eq!(replay, receipt);
    let state = store
        .resources()
        .resource_resident(&receipt.resident_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        state.state,
        crate::resource_ledger::ResidentAssessmentState::Assessed
    );
    assert_eq!(state.energy.unwrap().raw(), -12);
    stop(&store).await;
    let copied = store
        .capture_remembered(&crate::resident_transfer::SourceGuard {
            scope: destination.clone(),
            resident_id: receipt.resident_id.clone(),
            resident_revision: 1,
        })
        .await
        .unwrap();
    assert_eq!(copied.origin.store_id, receipt.store_id);
    assert_eq!(
        copied
            .resident
            .assessment
            .stamina_origin
            .execution()
            .unwrap()
            .resident
            .store_id,
        package
            .resident
            .assessment
            .stamina_origin
            .execution()
            .unwrap()
            .resident
            .store_id
    );
    assert!(copied.resident.memory.blocks[0].origin == package.resident.memory.blocks[0].origin);
    assert_eq!(
        copied.resident.memory.blocks[0].events[0].event_id,
        package.resident.memory.blocks[0].events[0].event_id
    );
    assert!(copied.resident.memory.recent[0].origin == package.resident.memory.recent[0].origin);
    let memory = store
        .native_catalog()
        .active_memory(&receipt.resident_id)
        .await
        .unwrap();
    assert_eq!(memory.summary, summary);
    assert_eq!(memory.experience_turn_ends, [(1502, 1)]);
    assert!(
        matches!(memory.experiences.as_slice(), [mederium_engine::turn::Experience::OwnReflection(text)] if text=="当人の短期経験")
    );
    let view = store.player_snapshot().await.unwrap();
    assert!(view.timeline.is_empty());
    let serialized = serde_json::to_string(&view).unwrap();
    assert!(!serialized.contains(summary) && !serialized.contains("当人の短期経験"));
    let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(executions, before_executions);
    let mut imported = store
        .catalog()
        .await
        .unwrap()
        .agents
        .into_iter()
        .find(|resident| resident.id == receipt.resident_id)
        .unwrap();
    assert!(imported.model_profile_id.is_none());
    imported.model_profile_id = model;
    store.save_agent(imported).await.unwrap();
    store
        .accept_resource_change(
            &Uuid::new_v4().to_string(),
            crate::resource_management::ResourceChange::Member {
                agent_id: receipt.resident_id.clone(),
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let preparation = store
        .prepare_turn(&Uuid::new_v4().to_string())
        .await
        .unwrap();
    let context = preparation
        .contexts()
        .iter()
        .find(|ctx| ctx.agent_id == receipt.resident_id)
        .unwrap();
    assert!(context.experiences.iter().any(
        |e| matches!(e, mederium_engine::turn::Experience::MemorySummary(text) if text==summary)
    ));
    assert!(context.experiences.iter().any(|e| matches!(e, mederium_engine::turn::Experience::OwnReflection(text) if text=="当人の短期経験")));
    let job = store
        .begin_memory_job_with_compaction(
            &Uuid::new_v4().to_string(),
            &receipt.resident_id,
            true,
            Some(1502),
        )
        .await
        .unwrap()
        .unwrap();
    let reloaded = store.native_catalog().memory_job(&job.id).await.unwrap();
    assert_eq!(reloaded.compacted_through, 1502);
    assert!(reloaded
        .sources
        .iter()
        .any(|s| s.kind == "Experience" && s.text == "当人の短期経験"));
    let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    let imported = view["managedResidents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|resident| resident["definition"]["id"] == receipt.resident_id)
        .unwrap();
    let target = |present: bool, revision: serde_json::Value| {
        serde_json::from_value(serde_json::json!({
            "id": receipt.resident_id,
            "revision": imported["definition"]["revision"],
            "worldId": imported["worldId"],
            "placeId": imported["placeId"],
            "present": present,
            "membershipRevision": revision,
        }))
        .unwrap()
    };
    let context =
        serde_json::from_value(serde_json::json!({"sessionId":"fixture","epoch":"0"})).unwrap();
    let deletion = Uuid::new_v4();
    assert_eq!(
        store
            .delete_resident(
                deletion,
                &target(true, imported["membershipRevision"].clone()),
                &context,
                || Ok(())
            )
            .await,
        Err(Error::GateClosed)
    );
    let membership_revision = imported["membershipRevision"].as_i64().unwrap();
    store
        .accept_resource_change(
            &Uuid::new_v4().to_string(),
            crate::resource_management::ResourceChange::Member {
                agent_id: receipt.resident_id.clone(),
                present: false,
                revision: membership_revision,
            },
            membership_revision,
            membership_revision,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let stopped_target = target(false, serde_json::json!(membership_revision + 1));
    assert_eq!(
        store
            .delete_resident(deletion, &stopped_target, &context, || Ok(()))
            .await,
        Err(Error::GateClosed),
        "a stopped resident with an unfinished job cannot be deleted"
    );
    sqlx::query("UPDATE memory_jobs SET status='Superseded' WHERE id=?")
        .bind(&job.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let other = store
        .accept_remembered_package(
            Uuid::new_v4(),
            &package,
            &destination,
            PackageCopy::Additional(receipt.acceptance_id),
            || Ok(()),
        )
        .await
        .unwrap();
    store
        .delete_resident(deletion, &stopped_target, &context, || Ok(()))
        .await
        .unwrap();
    let retried = store
        .accept_remembered_package(
            operation,
            &package,
            &destination,
            PackageCopy::Existing,
            || panic!("the replay must remain read-only"),
        )
        .await
        .unwrap();
    assert!(retried.deleted);
    assert_eq!(retried.resident_id, receipt.resident_id);
    assert_eq!(retried.acceptance_id, receipt.acceptance_id);
    let remaining = store
        .native_catalog()
        .active_memory(&other.resident_id)
        .await
        .unwrap();
    assert_eq!(remaining.summary, summary);
    assert!(matches!(remaining.experiences.as_slice(),
        [mederium_engine::turn::Experience::OwnReflection(text)] if text=="当人の短期経験"));
    let explicit_copy = store
        .accept_remembered_package(
            Uuid::new_v4(),
            &package,
            &destination,
            PackageCopy::Additional(receipt.acceptance_id),
            || Ok(()),
        )
        .await
        .unwrap();
    assert!(!explicit_copy.deleted);
    assert_ne!(explicit_copy.resident_id, receipt.resident_id);
    assert_ne!(explicit_copy.resident_id, other.resident_id);
    let effects: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_executions),
                (SELECT count(*) FROM resident_remembered_transfers WHERE agent_id=?1),
                (SELECT count(*) FROM memory_sources WHERE job_id=?2)",
    )
    .bind(&receipt.resident_id)
    .bind(&job.id)
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(effects, (before_executions, 0, 0));

    store.delete_place(&destination, || Ok(())).await.unwrap();
    let after_place = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    for copy in [&other, &explicit_copy] {
        let resident = after_place["managedResidents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["definition"]["id"] == copy.resident_id)
            .unwrap();
        assert_eq!(resident["worldId"], destination.world_id);
        assert!(resident["placeId"].is_null());
        assert_eq!(resident["present"], false);
    }
    store
        .delete_world(&destination.world_id, destination.world_revision, || Ok(()))
        .await
        .unwrap();
    let after_world = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    for copy in [&other, &explicit_copy] {
        let resident = after_world["managedResidents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["definition"]["id"] == copy.resident_id)
            .unwrap();
        assert!(resident["worldId"].is_null());
        assert!(resident["placeId"].is_null());
        let memory = store
            .native_catalog()
            .active_memory(&copy.resident_id)
            .await
            .unwrap();
        assert_eq!(memory.summary, summary);
        assert!(matches!(memory.experiences.as_slice(),
            [mederium_engine::turn::Experience::OwnReflection(text)] if text=="当人の短期経験"));
    }
    let replay_after_world = store
        .accept_remembered_package(
            operation,
            &package,
            &destination,
            PackageCopy::Existing,
            || panic!("the existing receipt must remain read-only"),
        )
        .await
        .unwrap();
    assert!(replay_after_world.deleted);
    assert_eq!(replay_after_world.acceptance_id, receipt.acceptance_id);
    assert_eq!(replay_after_world.resident_id, receipt.resident_id);
    store.close().await;
    let files = directory.join("generation-2");
    std::fs::remove_file(files.join("mederium.db")).unwrap();
    std::fs::remove_file(files.join("mederium.lock")).unwrap();
    std::fs::remove_dir(files).unwrap();
    std::fs::remove_dir(directory).unwrap();
}

#[tokio::test]
async fn local_transfer_separates_copies_and_rolls_back_on_membership_change() {
    use crate::resident_transfer::{LocalTransferKind, SourceGuard};
    let root = std::env::temp_dir().join(format!("mederium-local-transfer-{}", Uuid::new_v4()));
    let (store, signal, _) = crate::resource_binding::tests::assessed_fixture_on(
        Generation2Store::open(&root).await.unwrap(),
    )
    .await;
    stop(&store).await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let resident = &catalog.agents[0];
    let source = SourceGuard {
        scope: DestinationGuard {
            world_id: world.id.clone(),
            world_revision: world.revision,
            place_id: place.id.clone(),
            place_revision: place.revision,
        },
        resident_id: resident.id.clone(),
        resident_revision: resident.revision,
    };
    let world_b = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: "転送先".into(),
        revision: 0,
        ..world
    };
    let place_b = PlaceDto {
        id: Uuid::new_v4().to_string(),
        name: "Bの場".into(),
        world_id: world_b.id.clone(),
        revision: 0,
        ..place
    };
    let target = DestinationGuard {
        world_id: world_b.id.clone(),
        world_revision: 1,
        place_id: place_b.id.clone(),
        place_revision: 1,
    };
    store
        .create_observation_world(world_b, place_b, || Ok(()))
        .await
        .unwrap();

    let origin_turn = Uuid::new_v4().to_string();
    let origin_event = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                 VALUES(?,77,json_object('worldId',?,'placeId',?),'[]','spoken')",
    )
    .bind(&origin_turn)
    .bind(&source.scope.world_id)
    .bind(&source.scope.place_id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload)
                 VALUES(?,?,'Place','UtterancePublished',json_object('text','元の世界で体験した発話'))")
        .bind(&origin_event).bind(&origin_turn).execute(&store.resources().pool).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&resident.id)
        .bind(&origin_turn)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO agent_experiences VALUES(?,?)")
        .bind(&resident.id)
        .bind(&origin_event)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("UPDATE resident_energy SET raw=-1 WHERE agent_id=?")
        .bind(&resident.id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let copy = store
        .transfer_local_resident(
            Uuid::new_v4(),
            &source,
            &target,
            LocalTransferKind::Copy,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_ne!(copy.resident_id, resident.id);
    assert_ne!(copy.world_id, source.scope.world_id);
    let flags = |id: String| {
        let store = &store;
        async move {
            sqlx::query_as::<_, (bool, bool, i64)>(
                "SELECT m.present,EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=m.agent_id),e.raw
                 FROM memberships m JOIN resident_energy e ON e.agent_id=m.agent_id WHERE m.agent_id=?")
                .bind(id).fetch_one(&store.resources().pool).await.unwrap()
        }
    };
    let original = flags(resident.id.clone()).await;
    assert_eq!(original, (true, false, -1));
    assert_eq!(flags(copy.resident_id.clone()).await, (false, false, -1));

    sqlx::query("CREATE TRIGGER fixture_reject_move BEFORE UPDATE OF world_id ON agents WHEN NEW.world_id IS NOT OLD.world_id BEGIN SELECT RAISE(ABORT,'fixture'); END")
        .execute(&store.resources().pool).await.unwrap();
    store
        .prepare_memory_trait_draft(&resident.id, signal.permit())
        .await
        .unwrap();
    let operation = Uuid::new_v4();
    assert_eq!(
        store
            .transfer_local_resident(operation, &source, &target, LocalTransferKind::Move, || Ok(
                ()
            ))
            .await,
        Err(Error::Storage)
    );
    assert_eq!(flags(resident.id.clone()).await, original);
    let copies: i64 = sqlx::query_scalar("SELECT count(*) FROM agents WHERE world_id=?")
        .bind(&target.world_id)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(copies, 1);
    sqlx::query("DROP TRIGGER fixture_reject_move")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    let moved = store
        .transfer_local_resident(operation, &source, &target, LocalTransferKind::Move, || {
            Ok(())
        })
        .await
        .unwrap();
    assert_ne!(moved.resident_id, copy.resident_id);
    assert_eq!(moved.resident_id, resident.id);
    assert!(!moved.source_retired);
    assert_eq!(flags(moved.resident_id.clone()).await, (false, false, -1));
    assert_eq!(
        store
            .transfer_local_resident(operation, &source, &target, LocalTransferKind::Move, || Ok(
                ()
            ))
            .await
            .unwrap(),
        moved
    );
    assert_eq!(
        store
            .transfer_local_resident(operation, &source, &target, LocalTransferKind::Copy, || Ok(
                ()
            ))
            .await,
        Err(Error::Conflict)
    );
    let departure: String = sqlx::query_scalar(
        "SELECT s.place_id FROM publication_pending q JOIN publication_places s ON s.sequence=q.sequence WHERE q.command_id=? AND q.kind='AgentLeft'",
    ).bind(operation.to_string()).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(departure, source.scope.place_id);
    assert!(store.capture_remembered(&source).await.is_err());
    assert!(matches!(
        store
            .prepare_memory_trait_draft(&resident.id, signal.permit())
            .await,
        Err(Error::GateClosed)
    ));
    store.close().await;
    let reopened = Generation2Store::open(&root).await.unwrap();
    assert_eq!(
        reopened
            .transfer_local_resident(operation, &source, &target, LocalTransferKind::Move, || Ok(
                ()
            ))
            .await
            .unwrap(),
        moved
    );
    stop(&reopened).await;
    let read_memory = |agent: String| {
        let reopened = &reopened;
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT memory_snapshot FROM resident_remembered_transfers WHERE agent_id=?",
            )
            .bind(agent)
            .fetch_one(&reopened.resources().pool)
            .await
            .unwrap()
        }
    };
    let source_experience = || async {
        sqlx::query_scalar::<_, String>(
            "SELECT payload FROM resident_memory_events WHERE agent_id=? AND id=?",
        )
        .bind(&moved.resident_id)
        .bind(&origin_event)
        .fetch_one(&reopened.resources().pool)
        .await
        .unwrap()
    };
    let moved_memory = source_experience().await;
    let copy_memory = read_memory(copy.resident_id.clone()).await;
    assert!(moved_memory.contains("元の世界で体験した発話"));
    assert!(copy_memory.contains("元の世界で体験した発話"));
    reopened
        .delete_world(&source.scope.world_id, source.scope.world_revision, || {
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(source_experience().await, moved_memory);
    assert_eq!(read_memory(copy.resident_id.clone()).await, copy_memory);

    reopened
        .select_observation_scope(&target, || Ok(()))
        .await
        .unwrap();
    let b_view = reopened.player_snapshot().await.unwrap();
    assert!(b_view
        .catalog
        .agents
        .iter()
        .any(|agent| agent.id == moved.resident_id));
    assert!(b_view
        .catalog
        .agents
        .iter()
        .any(|agent| agent.id == copy.resident_id));
    assert!(b_view.timeline.is_empty());
    assert!(b_view.memberships.iter().all(|member| !member.present));
    reopened.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn relocation_keeps_identity_and_experience_origin_without_inviting_destination() {
    use crate::resident_transfer::{LocalTransferKind, SourceGuard};
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    stop(&store).await;
    let catalog = store.catalog().await.unwrap();
    let world = catalog.world.unwrap();
    let place = catalog.place.unwrap();
    let agent = &catalog.agents[0];
    let original = SourceGuard {
        scope: DestinationGuard {
            world_id: world.id.clone(),
            world_revision: world.revision,
            place_id: place.id.clone(),
            place_revision: place.revision,
        },
        resident_id: agent.id.clone(),
        resident_revision: agent.revision,
    };
    let turn = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,2001,'{}','[]','silent')")
        .bind(&turn).execute(&store.resources().pool).await.unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,?)")
        .bind(&agent.id)
        .bind(&turn)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let new_place = PlaceDto {
        id: Uuid::new_v4().to_string(),
        name: "次の場".into(),
        revision: 0,
        ..place
    };
    store.save_place(new_place.clone()).await.unwrap();
    let destination = DestinationGuard {
        place_id: new_place.id,
        place_revision: 1,
        ..original.scope.clone()
    };
    let operation = Uuid::new_v4();
    let relocated = store
        .transfer_local_resident(
            operation,
            &original,
            &destination,
            LocalTransferKind::Relocate,
            || Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(relocated.resident_id, original.resident_id);
    assert!(!relocated.source_retired);
    let state: (String, bool, i64, i64) = sqlx::query_as(
        "SELECT p.place_id,m.present,a.revision,COUNT(t.turn_id)
         FROM agents a JOIN resident_placements p ON p.agent_id=a.id JOIN memberships m ON m.agent_id=a.id
         LEFT JOIN experienced_turns t ON t.agent_id=a.id WHERE a.id=?",
    ).bind(&agent.id).fetch_one(&store.resources().pool).await.unwrap();
    assert_eq!(
        state,
        (destination.place_id.clone(), false, agent.revision + 1, 1)
    );
    assert!(store.capture_remembered(&original).await.is_err());

    store
        .select_observation_scope(&destination, || Ok(()))
        .await
        .unwrap();
    let moved_source = SourceGuard {
        scope: destination.clone(),
        resident_revision: original.resident_revision + 1,
        ..original
    };
    let captured = store.capture_remembered(&moved_source).await.unwrap();
    assert_eq!(captured.resident.memory.recent.len(), 1);
    assert_eq!(captured.resident.memory.recent[0].position, 2001);
    assert_ne!(
        captured.resident.memory.recent[0]
            .origin
            .place_id
            .to_string(),
        destination.place_id
    );
    assert!(store.player_snapshot().await.unwrap().timeline.is_empty());
}

#[tokio::test]
async fn relocated_resident_can_be_invited_using_the_current_management_projection() {
    use crate::{
        resident_transfer::{LocalTransferKind, SourceGuard},
        resource_management::ResourceChange,
    };
    let store = Generation2Store::memory().await.unwrap();
    let source = seed(&store).await;
    stop(&store).await;
    let agent = store.catalog().await.unwrap().agents.remove(0);
    let destination = DestinationGuard {
        place_id: Uuid::new_v4().to_string(),
        ..source.clone()
    };
    store
        .save_place(PlaceDto {
            id: destination.place_id.clone(),
            world_id: source.world_id.clone(),
            revision: 0,
            name: "移動先".into(),
            markdown: "移動先の場".into(),
        })
        .await
        .unwrap();
    let invite = |revision| ResourceChange::Member {
        agent_id: agent.id.clone(),
        present: true,
        revision,
    };
    store
        .accept_resource_change("invite-source", invite(1), 1, 1)
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    store
        .transfer_local_resident(
            Uuid::new_v4(),
            &SourceGuard {
                scope: source,
                resident_id: agent.id.clone(),
                resident_revision: agent.revision,
            },
            &destination,
            LocalTransferKind::Relocate,
            || Ok(()),
        )
        .await
        .unwrap();
    store
        .select_observation_scope(&destination, || Ok(()))
        .await
        .unwrap();
    let snapshot = store.player_snapshot().await.unwrap();
    let member_id = &agent.id;
    let actual = snapshot
        .memberships
        .iter()
        .find(|m| &m.agent_id == member_id)
        .unwrap();
    let editing = snapshot
        .editing_memberships
        .iter()
        .find(|m| &m.agent_id == member_id)
        .unwrap();
    assert_eq!((actual.present, actual.revision), (false, 3));
    assert_eq!((editing.present, editing.revision), (false, 3));
    let target = snapshot
        .targets
        .iter()
        .find(|t| t.target == format!("membership:{member_id}"))
        .unwrap();
    store
        .accept_resource_change(
            "invite-destination",
            invite(editing.revision),
            target.accepted_revision,
            target.applied_revision,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let snapshot = store.player_snapshot().await.unwrap();
    let current = snapshot
        .memberships
        .iter()
        .find(|m| &m.agent_id == member_id)
        .unwrap();
    assert_eq!((current.present, current.revision), (true, 4));
    assert!(snapshot
        .pending
        .iter()
        .any(|p| p.id == "invite-destination" && p.status == "Applied"));
}
