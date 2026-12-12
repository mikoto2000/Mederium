use super::measure;
use crate::{catalog::sample_draft, generation2::Generation2Store};

#[tokio::test]
async fn experiment_boundary_matches_personal_projection_and_independent_turn_counts() {
    let store = Generation2Store::memory().await.unwrap();
    store.register_samples(sample_draft()).await.unwrap();
    let agents = store.catalog().await.unwrap().agents;
    let a = &agents[0].id;
    let b = &agents[1].id;
    let mut tx = store.resources().pool.begin().await.unwrap();
    super::super::artifacts::observation_schema(&mut tx)
        .await
        .unwrap();
    sqlx::raw_sql(
        "WITH RECURSIVE t(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM t WHERE n<26)
        INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
        SELECT 't'||n,n,'{}','[]',CASE WHEN n=5 THEN 'failed' ELSE 'silent' END FROM t;
        INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES
        ('one','t1','Place','ActivityChanged','{\"text\":\"A😀\"}'),
        ('two','t2','Place','ActivityChanged','{\"text\":\"庭\"}');",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO experienced_turns SELECT ?,id FROM simulation_turns WHERE outcome='silent'",
    )
    .bind(a)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO experienced_turns VALUES(?,'t1')")
        .bind(b)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload,subject_agent_id)
        VALUES('private','t1','Self','SpeakingRightDenied','{}',?)",
    )
    .bind(b)
    .execute(&mut *tx)
    .await
    .unwrap();
    for id in [a, b] {
        sqlx::query("INSERT INTO agent_experiences SELECT ?,id FROM simulation_events")
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    let result = measure(&mut tx, a, None, None, None, 25, Some(26))
        .await
        .unwrap();
    assert_eq!(result["experienceTurns"], 25);
    assert_eq!(result["shortBytes"], 8);
    assert_eq!(result["shortUnits"], 3); // ceil(5/4) + ceil(3/4)
    assert_eq!(result["lastTurnNumber"], 26);
    let other = measure(&mut tx, b, None, None, None, 25, Some(26))
        .await
        .unwrap();
    assert_eq!(other["experienceTurns"], 1);
    assert_eq!(other["shortBytes"], 5 + "私は今回は聞き役になった。".len());
    assert_eq!(
        measure(&mut tx, a, None, None, None, 25, Some(26))
            .await
            .unwrap(),
        result
    );
}

#[test]
fn published_capacity_vectors_follow_the_product_table_and_evaluation_versions() {
    use mederium_domain::memory::{MemoryLevel, MEMORY_CAPACITY_TABLE_VERSION};
    use serde_json::{json, Value};
    let vector: Value = serde_json::from_str(include_str!(
        "../../../../scripts/experiment_harness/fixtures/memory-capacity-v1.json"
    ))
    .unwrap();
    let levels = (1..=5).map(|n| MemoryLevel::try_from(n).unwrap());
    assert_eq!(vector["tableVersion"], MEMORY_CAPACITY_TABLE_VERSION);
    assert_eq!(
        vector["short"],
        json!(levels
            .clone()
            .map(|v| v.short_capacity().get())
            .collect::<Vec<_>>())
    );
    assert_eq!(
        vector["long"],
        json!(levels.map(|v| v.long_capacity().get()).collect::<Vec<_>>())
    );
    assert_eq!(
        vector["evaluationVersions"],
        json!([
            crate::memory_trait_contract::RESPONSE_SCHEMA_VERSION,
            crate::memory_trait_contract::VERSION,
        ])
    );
}
