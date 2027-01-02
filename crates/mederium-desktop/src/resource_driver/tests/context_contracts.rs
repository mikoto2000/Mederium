use super::*;
#[tokio::test]
async fn stopped_renderer_intents_cannot_start_late_network_work() {
    let driver = fixture().await;
    let context = driver.operation_context();
    let serialized = serde_json::to_value(&context).unwrap();
    assert_eq!(serialized["epoch"], "0");
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let mut agent = driver.store.catalog().await.unwrap().agents.remove(0);
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    driver.store.save_agent(agent.clone()).await.unwrap();
    assert_eq!(
        driver
            .assess_stamina_scoped(&agent.id, true, &context)
            .await
            .err(),
        Some(crate::resource_gateway::ResourceGatewayFailure::Admission(
            Error::GateClosed
        ))
    );
    assert_eq!(
        driver
            .control_scoped(ResourceControl::Start, true, &context)
            .await,
        Err(Error::GateClosed)
    );
    assert_eq!(
        driver
            .list_connection_models_scoped(
                &uuid::Uuid::new_v4().to_string(),
                &driver.store.catalog().await.unwrap().connections[0].id,
                1,
                true,
                &context
            )
            .await
            .err(),
        Some(Error::GateClosed)
    );
    agent.id = uuid::Uuid::new_v4().to_string();
    assert_eq!(
        driver
            .register_resident_scoped(
                crate::resource_driver::RegistrationRequest {
                    command_id: uuid::Uuid::new_v4().to_string(),
                    value: agent.clone(),
                    assess_when_ready: true,
                    assess_memory_traits: false,
                    confirmation: None,
                    operation_context: context,
                },
                true,
            )
            .await
            .err(),
        Some(Error::GateClosed)
    );
    assert!(driver
        .store
        .resources()
        .resource_resident(&agent.id)
        .await
        .unwrap()
        .is_none());
    let metadata: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_metadata_claims")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    let generations: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        (metadata, generations),
        (0, 1),
        "only the prior offline fixture assessment"
    );
    assert!(!driver.status().await.run_intent);
    let store = driver.store.clone();
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn operation_context_is_process_owned_and_preserves_large_epochs_as_strings() {
    let driver = fixture().await;
    driver.epoch.store(9_007_199_254_740_993, Ordering::Release);
    let context = driver.operation_context();
    let mut value = serde_json::to_value(&context).unwrap();
    assert_eq!(value["epoch"], "9007199254740993");
    let lease = driver.lease().unwrap();
    driver.check_context(&context, &lease).unwrap();
    value["sessionId"] = serde_json::json!(uuid::Uuid::new_v4().to_string());
    let other: OperationContext = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(driver.check_context(&other, &lease), Err(Error::GateClosed));
    value["epoch"] = serde_json::json!(9007199254740993_u64);
    assert!(serde_json::from_value::<OperationContext>(value.clone()).is_err());
    value = serde_json::to_value(&context).unwrap();
    value["epoch"] = serde_json::json!("09007199254740993");
    let malformed: OperationContext = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(
        driver.check_context(&malformed, &lease),
        Err(Error::InvalidInput)
    );
    value["extra"] = serde_json::json!("rejected");
    assert!(serde_json::from_value::<OperationContext>(value).is_err());
    drop(lease);
    let store = driver.store.clone();
    drop(driver);
    Arc::try_unwrap(store).ok().unwrap().close().await;
}

#[tokio::test]
async fn definition_correction_preserves_identity_and_rejects_stale_edits() {
    let driver = fixture().await;
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let world = driver.store.catalog().await.unwrap().world.unwrap();
    let context = driver.operation_context();
    driver
        .correct_definition(
            crate::generation2::DefinitionTarget::World,
            &world.id,
            world.revision,
            "corrected body",
            &context,
        )
        .await
        .unwrap();
    let saved = driver.store.catalog().await.unwrap().world.unwrap();
    assert_eq!(saved.id, world.id);
    assert_eq!(saved.markdown, "corrected body");
    assert_eq!(saved.revision, world.revision + 1);
    assert_eq!(
        driver
            .correct_definition(
                crate::generation2::DefinitionTarget::World,
                &world.id,
                world.revision,
                "stale",
                &context
            )
            .await,
        Err(Error::Conflict)
    );
    driver.control(ResourceControl::Stop, false).await.unwrap();
    assert_eq!(
        driver
            .correct_definition(
                crate::generation2::DefinitionTarget::World,
                &world.id,
                saved.revision,
                "stale context",
                &context
            )
            .await,
        Err(Error::GateClosed)
    );
}

