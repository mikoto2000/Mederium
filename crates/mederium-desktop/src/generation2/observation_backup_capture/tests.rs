use super::*;
use crate::observation_backup;

const COMMITTED: &str = "2026-12-26T00:00:00Z";

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

async fn world(place_count: usize) -> (Generation2Store, Scope) {
    let store = Generation2Store::memory().await.unwrap();
    let world_id = new_id();
    let place_id = new_id();
    store
        .create_observation_world(
            WorldDto {
                id: world_id.clone(),
                name: "合成の世界".into(),
                markdown: "WORLD-BODY-MARKER".into(),
                revision: 0,
                interval_seconds: 7,
            },
            PlaceDto {
                id: place_id.clone(),
                world_id: world_id.clone(),
                name: "広場".into(),
                markdown: "PLACE-BODY-MARKER".into(),
                revision: 0,
            },
            || Ok(()),
        )
        .await
        .unwrap();
    for index in 1..place_count {
        store
            .save_place(PlaceDto {
                id: new_id(),
                world_id: world_id.clone(),
                name: format!("場{index}"),
                markdown: format!("PLACE-{index}-MARKER"),
                revision: 0,
            })
            .await
            .unwrap();
    }
    (
        store,
        Scope {
            world_id,
            world_revision: 1,
            place_id,
            place_revision: 1,
            run_generation: 0,
        },
    )
}

async fn add_agent(
    store: &Generation2Store,
    world_id: &str,
    name: &str,
    soul: &str,
    icon: Option<String>,
) -> String {
    let agent = AgentDto {
        icon_data_url: icon,
        id: new_id(),
        world_id: world_id.to_owned(),
        name: name.to_owned(),
        markdown: soul.to_owned(),
        revision: 0,
        model_profile_id: None,
    };
    let id = agent.id.clone();
    store.save_agent(agent).await.unwrap();
    id
}

async fn add_turn(
    store: &Generation2Store,
    world_id: &str,
    place_id: &str,
    number: i64,
    outcome: Option<&str>,
    terminal: Option<serde_json::Value>,
    participants: &[String],
) -> String {
    let turn = new_id();
    let snapshot = serde_json::json!({"worldId": world_id, "placeId": place_id}).to_string();
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome,terminal_result) VALUES(?,?,?,?,?,?)",
    )
    .bind(&turn)
    .bind(number)
    .bind(snapshot)
    .bind(serde_json::to_string(participants).unwrap())
    .bind(outcome)
    .bind(terminal.map(|value| value.to_string()))
    .execute(&store.resources().pool)
    .await
    .unwrap();
    turn
}

async fn add_event(
    store: &Generation2Store,
    turn: &str,
    subject: Option<&str>,
    visibility: &str,
    kind: &str,
    payload: serde_json::Value,
) -> String {
    let id = new_id();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload) VALUES(?,?,?,?,?,?)",
    )
    .bind(&id)
    .bind(turn)
    .bind(subject)
    .bind(visibility)
    .bind(kind)
    .bind(payload.to_string())
    .execute(&store.resources().pool)
    .await
    .unwrap();
    id
}

async fn experience(store: &Generation2Store, agent: &str, turn: &str, event: Option<&str>) {
    sqlx::query("INSERT OR IGNORE INTO experienced_turns VALUES(?,?)")
        .bind(agent)
        .bind(turn)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    if let Some(event) = event {
        sqlx::query("INSERT OR IGNORE INTO agent_experiences VALUES(?,?)")
            .bind(agent)
            .bind(event)
            .execute(&store.resources().pool)
            .await
            .unwrap();
    }
}

async fn provisional_traits(store: &Generation2Store, agent: &str) {
    sqlx::query(
        "INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version) VALUES(?,1,'Provisional',12000,6000,'resident-memory-capacity-v1')",
    )
    .bind(agent)
    .execute(&store.resources().pool)
    .await
    .unwrap();
}

