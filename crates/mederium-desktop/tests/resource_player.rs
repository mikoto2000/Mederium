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
    ] {
        sqlx::query("INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,'turn',?,?,?)")
            .bind(id).bind(visibility).bind(kind).bind(payload.to_string()).execute(&pool).await.unwrap();
    }
    let value = serde_json::to_value(store.player_snapshot().await.unwrap()).unwrap();
    assert_eq!(value["residents"].as_array().unwrap().len(), 3);
    assert_eq!(
        value["residents"][0]["gauge"],
        json!({"ratio":null,"label":"準備待ち"})
    );
    assert_eq!(value["timeline"].as_array().unwrap().len(), 1);
    assert_eq!(value["timeline"][0]["text"], "public words");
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
