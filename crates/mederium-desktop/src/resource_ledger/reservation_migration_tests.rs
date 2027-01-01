use super::*;

async fn open_fixture_schema(path: &Path, version: usize) -> SqliteConnection {
    let mut connection = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(false),
    )
    .await
    .unwrap();
    sqlx::query("CREATE TABLE resource_schema(generation INTEGER NOT NULL CHECK(generation=2),version INTEGER PRIMARY KEY,source TEXT NOT NULL) STRICT")
        .execute(&mut connection).await.unwrap();
    for (index, &source) in SCHEMAS[..version].iter().enumerate() {
        sqlx::raw_sql(source)
            .execute(&mut connection)
            .await
            .unwrap();
        sqlx::query("INSERT INTO resource_schema VALUES(2,?,?)")
            .bind(index as i64 + 1)
            .bind(source)
            .execute(&mut connection)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO resource_store_identity(singleton,id) VALUES(1,?)")
        .bind(uuid::Uuid::new_v4().to_string())
        .execute(&mut connection)
        .await
        .unwrap();
    connection
}

#[tokio::test]
async fn companion_model_migration_preserves_0076_data() {
    const SNAPSHOT: &str = "
        SELECT 'profile', json_array(revision,name,soul,memory_bytes) FROM companion_profile
        UNION ALL SELECT 'history', json_array(sequence,operation_id,world_id,place_id,mode,receipt)
            FROM companion_history
        UNION ALL SELECT 'memory', json_array(sequence,body,bytes) FROM companion_memos
        UNION ALL SELECT 'reviewed', json_array(turn_id) FROM companion_reviewed
        UNION ALL SELECT 'public', json_array(world_id,place_id,position,turn_id,event_id,kind,text,speaker)
            FROM companion_public_events
        UNION ALL SELECT 'period', json_array(id,world_id,capacity,consumed,held,starts_ms,closed)
            FROM companion_periods
        UNION ALL SELECT 'execution', json_array(id,world_id,place_id,period_id,purpose,connection_id,
            connection_name,profile_id,model,contract_revision,upper,used_ms,http_status,communication,
            result,reported,known,usage_revision,accounted,settlement,overrun,overrun_cleared,coverage,
            recovery_profile_id,recovery_contract_revision) FROM companion_executions
        UNION ALL SELECT 'adjustment', json_array(sequence,operation_id,world_id,account,period_id,
            previous_id,confirmed_ms,delta,reason,settled,preview_reference,covered_target,basis,confirmation)
            FROM period_usage_adjustments
        ORDER BY 1,2";

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mederium.db");
    let mut old = open_fixture_schema(&path, 76).await;
    sqlx::raw_sql(
        r#"UPDATE companion_profile SET revision=5,name='箱庭文鳥',soul='保存済み',memory_bytes=4096;
         INSERT INTO worlds(id,revision,data)
           VALUES('world',1,'{"id":"world","revision":1,"name":"旧世界"}');
         INSERT INTO places(id,revision,world_id,data)
           VALUES('place',1,'world','{"id":"place","revision":1,"worldId":"world","name":"旧場"}');
         INSERT INTO connections VALUES('connection',1,'{"id":"connection","revision":1}');
         INSERT INTO model_profiles VALUES('model',1,'connection',
           '{"id":"model","revision":1,"connectionId":"connection"}');
         INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES
           ('turn-1',1,'{"worldId":"world","placeId":"place"}','[]','spoken'),
           ('turn-2',2,'{"worldId":"world","placeId":"place"}','[]','spoken');
         INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES
           ('event-1','turn-1','Place','UtterancePublished','{"text":"お茶をいれた","speaker":"住人"}'),
           ('event-2','turn-2','Place','UtterancePublished','{"text":"庭を歩いた","speaker":"住人"}');
         INSERT INTO companion_reviewed VALUES('turn-1');
         INSERT INTO companion_history(sequence,operation_id,world_id,place_id,mode,receipt) VALUES
           (1,'chat','world','place','Chat',
             '{"operationId":"chat","target":{"worldId":"world","placeId":"place"},"savedMs":15,"speaker":"箱庭文鳥","question":"どう？","claims":[{"kind":"Inferred","text":"穏やかです","sources":[]}],"coverage":[],"missingTurns":0,"remainingTurns":0,"version":1}'),
           (2,'diary','world','place','Diary',
             '{"operationId":"diary","target":{"worldId":"world","placeId":"place"},"savedMs":17,"speaker":"箱庭文鳥","question":null,"claims":[{"kind":"Observed","text":"お茶をいれた","sources":[{"worldId":"world","placeId":"place","position":1,"eventId":"event-1"}]}],"coverage":[{"placeId":"place","position":1}],"missingTurns":0,"remainingTurns":1,"version":1}');
         INSERT INTO companion_memos
           SELECT sequence,receipt->'$.claims',length(CAST(receipt->'$.claims' AS BLOB))
           FROM companion_history WHERE mode='Diary';
         INSERT INTO companion_periods VALUES
           ('period','world',100,9,25,10,1),
           ('current','world',200,0,0,30,0);
         INSERT INTO companion_executions(
            id,world_id,place_id,period_id,purpose,connection_id,connection_name,profile_id,model,
            contract_revision,upper,used_ms,communication,result,reported,known,accounted,
            settlement,coverage) VALUES
           ('diary','world','place','period','Diary','connection','合成接続','model','合成モデル',
             1,12,17,'Response','Valid',9,9,9,'Settled','[{"placeId":"place","position":1}]'),
           ('unknown','world','place','period','Diary','connection','合成接続','model','合成モデル',
             1,25,18,'Interrupted','Unavailable',NULL,NULL,0,'Held','[{"placeId":"place","position":2}]');
         INSERT INTO period_usage_adjustments VALUES(1,'adjustment','world','Companion','period',
             NULL,20,3,'記録済みの参考値',9,12,NULL,'[]','fixture');"#,
    )
    .execute(&mut old)
    .await
    .unwrap();
    let before: Vec<(String, String)> = sqlx::query_as(SNAPSHOT).fetch_all(&mut old).await.unwrap();
    assert_eq!(before.len(), 12);
    old.close().await.unwrap();

    let ledger = ResourceLedger::open(&path).await.unwrap();
    let after: Vec<(String, String)> = sqlx::query_as(SNAPSHOT)
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(after, before);
    let model: Option<String> =
        sqlx::query_scalar("SELECT model_profile_id FROM companion_profile")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(model, None);
    ledger.close().await;
}