async fn retire(store: &Generation2Store, scope: &Scope, agent: &str) {
    let transfer = new_id();
    sqlx::query(
        "INSERT INTO local_resident_transfers(id,fingerprint,source_resident_id,world_id,place_id,resident_id,kind) VALUES(?,?,?,?,?,?,'Relocate')",
    )
    .bind(&transfer)
    .bind("fixture-fingerprint")
    .bind(agent)
    .bind(&scope.world_id)
    .bind(&scope.place_id)
    .bind(agent)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resident_retirements VALUES(?,?)")
        .bind(agent)
        .bind(&transfer)
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

async fn add_publication(store: &Generation2Store, text: &str) {
    let command = new_id();
    sqlx::query("INSERT INTO management_receipts VALUES(?,?)")
        .bind(&command)
        .bind(format!("fingerprint-{command}"))
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO publication_pending(command_id,kind,text) VALUES(?,'ThemeIntroduced',?)")
        .bind(&command)
        .bind(text)
        .execute(&store.resources().pool)
        .await
        .unwrap();
}

async fn setup_period(store: &Generation2Store, world_id: &str) -> String {
    let period = new_id();
    let mut tx = store.resources().pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO world_token_settings(world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period) VALUES(?,1,'Capped',1000,'Manual','UTC',0,50,?)",
    )
    .bind(world_id)
    .bind(&period)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO world_token_periods(id,world_id,starts_ms,ends_ms,cycle,timezone,capacity,consumed,held,revision) VALUES(?,?,0,NULL,'Manual','UTC',1000,0,0,1)",
    )
    .bind(&period)
    .bind(world_id)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    period
}

async fn configure_accounting(store: &Generation2Store, world_id: &str) -> String {
    let period = setup_period(store, world_id).await;
    sqlx::query("UPDATE world_token_periods SET consumed=950,revision=3 WHERE id=?")
        .bind(&period)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    let execution = new_id();
    sqlx::query(
        "INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,?, 'World',NULL,NULL,'Summary',1,'{}',NULL,NULL,NULL,NULL,100)",
    )
    .bind(&execution)
    .bind(new_id())
    .bind(world_id)
    .bind(&period)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO resource_send_intents VALUES(?,100)")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES(?,100)")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_communication_facts VALUES(?,'Response')")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_result_facts VALUES(?,'Valid')")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_usage_facts VALUES(?,'Known',950,'{}')")
        .bind(&execution)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO resource_world_settlement_times(period_id,period_revision,execution_id,usage_revision,settled_ms,delta) VALUES(?,2,?,1,1500,950)",
    )
    .bind(&period)
    .bind(&execution)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    period
}

fn lines(payloads: &BTreeMap<String, Vec<u8>>, path: &str) -> Vec<serde_json::Value> {
    payloads
        .get(path)
        .unwrap_or_else(|| panic!("missing {path}"))
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect()
}

