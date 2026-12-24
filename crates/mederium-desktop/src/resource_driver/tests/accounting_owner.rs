use super::*;
use crate::{
    catalog::{PlaceDto, WorldDto},
    resident_transfer::DestinationGuard,
    resource_ledger::WorldConfiguration,
    resource_player::PlayerUsageEvidence,
};
use mederium_domain::resources::world::{Cycle, Policy};
use uuid::Uuid;

#[tokio::test]
async fn recovery_projects_both_owners_and_settles_only_a_while_b_is_selected() {
    let driver = fixture().await;
    let store = &driver.store;
    let ledger = store.resources();
    let catalog = store.catalog().await.unwrap();
    let a = catalog.world.unwrap();
    let b = WorldDto {
        id: Uuid::new_v4().to_string(),
        name: "復旧対象の世界B".into(),
        markdown: "Synthetic world B".into(),
        revision: 0,
        interval_seconds: 180,
    };
    let place_b = PlaceDto {
        id: Uuid::new_v4().to_string(),
        world_id: b.id.clone(),
        name: "世界Bの場".into(),
        markdown: "Synthetic place".into(),
        revision: 0,
    };
    driver.control(ResourceControl::Stop, false).await.unwrap();
    driver
        .create_observation_world(b.clone(), place_b.clone(), &driver.operation_context())
        .await
        .unwrap();
    ledger
        .configure(
            &Uuid::new_v4().to_string(),
            &b.id,
            0,
            WorldConfiguration {
                policy: Policy::capped(1000, Cycle::Manual).unwrap(),
                cycle: Cycle::Manual,
                timezone: "UTC".into(),
                alert_enabled: false,
                alert_threshold: 20,
            },
            1000,
        )
        .await
        .unwrap();
    let mut expected = Vec::new();
    for (world, status) in [
        (&a, "Unknown"),
        (&a, "PendingSettlement"),
        (&b, "Unknown"),
        (&b, "PendingSettlement"),
    ] {
        let id = Uuid::new_v4().to_string();
        let known = status == "PendingSettlement";
        sqlx::query(
            "INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,
                        turn_id,purpose,configuration_revision,identity,created_ms)
                    SELECT ?1,?1,world_id,current_period,'World',NULL,?1,'Decision',revision,
                        json_object('connectionId',?2,'connectionName','同じ接続',
                            'modelName','同じモデル','modelId','same-model'),1
                    FROM world_token_settings WHERE world_id=?3",
        )
        .bind(&id)
        .bind(&catalog.connections[0].id)
        .bind(&world.id)
        .execute(&ledger.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO resource_required_accounts VALUES(?,'World')")
            .bind(&id)
            .execute(&ledger.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_send_intents VALUES(?,1)")
            .bind(&id)
            .execute(&ledger.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_dispatch_claims VALUES(?,1,0,1000)")
            .bind(&id)
            .execute(&ledger.pool)
            .await
            .unwrap();
        if known {
            sqlx::query("INSERT INTO resource_header_facts VALUES(?,200)")
                .bind(&id)
                .execute(&ledger.pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO resource_communication_facts VALUES(?,?)")
            .bind(&id)
            .bind(if known { "Response" } else { "Interrupted" })
            .execute(&ledger.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_result_facts VALUES(?,?)")
            .bind(&id)
            .bind(if known { "Valid" } else { "Missing" })
            .execute(&ledger.pool)
            .await
            .unwrap();
        let evidence = if known {
            r#"{"input":{"tokens":8,"source":"Reported"},"output":{"tokens":3,"source":"Reported"}}"#
        } else {
            "{}"
        };
        sqlx::query("INSERT INTO resource_usage_facts VALUES(?,?,?,?)")
            .bind(&id)
            .bind(if known { "Known" } else { "Unknown" })
            .bind(known.then_some(11))
            .bind(evidence)
            .execute(&ledger.pool)
            .await
            .unwrap();
        expected.push((id, world, status));
    }
    driver
        .select_observation_scope(
            &DestinationGuard {
                world_id: b.id.clone(),
                world_revision: 1,
                place_id: place_b.id,
                place_revision: 1,
            },
            &driver.operation_context(),
        )
        .await
        .unwrap();
    let snapshot = store.player_snapshot().await.unwrap();
    assert_eq!(snapshot.catalog.world.unwrap().id, b.id);
    for (id, world, status) in &expected {
        let row = snapshot
            .accounting_executions
            .iter()
            .find(|row| &row.execution_id == id)
            .unwrap();
        assert_eq!(row.world_id.as_deref(), Some(world.id.as_str()));
        assert_eq!(row.world_name.as_deref(), Some(world.name.as_str()));
        assert_eq!(
            (
                row.connection_name.as_str(),
                row.model_name.as_str(),
                row.status
            ),
            ("同じ接続", "同じモデル", *status)
        );
    }
    let totals = || async {
        (
            ledger.world(&a.id).await.unwrap().unwrap().consumed,
            ledger.world(&b.id).await.unwrap().unwrap().consumed,
        )
    };
    let before = totals().await;
    let a_unknown = &expected[0].0;
    let review = driver
        .review_usage_confirmation(
            a_unknown,
            PlayerUsageEvidence {
                input: "10".into(),
                output: "3".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(review.execution_id, *a_unknown);
    assert_eq!(totals().await, before);
    driver
        .approve_usage_confirmation(&Uuid::new_v4().to_string(), &review.review_id)
        .await
        .unwrap();
    assert_eq!(totals().await, (before.0 + 13, before.1));
    driver.repair_known_usage(&expected[1].0, 1).await.unwrap();
    assert_eq!(totals().await, (before.0 + 24, before.1));
    let after = store.player_snapshot().await.unwrap();
    assert_eq!(after.catalog.world.unwrap().id, b.id);
    for (id, _, status) in &expected[2..] {
        assert_eq!(
            after
                .accounting_executions
                .iter()
                .find(|row| &row.execution_id == id)
                .unwrap()
                .status,
            *status
        );
    }
    assert_eq!(
        ledger.usage_history(a_unknown).await.unwrap()[0].total,
        None
    );
}