#[tokio::test]
async fn soul_correction_keeps_completed_assessment_and_usage() {
    let driver = fixture().await;
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let agent = driver.store.catalog().await.unwrap().agents.remove(0);
    let resources = driver.store.resources();
    let prior = resources
        .resource_resident(&agent.id)
        .await
        .unwrap()
        .unwrap();
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&resources.pool)
        .await
        .unwrap();
    driver
        .correct_definition(
            crate::generation2::DefinitionTarget::Soul,
            &agent.id,
            agent.revision,
            "corrected soul",
            &driver.operation_context(),
        )
        .await
        .unwrap();
    let updated = driver.store.catalog().await.unwrap().agents.remove(0);
    assert_eq!(updated.id, agent.id);
    assert_eq!(updated.markdown, "corrected soul");
    let after = resources
        .resource_resident(&agent.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.state, prior.state);
    assert_eq!(after.revision, prior.revision);
    assert_eq!(after.energy, prior.energy);
    let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&resources.pool)
        .await
        .unwrap();
    assert_eq!(executions, before);
    let plan = driver
        .store
        .prepare_turn(&uuid::Uuid::new_v4().to_string())
        .await
        .unwrap();
    let own = plan
        .contexts()
        .iter()
        .find(|context| context.agent_id == agent.id)
        .unwrap();
    assert_eq!(own.soul, "corrected soul");
    assert!(plan
        .contexts()
        .iter()
        .filter(|context| context.agent_id != agent.id)
        .all(|context| context.soul != "corrected soul"));
}

#[tokio::test]
async fn isolated_connection_keeps_the_preparation_and_recovery_snapshot_available() {
    let driver = fixture().await;
    let catalog = driver.store.catalog().await.unwrap();
    let connection = &catalog.connections[0];
    sqlx::query("INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason,evidence_revision) VALUES(?,'Generation',?,'SecurityRejected',0)")
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&connection.id)
        .execute(&driver.store.resources().pool)
        .await
        .unwrap();
    let snapshot = driver.store.player_snapshot().await.unwrap();
    let public = serde_json::to_value(snapshot).unwrap();
    assert!(public["residentPreparation"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| {
            row["reason"] == "ResidentRecoveryRequired"
                && row["responseCheckProfileId"] == catalog.profiles[0].id
        }));
}

