use mederium_desktop::resource_player::EnergyGauge;
use mederium_domain::resources::energy::{Energy, StaminaLevel};
use serde_json::json;

#[test]
fn observer_gauge_exposes_only_visual_ratio_and_qualitative_label() {
    let small = Energy::restore(StaminaLevel::new(1).unwrap(), 45_000, 15_000).unwrap();
    let large = Energy::restore(StaminaLevel::new(5).unwrap(), 105_000, 35_000).unwrap();
    let expected = json!({"ratio": 0.5, "label": "普段どおり"});
    assert_eq!(
        serde_json::to_value(EnergyGauge::new(Some(small))).unwrap(),
        expected
    );
    assert_eq!(
        serde_json::to_value(EnergyGauge::new(Some(large))).unwrap(),
        expected
    );
    assert_eq!(
        serde_json::to_value(EnergyGauge::new(None)).unwrap(),
        json!({"ratio": null, "label": "準備待ち"})
    );
    let overrun = Energy::restore(StaminaLevel::new(3).unwrap(), i64::MIN, 549).unwrap();
    assert_eq!(
        serde_json::to_value(EnergyGauge::new(Some(overrun))).unwrap(),
        json!({"ratio": 0.0, "label": "かなり疲れている"})
    );
}

#[tokio::test]
async fn observer_snapshot_keeps_private_events_and_retired_financial_fields_out() {
    use mederium_desktop::{catalog::sample_draft, generation2::Generation2Store};
    let dir = std::env::temp_dir().join(format!("mederium-player-{}", uuid::Uuid::new_v4()));
    let store = Generation2Store::open(&dir).await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(dir.join("generation-2/mederium.db"))
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('turn',1,'{}','[]','silent')").execute(&pool).await.unwrap();
    for (id, visibility, kind, payload) in [
        (
            "private",
            "Self",
            "Decision",
            json!({"text":"PRIVATE_DECISION_REASON", "reason":"PRIVATE_REASON"}),
        ),
        (
            "future",
            "Place",
            "UnknownFuturePrivateKind",
            json!({"text":"PRIVATE_FUTURE"}),
        ),
        (
            "public",
            "Place",
            "UtterancePublished",
            json!({"text":"public words", "speaker":"Alice", "reason":"PRIVATE_EXTRA_FIELD"}),
        ),
        (
            "silence",
            "Place",
            "SilenceRecorded",
            json!({"text":"PRIVATE_SILENCE_PAYLOAD","reason":"PRIVATE_REASON","speaker":"PRIVATE_SILENCE_SPEAKER"}),
        ),
    ] {
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,'turn',?,?,?)")
            .bind(id).bind(visibility).bind(kind).bind(payload.to_string()).execute(&pool).await.unwrap();
    }
    sqlx::query("INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES('failed-turn',2,'{}','[]','failed')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES('invalid-silence','failed-turn','Place','SilenceRecorded',?)").bind(json!({"text":"PRIVATE_FAILED_TURN"}).to_string()).execute(&pool).await.unwrap();
    let value = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(value["residents"].as_array().unwrap().len(), 3);
    for resident in value["residents"].as_array().unwrap() {
        assert_eq!(resident["canAssess"], true);
        assert_eq!(resident["assessmentExecutionId"], serde_json::Value::Null);
    }
    assert_eq!(
        value["residents"][0]["gauge"],
        json!({"ratio":null,"label":"準備待ち"})
    );
    assert_eq!(value["timeline"].as_array().unwrap().len(), 2);
    assert_eq!(value["accountingExecutions"], json!([]));
    assert_eq!(value["memoryNotices"], json!([]));
    assert_eq!(value["credentialStates"], json!([]));
    assert_eq!(value["timeline"][0]["text"], "public words");
    assert_eq!(value["timeline"][1]["text"], "場は静かだった。");
    assert!(value["timeline"][1]["speaker"].is_null());
    assert!(value["timeline"][1]["speakerId"].is_null());
    let text = value.to_string();
    for forbidden in [
        "PRIVATE_",
        "staminaLevel",
        "activityKind",
        "billingClass",
        "consumedMoney",
        "heldRequests",
        "memorySummary",
        "capacity",
        "reason",
    ] {
        assert!(!text.contains(forbidden), "public DTO leaked {forbidden}");
    }
    let page = store
        .observation_history(
            value["catalog"]["world"]["id"].as_str().unwrap(),
            value["catalog"]["place"]["id"].as_str().unwrap(),
            &i64::MAX.to_string(),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(page.events).unwrap(),
        value["timeline"]
    );
    let lifecycle: (String, i64) =
        sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(lifecycle, ("Stopped".into(), 0));
    let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(executions, 0);
    pool.close().await;
    store.close().await;
    for name in ["mederium.db", "mederium.lock"] {
        std::fs::remove_file(dir.join("generation-2").join(name)).unwrap();
    }
    std::fs::remove_dir(dir.join("generation-2")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[tokio::test]
async fn public_editing_projection_separates_accepted_values_and_strips_retired_profile_fields() {
    use mederium_desktop::{
        catalog::{sample_draft, ConnectionDto, ProfileDto},
        generation2::Generation2Store,
        resource_management::ResourceChange,
        resource_player::PlayerChange,
    };
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let mut world = store.catalog().await.unwrap().world.unwrap();
    let original = world.name.clone();
    world.name = "accepted name".into();
    store
        .accept_resource_change(
            &uuid::Uuid::new_v4().to_string(),
            ResourceChange::World(world.clone()),
            1,
            1,
        )
        .await
        .unwrap();
    let connection = uuid::Uuid::new_v4().to_string();
    let profile = uuid::Uuid::new_v4().to_string();
    store
        .save_connection(ConnectionDto {
            id: connection.clone(),
            name: "connection".into(),
            url: "https://api.openai.com/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    let mut native = ProfileDto {
        id: profile.clone(),
        connection_id: connection,
        model_id: "fixture-2026-01-01".into(),
        context_limit: 4096,
        max_output: 512,
        count_towards_world_budget: true,
        verification: "Manual".into(),
        source: "original source".into(),
        confirmed_at: "".into(),
        revision: 0,
    };
    store.save_profile(native.clone()).await.unwrap();
    native.revision = 1;
    native.source = "accepted source".into();
    store
        .accept_resource_change(
            &uuid::Uuid::new_v4().to_string(),
            ResourceChange::Profile(native),
            1,
            1,
        )
        .await
        .unwrap();
    let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(view["catalog"]["world"]["name"], original);
    assert_eq!(view["editingCatalog"]["world"]["name"], "accepted name");
    assert_eq!(view["editingCatalog"]["world"]["revision"], 2);
    assert_eq!(view["catalog"]["profiles"][0]["source"], "original source");
    assert_eq!(
        view["editingCatalog"]["profiles"][0]["source"],
        "accepted source"
    );
    assert_eq!(view["pending"].as_array().unwrap().len(), 2);
    assert_eq!(
        view["credentialStates"][0]["connectionId"],
        view["catalog"]["connections"][0]["id"]
    );
    assert_eq!(view["credentialStates"][0]["metadata"]["state"], "Empty");
    assert!(!view.to_string().contains("billingClass"));
    assert!(
        serde_json::from_value::<PlayerChange>(json!({"kind":"MoneyPolicy","value":{}})).is_err()
    );
    let mut rejected = view["editingCatalog"]["profiles"][0].clone();
    rejected["billingClass"] = json!("Paid");
    assert!(
        serde_json::from_value::<PlayerChange>(json!({"kind":"Profile","value":rejected})).is_err()
    );
    let accepted =
        serde_json::from_value::<PlayerChange>(json!({"kind":"World","value":world})).unwrap();
    let _: ResourceChange = accepted.into();
    assert_eq!(store.lifecycle().await.unwrap(), "Paused");
    store.close().await;
}

#[tokio::test]
async fn observer_limits_latest_history_after_filtering_private_events() {
    use mederium_desktop::{catalog::sample_draft, generation2::Generation2Store};
    let dir = std::env::temp_dir().join(format!("mederium-observation-{}", uuid::Uuid::new_v4()));
    let store = Generation2Store::open(&dir).await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(dir.join("generation-2/mederium.db"))
                .foreign_keys(true),
        )
        .await
        .unwrap();
    let empty = store.player_snapshot().await.unwrap();
    assert!(empty.timeline.is_empty());
    assert!(!empty.timeline_has_older);
    let world_id = &empty.catalog.world.as_ref().unwrap().id;
    let place_id = &empty.catalog.place.as_ref().unwrap().id;
    const BASE: i64 = 9_007_199_254_740_993;
    let key = |i: i64| (BASE + i * 3).to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
         VALUES('log',1,'{}','[]','silent')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<201)
         INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
         SELECT ?+i*3, 'visible-'||i, 'log', 'Place',
                CASE i%3 WHEN 0 THEN 'AgentJoined'
                         WHEN 1 THEN 'ThemeIntroduced' ELSE 'AgentLeft' END,
                json_object('text','theme-'||i,'extra','PRIVATE_FIELD')
         FROM n",
    )
    .bind(BASE)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
         SELECT sequence+1, 'hidden-'||id, 'log',
                CASE sequence%4 WHEN 0 THEN 'Management'
                                WHEN 1 THEN 'Self' ELSE 'Place' END,
                CASE sequence%4 WHEN 0 THEN 'ThemeIntroduced'
                                WHEN 1 THEN 'ThemeIntroduced' ELSE 'FutureKind' END,
                json_object('text','PRIVATE_EVENT') FROM simulation_events",
    )
    .execute(&pool)
    .await
    .unwrap();

    let view = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(view["timeline"].as_array().unwrap().len(), 50);
    assert_eq!(view["timeline"][0]["text"], "theme-152");
    assert_eq!(view["timeline"][49]["text"], "theme-201");
    assert_eq!(view["timelineHasOlder"], true);
    assert!(!view.to_string().contains("PRIVATE_"));

    assert_eq!(view["timeline"][0]["sequenceKey"], key(152));

    for (upper, size, has_older) in [(1, 0, false), (51, 50, false), (52, 50, true)] {
        let page = store
            .observation_history(world_id, place_id, &key(upper))
            .await
            .unwrap();
        assert_eq!(page.events.len(), size);
        assert_eq!(page.has_older, has_older);
        if let Some(last) = page.events.last() {
            assert_eq!(last.sequence_key, key(upper - 1));
        }
    }
    for invalid in ["0", "-1", "01", "+1", " 1", "1.0", "9223372036854775808"] {
        assert!(matches!(
            store.observation_history(world_id, place_id, invalid).await,
            Err(mederium_domain::Error::InvalidInput)
        ));
    }
    for (world, place) in [
        (world_id.as_str(), "foreign-place"),
        ("old-world", place_id.as_str()),
    ] {
        assert!(matches!(
            store.observation_history(world, place, &key(152)).await,
            Err(mederium_domain::Error::Conflict)
        ));
    }

    // Search can reach records outside the current 50 and uses exact event keys.
    use mederium_desktop::resource_player::{
        ObservationHistoryDestination, ObservationSearchCriteria,
    };
    let criteria = || ObservationSearchCriteria {
        keyword: Some("theme-".into()),
        agent_id: None,
        first_turn: Some("1".into()),
        last_turn: Some("1".into()),
    };
    let first = store
        .search_observation_history(world_id, place_id, Some(criteria()), None)
        .await
        .unwrap();
    assert_eq!(first.events.len(), 50);
    assert!(first.has_older);
    assert_eq!(first.events[0].sequence_key, key(201));
    let next = store
        .search_observation_history(
            world_id,
            place_id,
            Some(criteria()),
            Some(&first.events[49].sequence_key),
        )
        .await
        .unwrap();
    assert_eq!(next.events.len(), 50);
    assert_eq!(next.events[0].sequence_key, key(151));

    let destination = |sequence_key: String| ObservationHistoryDestination {
        world_id: world_id.clone(),
        place_id: place_id.clone(),
        sequence_key,
    };
    let context = store
        .observation_context(destination(key(40)))
        .await
        .unwrap();
    assert_eq!(context.events.len(), 51);
    assert!(context.has_older);
    assert_eq!(context.events[0].sequence_key, key(15));
    assert_eq!(context.events[25].sequence_key, key(40));
    assert_eq!(context.events[50].sequence_key, key(65));
    assert!(!serde_json::to_string(&context)
        .unwrap()
        .contains("PRIVATE_"));

    let hidden_key = (BASE + 40 * 3 + 1).to_string();
    assert!(matches!(
        store
            .observation_context(destination(hidden_key.clone()))
            .await,
        Err(mederium_domain::Error::Conflict)
    ));
    assert!(matches!(
        store
            .search_observation_history(world_id, place_id, Some(criteria()), Some(&hidden_key))
            .await,
        Err(mederium_domain::Error::Conflict)
    ));

    // A new event after the initial snapshot cannot enter the fixed old range.
    sqlx::query(
        "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
         VALUES(?,'appended','log','Place','UtterancePublished',json_object('text','new'))",
    )
    .bind(BASE + 202 * 3)
    .execute(&pool)
    .await
    .unwrap();
    let version_before: i64 = sqlx::query_scalar("PRAGMA data_version")
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut windows = vec![view["timeline"].as_array().unwrap().clone()];
    let mut cursor = key(152);
    loop {
        let page = store
            .observation_history(world_id, place_id, &cursor)
            .await
            .unwrap();
        assert!(!serde_json::to_string(&page).unwrap().contains("PRIVATE_"));
        cursor = page.events.first().unwrap().sequence_key.clone();
        windows.push(
            serde_json::to_value(&page.events)
                .unwrap()
                .as_array()
                .unwrap()
                .clone(),
        );
        if !page.has_older {
            break;
        }
    }
    let actual = windows
        .into_iter()
        .rev()
        .flatten()
        .map(|row| row["sequenceKey"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(actual, (1..=201).map(key).collect::<Vec<_>>());

    sqlx::query(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<25)
         INSERT INTO management_receipts(id,fingerprint) SELECT 'receipt-'||i,'test' FROM n",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO publication_pending(command_id,kind,text)
         SELECT id,'ThemeIntroduced','notice-'||substr(id,9)
         FROM management_receipts ORDER BY CAST(substr(id,9) AS INTEGER)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let latest = store.player_snapshot().await.unwrap();
    assert_eq!(latest.timeline.last().unwrap().text, "new");
    assert_eq!(latest.themes.len(), 20);
    assert!(latest.themes_omitted);
    assert_eq!(latest.themes.first().unwrap().text, "notice-6");
    assert_eq!(latest.themes.last().unwrap().text, "notice-25");
    let version_after: i64 = sqlx::query_scalar("PRAGMA data_version")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        version_after, version_before,
        "observer reads never wrote to the store"
    );
    let executions: i64 = sqlx::query_scalar("SELECT count(*) FROM resource_executions")
        .fetch_one(&pool)
        .await
        .unwrap();
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM publication_pending")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((executions, receipts), (0, 25));
    pool.close().await;
    store.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn observation_bookmarks_keep_exact_public_references_after_reopen() {
    use mederium_desktop::{
        catalog::{sample_draft, ConnectionDto, ProfileDto},
        generation2::Generation2Store,
        resource_player::ObservationHistoryDestination,
    };
    use mederium_domain::Error;
    let dir = std::env::temp_dir().join(format!("mederium-bookmarks-{}", uuid::Uuid::new_v4()));
    let store = Generation2Store::open(&dir).await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let selected = store.player_snapshot().await.unwrap().catalog;
    let world = selected.world.unwrap();
    let place = selected.place.unwrap();
    let other = mederium_desktop::catalog::PlaceDto {
        id: uuid::Uuid::new_v4().to_string(),
        revision: 0,
        ..place.clone()
    };
    store.save_place(other.clone()).await.unwrap();
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(dir.join("generation-2/mederium.db"))
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
         VALUES('public',1,json_object('worldId',?1,'placeId',?2),'[]','spoken'),
               ('foreign',2,json_object('worldId',?1,'placeId',?3),'[]','silent'),
               ('pending',3,json_object('worldId',?1,'placeId',?2),'[]',NULL),
               ('failed',4,json_object('worldId',?1,'placeId',?2),'[]','failed')",
    )
    .bind(&world.id)
    .bind(&place.id)
    .bind(&other.id)
    .execute(&pool)
    .await
    .unwrap();
    const BASE: i64 = 9_007_199_254_740_993;
    sqlx::query(
        "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
         VALUES
         (?1,'speech','public','Place','UtterancePublished',json_object('text','公開本文','speaker','住人','private','EXTRA_MARKER')),
         (?1+1,'activity','public','Place','ActivityChanged',json_object('currentActivity','庭を歩く','text','住人: 庭を歩く','private','EXTRA_MARKER')),
         (?1+2,'private','public','Self','ThemeIntroduced',json_object('text','PRIVATE_MARKER')),
         (?1+3,'other','foreign','Place','SilenceRecorded','{}'),
         (?1+4,'pending','pending','Place','ThemeIntroduced',json_object('text','PENDING_MARKER')),
         (?1+5,'failed','failed','Place','SilenceRecorded','{}')",
    )
    .bind(BASE)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "WITH RECURSIVE n(i) AS (VALUES(6) UNION ALL SELECT i+1 FROM n WHERE i<56)
         INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
         SELECT ?+i,'entry-'||i,'public','Place',
                CASE WHEN i=56 THEN 'SceneIntroduced' ELSE 'ThemeIntroduced' END,
                json_object('text',CASE WHEN i=56 THEN '窓辺の情景' ELSE '隣の記録' END)
         FROM n",
    )
    .bind(BASE)
    .execute(&pool)
    .await
    .unwrap();

    let latest_schema = || async {
        sqlx::query_as::<_, (i64, String)>(
            "SELECT version,source FROM resource_schema ORDER BY version DESC LIMIT 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let latest_row = (77, include_str!("../schema/resources_0077.sql").to_owned());
    assert_eq!(latest_schema().await, latest_row);
    assert!(store
        .observation_bookmarks(&world.id, &place.id, None)
        .await
        .unwrap()
        .records
        .is_empty());
    let profile = uuid::Uuid::new_v4().to_string();
    let connection = uuid::Uuid::new_v4().to_string();
    store
        .save_connection(ConnectionDto {
            id: connection.clone(),
            name: "Synthetic connection".into(),
            url: "https://fixture.invalid/v1".into(),
            auth_mode: "none".into(),
            revision: 0,
        })
        .await
        .unwrap();
    store
        .save_profile(ProfileDto {
            id: profile.clone(),
            connection_id: connection,
            model_id: "migration-fixture".into(),
            context_limit: 4096,
            max_output: 512,
            count_towards_world_budget: true,
            verification: "Manual".into(),
            source: "Synthetic fixture".into(),
            confirmed_at: String::new(),
            revision: 0,
        })
        .await
        .unwrap();
    sqlx::query("UPDATE default_resident_model SET profile_id=?,revision=3 WHERE singleton=1")
        .bind(&profile)
        .execute(&pool)
        .await
        .unwrap();
    let event_rows = || async {
        sqlx::query_scalar::<_, String>(
            "SELECT json_array(sequence,id,turn_id,subject_agent_id,visibility,kind,payload)
             FROM simulation_events ORDER BY sequence",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };
    let original_events = event_rows().await;
    store.close().await;
    // Recreate 0072 by reversing the bookmark and observation-backup migrations
    // in this isolated fixture. The preceding schema sources and seeded data stay
    // in place.
    let mut old = pool.begin().await.unwrap();
    sqlx::raw_sql(
        "DROP TABLE observation_backup_remembered_memory;
         DROP TABLE observation_backup_reference_settlements;
         DROP TABLE observation_backup_reference_periods;
         DROP TABLE observation_backup_reference_settings;
         DROP TABLE observation_backup_profile_origins;
         DROP TABLE observation_backup_receipts;
         DROP TABLE observation_bookmarks;
         DELETE FROM resource_schema WHERE version>=73",
    )
    .execute(&mut *old)
    .await
    .unwrap();
    old.commit().await.unwrap();
    assert_eq!(
        latest_schema().await,
        (72, include_str!("../schema/resources_0072.sql").to_owned()),
    );
    let store = Generation2Store::open(&dir).await.unwrap();
    assert_eq!(latest_schema().await, latest_row);
    assert_eq!(event_rows().await, original_events);
    let settings = store.player_settings().await.unwrap();
    assert_eq!(
        settings.default_resident_model_profile_id.as_deref(),
        Some(profile.as_str())
    );
    assert_eq!(settings.default_resident_model_revision, 3);

    let detail = store
        .observation_turn_records(&world.id, &place.id, 1)
        .await
        .unwrap();
    assert_eq!(detail.len(), 53);
    assert_eq!(detail[0].text, "公開本文");
    assert_eq!(detail[0].sequence_key, BASE.to_string());
    assert_eq!(detail[1].text, "住人: 庭を歩く");
    assert!(detail.iter().all(|entry| !entry.saved));
    let serialized = serde_json::to_string(&detail).unwrap();
    assert!(!serialized.contains("_MARKER"));
    for offset in 2..=5 {
        assert!(matches!(
            store
                .set_observation_bookmark(&world.id, &place.id, &(BASE + offset).to_string(), true)
                .await,
            Err(Error::Conflict)
        ));
    }
    assert!(matches!(
        store
            .observation_bookmarks(&world.id, &other.id, None)
            .await,
        Err(Error::Conflict)
    ));
    assert!(matches!(
        store
            .observation_bookmarks(&world.id, &place.id, Some("+1"))
            .await,
        Err(Error::InvalidInput)
    ));
    for entry in &detail {
        store
            .set_observation_bookmark(&world.id, &place.id, &entry.sequence_key, true)
            .await
            .unwrap();
    }
    store
        .set_observation_bookmark(&world.id, &place.id, &BASE.to_string(), true)
        .await
        .unwrap();
    store.close().await;

    let reopened = Generation2Store::open(&dir).await.unwrap();
    let latest = reopened
        .observation_bookmarks(&world.id, &place.id, None)
        .await
        .unwrap();
    assert_eq!(latest.records.len(), 50);
    assert_eq!(latest.records[0].sequence_key, (BASE + 56).to_string());
    let scene = &latest.records[0];
    assert_eq!(scene.kind, "SceneIntroduced");
    assert_eq!(scene.text, "窓辺の情景");
    let context = reopened
        .observation_context(ObservationHistoryDestination {
            world_id: world.id.clone(),
            place_id: place.id.clone(),
            sequence_key: scene.sequence_key.clone(),
        })
        .await
        .unwrap();
    let origin = context
        .events
        .iter()
        .find(|event| event.sequence_key == scene.sequence_key)
        .unwrap();
    assert_eq!(origin.text, scene.text);
    assert_eq!(origin.turn_number, scene.turn_number);
    let older = reopened
        .observation_bookmarks(&world.id, &place.id, latest.next_before_sequence.as_deref())
        .await
        .unwrap();
    assert!(older.next_before_sequence.is_none());
    assert_eq!(older.records.len(), 3);
    assert_eq!(older.records[1].text, "住人: 庭を歩く");
    assert_eq!(older.records[2].text, "公開本文");
    assert!(older.records.iter().all(|entry| entry.saved));
    for _ in 0..2 {
        reopened
            .set_observation_bookmark(&world.id, &place.id, &BASE.to_string(), false)
            .await
            .unwrap();
    }
    assert_eq!(event_rows().await, original_events);
    sqlx::query("DELETE FROM simulation_events WHERE id='activity'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        reopened
            .observation_bookmarks(&world.id, &place.id, latest.next_before_sequence.as_deref())
            .await
            .unwrap()
            .records
            .len(),
        1
    );
    let bookmarks: i64 = sqlx::query_scalar("SELECT count(*) FROM observation_bookmarks")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(bookmarks, 51);
    pool.close().await;
    reopened.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}