#[tokio::test]
async fn capture_round_trip_keeps_confirmed_state_and_hides_preview_text() {
    let (store, scope) = world(2).await;
    let agent = add_agent(
        &store,
        &scope.world_id,
        "住人A",
        "SOUL-PRIVATE-MARKER",
        None,
    )
    .await;
    let retired = add_agent(
        &store,
        &scope.world_id,
        "退役した話者",
        "RETIRED-SOUL-MARKER",
        None,
    )
    .await;
    retire(&store, &scope, &retired).await;
    provisional_traits(&store, &agent).await;

    let participants = vec![agent.clone()];
    let spoken = add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        1,
        Some("spoken"),
        None,
        &participants,
    )
    .await;
    let utterance = add_event(
        &store,
        &spoken,
        Some(&agent),
        "Place",
        "UtterancePublished",
        serde_json::json!({"text":"こんにちは","speaker":"住人A"}),
    )
    .await;
    experience(&store, &agent, &spoken, Some(&utterance)).await;
    let silent = add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        2,
        Some("silent"),
        Some(serde_json::json!({"proposalHash":"silent","outcome":"silent"})),
        &participants,
    )
    .await;
    let quiet = add_event(
        &store,
        &silent,
        None,
        "Place",
        "SilenceRecorded",
        serde_json::json!({"text":"場は静かだった。"}),
    )
    .await;
    experience(&store, &agent, &silent, Some(&quiet)).await;
    add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        3,
        Some("interrupted"),
        Some(serde_json::json!({"outcome":"interrupted","reason":"restart"})),
        &participants,
    )
    .await;
    let empty_turn = add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        4,
        Some("silent"),
        None,
        &participants,
    )
    .await;
    experience(&store, &agent, &empty_turn, None).await;
    add_publication(&store, "テーマ: 朝").await;
    let period = configure_accounting(&store, &scope.world_id).await;

    let capture = store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();
    assert_eq!(capture.manifest.format, observation_backup::FORMAT);
    assert_eq!(capture.manifest.scope, observation_backup::SCOPE);
    assert!(capture
        .revisions
        .iter()
        .any(|(key, _)| key == &scope.world_id));
    assert!(capture
        .revisions
        .iter()
        .any(|(key, _)| key == &scope.place_id));
    assert_eq!(capture.manifest.source, {
        sqlx::query_scalar::<_, String>("SELECT id FROM resource_store_identity WHERE singleton=1")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap()
    });
    let (manifest, payloads) = observation_backup::read_backup(&capture.bytes).unwrap();
    assert_eq!(manifest, capture.manifest);

    // Preview carries counts and names only, not private bodies or paths.
    let preview = serde_json::to_string(&capture.preview).unwrap();
    assert!(!preview.contains("SOUL-PRIVATE-MARKER"));
    assert!(!preview.contains("WORLD-BODY-MARKER"));
    assert!(!preview.contains("definition/world.jsonl"));
    assert_eq!(capture.preview.world_name, "合成の世界");
    assert_eq!(capture.preview.place_names.len(), 2);
    assert_eq!(capture.preview.resident_names, vec!["住人A".to_owned()]);
    assert_eq!(capture.preview.period_count, 1);
    assert!(capture
        .bytes
        .windows(b"SOUL-PRIVATE-MARKER".len())
        .any(|window| window == b"SOUL-PRIVATE-MARKER"));

    let world_lines = lines(&payloads, "definition/world.jsonl");
    assert_eq!(world_lines.len(), 1);
    assert_eq!(world_lines[0]["selectedPlaceId"], scope.place_id);
    assert_eq!(world_lines[0]["intervalSeconds"], 7);
    assert_eq!(
        lines(&payloads, "definition/places.jsonl").len(),
        2,
        "both places are captured"
    );
    let residents = lines(&payloads, "definition/residents.jsonl");
    assert_eq!(residents.len(), 1);
    assert_eq!(residents[0]["id"], agent);
    assert_eq!(residents[0]["soul"], "SOUL-PRIVATE-MARKER");
    assert!(residents[0]["iconPngBase64"].is_null());
    let retired_lines = lines(&payloads, "definition/retired.jsonl");
    assert_eq!(retired_lines.len(), 1);
    assert_eq!(retired_lines[0]["id"], retired);

    let states = lines(&payloads, "observation/states.jsonl");
    assert_eq!(states.len(), 2);
    let selected = states
        .iter()
        .find(|state| state["placeId"] == scope.place_id)
        .unwrap();
    assert!(matches!(
        selected["lifecycle"].as_str(),
        Some("Stopped" | "Paused")
    ));
    assert_eq!(selected["runIntent"], false);
    assert_eq!(selected["lastTurnPosition"], 4);

    let resident_states = lines(&payloads, "observation/residents.jsonl");
    assert_eq!(resident_states.len(), 1);
    assert_eq!(resident_states[0]["placeId"], scope.place_id);
    assert_eq!(resident_states[0]["membershipPresent"], false);
    assert_eq!(resident_states[0]["resourceState"], "Pending");
    assert!(resident_states[0]["stamina"].is_null());
    assert!(resident_states[0]["energy"].is_null());
    assert_eq!(
        resident_states[0]["memoryTraits"]["origin"],
        "Provisional"
    );
    // Private evaluation details are not captured.
    let serialized_state = serde_json::to_string(&resident_states[0]).unwrap();
    assert!(!serialized_state.contains("executionId"));
    assert!(!serialized_state.contains("reason"));

    let turns = lines(&payloads, "observation/history-turns.jsonl");
    assert_eq!(turns.len(), 4);
    assert_eq!(turns[0]["outcome"], "spoken");
    assert_eq!(turns[1]["outcome"], "silent");
    assert!(turns[1]["terminalReason"].is_null());
    assert_eq!(turns[2]["outcome"], "interrupted");
    assert_eq!(turns[2]["terminalReason"], "restart");
    assert_eq!(turns[3]["outcome"], "silent");
    let events = lines(&payloads, "observation/history-events.jsonl");
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["kind"], "UtterancePublished");
    assert_eq!(events[0]["payload"]["speaker"], "住人A");
    assert_eq!(events[1]["kind"], "SilenceRecorded");
    let publications = lines(&payloads, "observation/publications.jsonl");
    assert_eq!(publications.len(), 1);
    assert_eq!(publications[0]["placeId"], scope.place_id);
    assert_eq!(publications[0]["text"], "テーマ: 朝");

    let heads = lines(&payloads, "memory/heads.jsonl");
    assert_eq!(heads.len(), 1);
    assert_eq!(heads[0]["residentId"], agent);
    assert_eq!(heads[0]["headPresent"], false);
    assert_eq!(heads[0]["compactedThrough"], 0);
    assert_eq!(heads[0]["highWater"], 4);
    assert!(heads[0]["blocks"].as_array().unwrap().is_empty());
    let experiences = lines(&payloads, "memory/experiences.jsonl");
    assert_eq!(experiences.len(), 3);
    assert_eq!(experiences[0]["position"], 1);
    assert_eq!(experiences[0]["events"][0]["text"], "住人A: こんにちは");
    assert_eq!(experiences[1]["position"], 2);
    assert_eq!(experiences[1]["events"][0]["text"], "場は静かだった。");
    assert_eq!(experiences[2]["position"], 4);
    assert!(experiences[2]["events"].as_array().unwrap().is_empty());

    let settings = lines(&payloads, "accounting/settings.jsonl");
    assert_eq!(settings.len(), 1);
    assert_eq!(settings[0]["mode"], "Capped");
    assert_eq!(settings[0]["capacity"], 1000);
    assert_eq!(settings[0]["currentPeriodId"], period);
    let periods = lines(&payloads, "accounting/periods.jsonl");
    assert_eq!(periods.len(), 1);
    assert_eq!(periods[0]["periodId"], period);
    assert_eq!(periods[0]["consumed"], 950);
    assert_eq!(periods[0]["seriesComplete"], true);
    let settlements = lines(&payloads, "accounting/settlements.jsonl");
    assert_eq!(settlements.len(), 1);
    assert_eq!(settlements[0]["periodRevision"], 2);
    assert_eq!(settlements[0]["settledMs"], 1500);
    assert_eq!(settlements[0]["delta"], 950);

    // Unchanged state keeps the same digest even with a new package id/time.
    let again = store
        .capture_observation_backup(&scope, Uuid::new_v4(), "2026-12-26T01:00:00Z")
        .await
        .unwrap();
    assert_eq!(capture.digest, again.digest);
    // A newly confirmed turn changes the captured state and its digest.
    add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        5,
        Some("silent"),
        None,
        &participants,
    )
    .await;
    let changed = store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();
    assert_ne!(capture.digest, changed.digest);
}

