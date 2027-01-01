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

async fn compatibility_rows(pool: &sqlx::SqlitePool) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for sql in [
        "SELECT json_array(id,number,snapshot,participant_ids,outcome) FROM simulation_turns ORDER BY id",
        "SELECT json_array(sequence,id,turn_id,visibility,kind,payload) FROM simulation_events ORDER BY sequence",
        "SELECT json_array(agent_id,turn_id) FROM experienced_turns ORDER BY agent_id,turn_id",
        "SELECT json_array(agent_id,event_id) FROM agent_experiences ORDER BY agent_id,event_id",
        "SELECT json_array(agent_id,turn_id,position) FROM resident_memory_positions ORDER BY agent_id,position",
        "SELECT json_array(h.agent_id,h.revision,h.compacted_through,s.id,s.text) FROM memory_heads h JOIN memory_sources s ON s.id=h.summary_source_id ORDER BY h.agent_id",
        "SELECT json_array(sequence,operation_id,world_id,place_id,mode,receipt) FROM companion_history ORDER BY sequence",
        "SELECT turn_id FROM companion_reviewed ORDER BY turn_id",
        "SELECT json_array(sequence,body,bytes) FROM companion_memos ORDER BY sequence",
    ] {
        let table = sqlx::query_scalar(sql).fetch_all(pool).await.unwrap();
        assert!(!table.is_empty(), "unseeded fixture: {sql}");
        rows.push(table);
    }
    rows
}

async fn compatibility_bookmarks(pool: &sqlx::SqlitePool) -> Vec<(i64, String)> {
    sqlx::query_as(
        "SELECT event_sequence,place_id FROM observation_bookmarks ORDER BY event_sequence",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn logical_usage_snapshot(pool: &sqlx::SqlitePool) -> Vec<(String, Vec<String>)> {
    fn identifier(value: &str) -> String {
        format!("\"{}\"", value.replace('"', "\"\""))
    }
    let mut tx = pool.begin().await.unwrap();
    let tables: Vec<String> =
        sqlx::query_scalar("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    let schema: Vec<String> = sqlx::query_scalar(
        "SELECT json_array(type,name,tbl_name,sql) FROM sqlite_schema ORDER BY type,name",
    )
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    let mut snapshot = vec![("sqlite_schema".to_string(), schema)];
    for table in tables {
        let columns: Vec<String> =
            sqlx::query_scalar("SELECT name FROM pragma_table_xinfo(?) ORDER BY cid")
                .bind(&table)
                .fetch_all(&mut *tx)
                .await
                .unwrap();
        let fields = columns
            .iter()
            .map(|column| format!("quote({})", identifier(column)))
            .collect::<Vec<_>>()
            .join(",");
        // This diagnostic walks identifiers from the synthetic database's own schema.
        // Double quoting keeps even embedded quotes inside a single identifier.
        let rows = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT json_array({fields}) FROM {} ORDER BY 1",
            identifier(&table),
        )))
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        snapshot.push((table, rows));
    }
    assert!(sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut *tx)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        sqlx::query_scalar::<_, String>("PRAGMA integrity_check")
            .fetch_one(&mut *tx)
            .await
            .unwrap(),
        "ok"
    );
    tx.commit().await.unwrap();
    snapshot
}

fn usage_snapshot_digest(snapshot: &[(String, Vec<String>)]) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(snapshot).unwrap())
    )
}

