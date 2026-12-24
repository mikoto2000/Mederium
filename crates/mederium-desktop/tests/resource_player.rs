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
    let lifecycle: (String, i64) =
        sqlx::query_as("SELECT lifecycle,run_intent FROM checkpoint WHERE singleton=1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(lifecycle, ("Paused".into(), 0));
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
         SELECT i*3, 'visible-'||i, 'log', 'Place', 'ThemeIntroduced',
                json_object('text','theme-'||i,'extra','PRIVATE_FIELD')
         FROM n",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO simulation_events(sequence,id,turn_id,visibility,kind,payload)
         SELECT sequence+1, 'hidden-'||id, 'log', 'Self', 'ThemeIntroduced',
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

    pool.close().await;
    store.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}