#[tokio::test]
async fn capture_revalidates_scope_and_stopped_boundary() {
    let (store, scope) = world(1).await;
    add_agent(&store, &scope.world_id, "住人A", "SOUL", None).await;
    store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();

    let wrong_world = Scope {
        world_revision: scope.world_revision + 1,
        ..scope.clone()
    };
    assert_eq!(
        store
            .capture_observation_backup(&wrong_world, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::Conflict)
    );
    let wrong_place = Scope {
        place_revision: scope.place_revision + 1,
        ..scope.clone()
    };
    assert_eq!(
        store
            .capture_observation_backup(&wrong_place, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::Conflict)
    );
    let wrong_generation = Scope {
        run_generation: scope.run_generation + 1,
        ..scope.clone()
    };
    assert_eq!(
        store
            .capture_observation_backup(&wrong_generation, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::Conflict)
    );

    // A running place or run intent closes the capture boundary.
    sqlx::query("UPDATE place_checkpoints SET lifecycle='Running',run_intent=1 WHERE place_id=?")
        .bind(&scope.place_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query("UPDATE place_checkpoints SET lifecycle='Paused',run_intent=0 WHERE place_id=?")
        .bind(&scope.place_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();
    sqlx::query("UPDATE checkpoint SET lifecycle='Running',run_intent=1 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query("UPDATE checkpoint SET lifecycle='Paused',run_intent=0 WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();

    // Held tokens or a clock review leave accounting unsettled.
    let period = setup_period(&store, &scope.world_id).await;
    sqlx::query("UPDATE world_token_periods SET held=1 WHERE id=?")
        .bind(&period)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::AccountingReviewRequired)
    );
    sqlx::query("UPDATE world_token_periods SET held=0 WHERE id=?")
        .bind(&period)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    sqlx::query("UPDATE resource_clock SET review='forward' WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::AccountingReviewRequired)
    );
    sqlx::query("UPDATE resource_clock SET review=NULL WHERE singleton=1")
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();
}

#[tokio::test]
async fn active_turn_memory_job_reset_and_recovery_block_capture() {
    let (store, scope) = world(1).await;
    let agent = add_agent(&store, &scope.world_id, "住人A", "SOUL", None).await;
    // An in-progress turn has no confirmed boundary.
    let running = add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        1,
        None,
        None,
        &[agent.clone()],
    )
    .await;
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query("DELETE FROM simulation_turns WHERE id=?")
        .bind(&running)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();

    // An active memory organization job is unfinished work.
    let job = format!("job-{}", new_id());
    sqlx::query(
        "INSERT INTO memory_jobs(id,agent_id,expected_head_revision,source_turn_count,compacted_through,context_json,snapshot_hash) VALUES(?,?,0,0,0,'{}','snapshot')",
    )
    .bind(&job)
    .bind(&agent)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query("UPDATE memory_jobs SET status='Superseded' WHERE id=?")
        .bind(&job)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();

    // A pending H1 reset is an unresolved memory state.
    sqlx::query("INSERT INTO memory_h1_reset_required(world_id) VALUES(?)")
        .bind(&scope.world_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query("DELETE FROM memory_h1_reset_required WHERE world_id=?")
        .bind(&scope.world_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();

    // A recovery boundary or recorded stop reason requires the recovery screen.
    let turn = add_turn(
        &store,
        &scope.world_id,
        &scope.place_id,
        2,
        Some("interrupted"),
        Some(serde_json::json!({"outcome":"interrupted","reason":"restart"})),
        &[agent],
    )
    .await;
    sqlx::query(
        "INSERT INTO observation_runtime_details(place_id,run_generation,stop_reason,recovery_turn_id) VALUES(?,0,NULL,?)",
    )
    .bind(&scope.place_id)
    .bind(&turn)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query(
        "UPDATE observation_runtime_details SET recovery_turn_id=NULL,stop_reason='TurnInterrupted' WHERE place_id=?",
    )
    .bind(&scope.place_id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );
    sqlx::query("UPDATE observation_runtime_details SET stop_reason=NULL WHERE place_id=?")
        .bind(&scope.place_id)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();
}

#[tokio::test]
async fn unknown_owner_care_and_unsettled_execution_are_rejected() {
    // A turn owned by no identifiable place is rejected when several places exist.
    let (store, scope) = world(2).await;
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) VALUES(?,99,'{}','[]','spoken')",
    )
    .bind(new_id())
    .execute(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        store
            .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );

    // Pending care is unfinished maintenance.
    let (care_store, care_scope) = world(1).await;
    let command = new_id();
    sqlx::query("INSERT INTO resource_commands VALUES(?,'Care','{}','{}')")
        .bind(&command)
        .execute(&care_store.resources().pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO care_queue(command_id,world_id,eligible,excluded) VALUES(?,?,0,0)")
        .bind(&command)
        .bind(&care_scope.world_id)
        .execute(&care_store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        care_store
            .capture_observation_backup(&care_scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::GateClosed)
    );

    // A world observation execution without terminal facts is unsettled.
    let (unsettled_store, unsettled_scope) = world(1).await;
    let period = setup_period(&unsettled_store, &unsettled_scope.world_id).await;
    sqlx::query(
        "INSERT INTO resource_executions(id,cohort_id,world_id,period_id,scope,agent_id,turn_id,purpose,configuration_revision,identity,input_upper,output_upper,reservation_total,bound_evidence,created_ms) VALUES(?,?,?,?, 'World',NULL,NULL,'Summary',1,'{}',NULL,NULL,NULL,NULL,100)",
    )
    .bind(new_id())
    .bind(new_id())
    .bind(&unsettled_scope.world_id)
    .bind(&period)
    .execute(&unsettled_store.resources().pool)
    .await
    .unwrap();
    assert_eq!(
        unsettled_store
            .capture_observation_backup(&unsettled_scope, Uuid::new_v4(), COMMITTED)
            .await
            .err(),
        Some(Error::AccountingReviewRequired)
    );
}

#[tokio::test]
async fn icon_png_is_normalized_and_captured() {
    let (store, scope) = world(1).await;
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 128, 128);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&vec![23u8; 128 * 128 * 3])
            .unwrap();
    }
    let icon = format!(
        "data:image/png;base64,{}",
        STANDARD.encode(&png)
    );
    let agent = add_agent(
        &store,
        &scope.world_id,
        "絵のある住人",
        "SOUL",
        Some(icon),
    )
    .await;
    let capture = store
        .capture_observation_backup(&scope, Uuid::new_v4(), COMMITTED)
        .await
        .unwrap();
    let (_, payloads) = observation_backup::read_backup(&capture.bytes).unwrap();
    let residents = lines(&payloads, "definition/residents.jsonl");
    assert_eq!(residents.len(), 1);
    assert_eq!(residents[0]["id"], agent);
    let encoded = residents[0]["iconPngBase64"].as_str().unwrap();
    let normalized = STANDARD.decode(encoded).unwrap();
    assert!(normalized.starts_with(b"\x89PNG\r\n\x1a\n"));
}