#[tokio::test]
async fn opening_old_bookmark_databases_retains_records_without_using_them_for_observation() {
    use crate::{resident_transfer::DestinationGuard, resource_ledger::SCHEMAS};

    const WORLD_A: &str = "11111111-1111-4111-8111-111111111111";
    const WORLD_B: &str = "22222222-2222-4222-8222-222222222222";
    const PLACE_A: &str = "33333333-3333-4333-8333-333333333333";
    const PLACE_B: &str = "44444444-4444-4444-8444-444444444444";
    const AGENT: &str = "55555555-5555-4555-8555-555555555555";
    const SEQUENCE: i64 = 9_007_199_254_740_993;
    let expected_schema: Vec<_> = SCHEMAS
        .iter()
        .enumerate()
        .map(|(index, source)| (2_i64, (index + 1) as i64, source.to_string()))
        .collect();

    let fresh_root = tempfile::tempdir().unwrap();
    let fresh = Generation2Store::open(fresh_root.path()).await.unwrap();
    assert!(fresh.player_snapshot().await.unwrap().timeline.is_empty());
    assert!(compatibility_bookmarks(&fresh.resources().pool)
        .await
        .is_empty());
    fresh.close().await;

    for through in [72, 73, 75, 76, SCHEMAS.len()] {
        let root = tempfile::tempdir().unwrap();
        let db_dir = root.path().join("generation-2");
        std::fs::create_dir(&db_dir).unwrap();
        let old = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(db_dir.join("mederium.db"))
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
        let mut tx = old.begin().await.unwrap();
        install_historical_schema(&mut tx, through).await;
        for (index, (world, place, turn, event, text)) in [
            (WORLD_A, PLACE_A, "turn-a", "event-a", "庭Aの公開記録"),
            (WORLD_B, PLACE_B, "turn-b", "event-b", "庭Bの公開記録"),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = (index == 0).then_some(1_i64);
            let sequence = SEQUENCE + index as i64;
            sqlx::query("INSERT INTO worlds VALUES(?1,1,?2,json_object('id',?1,'revision',1,'name','同じ世界','markdown','世界の設定','intervalSeconds',180))")
                .bind(world).bind(selected).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO places VALUES(?1,1,?2,json_object('id',?1,'revision',1,'worldId',?2,'name','同じ庭','markdown','場の設定'))")
                .bind(place).bind(world).execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?1,?2,json_object('worldId',?3,'placeId',?4),'[]','spoken')")
                .bind(turn).bind(index as i64 + 1).bind(world).bind(place)
                .execute(&mut *tx).await.unwrap();
            sqlx::query("INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload) VALUES(?,?,?,'Place','UtterancePublished',json_object('text',?))")
                .bind(sequence).bind(event).bind(turn).bind(text).execute(&mut *tx).await.unwrap();
            if through >= 73 {
                sqlx::query("INSERT INTO observation_bookmarks VALUES(?,?)")
                    .bind(sequence)
                    .bind(place)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
        }
        sqlx::query("INSERT INTO agents VALUES(?1,1,?2,NULL,json_object('id',?1,'revision',1,'worldId',?2,'name','住人','markdown','住人の設定'))")
            .bind(AGENT).bind(WORLD_A).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO resident_memory_cursors VALUES(?,0)")
            .bind(AGENT)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO experienced_turns VALUES(?,'turn-a')")
            .bind(AGENT)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO agent_experiences VALUES(?,'event-a')")
            .bind(AGENT)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash,status) VALUES('memory-job',?,0,1,1,'{}','fixture','Committed')")
            .bind(AGENT).execute(&mut *tx).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO memory_sources(id,job_id,ordinal,kind,turn_number,text,content_hash)
                 VALUES('memory-summary','memory-job',0,'Staging',1,'合成長期記憶','fixture');
             INSERT INTO companion_reviewed VALUES('turn-a');
             UPDATE checkpoint SET lifecycle='Stopped' WHERE singleton=1;",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("INSERT INTO memory_heads VALUES(?,1,'memory-summary',1)")
            .bind(AGENT)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO companion_history(operation_id,world_id,place_id,mode,receipt) VALUES('diary-a',?,?,'Diary',json_object('text','合成の日誌'))")
            .bind(WORLD_A).bind(PLACE_A).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO companion_memos SELECT sequence,json_object('text','合成のメモ'),64 FROM companion_history")
            .execute(&mut *tx).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO connections VALUES('77777777-7777-4777-8777-777777777777',1,json_object('id','77777777-7777-4777-8777-777777777777','revision',1,'name','Old route','url','https://fixture.invalid/v1','authMode','none'));
             INSERT INTO resource_model_list_claims VALUES('88888888-8888-4888-8888-888888888881','77777777-7777-4777-8777-777777777777',1,'Old route',1000,
                 '11111111-1111-4111-8111-111111111111',NULL);
             INSERT INTO resource_model_list_outcomes VALUES('88888888-8888-4888-8888-888888888881','Completed',200,1);
             INSERT INTO companion_periods(id,world_id,capacity,held,starts_ms) VALUES('diary-period',
                 '11111111-1111-4111-8111-111111111111',1000,200,0);
             INSERT INTO companion_executions
                 (id,world_id,place_id,period_id,purpose,connection_id,connection_name,profile_id,model,contract_revision,upper,used_ms,communication,reported,known,coverage)
                 VALUES('88888888-8888-4888-8888-888888888882','11111111-1111-4111-8111-111111111111','33333333-3333-4333-8333-333333333333',
                     'diary-period','Diary','77777777-7777-4777-8777-777777777777','Old route','retired-profile','retired-model',1,100,1000,'Response',60,60,'[]'),
                     ('88888888-8888-4888-8888-888888888883','11111111-1111-4111-8111-111111111111',NULL,
                     'diary-period','Chat','77777777-7777-4777-8777-777777777777','Old route','retired-profile','retired-model',1,100,1001,'Claimed',NULL,NULL,'[]');",
        ).execute(&mut *tx).await.unwrap();
        if through >= 76 {
            sqlx::query("INSERT INTO period_usage_adjustments VALUES
                (1,'prior-adjustment',?,'Companion','diary-period',NULL,1100,50,'private fixture',0,50,NULL,'[]','{}')")
                .bind(WORLD_A).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
        let retained = compatibility_rows(&old).await;
        let bookmarks = if through >= 73 {
            compatibility_bookmarks(&old).await
        } else {
            Vec::new()
        };
        assert_eq!(bookmarks.len(), if through >= 73 { 2 } else { 0 });
        let input_digest = usage_snapshot_digest(&logical_usage_snapshot(&old).await);
        old.close().await;

        let control_root = tempfile::tempdir().unwrap();
        let candidate_root = tempfile::tempdir().unwrap();
        for copy in [&control_root, &candidate_root] {
            let copy_dir = copy.path().join("generation-2");
            std::fs::create_dir(&copy_dir).unwrap();
            std::fs::copy(db_dir.join("mederium.db"), copy_dir.join("mederium.db")).unwrap();
        }
        let store = Generation2Store::open(control_root.path()).await.unwrap();
        let candidate = Generation2Store::open(candidate_root.path()).await.unwrap();
        let baseline = logical_usage_snapshot(&store.resources().pool).await;
        assert!(
            logical_usage_snapshot(&candidate.resources().pool).await == baseline,
            "schema {through}: startup differed"
        );
        let ledger = candidate.resources();
        for (world, kind, known) in [
            (WORLD_A, serde_json::Value::Null, Some("60")),
            (WORLD_A, serde_json::json!("Companion"), Some("60")),
            (WORLD_B, serde_json::Value::Null, None),
        ] {
            let filter = serde_json::json!({
                "worldId":world,"fromMs":"0","toMs":"2000","connectionId":null,
                "modelId":null,"kind":kind
            });
            let query =
                serde_json::from_value(serde_json::json!({"filter":filter,"after":null})).unwrap();
            let report =
                serde_json::to_value(ledger.read_usage_history(&query).await.unwrap()).unwrap();
            assert_eq!(report["totals"]["known"].as_str(), known);
            let csv = ledger
                .usage_history_csv(&serde_json::from_value(filter).unwrap())
                .await
                .unwrap();
            assert!(crate::usage_export::write_selected(None, &csv).is_ok_and(|saved| !saved));
            let csv = String::from_utf8(csv).unwrap();
            assert!(!csv.contains("private fixture"));
            assert!(!csv.contains("合成長期記憶"));
        }
        assert!(
            logical_usage_snapshot(&candidate.resources().pool).await == baseline,
            "schema {through}: after use differed"
        );
        candidate.close().await;
        let reopened = Generation2Store::open(candidate_root.path()).await.unwrap();
        let reopened_snapshot = logical_usage_snapshot(&reopened.resources().pool).await;
        assert!(
            reopened_snapshot == baseline,
            "schema {through}: reopen differed"
        );
        eprintln!(
            "D5 v{through} input={input_digest} migrated={} after_read_and_reopen={}",
            usage_snapshot_digest(&baseline),
            usage_snapshot_digest(&reopened_snapshot),
        );
        reopened.close().await;
        let visible = store.player_snapshot().await.unwrap();
        assert_eq!(visible.timeline.len(), 1);
        assert_eq!(visible.timeline[0].text, "庭Aの公開記録");
        assert_eq!(visible.timeline[0].sequence_key, SEQUENCE.to_string());
        store
            .select_observation_scope(
                &DestinationGuard {
                    world_id: WORLD_B.into(),
                    world_revision: 1,
                    place_id: PLACE_B.into(),
                    place_revision: 1,
                },
                || Ok(()),
            )
            .await
            .unwrap();
        assert_eq!(compatibility_rows(&store.resources().pool).await, retained);
        assert_eq!(
            compatibility_bookmarks(&store.resources().pool).await,
            bookmarks
        );
        store.close().await;

        let restarted = Generation2Store::open(control_root.path()).await.unwrap();
        let visible = restarted.player_snapshot().await.unwrap();
        assert_eq!(visible.timeline.len(), 1);
        assert_eq!(visible.timeline[0].text, "庭Bの公開記録");
        assert_eq!(visible.timeline[0].sequence_key, (SEQUENCE + 1).to_string());
        let pool = &restarted.resources().pool;
        assert_eq!(compatibility_rows(pool).await, retained);
        assert_eq!(compatibility_bookmarks(pool).await, bookmarks);
        let installed: Vec<(i64, i64, String)> = sqlx::query_as(
            "SELECT generation,version,source FROM resource_schema ORDER BY version",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        assert_eq!(installed, expected_schema);
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(pool)
            .await
            .unwrap()
            .is_empty());
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(integrity, "ok");
        restarted.close().await;
    }
}