#[tokio::test]
async fn scene_switch_fences_old_registration_but_leaves_the_new_scene_writable() {
    let driver = fixture().await;
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let snapshot = driver.store.catalog().await.unwrap();
    let old = driver.operation_context();
    let original_place = snapshot.place.unwrap();
    let new_place = crate::catalog::PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        name: "別の場".into(),
        revision: 0,
        ..original_place
    };
    driver.store.save_place(new_place.clone()).await.unwrap();
    let world = snapshot.world.unwrap();
    let destination = crate::resident_transfer::DestinationGuard {
        world_id: world.id,
        world_revision: world.revision,
        place_id: new_place.id,
        place_revision: 1,
    };
    driver
        .select_observation_scope(&destination, &old)
        .await
        .unwrap();
    let mut agent = snapshot.agents[0].clone();
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    let command = uuid::Uuid::new_v4().to_string();
    let request = |operation_context| crate::resource_driver::RegistrationRequest {
        command_id: command.clone(),
        value: agent.clone(),
        assess_when_ready: false,
        assess_memory_traits: false,
        confirmation: None,
        operation_context,
    };
    assert!(matches!(
        driver.register_resident_scoped(request(old), false).await,
        Err(Error::GateClosed)
    ));
    let current = driver.operation_context();
    driver
        .register_resident_scoped(request(current), false)
        .await
        .unwrap();
    let placement: Option<String> =
        sqlx::query_scalar("SELECT place_id FROM resident_placements WHERE agent_id=?")
            .bind(&agent.id)
            .fetch_optional(&driver.store.resources().pool)
            .await
            .unwrap();
    assert_eq!(placement, None);
    driver
        .change_resident_membership(
            uuid::Uuid::new_v4(),
            &agent.id,
            1,
            &crate::generation2::MembershipChange::Place {
                destination: destination.clone(),
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    let placement: String =
        sqlx::query_scalar("SELECT place_id FROM resident_placements WHERE agent_id=?")
            .bind(&agent.id)
            .fetch_one(&driver.store.resources().pool)
            .await
            .unwrap();
    assert_eq!(placement, destination.place_id);
}

#[tokio::test]
async fn explicit_start_with_unassessed_residents_requires_preparing_them_first() {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let pool = &store.resources().pool;
    let mut agent = store.catalog().await.unwrap().agents.remove(0);
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    store.save_agent(agent.clone()).await.unwrap();
    store
        .resources()
        .register_resource_resident(
            "11111111-1111-4111-8111-111111111111",
            &agent.id,
            &agent.markdown,
        )
        .await
        .unwrap();
    sqlx::query("INSERT INTO memberships(agent_id,present,revision) VALUES(?,1,1) ON CONFLICT(agent_id) DO UPDATE SET present=1")
        .bind(&agent.id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resident_placements(agent_id,place_id) VALUES(?,?) ON CONFLICT(agent_id) DO UPDATE SET place_id=excluded.place_id")
        .bind(&agent.id)
        .bind("22222222-2222-4222-8222-222222222222")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM resident_memory_traits WHERE agent_id=?")
        .bind(&agent.id)
        .execute(pool)
        .await
        .unwrap();
    let driver = ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let context = driver.operation_context();
    driver
        .control_scoped(ResourceControl::Start, true, &context)
        .await
        .unwrap();
    let status = driver.status().await;
    assert!(status.run_intent && status.lifecycle == "Running");
    let progress = status
        .auto_evaluation
        .expect("pending evaluations are frozen on start");
    assert_eq!(
        progress.items.len(),
        2,
        "only the unassessed resident's two kinds are targeted"
    );
    assert!(progress.items.iter().all(|item| item.agent_id == agent.id));
    assert_eq!(
        progress.items[0].kind,
        auto_eval::AutoEvaluationKind::Stamina
    );
    assert_eq!(
        progress.items[1].kind,
        auto_eval::AutoEvaluationKind::MemoryTraits
    );
    assert_eq!(progress.completed, 0);
    assert_eq!(progress.current, Some(0));
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    let gate = Arc::new(PermitSignal::new());
    gate.activate();
    assert!(
        driver.start_fixture(gate.permit()).await.is_err(),
        "a second start is rejected while active"
    );
    let started = driver.status().await;
    assert_eq!(
        started.auto_evaluation.expect("progress kept").items.len(),
        2
    );
    assert_eq!(before, 1, "no dispatch was issued by the start itself");
}
#[tokio::test]
async fn an_exhausted_world_budget_keeps_start_in_dormant_without_preparing() {
    let (store, _, _) = crate::resource_binding::tests::assessed_fixture().await;
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES('dddddddd-dddd-4ddd-8ddd-dddddddddddd','11111111-1111-4111-8111-111111111111',0,NULL,'Manual','UTC',5000,5000,0,1)")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE world_token_settings SET current_period='dddddddd-dddd-4ddd-8ddd-dddddddddddd'",
    )
    .execute(pool)
    .await
    .unwrap();
    let mut agent = store.catalog().await.unwrap().agents.remove(0);
    agent.id = uuid::Uuid::new_v4().to_string();
    agent.revision = 0;
    store.save_agent(agent.clone()).await.unwrap();
    store
        .resources()
        .register_resource_resident(
            "11111111-1111-4111-8111-111111111111",
            &agent.id,
            &agent.markdown,
        )
        .await
        .unwrap();
    sqlx::query("INSERT INTO memberships(agent_id,present,revision) VALUES(?,1,1) ON CONFLICT(agent_id) DO UPDATE SET present=1")
        .bind(&agent.id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resident_placements(agent_id,place_id) VALUES(?,?) ON CONFLICT(agent_id) DO UPDATE SET place_id=excluded.place_id")
        .bind(&agent.id)
        .bind("22222222-2222-4222-8222-222222222222")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM resident_memory_traits WHERE agent_id=?")
        .bind(&agent.id)
        .execute(pool)
        .await
        .unwrap();
    let driver = ResourceDriver::new(Arc::new(store), Time(AtomicU64::new(0)), Random)
        .await
        .unwrap();
    driver.control(ResourceControl::Stop, false).await.unwrap();
    let context = driver.operation_context();
    driver
        .control_scoped(ResourceControl::Start, true, &context)
        .await
        .unwrap();
    let status = driver.status().await;
    assert_eq!(
        status.lifecycle, "Dormant",
        "an exhausted world budget stays dormant"
    );
    let progress = status
        .auto_evaluation
        .expect("frozen items are still recorded");
    assert_eq!(progress.items.len(), 2);
    let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&driver.store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        claims, 1,
        "no evaluation or turn was dispatched while dormant"
    );
}
