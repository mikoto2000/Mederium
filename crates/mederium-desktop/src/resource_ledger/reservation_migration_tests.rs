use super::*;

#[tokio::test]
async fn retirement_archives_reservations_and_preserves_confirmed_balances_and_send_evidence() {
    let dir = std::env::temp_dir().join(format!("mederium-reservations-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("mederium.db");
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
    for (index, &source) in SCHEMAS[..34].iter().enumerate() {
        sqlx::raw_sql(source).execute(&mut old).await.unwrap();
        sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
            .bind(index as i64 + 1)
            .bind(source)
            .execute(&mut old)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO resource_store_identity(singleton,id) VALUES(1,?)")
        .bind(uuid::Uuid::new_v4().to_string())
        .execute(&mut old)
        .await
        .unwrap();
    sqlx::raw_sql(
        "INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period)
         VALUES('world',1,'Capped',100,'Manual','UTC',0,20,'period');
         INSERT INTO world_token_periods VALUES('period','world',0,NULL,'Manual','UTC',100,23,11,4);
         INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms)
         VALUES ('assessment','assessment','world','period','World','agent','Stamina',1,'{}',1,10,11,'VerifiedEnvelope',0),
                ('prior','prior','world','period','World','agent','Decision',1,'{}',1,10,11,'VerifiedEnvelope',1),
                ('pending','pending','world','period','World','agent','Decision',1,'{}',1,10,11,'VerifiedEnvelope',2);
         INSERT INTO resource_residents VALUES('agent','world',printf('%064d',0),0,'Assessed',3,NULL);
         INSERT INTO resident_assessments VALUES('agent','assessment',1,100000,1,'Fixture');
         INSERT INTO resident_energy VALUES('agent',100000,99977,11,4);
         INSERT INTO resource_required_accounts VALUES('prior','World'),('prior','Energy'),('pending','World'),('pending','Energy');
         INSERT INTO resource_world_holds VALUES('prior','world','period',0,23,2),('pending','world','period',11,0,1);
         INSERT INTO resource_energy_holds VALUES('prior','agent',0,23,2),('pending','agent',11,0,1);
         INSERT INTO resource_send_intents VALUES('prior',1),('pending',2);
         INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES('prior',1),('pending',2);
         INSERT INTO resource_executions(id,cohort_id,world_id,scope,purpose,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms)
         VALUES('old-probe','review','world','ConnectionTest','ConnectionTest','{}',37,16,53,'VerifiedRemoteCount',1);
         INSERT INTO resource_probe_reviews VALUES('review','old-probe','world','session',0,100,'{}',37,16,53,'VerifiedRemoteCount',0);
         INSERT INTO resource_commands VALUES('probe-command','ApproveTokenProbe','{}','{}');
         INSERT INTO resource_probe_approvals VALUES('review','old-probe','probe-command');
         INSERT INTO resource_probe_holds VALUES('old-probe',53,0,1);
         INSERT INTO resource_communication_facts VALUES('prior','Response');
         INSERT INTO resource_result_facts VALUES('prior','Valid');
         INSERT INTO resource_usage_facts VALUES('prior','Known',23,'{}');
         INSERT INTO resource_account_receipts VALUES('prior','World',23,23,11,1),('prior','Energy',23,23,11,1);
         INSERT INTO resource_energy_credits(execution_id,usage_revision,discarded_credit,unapplied_debit) VALUES('prior',1,0,0);",
    )
    .execute(&mut old)
    .await
    .unwrap();
    old.close().await.unwrap();

    let ledger = ResourceLedger::open(&path).await.unwrap();
    let balance: (i64, i64) = sqlx::query_as("SELECT consumed,held FROM world_token_periods")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    let energy: (i64, i64) = sqlx::query_as("SELECT raw,held FROM resident_energy")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(balance, (23, 0));
    assert_eq!(energy, (99977, 0));
    for query in [
        "SELECT execution_id,accounted FROM resource_world_account_state ORDER BY execution_id",
        "SELECT execution_id,accounted FROM resource_energy_account_state ORDER BY execution_id",
    ] {
        let accounts: Vec<(String, i64)> =
            sqlx::query_as(query).fetch_all(&ledger.pool).await.unwrap();
        assert_eq!(accounts, [("pending".into(), 0), ("prior".into(), 23)]);
    }
    let claims: Vec<String> = sqlx::query_scalar(
        "SELECT execution_id FROM resource_dispatch_claims ORDER BY execution_id",
    )
    .fetch_all(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(claims, ["pending", "prior"]);
    let old_results: String = sqlx::query_scalar("SELECT status FROM resource_result_facts")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(old_results, "Valid");
    let probe: (i64, i64, String) = sqlx::query_as(
        "SELECT h.held, e.reservation_total, q.bound_evidence FROM resource_probe_holds h
         JOIN resource_executions e ON e.id=h.execution_id
         JOIN resource_probe_approvals a ON a.execution_id=e.id
         JOIN resource_probe_reviews q ON q.id=a.review_id WHERE e.id='old-probe'",
    )
    .fetch_one(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(probe, (53, 53, "VerifiedRemoteCount".into()));
    ledger.close().await;
    let archive = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("mederium.pre-imp048-")
        })
        .unwrap();
    let mut archived = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(archive.path())
            .read_only(true),
    )
    .await
    .unwrap();
    let prior_hold: i64 =
        sqlx::query_scalar("SELECT held FROM resource_world_holds WHERE execution_id='pending'")
            .fetch_one(&mut archived)
            .await
            .unwrap();
    assert_eq!(prior_hold, 11);
    archived.close().await.unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