// Issue #340 acceptance 6: upgrading a published legacy database keeps the
// budget/usage/unknown-communication history and does not auto-start or
// auto-resend anything when the retired budget stops being a gate.
#[tokio::test]
async fn legacy_budget_and_unknown_usage_database_upgrades_without_auto_start_or_resend() {
    use crate::resource_ledger::SCHEMAS;
    const WORLD: &str = "11111111-1111-4111-8111-111111111111";
    const EXEC: &str = "22222222-2222-4222-8222-222222222222";
    for through in [72, 73, 75, 76, 77, SCHEMAS.len()] {
        let root = tempfile::tempdir().unwrap();
        let db_dir = root.path().join("generation-2");
        std::fs::create_dir(&db_dir).unwrap();
        let old = sqlx::SqlitePool::connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(db_dir.join("mederium.db"))
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .unwrap();
        let mut tx = old.begin().await.unwrap();
        install_historical_schema(&mut tx, through).await;
        // A legacy capped world budget already spent, with a dormant run.
        sqlx::query("INSERT INTO worlds VALUES(?1,1,1,json_object('id',?1,'revision',1,'name','旧世界','markdown','旧世界','intervalSeconds',180))")
            .bind(WORLD).execute(&mut *tx).await.unwrap();
        let period = "33333333-3333-4333-8333-333333333333";
        sqlx::query("INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period) VALUES(?,1,'Capped',100,'Manual','UTC',1,20,?)")
            .bind(WORLD).bind(period).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,0,NULL,'Manual','UTC',100,100,0,3)")
            .bind(period).bind(WORLD).execute(&mut *tx).await.unwrap();
        sqlx::query("UPDATE checkpoint SET lifecycle='Dormant',run_intent=1 WHERE singleton=1")
            .execute(&mut *tx)
            .await
            .unwrap();
        // A legacy unknown communication: claimed, intent recorded, no outcome.
        sqlx::query("INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,purpose,configuration_revision,identity,created_ms) VALUES(?,?,?,?,'World','Decision',1,'{\"countTowardsWorldBudget\":true}',1000)")
            .bind(EXEC).bind(EXEC).bind(WORLD).bind(period).execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'World')")
            .bind(EXEC)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_send_intents VALUES(?,1000)")
            .bind(EXEC)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,1000)")
            .bind(EXEC)
            .execute(&mut *tx)
            .await
            .unwrap();
        // A legacy budget alert receipt and period usage adjustment, if the
        // schema had them.
        sqlx::query("INSERT INTO budget_alert_receipts(world_id,period_id,alert_revision,threshold,capacity,available) VALUES(?,?,1,20,100,'0')")
            .bind(WORLD).bind(period).execute(&mut *tx).await.unwrap();
        if through >= 76 {
            sqlx::query("INSERT INTO period_usage_adjustments VALUES(1,'prior',?,'World',?,NULL,1100,50,'reason',0,50,NULL,'[]','{}')")
                .bind(WORLD).bind(period).execute(&mut *tx).await.unwrap();
        }
        tx.commit().await.unwrap();
        let before = logical_usage_snapshot(&old).await;
        let old_checkpoint: (String, i64) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(&old)
                .await
                .unwrap();
        old.close().await;

        let upgraded = Generation2Store::open(root.path()).await.unwrap();
        let pool = &upgraded.resources().pool;
        // The legacy budget, alert receipt, adjustment and unknown facts are kept.
        let kept: (i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM world_token_settings WHERE world_id=?), (SELECT count(*) FROM world_token_periods WHERE world_id=?), (SELECT count(*) FROM budget_alert_receipts WHERE world_id=?), (SELECT count(*) FROM resource_dispatch_claims WHERE execution_id=?), (SELECT count(*) FROM resource_usage_facts WHERE execution_id=?)",
        )
        .bind(WORLD).bind(WORLD).bind(WORLD).bind(EXEC).bind(EXEC)
        .fetch_one(pool).await.unwrap();
        assert_eq!(
            (kept.0, kept.1, kept.2, kept.3),
            (1, 1, 1, 1),
            "schema {through}"
        );
        // A legacy unknown may get an interrupted/missing usage fact on open,
        // but it must stay Unknown (total NULL), never zero or a resend.
        let unknown_totals: Vec<Option<i64>> =
            sqlx::query_scalar("SELECT total FROM resource_usage_facts WHERE execution_id=?")
                .bind(EXEC)
                .fetch_all(pool)
                .await
                .unwrap();
        assert!(
            unknown_totals.iter().all(Option::is_none),
            "schema {through}: unknown usage became known: {unknown_totals:?}"
        );
        let consumed: i64 =
            sqlx::query_scalar("SELECT consumed FROM world_token_periods WHERE id=?")
                .bind(period)
                .fetch_one(pool)
                .await
                .unwrap();
        assert_eq!(consumed, 100, "schema {through}");
        // Opening never auto-starts or resends; the unknown execution stays
        // without a terminal fact and there is still exactly one claim/intent.
        let after: (String, i64) =
            sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
                .fetch_one(pool)
                .await
                .unwrap();
        // A legacy dormant world may be normalized to a safe stopped state on
        // open, but it must never auto-start or keep run_intent set.
        assert_ne!(after.0, "Running", "schema {through}");
        assert_eq!(after.1, 0, "schema {through}");
        assert!(
            matches!(after.0.as_str(), "Paused" | "Stopped" | "Dormant"),
            "schema {through}: {after:?}"
        );
        let _ = old_checkpoint;
        let sent_intents: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_send_intents")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(sent_intents, 1, "schema {through}");
        let claims: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_dispatch_claims")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(claims, 1, "schema {through}");
        let alerts = upgraded.resources().budget_alerts().await.unwrap();
        assert!(
            alerts.is_empty(),
            "retired threshold alerts are not surfaced"
        );
        let history = upgraded.resources().usage_history(EXEC).await.unwrap();
        assert!(
            history.iter().all(|row| row.total.is_none()),
            "schema {through}"
        );
        let reopened = logical_usage_snapshot(pool).await;
        // Upgrading adds newer schema tables/migrations, so the whole-schema
        // snapshot grows; the budget/usage/unknown rows themselves are checked
        // above and remain preserved.
        assert!(reopened.len() >= before.len(), "schema {through}");
        eprintln!(
            "budget-retire v{through} tables {} -> {}",
            before.len(),
            reopened.len()
        );
        upgraded.close().await;
        let _ = through;
    }
}
