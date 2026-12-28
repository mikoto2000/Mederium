use super::Generation2Store;

#[tokio::test]
async fn fresh_g2_keeps_current_safety_tables_without_retired_monetary_schema() {
    let product = Generation2Store::memory().await.unwrap();
    let pool = &product.resources().pool;
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")
            .fetch_all(pool)
            .await
            .unwrap();
    for old in [
        "model_contract_versions",
        "model_contract_receipts",
        "budget_accounts",
        "executions",
        "reservations",
    ] {
        assert!(
            !tables.iter().any(|name| name == old),
            "retired table: {old}"
        );
    }
    for current in [
        "resource_token_model_versions",
        "resource_executions",
        "resource_usage_facts",
        "resource_account_receipts",
        "resource_dispatch_claims",
        "credential_states",
        "credential_operations",
        "connection_route_approvals",
        "memory_heads",
        "memory_frontiers",
        "memory_generation_receipts",
        "simulation_turns",
        "turn_recovery_receipts",
    ] {
        assert!(
            tables.iter().any(|name| name == current),
            "missing current table: {current}"
        );
    }
    let columns: Vec<String> =
        sqlx::query_scalar("SELECT name FROM pragma_table_info('memory_generation_receipts')")
            .fetch_all(pool)
            .await
            .unwrap();
    assert!(!columns.iter().any(|name| name == "max_money_per_step"));
    product
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    assert_eq!(product.catalog().await.unwrap().agents.len(), 3);
    assert_eq!(product.lifecycle().await.unwrap(), "Paused");
    product.close().await;
}

async fn fingerprint(product: &Generation2Store) -> String {
    let mut tx = product.resources().pool.begin().await.unwrap();
    let scene = super::scene::load_in(&mut tx).await.unwrap();
    tx.rollback().await.unwrap();
    scene.static_fingerprint
}