#[tokio::test]
async fn companion_approval_migration_preserves_0077_data_and_starts_unset() {
    const SNAPSHOT: &str = "
        SELECT 'profile', json_array(revision,name,soul,memory_bytes,model_profile_id) FROM companion_profile
        UNION ALL SELECT 'history', json_array(sequence,operation_id,world_id,place_id,mode,receipt)
            FROM companion_history
        UNION ALL SELECT 'memory', json_array(sequence,body,bytes) FROM companion_memos
        UNION ALL SELECT 'reviewed', json_array(turn_id) FROM companion_reviewed
        UNION ALL SELECT 'public', json_array(world_id,place_id,position,turn_id,event_id,kind,text,speaker)
            FROM companion_public_events
        UNION ALL SELECT 'period', json_array(id,world_id,capacity,consumed,held,starts_ms,closed)
            FROM companion_periods
        UNION ALL SELECT 'execution', json_array(id,world_id,place_id,period_id,purpose,connection_id,
            connection_name,profile_id,model,contract_revision,upper,used_ms,http_status,communication,
            result,reported,known,usage_revision,accounted,settlement,overrun,overrun_cleared,coverage,
            recovery_profile_id,recovery_contract_revision) FROM companion_executions
        UNION ALL SELECT 'adjustment', json_array(sequence,operation_id,world_id,account,period_id,
            previous_id,confirmed_ms,delta,reason,settled,preview_reference,covered_target,basis,confirmation)
            FROM period_usage_adjustments
        ORDER BY 1,2";

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mederium.db");
    let mut old = open_fixture_schema(&path, 77).await;
    sqlx::raw_sql(
        r#"UPDATE companion_profile SET revision=5,name='箱庭文鳥',soul='保存済み',memory_bytes=4096,model_profile_id='model';
         INSERT INTO worlds(id,revision,data)
           VALUES('world',1,'{"id":"world","revision":1,"name":"旧世界"}');
         INSERT INTO places(id,revision,world_id,data)
           VALUES('place',1,'world','{"id":"place","revision":1,"worldId":"world","name":"旧場"}');
         INSERT INTO connections VALUES('connection',1,'{"id":"connection","revision":1}');
         INSERT INTO model_profiles VALUES('model',1,'connection',
           '{"id":"model","revision":1,"connectionId":"connection"}');
         INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES
           ('turn-1',1,'{"worldId":"world","placeId":"place"}','[]','spoken'),
           ('turn-2',2,'{"worldId":"world","placeId":"place"}','[]','spoken');
         INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES
           ('event-1','turn-1','Place','UtterancePublished','{"text":"お茶をいれた","speaker":"住人"}'),
           ('event-2','turn-2','Place','UtterancePublished','{"text":"庭を歩いた","speaker":"住人"}');
         INSERT INTO companion_reviewed VALUES('turn-1');
         INSERT INTO companion_history(sequence,operation_id,world_id,place_id,mode,receipt) VALUES
           (1,'chat','world','place','Chat',
             '{"operationId":"chat","target":{"worldId":"world","placeId":"place"},"savedMs":15,"speaker":"箱庭文鳥","question":"どう？","claims":[{"kind":"Inferred","text":"穏やかです","sources":[]}],"coverage":[],"missingTurns":0,"remainingTurns":0,"version":1}'),
           (2,'diary','world','place','Diary',
             '{"operationId":"diary","target":{"worldId":"world","placeId":"place"},"savedMs":17,"speaker":"箱庭文鳥","question":null,"claims":[{"kind":"Observed","text":"お茶をいれた","sources":[{"worldId":"world","placeId":"place","position":1,"eventId":"event-1"}]}],"coverage":[{"placeId":"place","position":1}],"missingTurns":0,"remainingTurns":1,"version":1}');
         INSERT INTO companion_memos
           SELECT sequence,receipt->'$.claims',length(CAST(receipt->'$.claims' AS BLOB))
           FROM companion_history WHERE mode='Diary';
         INSERT INTO companion_periods VALUES
           ('period','world',100,9,25,10,1),
           ('current','world',200,0,0,30,0);
         INSERT INTO companion_executions(
            id,world_id,place_id,period_id,purpose,connection_id,connection_name,profile_id,model,
            contract_revision,upper,used_ms,communication,result,reported,known,accounted,
            settlement,coverage) VALUES
           ('diary','world','place','period','Diary','connection','合成接続','model','合成モデル',
             1,12,17,'Response','Valid',9,9,9,'Settled','[{"placeId":"place","position":1}]'),
           ('unknown','world','place','period','Diary','connection','合成接続','model','合成モデル',
             1,25,18,'Interrupted','Unavailable',NULL,NULL,0,'Held','[{"placeId":"place","position":2}]');
         INSERT INTO period_usage_adjustments VALUES(1,'adjustment','world','Companion','period',
             NULL,20,3,'記録済みの参考値',9,12,NULL,'[]','fixture');"#,
    )
    .execute(&mut old)
    .await
    .unwrap();
    let before: Vec<(String, String)> = sqlx::query_as(SNAPSHOT).fetch_all(&mut old).await.unwrap();
    assert_eq!(before.len(), 12);
    old.close().await.unwrap();

    let ledger = ResourceLedger::open(&path).await.unwrap();
    let after: Vec<(String, String)> = sqlx::query_as(SNAPSHOT)
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(after, before);
    let approvals: i64 = sqlx::query_scalar("SELECT count(*) FROM companion_approvals")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(approvals, 0);
    let tip: i64 = sqlx::query_scalar("SELECT max(version) FROM resource_schema")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(tip, SCHEMAS.len() as i64);
    ledger.close().await;
}