#[tokio::test]
async fn current_token_contract_revisions_still_invalidate_the_frozen_scene() {
    use crate::{
        catalog::{ConnectionDto, ProfileDto},
        resource_ledger::WorldConfiguration,
        resource_model::TokenModelSetting,
    };
    use mederium_domain::resources::world::{Cycle, Policy};
    let product = Generation2Store::memory().await.unwrap();
    product
        .register_samples(crate::catalog::sample_draft())
        .await
        .unwrap();
    let world = product.catalog().await.unwrap().world.unwrap().id;
    product
        .resources()
        .configure(
            "11111111-1111-4111-8111-111111111111",
            &world,
            0,
            WorldConfiguration {
                policy: Policy::Uncapped,
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let connection = "55555555-5555-4555-8555-555555555555";
    let profile = "66666666-6666-4666-8666-666666666666";
    product
        .save_connection(ConnectionDto {
            id: connection.into(),
            name: "offline".into(),
            url: "https://api.openai.com/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    product
        .save_profile(ProfileDto {
            id: profile.into(),
            connection_id: connection.into(),
            model_id: "fixture-2026-01-01".into(),
            context_limit: 4096,
            max_output: 512,
            count_towards_world_budget: true,
            verification: "Manual".into(),
            source: "offline fixture".into(),
            confirmed_at: "".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let mut setting = TokenModelSetting {
        profile_id: profile.into(),
        profile_revision: 1,
        connection_revision: 1,
        revision: 0,
        model_name: "offline first".into(),
        adapter: "OpenAIResponses".into(),
        input_method: "OpenAIExactInputTokens".into(),
        total_output_confirmed: true,
        evidence_source: "offline fixture".into(),
        reasoning: Default::default(),
    };
    // Owned offline assessment/ledger fixture, never C5 normal-turn evidence.
    use crate::resource_ledger::{
        CommunicationFact, NativeRequestFacts, PreparedResourceRequest, RequestIdentity,
        ResourceUsage, StaminaPreparation, TokenPurpose,
    };
    use mederium_domain::{
        budget::ClockReading,
        resources::usage::{
            BoundEvidence, NormalizedUsage, Report, ReportedUsage, ReservationBound,
        },
    };
    let agent = product.catalog().await.unwrap().agents.remove(0);
    let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: connection.into(),
        connection_name: "offline".into(),
        profile_id: profile.into(),
        model_id: "fixture-2026-01-01".into(),
        model_name: "offline".into(),
        connection_revision: 1,
        profile_revision: 1,
        count_towards_world_budget: true,
        contract_revision: 1,
        route_revision: 1,
        credential_revision: None,
        agent_revision: Some(1),
        memory_revision: None,
        prompt_version: "stamina-v1".into(),
        payload_sha256: "a".repeat(64),
        safety_sha256: "b".repeat(64),
    })
    .unwrap();
    let execution = "77777777-7777-4777-8777-777777777777";
    let request = PreparedResourceRequest::from_native_snapshot(
        execution,
        Some(&agent.id),
        None,
        TokenPurpose::Stamina,
        ReservationBound::new(0, 40, 4096, Some(BoundEvidence::VerifiedEnvelope)).unwrap(),
        identity.clone(),
    )
    .unwrap();
    let mut clock = product.resources().clock_session().await.unwrap();
    product
        .resources()
        .observe_clock(
            &mut clock,
            ClockReading {
                utc_ms: 1000,
                monotonic_ms: 0,
            },
        )
        .await
        .unwrap();
    let reserved = product
        .resources()
        .begin_stamina(
            StaminaPreparation::from_native_snapshot(&world, 1, 1, &agent.markdown, request)
                .unwrap(),
            &clock,
            1000,
        )
        .await
        .unwrap();
    product
        .resources()
        .record_send_intent(&reserved, &clock, 1000)
        .await
        .unwrap();
    let claim = product
        .resources()
        .claim_dispatch(&reserved, &identity, &clock, 1000)
        .await
        .unwrap();
    product
        .resources()
        .record_headers(&claim, 200)
        .await
        .unwrap();
    let usage = ResourceUsage::Normalized(
        NormalizedUsage::resolve(
            Report::Valid(ReportedUsage::new(Some(0), Some(0), None, None, Some(0)).unwrap()),
            None,
            None,
        )
        .unwrap(),
    );
    product
        .resources()
        .record_stamina_observation(
            &claim,
            CommunicationFact::Response,
            usage,
            Some(r#"{"staminaLevel":3,"reason":"offline fixture"}"#),
            &[],
        )
        .await
        .unwrap();
    product.resources().finish_stamina(execution).await.unwrap();
    product.resources().settle_world(execution).await.unwrap();
    product
        .accept_resource_change(
            "offline-member",
            crate::resource_management::ResourceChange::Member {
                agent_id: agent.id,
                present: true,
                revision: 1,
            },
            1,
            1,
        )
        .await
        .unwrap();
    product.apply_resource_management_boundary().await.unwrap();
    let claims_before: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
        .fetch_one(&product.resources().pool)
        .await
        .unwrap();
    let before = fingerprint(&product).await;
    product
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", setting.clone())
        .await
        .unwrap();
    let first = fingerprint(&product).await;
    assert_ne!(before, first);
    setting.revision = 1;
    setting.model_name = "offline second".into();
    product
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaab", setting.clone())
        .await
        .unwrap();
    let second = fingerprint(&product).await;
    assert_ne!(first, second);
    setting.revision = 0;
    setting.model_name = "offline first".into();
    product
        .save_token_model("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", setting)
        .await
        .unwrap();
    assert_eq!(fingerprint(&product).await, second);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(&product.resources().pool)
            .await
            .unwrap(),
        claims_before
    );
    product.close().await;
}

async fn install_historical_schema(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, through: usize) {
    use crate::resource_ledger::SCHEMAS;
    sqlx::query("CREATE TABLE resource_schema(generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT")
        .execute(&mut **tx).await.unwrap();
    for (index, sql) in SCHEMAS.iter().copied().take(through).enumerate() {
        let version = i64::try_from(index + 1).unwrap();
        sqlx::raw_sql(sql).execute(&mut **tx).await.unwrap();
        if version == 7 {
            sqlx::query("INSERT INTO resource_store_identity(singleton,id) VALUES(1,'11111111-1111-4111-8111-111111111111')")
                .execute(&mut **tx).await.unwrap();
        }
        sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
            .bind(version)
            .bind(sql)
            .execute(&mut **tx)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn execution_schema_upgrade_preserves_prior_dispatch_facts_and_foreign_keys() {
    use crate::resource_ledger::ResourceLedger;
    let path =
        std::env::temp_dir().join(format!("mederium-pre-postpaid-{}.db", uuid::Uuid::new_v4()));
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let old_pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let mut tx = old_pool.begin().await.unwrap();
    install_historical_schema(&mut tx, 28).await;
    let execution = "22222222-2222-4222-8222-222222222222";
    sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,scope,purpose,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,'ConnectionTest','ConnectionTest','{}',20,30,50,'VerifiedRemoteCount',1000)")
        .bind(execution).bind(execution).bind("33333333-3333-4333-8333-333333333333")
        .execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,1001)")
        .bind(execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims VALUES(?,1002)")
        .bind(execution)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    old_pool.close().await;

    let migrated = ResourceLedger::open(&path).await.unwrap();
    let facts: (i64, i64, i64) = sqlx::query_as(
        "SELECT reservation_total,recorded_ms,claimed_ms FROM resource_executions e JOIN resource_send_intents i ON i.execution_id=e.id JOIN resource_dispatch_claims d ON d.execution_id=e.id WHERE e.id=?",
    ).bind(execution).fetch_one(&migrated.pool).await.unwrap();
    assert_eq!(facts, (50, 1001, 1002));
    let keys_enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&migrated.pool)
        .await
        .unwrap();
    assert_eq!(keys_enabled, 1);
    assert!(
        sqlx::query("INSERT INTO resource_send_intents VALUES('unmatched',1003)")
            .execute(&migrated.pool)
            .await
            .is_err()
    );
    migrated.close().await;
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn opening_v70_upgrades_scene_queue_without_reassigning_old_publications() {
    use crate::resource_management::ResourceChange;
    let dir = tempfile::tempdir().unwrap();
    let db_dir = dir.path().join("generation-2");
    std::fs::create_dir(&db_dir).unwrap();
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(db_dir.join("mederium.db"))
        .create_if_missing(true)
        .foreign_keys(true);
    let old = sqlx::SqlitePool::connect_with(options).await.unwrap();
    let mut tx = old.begin().await.unwrap();
    install_historical_schema(&mut tx, 70).await;
    let world = "11111111-1111-4111-8111-111111111111";
    let place = "22222222-2222-4222-8222-222222222222";
    sqlx::query("INSERT INTO worlds VALUES(?,1,1,json_object('id',?,'revision',1,'name','World','markdown','WORLD','intervalSeconds',180))")
        .bind(world).bind(world).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO places VALUES(?,1,?,json_object('id',?,'revision',1,'worldId',?,'name','Garden','markdown','PLACE'))")
        .bind(place).bind(world).bind(place).bind(world).execute(&mut *tx).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO management_receipts VALUES('old-theme','old-theme'),('removed','removed');
         INSERT INTO publication_pending(sequence,command_id,kind,text)
         VALUES(4,'old-theme','ThemeIntroduced','Old theme'),(12,'removed','ThemeIntroduced','Removed');
         DELETE FROM publication_pending WHERE sequence=12;",
    ).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    old.close().await;

    let store = Generation2Store::open(dir.path()).await.unwrap();
    store
        .accept_resource_change(
            "first-scene",
            ResourceChange::Scene {
                world_id: world.into(),
                place_id: place.into(),
                text: "Mist".into(),
            },
            0,
            0,
        )
        .await
        .unwrap();
    store.apply_resource_management_boundary().await.unwrap();
    let pool = &store.resources().pool;
    let queued: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT q.sequence,q.kind,p.place_id FROM publication_pending q
         JOIN publication_places p USING(sequence) ORDER BY q.sequence",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(
        queued,
        [
            (4, "ThemeIntroduced".to_owned(), place.to_owned()),
            (13, "SceneIntroduced".to_owned(), place.to_owned()),
        ]
    );
    let version: i64 = sqlx::query_scalar("SELECT max(version) FROM resource_schema")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(version, crate::resource_ledger::SCHEMAS.len() as i64);
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(pool)
        .await
        .unwrap()
        .is_empty());
    assert!(store.player_snapshot().await.unwrap().timeline.is_empty());
    store.close().await;
}