#[tokio::test]
async fn retirement_archives_reservations_and_preserves_confirmed_balances_and_send_evidence() {
    let dir = std::env::temp_dir().join(format!("mederium-reservations-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("mederium.db");
    let mut old = open_fixture_schema(&path, 34).await;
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

#[tokio::test]
async fn schema_53_preserves_existing_turn_corrections_unknown_usage_and_connection_holds() {
    let dir =
        std::env::temp_dir().join(format!("mederium-turn-migration-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("mederium.db");
    let mut old = open_fixture_schema(&path, 52).await;
    sqlx::query("PRAGMA foreign_keys=ON")
        .execute(&mut old)
        .await
        .unwrap();

    // A completed correction and an independent interrupted generation predate v53.
    let mut seed = old.begin().await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO worlds VALUES('fixture-world',1,1,json_object('id','fixture-world','revision',1,
             'name','Fixture world','markdown','Synthetic world','intervalSeconds',180));
         INSERT INTO places VALUES('fixture-place',1,'fixture-world',
             json_object('id','fixture-place','revision',1,'worldId','fixture-world'));
         INSERT INTO connections VALUES('fixture-route',1,json_object('id','fixture-route','revision',1));
         INSERT INTO agents VALUES('fixture-agent',1,'fixture-world',NULL,
             json_object('id','fixture-agent','revision',1,'worldId','fixture-world'));
         INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period)
         VALUES('fixture-world',1,'Capped',100,'Manual','UTC',0,20,'fixture-period');
         INSERT INTO world_token_periods VALUES('fixture-period','fixture-world',0,NULL,'Manual','UTC',100,16,0,3);
         INSERT INTO simulation_turns VALUES
             ('corrected-turn',1,'{}',json_array('fixture-agent'),'silent','{}'),
             ('interrupted-turn',2,'{}',json_array('fixture-agent'),'failed','{}');
         INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,created_ms)
         SELECT id,turn_id,'fixture-world','fixture-period','World','fixture-agent',turn_id,'Decision',1,
             json_object('connectionId','fixture-route'),created_ms FROM (
               SELECT 'original' AS id,'corrected-turn' AS turn_id,1 AS created_ms
               UNION ALL SELECT 'correction','corrected-turn',2
               UNION ALL SELECT 'interrupted','interrupted-turn',3
             );
         INSERT INTO generation2_turn_executions VALUES
             ('original','corrected-turn','fixture-agent','Decision'),
             ('interrupted','interrupted-turn','fixture-agent','Decision');
         INSERT INTO resource_required_accounts VALUES('original','World'),('correction','World'),('interrupted','World');
         INSERT INTO resource_send_intents VALUES('original',1),('correction',2),('interrupted',3);
         INSERT INTO resource_dispatch_claims VALUES('original',1,0,100),('correction',2,6,100),('interrupted',3,16,100);
         INSERT INTO resource_header_facts VALUES('original',200),('correction',200);
         INSERT INTO resource_communication_facts VALUES('original','Response'),('correction','Response'),('interrupted','Interrupted');
         INSERT INTO resource_result_facts VALUES('original','Invalid'),('correction','Valid'),('interrupted','Missing');
         INSERT INTO resource_result_failures VALUES('original','PurposeContract');
         INSERT INTO resource_decision_failures VALUES('original','ActivityKindOnlyChange','activityKind');
         INSERT INTO resource_decision_corrections VALUES('corrected-turn','fixture-agent','original','correction');
         INSERT INTO resource_transport_failures VALUES('interrupted','Unknown','TotalTimeout',NULL);
         INSERT INTO resource_usage_facts VALUES('original','Known',6,'{}'),('correction','Known',10,'{}'),('interrupted','Unknown',NULL,'{}');
         INSERT INTO resource_account_receipts VALUES('original','World',6,6,0,0),('correction','World',10,10,0,0);
         INSERT INTO resource_connection_issues(source_id,source_kind,connection_id,reason)
         VALUES('interrupted','Generation','fixture-route','Transport');",
    ).execute(&mut *seed).await.unwrap();
    seed.commit().await.unwrap();
    old.close().await.unwrap();

    let ledger = ResourceLedger::open(&path).await.unwrap();
    let version: i64 = sqlx::query_scalar("SELECT max(version) FROM resource_schema")
        .fetch_one(&ledger.pool)
        .await
        .unwrap();
    assert_eq!(version, SCHEMAS.len() as i64);
    let installed: String =
        sqlx::query_scalar("SELECT source FROM resource_schema WHERE version=53")
            .fetch_one(&ledger.pool)
            .await
            .unwrap();
    assert_eq!(
        installed.as_bytes(),
        include_bytes!("../../schema/resources_0053.sql")
    );
    let correction: (String, String, String, String) = sqlx::query_as(
        "SELECT turn_id,agent_id,original_execution_id,execution_id FROM resource_decision_corrections",
    ).fetch_one(&ledger.pool).await.unwrap();
    assert_eq!(
        correction,
        (
            "corrected-turn".into(),
            "fixture-agent".into(),
            "original".into(),
            "correction".into()
        ),
    );
    let history: Vec<(String, String, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT u.execution_id,u.status,u.total,a.target FROM resource_effective_usage u
         LEFT JOIN resource_account_versions a
           ON a.execution_id=u.execution_id AND a.usage_revision=u.revision
         ORDER BY u.execution_id",
    )
    .fetch_all(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(
        history,
        [
            ("correction".into(), "Known".into(), Some(10), Some(10)),
            ("interrupted".into(), "Unknown".into(), None, None),
            ("original".into(), "Known".into(), Some(6), Some(6)),
        ]
    );
    let held: (i64, String, String) = sqlx::query_as(
        "SELECT p.consumed,i.reason,t.evidence FROM world_token_periods p
         JOIN resource_connection_issues i ON i.source_id='interrupted'
         JOIN resource_transport_failures t ON t.execution_id=i.source_id",
    )
    .fetch_one(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(held, (16, "Transport".into(), "Unknown".into()));
    let new_links: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM resource_turn_retries),
                (SELECT count(*) FROM resource_turn_retry_releases)",
    )
    .fetch_one(&ledger.pool)
    .await
    .unwrap();
    assert_eq!(new_links, (0, 0));
    let duplicate =
        sqlx::query("INSERT INTO resource_turn_retries VALUES('original','correction','Response')")
            .execute(&ledger.pool)
            .await
            .unwrap_err();
    assert!(duplicate
        .as_database_error()
        .unwrap()
        .message()
        .contains("ResourceTurnRetryAlreadyLinked"));
    let violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&ledger.pool)
        .await
        .unwrap();
    assert!(violations.is_empty());
    ledger.close().await;
    std::fs::remove_dir_all(dir).unwrap();
}
