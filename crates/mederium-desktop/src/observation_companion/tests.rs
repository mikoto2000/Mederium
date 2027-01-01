use super::*;
use serde_json::json;

async fn scope(store: &Generation2Store, name: &str) -> Target {
    let world = uuid::Uuid::new_v4().to_string();
    let place = uuid::Uuid::new_v4().to_string();
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO worlds(id,revision,data) VALUES(?,1,?)")
        .bind(&world)
        .bind(json!({"id":world,"revision":1,"name":name}).to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO places(id,revision,world_id,data) VALUES(?,1,?,?)")
        .bind(&place)
        .bind(&world)
        .bind(json!({"id":place,"revision":1,"worldId":world,"name":"同名の場"}).to_string())
        .execute(pool)
        .await
        .unwrap();
    Target {
        world_id: world,
        place_id: Some(place),
    }
}

async fn turn(store: &Generation2Store, target: &Target, outcome: Option<&str>) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let pool = &store.resources().pool;
    sqlx::query(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome)
                 SELECT ?,COALESCE(max(number),0)+1,?,'[]',? FROM simulation_turns",
    )
    .bind(&id)
    .bind(json!({"worldId":target.world_id,"placeId":target.place_id}).to_string())
    .bind(outcome)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn event(
    store: &Generation2Store,
    turn: &str,
    visibility: &str,
    kind: &str,
    text: &str,
) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO simulation_events(id,turn_id,visibility,kind,payload) VALUES(?,?,?,?,?)",
    )
    .bind(&id)
    .bind(turn)
    .bind(visibility)
    .bind(kind)
    .bind(json!({"text":text,"currentActivity":text,"reason":"private reason"}).to_string())
    .execute(&store.resources().pool)
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn public_search_is_scoped_by_ids_and_counts_only_confirmed_public_turns() {
    let store = Generation2Store::memory().await.unwrap();
    let a = scope(&store, "A").await;
    let b = scope(&store, "B").await;
    let first = turn(&store, &a, Some("spoken")).await;
    let source = event(
        &store,
        &first,
        "Place",
        "UtterancePublished",
        "二角取りをしよう",
    )
    .await;
    event(&store, &first, "Place", "ActivityChanged", "ピースを並べた").await;
    event(
        &store,
        &first,
        "Self",
        "ThemeIntroduced",
        "二角取り private memory",
    )
    .await;
    event(
        &store,
        &first,
        "Place",
        "InternalDecision",
        "二角取り internal",
    )
    .await;
    let failed = turn(&store, &a, Some("failed")).await;
    event(
        &store,
        &failed,
        "Place",
        "ActivityChanged",
        "二角取り failed",
    )
    .await;
    let other = turn(&store, &b, Some("spoken")).await;
    event(
        &store,
        &other,
        "Place",
        "UtterancePublished",
        "二角取り other world",
    )
    .await;

    let state = store.companion_tree().await.unwrap();
    assert_eq!(state[0].unread, 1);
    let results = store
        .companion_search(
            &a,
            Search {
                keyword: "二角取り".into(),
                ..Search::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(results.events.len(), 2);
    assert_eq!(results.events[0].source.event_id, source);
    let payload = serde_json::to_string(&results).unwrap();
    for secret in ["private", "internal", "failed", "other world"] {
        assert!(!payload.contains(secret));
    }
    let forged = Target {
        world_id: a.world_id,
        place_id: b.place_id,
    };
    assert_eq!(
        store
            .companion_search(&forged, Search::default())
            .await
            .err(),
        Some(Error::InvalidInput)
    );
}

#[tokio::test]
async fn long_companion_diary_search_reports_scan_and_result_limits() {
    let store = Generation2Store::memory().await.unwrap();
    let target = scope(&store, "diary search").await;
    let place = target.place_id.as_deref().unwrap();
    let mut sources = Vec::new();
    for position in 1..=2 {
        let id = turn(&store, &target, Some("spoken")).await;
        sources.push(Source {
            world_id: target.world_id.clone(),
            place_id: place.into(),
            position,
            event_id: event(&store, &id, "Place", "ActivityChanged", "公開した庭の記録").await,
        });
    }
    let pool = &store.resources().pool;
    let fill = |text: &str, source: &Source| {
        json!({
            "operationId":"","target":target,"savedMs":1000,"speaker":"監視文鳥","question":null,
            "claims":[{"kind":"Observed","text":text,"sources":[source]}],
            "coverage":[],"missingTurns":0,"remainingTurns":0,"version":1
        })
        .to_string()
    };
    for (label, copies, sample) in [
        ("outside-cap", 1, fill("完全に古い記録", &sources[0])),
        ("old", 1, fill("二角取りの古い記録", &sources[0])),
        ("distractor", 4999, fill("二角取りの区間外", &sources[1])),
    ] {
        sqlx::query(
            "WITH RECURSIVE ids(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM ids WHERE n<?1)
             INSERT INTO companion_history(operation_id,world_id,place_id,mode,receipt)
             SELECT ?2||'-'||n,?3,?4,'Diary',json_set(?5,'$.operationId',?2||'-'||n) FROM ids",
        )
        .bind(copies)
        .bind(label)
        .bind(&target.world_id)
        .bind(place)
        .bind(sample)
        .execute(pool)
        .await
        .unwrap();
    }

    let query = |keyword: &str| Search {
        keyword: keyword.into(),
        from: Some(1),
        through: Some(1),
    };
    let mut samples = Vec::new();
    for _ in 0..10 {
        let started = std::time::Instant::now();
        let result = store
            .companion_search(&target, query("二角取り"))
            .await
            .unwrap();
        samples.push(started.elapsed().as_micros());
        assert_eq!(result.diaries.len(), 1);
        assert_eq!(result.diaries[0].operation_id, "old-1");
        assert!(result.limited, "older candidate beyond scan cap");
    }
    samples.sort_unstable();
    println!(
        "companion-diaries fixture=5001 matches=1 search_samples=10 p50_us={} p95_us={}",
        samples[4], samples[9]
    );
    let omitted = store
        .companion_search(&target, query("完全に古い記録"))
        .await
        .unwrap();
    assert!(omitted.diaries.is_empty() && omitted.limited);
    let full = store
        .companion_search(
            &target,
            Search {
                keyword: "二角取り".into(),
                ..Search::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(full.diaries.len(), 5);
    assert!(full.limited, "more than five matching diaries");
    sqlx::query(
        "DELETE FROM companion_history WHERE operation_id LIKE 'distractor-%' AND sequence>6",
    )
    .execute(pool)
    .await
    .unwrap();
    let exactly = store
        .companion_search(
            &target,
            Search {
                keyword: "二角取り".into(),
                ..Search::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(exactly.diaries.len(), 5);
    assert!(!exactly.limited);
}

#[tokio::test]
async fn diary_save_is_atomic_and_uses_the_actual_set_of_frozen_public_turns() {
    use reports::{save_answer_in, Answer};
    let root = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(root.path()).await.unwrap();
    let a = scope(&store, "world A").await;
    let first = turn(&store, &a, Some("spoken")).await;
    event(
        &store,
        &first,
        "Place",
        "UtterancePublished",
        "あとで休憩しよう",
    )
    .await;
    event(&store, &first, "Place", "ActivityChanged", "盤を開いた").await;
    let delayed = turn(&store, &a, None).await;
    event(&store, &delayed, "Place", "ActivityChanged", "休憩した").await;
    let third = turn(&store, &a, Some("silent")).await;
    event(&store, &third, "Place", "SilenceRecorded", "private detail").await;

    let frozen = store.preview_companion_report(&a, None).await.unwrap();
    assert_eq!(
        frozen
            .coverage
            .iter()
            .map(|p| p.position)
            .collect::<Vec<_>>(),
        [1, 3]
    );
    assert_eq!(frozen.events.len(), 3);
    let entry = Entry {
        operation_id: uuid::Uuid::new_v4().to_string(),
        target: a.clone(),
        saved_ms: 1000,
        speaker: store.companion_profile().await.unwrap().name,
        question: None,
        claims: Vec::new(),
        coverage: Vec::new(),
        missing_turns: 0,
        remaining_turns: 0,
        version: 1,
    };
    let valid = Answer {
        claims: vec![Claim {
            kind: ClaimKind::Planned,
            text: "休憩する予定を話した。".into(),
            sources: vec![frozen.events[0].source.clone()],
        }],
        coverage: vec![frozen.coverage[0].clone()],
    };
    let ledger = &store.resources().pool;
    sqlx::query("UPDATE simulation_turns SET outcome='spoken' WHERE id=?")
        .bind(&delayed)
        .execute(ledger)
        .await
        .unwrap();
    let fourth = turn(&store, &a, Some("spoken")).await;
    event(
        &store,
        &fourth,
        "Place",
        "ActivityChanged",
        "休憩から戻った",
    )
    .await;
    {
        let mut tx = ledger.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let mut exaggerated = valid.clone();
        exaggerated.coverage.push(frozen.coverage[1].clone());
        assert_eq!(
            save_answer_in(&mut tx, &entry, &exaggerated, &frozen.events, Some(&frozen))
                .await
                .err(),
            Some(Error::InvalidInput)
        );
        let mut invalid = valid.clone();
        invalid.claims[0].sources[0].event_id = uuid::Uuid::new_v4().to_string();
        assert_eq!(
            save_answer_in(&mut tx, &entry, &invalid, &frozen.events, Some(&frozen))
                .await
                .err(),
            Some(Error::InvalidInput)
        );
        let _ = save_answer_in(&mut tx, &entry, &valid, &frozen.events, Some(&frozen))
            .await
            .unwrap();
        tx.rollback().await.unwrap();
    }
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 4);
    assert!(store
        .companion_receipt(&entry.operation_id)
        .await
        .unwrap()
        .is_none());
    {
        let mut tx = ledger.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let saved = save_answer_in(&mut tx, &entry, &valid, &frozen.events, Some(&frozen))
            .await
            .unwrap();
        assert_eq!(saved.remaining_turns, 1);
        let again = save_answer_in(&mut tx, &entry, &valid, &frozen.events, Some(&frozen))
            .await
            .unwrap();
        assert_eq!(again.operation_id, saved.operation_id);
        tx.commit().await.unwrap();
    }
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 3);

    let old = store
        .preview_companion_report(&a, Some((2, 2)))
        .await
        .unwrap();
    let mut explicit = entry.clone();
    explicit.operation_id = uuid::Uuid::new_v4().to_string();
    let answer = Answer {
        claims: vec![Claim {
            kind: ClaimKind::Observed,
            text: "休憩した。".into(),
            sources: vec![old.events[0].source.clone()],
        }],
        coverage: old.coverage.clone(),
    };
    let mut tx = ledger.begin_with("BEGIN IMMEDIATE").await.unwrap();
    save_answer_in(&mut tx, &explicit, &answer, &old.events, Some(&old))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 3);

    let mut profile = store.companion_profile().await.unwrap();
    profile.name = "観察猫".into();
    profile.memory_bytes = 0;
    store.save_companion_profile(profile).await.unwrap();
    let saved = store
        .companion_receipt(&entry.operation_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.speaker, "監視文鳥");
    assert_eq!(saved.claims[0].text, "休憩する予定を話した。");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_memos")
            .fetch_one(ledger)
            .await
            .unwrap(),
        0
    );
    let world = Target {
        world_id: a.world_id.clone(),
        place_id: None,
    };
    assert!(store
        .companion_history(&world, true, None)
        .await
        .unwrap()
        .is_empty());
    assert!(store
        .companion_history(&a, false, None)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        store.companion_history(&a, true, None).await.unwrap().len(),
        2
    );
    store.close().await;
    let store = Generation2Store::open(root.path()).await.unwrap();
    let next = store.preview_companion_report(&a, None).await.unwrap();
    assert_eq!(
        next.coverage.iter().map(|p| p.position).collect::<Vec<_>>(),
        [2, 3, 4]
    );
    let covered = Answer {
        claims: next.events[..2]
            .iter()
            .map(|event| Claim {
                kind: ClaimKind::Observed,
                text: event.text.clone(),
                sources: vec![event.source.clone()],
            })
            .collect(),
        coverage: next.coverage[..2].to_vec(),
    };
    let mut second = entry.clone();
    second.operation_id = uuid::Uuid::new_v4().to_string();
    let mut tx = store
        .resources()
        .pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let saved = save_answer_in(&mut tx, &second, &covered, &next.events, Some(&next))
        .await
        .unwrap();
    assert_eq!(saved.coverage.len(), 2);
    tx.commit().await.unwrap();
    store.close().await;
    let store = Generation2Store::open(root.path()).await.unwrap();
    let unread = store.preview_companion_report(&a, None).await.unwrap();
    assert_eq!(
        unread
            .coverage
            .iter()
            .map(|p| p.position)
            .collect::<Vec<_>>(),
        [4]
    );
    store.close().await;
}

#[tokio::test]
async fn profile_survives_reopen_with_no_send_or_observation_changes() {
    let root = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(root.path()).await.unwrap();
    let mut profile = store.companion_profile().await.unwrap();
    assert_eq!((&*profile.name, profile.memory_bytes), ("監視文鳥", 8192));
    profile.name = "庭を見守る猫".into();
    profile.soul = "風の音にも耳を澄ませる。".into();
    profile.memory_bytes = 65_536;
    store.save_companion_profile(profile.clone()).await.unwrap();
    assert_eq!(
        store.save_companion_profile(profile).await.err(),
        Some(Error::Conflict)
    );
    store.close().await;
    let store = Generation2Store::open(root.path()).await.unwrap();
    let actual = store.companion_profile().await.unwrap();
    assert_eq!(
        (&*actual.name, &*actual.soul, actual.memory_bytes),
        ("庭を見守る猫", "風の音にも耳を澄ませる。", 65_536)
    );
    assert!(store.companion_tree().await.unwrap().is_empty());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[tokio::test]
async fn standing_approval_is_recorded_revoked_and_invalidated_by_revision_changes() {
    use crate::resource_binding::tests::fixture_with_url;

    let root = tempfile::tempdir().unwrap();
    let (store, _) = fixture_with_url(
        Generation2Store::open(root.path()).await.unwrap(),
        "http://127.0.0.1:19876/v1",
    )
    .await;
    let mut model = store.catalog().await.unwrap().profiles[0].clone();
    model.id = uuid::Uuid::new_v4().to_string();
    model.revision = 0;
    store.save_profile(model.clone()).await.unwrap();
    let connection_revision = store
        .catalog()
        .await
        .unwrap()
        .connections
        .iter()
        .find(|connection| connection.id == model.connection_id)
        .unwrap()
        .revision;
    let setting = crate::resource_model::TokenModelSetting {
        profile_id: model.id.clone(),
        profile_revision: 1,
        connection_revision,
        revision: 0,
        model_name: "退役確認用のモデル".into(),
        adapter: "OpenAIChatCompletions".into(),
        input_method: "Unavailable".into(),
        total_output_confirmed: false,
        evidence_source: "synthetic fixture".into(),
        reasoning: Default::default(),
    };
    store
        .save_token_model(&uuid::Uuid::new_v4().to_string(), setting.clone())
        .await
        .unwrap();
    let mut draft = store.companion_profile().await.unwrap();
    assert_eq!(store.companion_approval().await.unwrap(), None);
    assert_eq!(
        store
            .approve_companion(draft.revision, &model.id, 1000)
            .await
            .err(),
        Some(Error::Conflict)
    );
    draft.model_profile_id = Some(model.id.clone());
    let saved = store.save_companion_profile(draft).await.unwrap();
    assert_eq!(
        store
            .approve_companion(saved.revision - 1, &model.id, 1000)
            .await
            .err(),
        Some(Error::Conflict)
    );
    let view = store
        .approve_companion(saved.revision, &model.id, 1000)
        .await
        .unwrap();
    assert!(view.approved && view.active);
    assert_eq!(view.model_profile_id, model.id);
    assert!(store.companion_approval_active().await.unwrap());
    let current = store.companion_approval().await.unwrap().unwrap();
    assert_eq!(current.id, view.id);
    assert!(current.active);
    let mut edited = saved.clone();
    edited.soul = "変更後のプロフィール".into();
    let edited = store.save_companion_profile(edited).await.unwrap();
    assert_ne!(edited.revision, saved.revision);
    assert!(!store.companion_approval_active().await.unwrap());
    let stale = store.companion_approval().await.unwrap().unwrap();
    assert!(!stale.active);
    let renewed = store
        .approve_companion(edited.revision, &model.id, 2000)
        .await
        .unwrap();
    assert!(renewed.active);
    assert_ne!(renewed.id, view.id);
    store.revoke_companion_approval().await.unwrap();
    assert_eq!(store.companion_approval().await.unwrap(), None);
    assert!(!store.companion_approval_active().await.unwrap());
    let reapproved = store
        .approve_companion(edited.revision, &model.id, 3000)
        .await
        .unwrap();
    assert!(reapproved.active);
    assert_ne!(reapproved.id, renewed.id);
    store.delete_profile(&model.id, 1).await.unwrap();
    assert_eq!(store.companion_approval().await.unwrap(), None);
    assert!(!store.companion_approval_active().await.unwrap());
    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM companion_approvals")
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
    store.close().await;
}

#[tokio::test]
async fn explicit_model_selection_survives_restart_and_retirement_disables_it() {
    use crate::resource_binding::tests::fixture_with_url;

    let root = tempfile::tempdir().unwrap();
    let (store, _) = fixture_with_url(
        Generation2Store::open(root.path()).await.unwrap(),
        "http://127.0.0.1:19876/v1",
    )
    .await;
    let mut alias = store.catalog().await.unwrap().profiles[0].clone();
    alias.id = uuid::Uuid::new_v4().to_string();
    alias.revision = 0;
    store.save_profile(alias.clone()).await.unwrap();
    let mut draft = store.companion_profile().await.unwrap();
    assert!(draft.model_profile_id.is_none());
    draft.model_profile_id = Some(alias.id.clone());
    let saved = store.save_companion_profile(draft.clone()).await.unwrap();
    assert_eq!(
        store.save_companion_profile(draft).await.err(),
        Some(Error::Conflict)
    );
    store.close().await;

    let store = Generation2Store::open(root.path()).await.unwrap();
    let persisted = store.companion_profile().await.unwrap();
    assert_eq!(
        persisted.model_profile_id.as_deref(),
        Some(alias.id.as_str())
    );
    assert_eq!(persisted.revision, saved.revision);
    store.delete_profile(&alias.id, 1).await.unwrap();
    let retired = store.companion_profile().await.unwrap();
    assert!(retired.model_profile_id.is_none());
    assert_eq!(retired.revision, persisted.revision + 1);
    assert_eq!(
        store.save_companion_profile(persisted).await.err(),
        Some(Error::ModelContractMissing)
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
    store.close().await;
}

#[tokio::test]
async fn diary_confirmed_position_stops_at_each_places_first_gap() {
    use reports::{save_answer_in, Answer, DiaryConfirmedPosition};

    let root = tempfile::tempdir().unwrap();
    let store = Generation2Store::open(root.path()).await.unwrap();
    let a = scope(&store, "日誌の世界").await;
    let a_id = a.place_id.as_ref().unwrap();
    let pool = &store.resources().pool;
    let b_id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO places(id,revision,world_id,data) VALUES(?,1,?,?)")
        .bind(&b_id)
        .bind(&a.world_id)
        .bind(json!({"id":b_id,"revision":1,"worldId":a.world_id,"name":"同名の場"}).to_string())
        .execute(pool)
        .await
        .unwrap();
    let b = Target {
        world_id: a.world_id.clone(),
        place_id: Some(b_id.clone()),
    };
    let outside = scope(&store, "別世界").await;
    let empty = store.companion_diary_candidate(&outside).await.unwrap();
    assert_eq!(empty.confirmed_positions[0].through, 0);
    assert!(!empty.confirmed_positions[0].waiting_for_public_turn);
    for _ in 1..=13 {
        let id = turn(&store, &b, Some("spoken")).await;
        event(&store, &id, "Place", "ActivityChanged", "別の場の記録").await;
    }
    let mut a13 = String::new();
    for position in 1..=14 {
        if position == 13 {
            a13 = turn(&store, &a, Some("silent")).await;
            event(&store, &a13, "Self", "SilenceRecorded", "非公開の沈黙").await;
            continue;
        }
        let id = turn(&store, &a, Some("spoken")).await;
        event(&store, &id, "Place", "ActivityChanged", "場 A の公開記録").await;
        if position == 12 {
            event(
                &store,
                &id,
                "Place",
                "ThemeIntroduced",
                "同じターンの別記録",
            )
            .await;
        }
    }
    sqlx::query(
        "INSERT INTO companion_reviewed
         SELECT turn_id FROM observation_turn_positions
         WHERE (place_id=? AND position<=10) OR place_id=?",
    )
    .bind(a_id)
    .bind(&b_id)
    .execute(pool)
    .await
    .unwrap();

    let initial = store.companion_diary_candidate(&a).await.unwrap();
    let at = |through, waiting_for_public_turn| DiaryConfirmedPosition {
        place_id: a_id.clone(),
        through,
        waiting_for_public_turn,
    };
    assert_eq!(initial.confirmed_positions, [at(10, false)]);
    let frozen = store.preview_companion_report(&a, None).await.unwrap();
    assert_eq!(
        frozen
            .coverage
            .iter()
            .map(|p| p.position)
            .collect::<Vec<_>>(),
        [11, 12, 14],
    );
    let newest = turn(&store, &a, Some("spoken")).await;
    event(
        &store,
        &newest,
        "Place",
        "ActivityChanged",
        "候補確定後の新着",
    )
    .await;
    assert_eq!(
        store
            .companion_diary_candidate(&a)
            .await
            .unwrap()
            .confirmed_positions,
        [at(10, false)],
    );
    let entry = Entry {
        operation_id: uuid::Uuid::new_v4().to_string(),
        target: a.clone(),
        saved_ms: 1000,
        speaker: "監視文鳥".into(),
        question: None,
        claims: vec![],
        coverage: vec![],
        missing_turns: frozen.missing_turns,
        remaining_turns: frozen.remaining_turns,
        version: 1,
    };
    let answer = Answer {
        claims: vec![Claim {
            kind: ClaimKind::Observed,
            text: "場 A の公開記録を確認した。".into(),
            sources: frozen.events.iter().map(|e| e.source.clone()).collect(),
        }],
        coverage: frozen.coverage.clone(),
    };
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let mut changed = answer.clone();
    changed.coverage[2].position = 15;
    assert_eq!(
        save_answer_in(&mut tx, &entry, &changed, &frozen.events, Some(&frozen))
            .await
            .err(),
        Some(Error::InvalidInput),
    );
    save_answer_in(&mut tx, &entry, &answer, &frozen.events, Some(&frozen))
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(
        store
            .companion_diary_candidate(&a)
            .await
            .unwrap()
            .confirmed_positions,
        [at(10, false)],
    );
    assert!(store
        .companion_receipt(&entry.operation_id)
        .await
        .unwrap()
        .is_none());

    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
    save_answer_in(&mut tx, &entry, &answer, &frozen.events, Some(&frozen))
        .await
        .unwrap();
    save_answer_in(&mut tx, &entry, &answer, &frozen.events, Some(&frozen))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let world = Target {
        world_id: a.world_id.clone(),
        place_id: None,
    };
    let progress = store.companion_diary_candidate(&world).await.unwrap();
    assert_eq!(progress.confirmed_positions.len(), 2);
    assert!(progress.confirmed_positions.contains(&at(12, true)));
    assert!(progress
        .confirmed_positions
        .contains(&DiaryConfirmedPosition {
            place_id: b_id,
            through: 13,
            waiting_for_public_turn: false,
        }));
    assert_eq!(progress.coverage.len(), 1);
    assert_eq!(
        (
            &progress.coverage[0].place_id,
            progress.coverage[0].position
        ),
        (a_id, 15)
    );
    let remaining: Vec<i64> = sqlx::query_scalar(
        "SELECT p.position FROM observation_turn_positions p
         WHERE p.place_id=? AND NOT EXISTS(
             SELECT 1 FROM companion_reviewed r WHERE r.turn_id=p.turn_id
         ) ORDER BY p.position",
    )
    .bind(a_id)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(remaining, [13, 15]);
    let history = store.companion_history(&a, true, None).await.unwrap();
    assert_eq!(history.len(), 1);
    let receipt = serde_json::to_value(&history[0].entry).unwrap();
    store.close().await;

    let store = Generation2Store::open(root.path()).await.unwrap();
    assert_eq!(
        store
            .companion_diary_candidate(&a)
            .await
            .unwrap()
            .confirmed_positions,
        [at(12, true)],
    );
    event(
        &store,
        &a13,
        "Place",
        "SilenceRecorded",
        "確定した公開の沈黙",
    )
    .await;
    assert_eq!(
        store
            .companion_diary_candidate(&a)
            .await
            .unwrap()
            .confirmed_positions,
        [at(12, false)],
    );
    // Model the existing confirmed set after a later, successful diary covers A13.
    sqlx::query("INSERT INTO companion_reviewed VALUES(?)")
        .bind(a13)
        .execute(&store.resources().pool)
        .await
        .unwrap();
    assert_eq!(
        store
            .companion_diary_candidate(&a)
            .await
            .unwrap()
            .confirmed_positions,
        [at(14, false)],
    );
    let b_progress = store.companion_diary_candidate(&b).await.unwrap();
    assert_eq!(b_progress.confirmed_positions.len(), 1);
    assert_eq!(b_progress.confirmed_positions[0].through, 13);
    let history = store.companion_history(&a, true, None).await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(serde_json::to_value(&history[0].entry).unwrap(), receipt);
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM companion_reviewed),
                (SELECT count(*) FROM companion_executions),
                (SELECT count(*) FROM companion_periods)",
    )
    .fetch_one(&store.resources().pool)
    .await
    .unwrap();
    assert_eq!(counts, (27, 0, 0));
}

#[tokio::test]
async fn long_public_search_finds_old_sources_and_context_with_bounded_output() {
    let store = Generation2Store::memory().await.unwrap();
    let a = scope(&store, "long").await;
    let b = scope(&store, "other").await;
    let started = std::time::Instant::now();
    let mut evidence = Vec::new();
    for i in 1..=1005 {
        let id = turn(&store, &a, Some("spoken")).await;
        let text = match i {
            8 => "二角取りを始めると話した",
            9 => "盤のピースを並べた",
            950 => "二角取りの手を止め、お茶をいれた",
            1005 => "二角取りを再開した",
            _ => "庭の観察",
        };
        let kind = if i == 8 {
            "UtterancePublished"
        } else {
            "ActivityChanged"
        };
        let id = event(&store, &id, "Place", kind, text).await;
        if [8, 9, 950, 1005].contains(&i) {
            evidence.push(id);
        }
    }
    let secret = turn(&store, &b, Some("spoken")).await;
    event(
        &store,
        &secret,
        "Place",
        "ActivityChanged",
        "二角取り OUTSIDE",
    )
    .await;
    let seeded = started.elapsed();
    let mut samples = Vec::new();
    for _ in 0..30 {
        let clock = std::time::Instant::now();
        let search = store
            .companion_search(
                &a,
                Search {
                    keyword: "二角取り".into(),
                    ..Search::default()
                },
            )
            .await
            .unwrap();
        samples.push(clock.elapsed().as_micros());
        assert!(evidence.iter().all(|id| search
            .events
            .iter()
            .any(|event| &event.source.event_id == id)));
        assert_eq!(
            search
                .events
                .iter()
                .filter(|e| e.text.contains("二角取り"))
                .count(),
            3
        );
        assert!(search
            .events
            .iter()
            .all(|event| event.source.world_id == a.world_id));
        assert!(serde_json::to_vec(&search).unwrap().len() <= REPORT_MAX_BYTES);
    }
    samples.sort_unstable();
    println!(
        "companion-long fixture=1005+1 seed_ms={} search_samples={} p50_us={} p95_us={}",
        seeded.as_millis(),
        samples.len(),
        samples[14],
        samples[28]
    );
    let terms = generation::keywords_from_question("あの二角取り、もう終わった？");
    assert_eq!(terms, ["二角取り"]);
    assert_eq!(
        generation::keywords_from_question("「二角取り」はどうなった？"),
        terms
    );
    assert!(generation::keywords_from_question("最近どう？").is_empty());
    let mut tx = store.resources().pool.begin().await.unwrap();
    let result = search_keywords_in(&mut tx, &a, &Search::default(), &terms)
        .await
        .unwrap();
    assert!(evidence
        .iter()
        .all(|id| result.events.iter().any(|row| &row.source.event_id == id)));
    assert!(result
        .events
        .iter()
        .all(|row| row.source.world_id == a.world_id));
    assert_eq!(
        result
            .events
            .iter()
            .filter(|row| row.text.contains("二角取り"))
            .count(),
        3
    );
    tx.rollback().await.unwrap();

    let report = store.companion_diary_candidate(&a).await.unwrap();
    assert!(!report.coverage.is_empty() && report.coverage.len() <= 128);
    assert_eq!(report.remaining_turns + report.coverage.len() as i64, 1005);
    let sources = report
        .coverage
        .iter()
        .map(|p| p.position)
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        (1..=report.coverage.len() as i64).collect::<Vec<_>>()
    );
    assert_eq!(store.companion_tree().await.unwrap()[0].unread, 1005);
    sqlx::query(
        "INSERT INTO companion_reviewed
         SELECT turn_id FROM observation_turn_positions WHERE place_id=? AND position<=1000",
    )
    .bind(&a.place_id)
    .execute(&store.resources().pool)
    .await
    .unwrap();
    let mut diary_samples = Vec::new();
    let mut diary_bytes = 0;
    for _ in 0..10 {
        let clock = std::time::Instant::now();
        let candidate = store.companion_diary_candidate(&a).await.unwrap();
        diary_samples.push(clock.elapsed().as_micros());
        assert_eq!(candidate.confirmed_positions.len(), 1);
        assert_eq!(candidate.confirmed_positions[0].through, 1000);
        assert_eq!(candidate.coverage.len(), 5);
        assert_eq!(candidate.remaining_turns, 0);
        diary_bytes = serde_json::to_vec(&candidate).unwrap().len();
        assert!(diary_bytes < 1024);
    }
    diary_samples.sort_unstable();
    println!(
        "companion-diary-progress fixture=1005+1 samples={} p50_us={} max_us={} response_bytes={diary_bytes}",
        diary_samples.len(),
        diary_samples[4],
        diary_samples[9]
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM companion_executions")
            .fetch_one(&store.resources().pool)
            .await
            .unwrap(),
        0
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reply {
    Normal,
    ForgedSource,
    NoUsage,
    Interrupted,
    Overrun,
    SettlementFailure,
}

struct Wire {
    calls: std::sync::atomic::AtomicUsize,
    reply: Reply,
    scoped: bool,
}

impl crate::transport::RawWire for Wire {
    fn respond(
        &self,
        endpoint: crate::transport::ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), crate::transport::TransportFailure> {
        use crate::transport::{ModelEndpoint, TransportFailure};
        use std::sync::atomic::Ordering;
        self.calls.fetch_add(1, Ordering::AcqRel);
        assert_eq!(endpoint, ModelEndpoint::ChatCompletions);
        let wire: serde_json::Value = serde_json::from_slice(body).unwrap();
        assert_eq!(wire["model"], "fixture-2026-01-01");
        assert_eq!(wire["messages"][0]["role"], "system");
        assert_eq!(wire["messages"][1]["role"], "user");
        assert!(wire.get("tools").is_none());
        let input = wire["messages"][1]["content"].as_str().unwrap();
        for secret in [
            "PRIVATE_STATE_CANARY",
            "OTHER_SCOPE_CANARY",
            "own SOUL",
            "WORLD must not enter",
        ] {
            assert!(!input.contains(secret));
        }
        let input: serde_json::Value = serde_json::from_str(input).unwrap();
        if self.scoped {
            for forbidden in [
                "SECONDARY_OUTSIDE",
                "SECONDARY_MIXED",
                "SECONDARY_UNKNOWN",
                "SECONDARY_STALE",
            ] {
                assert!(
                    !input.to_string().contains(forbidden),
                    "{forbidden} reached the approved wire"
                );
            }
            assert!(input["memory"].to_string().contains("SECONDARY_INSIDE"));
            assert!(input["recentChat"].as_array().unwrap().is_empty());
            if input["mode"] == "Chat" {
                assert!(input["confirmedDiaries"]
                    .to_string()
                    .contains("SECONDARY_INSIDE"));
                let excerpt = &input["confirmedDiaries"][0];
                assert!(excerpt.get("missingTurns").is_none());
                assert!(excerpt.get("remainingTurns").is_none());
            }
        }
        let mut source = input["publicEvents"][0]["source"].clone();
        assert_eq!(input["publicEvents"][0]["text"], "二角取りを始めると話した");
        if self.reply == Reply::Interrupted {
            return Err(TransportFailure::ConnectionInterrupted);
        }
        if self.reply == Reply::ForgedSource {
            source["eventId"] = json!("invented");
        }
        let answer = json!({
            "claims":[{"kind":"Planned","text":"二角取りをする予定を話した。","sources":[source]}],
            "coverage":if input["mode"]=="Diary" {input["coverage"].clone()} else {json!([])}
        });
        let total = if self.reply == Reply::Overrun {
            5000
        } else {
            42
        };
        let mut response = json!({
            "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":answer.to_string()}}],
            "usage":{"prompt_tokens":total-9,"completion_tokens":9,"total_tokens":total}
        });
        if self.reply == Reply::NoUsage {
            response.as_object_mut().unwrap().remove("usage");
        }
        Ok((200, serde_json::to_vec(&response).unwrap()))
    }
}

struct OfflineLoopback;
impl crate::network_observation::AddressResolver for OfflineLoopback {
    async fn resolve(
        &self,
        _: &str,
        _: u16,
    ) -> Result<Vec<std::net::SocketAddr>, crate::network_observation::ObservationFailure> {
        panic!("a pinned numeric loopback route never needs a DNS call")
    }
}

impl crate::network_observation::NetworkSource for OfflineLoopback {
    async fn epoch(&self) -> Result<String, crate::network_observation::ObservationFailure> {
        Ok("synthetic loopback epoch".into())
    }
    async fn observe(
        &self,
        addresses: &[std::net::SocketAddr],
        interface: Option<u32>,
    ) -> Result<
        crate::network_observation::ObservedNetwork,
        crate::network_observation::ObservationFailure,
    > {
        assert_eq!(interface, Some(7));
        assert_eq!(addresses, &["127.0.0.1:19876".parse().unwrap()]);
        Ok(crate::network_observation::ObservedNetwork {
            identity: "synthetic loopback".into(),
            epoch: "synthetic loopback epoch".into(),
            interface,
            prefixes: Vec::new(),
        })
    }
}
struct FixedTime;
impl mederium_engine::Clock for FixedTime {
    fn monotonic_millis(&self) -> u64 {
        1000
    }
    fn accounting_utc_seconds(&self) -> Result<i64, Error> {
        Ok(1)
    }
}
struct UnusedRandom;
impl mederium_engine::RandomSource for UnusedRandom {
    fn next_u64(&mut self) -> Result<u64, Error> {
        panic!("companion must not draw the observation random source")
    }
}

#[tokio::test]
async fn approved_raw_wire_companion_has_its_own_account_on_the_registered_local_model() {
    use crate::{
        dispatch_permit::PermitSignal,
        resource_binding::tests::fixture_with_url,
        resource_driver::ResourceDriver,
        resource_gateway::ResourceGateway,
        resource_ledger::{ResourceLedger, WorldConfiguration},
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
    };
    use mederium_domain::{
        budget::ClockReading,
        resources::world::{Cycle, Policy},
    };
    use std::sync::{atomic::Ordering, Arc};

    for reply in [
        Reply::Normal,
        Reply::ForgedSource,
        Reply::NoUsage,
        Reply::Interrupted,
        Reply::Overrun,
        Reply::SettlementFailure,
    ] {
        let url = "http://127.0.0.1:19876/v1";
        let root = tempfile::tempdir().unwrap();
        let (store, _) =
            fixture_with_url(Generation2Store::open(root.path()).await.unwrap(), url).await;
        let catalog = store.catalog().await.unwrap();
        let world = catalog.world.unwrap().id;
        let place = uuid::Uuid::new_v4().to_string();
        let target = Target {
            world_id: world.clone(),
            place_id: Some(place.clone()),
        };
        let model = &catalog.profiles[0];
        let connection = &catalog.connections[0];
        let same_provider_alias = if reply == Reply::Overrun {
            let mut alias = model.clone();
            alias.id = uuid::Uuid::new_v4().to_string();
            alias.revision = 0;
            store.save_profile(alias.clone()).await.unwrap();
            let mut setting = crate::resource_model::TokenModelSetting {
                profile_id: alias.id,
                profile_revision: 1,
                connection_revision: connection.revision,
                revision: 0,
                model_name: "Same provider fixture".into(),
                adapter: "OpenAIChatCompletions".into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: "synthetic fixture".into(),
                reasoning: Default::default(),
            };
            store
                .save_token_model(&uuid::Uuid::new_v4().to_string(), setting.clone())
                .await
                .unwrap();
            setting.revision = 1;
            Some(setting)
        } else {
            None
        };
        if matches!(reply, Reply::Overrun | Reply::Normal) {
            let mut unused = catalog.agents[0].clone();
            unused.model_profile_id = None;
            store.save_agent(unused).await.unwrap();
        }
        let route = RouteSnapshot::new(
            url,
            &["127.0.0.1:19876".parse().unwrap()],
            "synthetic loopback",
            Some(7),
        )
        .unwrap();
        let consent = RouteConsentService::new();
        let review = consent
            .review(
                store.native_catalog(),
                &connection.id,
                connection.revision,
                &route,
                0,
            )
            .await
            .unwrap();
        consent
            .approve_generation2(
                &store,
                &uuid::Uuid::new_v4().to_string(),
                &review.review_id,
                PlaintextConsent::BodyOnly,
                &route,
                1,
            )
            .await
            .unwrap();
        store
            .save_place(crate::catalog::PlaceDto {
                id: place,
                world_id: world.clone(),
                name: "庭".into(),
                markdown: "PRIVATE_STATE_CANARY".into(),
                revision: 0,
            })
            .await
            .unwrap();
        let id = turn(&store, &target, Some("spoken")).await;
        event(
            &store,
            &id,
            "Place",
            "UtterancePublished",
            "二角取りを始めると話した",
        )
        .await;
        event(&store, &id, "Self", "AgentJoined", "PRIVATE_STATE_CANARY").await;
        let other = scope(&store, "other").await;
        let id = turn(&store, &other, Some("spoken")).await;
        event(
            &store,
            &id,
            "Place",
            "ActivityChanged",
            "二角取り OTHER_SCOPE_CANARY",
        )
        .await;
        let ledger = store.resources();
        sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
            .execute(&ledger.pool)
            .await
            .unwrap();
        ledger
            .configure(
                &uuid::Uuid::new_v4().to_string(),
                &world,
                0,
                WorldConfiguration {
                    policy: Policy::capped(100, Cycle::Manual).unwrap(),
                    cycle: Cycle::Manual,
                    timezone: "UTC".into(),
                    alert_enabled: false,
                    alert_threshold: 20,
                },
                1000,
            )
            .await
            .unwrap();
        let mut preference = store.companion_profile().await.unwrap();
        preference.model_profile_id = Some(model.id.clone());
        store.save_companion_profile(preference).await.unwrap();
        let store = Arc::new(store);
        let driver = ResourceDriver::new(store.clone(), FixedTime, UnusedRandom)
            .await
            .unwrap();
        let original = driver.status().await;
        let request = || Request::Diary {
            from: None,
            through: None,
        };
        assert_eq!(
            driver
                .review_companion(target.clone(), request(), &model.id, false)
                .await
                .err()
                .map(|failure| failure.code),
            Some(Error::SendingDisabled)
        );
        assert_eq!(
            driver
                .review_companion(target.clone(), request(), &model.id, true)
                .await
                .err()
                .map(|failure| failure.code),
            Some(Error::WorldBudgetUnconfigured)
        );
        let small = driver.set_companion_period(&world, None, 0).await.unwrap();
        assert_eq!(
            driver
                .review_companion(target.clone(), request(), &model.id, true)
                .await
                .err()
                .map(|failure| failure.code),
            Some(Error::BudgetInsufficient)
        );
        let period = driver
            .set_companion_period(&world, Some(&small.period_id), 12_000)
            .await
            .unwrap();
        if reply == Reply::Normal {
            let signal = Arc::new(PermitSignal::new());
            signal.activate();
            let prepared = store
                .prepare_companion(
                    target.clone(),
                    request(),
                    &model.id,
                    uuid::Uuid::new_v4(),
                    1000,
                    signal.permit(),
                )
                .await
                .unwrap();
            let mut settings = store.companion_profile().await.unwrap();
            settings.model_profile_id = None;
            let mut cleared = store.save_companion_profile(settings).await.unwrap();
            assert_eq!(
                store
                    .prepare_companion(
                        target.clone(),
                        request(),
                        &model.id,
                        uuid::Uuid::new_v4(),
                        1000,
                        signal.permit()
                    )
                    .await
                    .err()
                    .map(|failure| failure.code),
                Some(Error::ModelContractMissing)
            );
            cleared.model_profile_id = Some(model.id.clone());
            store.save_companion_profile(cleared).await.unwrap();
            let mut tx = store.resources().pool.begin().await.unwrap();
            assert_eq!(
                prepared
                    .validate_in(&mut tx, 1000)
                    .await
                    .map_err(|failure| failure.public_error()),
                Err(Error::Conflict)
            );
            tx.rollback().await.unwrap();
        }
        let wire = Arc::new(Wire {
            calls: Default::default(),
            reply,
            scoped: false,
        });
        let now = || {
            Ok(ClockReading {
                utc_ms: 1000,
                monotonic_ms: 1000,
            })
        };
        let mut gateway = ResourceGateway::new(
            &store,
            &OfflineLoopback,
            &OfflineLoopback,
            &now,
            crate::resource_fake_wire_tests::limits(),
        );
        gateway.test_wire = Some(wire.clone());
        let network = Arc::new(PermitSignal::new());
        network.activate();

        let cancelled = driver
            .review_companion(
                target.clone(),
                Request::Diary {
                    from: None,
                    through: None,
                },
                &model.id,
                true,
            )
            .await
            .unwrap();
        driver.cancel_companion(&cancelled.id).await.unwrap();
        assert_eq!(
            driver
                .run_companion_fixture(&cancelled.id, network.permit(), &gateway)
                .await
                .err(),
            Some(Error::GateClosed)
        );
        assert_eq!(wire.calls.load(Ordering::Acquire), 0);
        assert!(store.companion_usage(&world).await.unwrap().is_empty());
        let review = driver
            .review_companion(
                target.clone(),
                Request::Diary {
                    from: None,
                    through: None,
                },
                &model.id,
                true,
            )
            .await
            .unwrap();
        assert_eq!(review.maximum_tokens, 4096);
        assert_eq!(review.events.len(), 1);
        if reply == Reply::SettlementFailure {
            sqlx::raw_sql("CREATE TRIGGER fixture_fail_settlement BEFORE UPDATE OF consumed ON companion_periods
                BEGIN SELECT RAISE(ABORT,'synthetic settlement failure'); END;")
                .execute(&store.resources().pool).await.unwrap();
        }
        let result = driver
            .run_companion_fixture(&review.id, network.permit(), &gateway)
            .await;
        assert_eq!(
            wire.calls.load(Ordering::Acquire),
            1,
            "model must be called exactly once"
        );
        assert_eq!(result.is_ok(), reply == Reply::Normal);
        assert!(driver
            .run_companion_fixture(&review.id, network.permit(), &gateway)
            .await
            .is_err());
        assert_eq!(wire.calls.load(Ordering::Acquire), 1);
        assert_eq!(
            store
                .companion_history(&target, true, None)
                .await
                .unwrap()
                .len(),
            usize::from(reply == Reply::Normal)
        );
        let usage = &store.companion_usage(&world).await.unwrap()[0];
        assert_eq!(usage.period_id, period.period_id);
        assert_eq!(usage.model, model.model_id);
        assert_eq!(usage.overrun, reply == Reply::Overrun);
        assert_eq!(
            usage.settlement == "Held",
            matches!(
                reply,
                Reply::NoUsage | Reply::Interrupted | Reply::SettlementFailure
            )
        );
        let view = store.resources().world(&world).await.unwrap().unwrap();
        assert_eq!((view.consumed, view.held), (0, 0));
        let again = driver.status().await;
        assert_eq!(
            (
                original.run_intent,
                original.lifecycle,
                original.observation_generation
            ),
            (
                again.run_intent,
                again.lifecycle,
                again.observation_generation
            )
        );
        let mut tx = store.resources().pool.begin().await.unwrap();
        assert_eq!(
            ResourceLedger::connection_ready_in(&mut tx, &connection.id)
                .await
                .is_err(),
            reply == Reply::Interrupted
        );
        tx.rollback().await.unwrap();

        let next = driver
            .set_companion_period(&world, Some(&period.period_id), 12_000)
            .await
            .unwrap();
        assert_eq!(next.consumed, 0);
        assert_eq!(next.available, if next.guarded { 0 } else { 12_000 });
        assert_eq!(
            next.guarded,
            matches!(
                reply,
                Reply::NoUsage | Reply::Interrupted | Reply::Overrun | Reply::SettlementFailure
            )
        );
        if reply == Reply::Normal {
            let chat = driver
                .review_companion(
                    target.clone(),
                    Request::Chat {
                        question: "「二角取り」はどうなった？".into(),
                        search: Search::default(),
                        source: None,
                    },
                    &model.id,
                    true,
                )
                .await
                .unwrap();
            assert_eq!(chat.search_keyword.as_deref(), Some("二角取り"));
            let entry = driver
                .run_companion_fixture(&chat.id, network.permit(), &gateway)
                .await
                .unwrap();
            assert_eq!(entry.claims[0].kind, ClaimKind::Planned);
            assert_eq!(wire.calls.load(Ordering::Acquire), 2);
            assert_eq!(
                store
                    .companion_history(&target, false, None)
                    .await
                    .unwrap()
                    .len(),
                1
            );
            assert_eq!(
                store
                    .companion_history(&target, true, None)
                    .await
                    .unwrap()
                    .len(),
                1
            );
            assert_eq!(
                store
                    .companion_tree()
                    .await
                    .unwrap()
                    .iter()
                    .find(|w| w.id == world)
                    .unwrap()
                    .unread,
                0
            );
            assert_eq!(
                store
                    .resources()
                    .world(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .consumed,
                0
            );
        }
        if reply == Reply::Normal {
            let id = turn(&store, &target, Some("spoken")).await;
            event(
                &store,
                &id,
                "Place",
                "ActivityChanged",
                "SECONDARY_OUTSIDE_EVENT",
            )
            .await;
            let first = store
                .preview_companion_report(&target, Some((1, 1)))
                .await
                .unwrap();
            let second = store
                .preview_companion_report(&target, Some((2, 2)))
                .await
                .unwrap();
            let inside = first.events[0].source.clone();
            let outside = second.events[0].source.clone();
            let mut stale = inside.clone();
            stale.event_id = uuid::Uuid::new_v4().to_string();
            let mut diary = store.companion_receipt(&review.id).await.unwrap().unwrap();
            diary.operation_id = uuid::Uuid::new_v4().to_string();
            diary.claims = [
                ("SECONDARY_INSIDE", vec![inside.clone()]),
                ("SECONDARY_OUTSIDE", vec![outside.clone()]),
                ("SECONDARY_MIXED", vec![inside, outside]),
                ("SECONDARY_UNKNOWN", vec![]),
                ("SECONDARY_STALE", vec![stale]),
            ]
            .into_iter()
            .map(|(text, sources)| Claim {
                kind: ClaimKind::Inferred,
                text: format!("範囲検証 {text}"),
                sources,
            })
            .collect();
            let pool = &store.resources().pool;
            let saved = sqlx::query(
                "INSERT INTO companion_history(operation_id,world_id,place_id,mode,receipt) VALUES(?,?,?,'Diary',?)",
            ).bind(&diary.operation_id).bind(&world).bind(&target.place_id)
                .bind(serde_json::to_string(&diary).unwrap()).execute(pool).await.unwrap();
            let memo = serde_json::to_string(&diary.claims).unwrap();
            sqlx::query("INSERT INTO companion_memos VALUES(?,?,?)")
                .bind(saved.last_insert_rowid())
                .bind(&memo)
                .bind(memo.len() as i64)
                .execute(pool)
                .await
                .unwrap();
            let range = || Search {
                keyword: "範囲検証".into(),
                from: Some(1),
                through: Some(1),
            };
            let found = store.companion_search(&target, range()).await.unwrap();
            assert_eq!(found.diaries.len(), 1);
            assert_eq!(found.diaries[0].claims.len(), 1);
            assert!(found.diaries[0].claims[0].text.contains("SECONDARY_INSIDE"));
            let excerpt = serde_json::to_value(&found.diaries[0]).unwrap();
            assert!(excerpt.get("missingTurns").is_none());
            assert!(excerpt.get("remainingTurns").is_none());
            let mut scoped_gateway = ResourceGateway::new(
                &store,
                &OfflineLoopback,
                &OfflineLoopback,
                &now,
                crate::resource_fake_wire_tests::limits(),
            );
            let scoped_wire = Arc::new(Wire {
                calls: Default::default(),
                reply,
                scoped: true,
            });
            scoped_gateway.test_wire = Some(scoped_wire.clone());
            for request in [
                Request::Chat {
                    question: "範囲検証".into(),
                    search: range(),
                    source: None,
                },
                Request::Diary {
                    from: Some(1),
                    through: Some(1),
                },
            ] {
                let scoped = driver
                    .review_companion(target.clone(), request, &model.id, true)
                    .await
                    .unwrap();
                driver
                    .run_companion_fixture(&scoped.id, network.permit(), &scoped_gateway)
                    .await
                    .unwrap();
            }
            assert_eq!(scoped_wire.calls.load(Ordering::Acquire), 2);
            for _ in 0..16 {
                let id = turn(&store, &target, Some("spoken")).await;
                event(
                    &store,
                    &id,
                    "Place",
                    "ActivityChanged",
                    &"公開描写。".repeat(44),
                )
                .await;
            }
            let report = driver
                .review_companion(target.clone(), request(), &model.id, true)
                .await
                .unwrap();
            assert!(!report.events.is_empty());
            assert_eq!(report.events.len() as i64 + report.remaining_turns, 17);
            assert!(report.remaining_turns > 0);
            assert_eq!(report.events[0].position, 2);
            driver.cancel_companion(&report.id).await.unwrap();
            assert_eq!(wire.calls.load(Ordering::Acquire), 2);
        }
        if reply == Reply::SettlementFailure {
            assert_eq!(usage.known, Some(42));
            assert_eq!(usage.accounted, 0);
            sqlx::query("DROP TRIGGER fixture_fail_settlement")
                .execute(&store.resources().pool)
                .await
                .unwrap();
        }
        if reply == Reply::Overrun {
            assert_eq!(
                store.delete_profile(&model.id, model.revision).await,
                Err(Error::CompanionModelInUse)
            );
        }
        drop(gateway);
        drop(driver);
        Arc::try_unwrap(store).ok().unwrap().close().await;
        let store = Generation2Store::open(root.path()).await.unwrap();
        assert_eq!(
            wire.calls.load(Ordering::Acquire),
            if reply == Reply::Normal { 2 } else { 1 }
        );
        assert_eq!(
            store.companion_receipt(&review.id).await.unwrap().is_some(),
            reply == Reply::Normal
        );
        if reply == Reply::SettlementFailure {
            let received = store.companion_usage(&world).await.unwrap();
            assert_eq!(received[0].accounted, 42);
            assert_eq!(received[0].settlement, "Settled");
            assert!(
                !store
                    .companion_budget(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .guarded
            );
        }
        if matches!(reply, Reply::Overrun | Reply::Normal) {
            use crate::resource_model::TokenModelSetting;
            let mut recovered_profile = model.clone();
            let contract_revision = if reply == Reply::Overrun {
                assert_eq!(
                    store.delete_profile(&model.id, model.revision).await,
                    Err(Error::CompanionModelInUse)
                );
                assert_eq!(
                    store.delete_world(&world, 1, || Ok(())).await,
                    Err(Error::AccountingReviewRequired)
                );
                1
            } else {
                // A provider may correct a previously settled total after
                // the old profile was retired. Keep the charge and allow a
                // newly confirmed registration of the same connection/model.
                store
                    .delete_profile(&model.id, model.revision)
                    .await
                    .unwrap();
                store
                    .correct_companion_usage(Correction {
                        world_id: world.clone(),
                        operation_id: review.id.clone(),
                        approval_id: uuid::Uuid::new_v4().to_string(),
                        previously_known: Some(42),
                        previous_revision: 0,
                        confirmed_total: 5000,
                        provider_ended: true,
                    })
                    .await
                    .unwrap();
                recovered_profile.id = uuid::Uuid::new_v4().to_string();
                recovered_profile.revision = 0;
                store.save_profile(recovered_profile.clone()).await.unwrap();
                recovered_profile.revision = 1;
                0
            };
            assert_eq!(
                store
                    .acknowledge_companion_overrun(&world, &review.id)
                    .await,
                Err(Error::ModelContractChanged)
            );
            let mut setting = TokenModelSetting {
                profile_id: recovered_profile.id.clone(),
                profile_revision: recovered_profile.revision,
                connection_revision: connection.revision,
                revision: contract_revision,
                model_name: "Reconfirmed fixture".into(),
                adapter: "OpenAIChatCompletions".into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: "synthetic corrected upper bound".into(),
                reasoning: Default::default(),
            };
            if let Some(alias) = &same_provider_alias {
                store
                    .save_token_model(&uuid::Uuid::new_v4().to_string(), alias.clone())
                    .await
                    .unwrap();
                assert_eq!(
                    store
                        .acknowledge_companion_overrun(&world, &review.id)
                        .await,
                    Err(Error::ModelContractChanged),
                    "another registration of the same provider model cannot clear an active origin"
                );
                store
                    .correct_companion_usage(Correction {
                        world_id: world.clone(),
                        operation_id: review.id.clone(),
                        approval_id: uuid::Uuid::new_v4().to_string(),
                        previously_known: Some(5000),
                        previous_revision: 0,
                        confirmed_total: 5001,
                        provider_ended: true,
                    })
                    .await
                    .unwrap();
            }
            let mut unrelated = recovered_profile.clone();
            unrelated.id = uuid::Uuid::new_v4().to_string();
            unrelated.model_id = "different-fixture-model".into();
            unrelated.revision = 0;
            store.save_profile(unrelated.clone()).await.unwrap();
            setting.profile_id = unrelated.id;
            setting.profile_revision = 1;
            setting.revision = 0;
            store
                .save_token_model(&uuid::Uuid::new_v4().to_string(), setting.clone())
                .await
                .unwrap();
            assert_eq!(
                store
                    .acknowledge_companion_overrun(&world, &review.id)
                    .await,
                Err(Error::ModelContractChanged)
            );
            setting.profile_id = recovered_profile.id.clone();
            setting.profile_revision = recovered_profile.revision;
            setting.revision = contract_revision;
            store
                .save_token_model(&uuid::Uuid::new_v4().to_string(), setting)
                .await
                .unwrap();
            store
                .acknowledge_companion_overrun(&world, &review.id)
                .await
                .unwrap();
            let usage = store.companion_usage(&world).await.unwrap();
            let audited = usage
                .iter()
                .find(|row| row.operation_id == review.id)
                .unwrap();
            assert_eq!(
                (audited.accounted, audited.overrun, audited.overrun_cleared),
                (
                    if reply == Reply::Overrun { 5001 } else { 5000 },
                    true,
                    true
                )
            );
            assert_eq!(audited.period_id, period.period_id);
            if let Some(mut alias) = same_provider_alias {
                let signal = Arc::new(PermitSignal::new());
                signal.activate();
                assert!(store
                    .prepare_companion(
                        target.clone(),
                        request(),
                        &model.id,
                        uuid::Uuid::new_v4(),
                        1000,
                        signal.permit(),
                    )
                    .await
                    .is_ok());
                let mut preference = store.companion_profile().await.unwrap();
                preference.model_profile_id = Some(alias.profile_id.clone());
                store.save_companion_profile(preference).await.unwrap();
                assert_eq!(
                    store
                        .prepare_companion(
                            target.clone(),
                            request(),
                            &alias.profile_id,
                            uuid::Uuid::new_v4(),
                            1000,
                            signal.permit(),
                        )
                        .await
                        .err()
                        .map(|failure| failure.code),
                    Some(Error::ModelContractChanged)
                );
                alias.revision = 2;
                store
                    .save_token_model(&uuid::Uuid::new_v4().to_string(), alias.clone())
                    .await
                    .unwrap();
                assert!(store
                    .prepare_companion(
                        target.clone(),
                        request(),
                        &alias.profile_id,
                        uuid::Uuid::new_v4(),
                        1000,
                        signal.permit(),
                    )
                    .await
                    .is_ok());
            }
            assert!(
                !store
                    .companion_budget(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .guarded
            );
            store
                .delete_profile(&recovered_profile.id, recovered_profile.revision)
                .await
                .unwrap();
            if reply == Reply::Overrun {
                store.delete_world(&world, 1, || Ok(())).await.unwrap();
                assert_eq!(
                    store.companion_usage(&world).await.unwrap()[0].accounted,
                    5001
                );
            }
        }
        if reply == Reply::NoUsage {
            let approval = uuid::Uuid::new_v4().to_string();
            for _ in 0..2 {
                store
                    .correct_companion_usage(Correction {
                        world_id: world.clone(),
                        operation_id: review.id.clone(),
                        approval_id: approval.clone(),
                        previously_known: None,
                        previous_revision: 0,
                        confirmed_total: 57,
                        provider_ended: true,
                    })
                    .await
                    .unwrap();
            }
            let old: (i64, i64) =
                sqlx::query_as("SELECT consumed,held FROM companion_periods WHERE id=?")
                    .bind(&period.period_id)
                    .fetch_one(&store.resources().pool)
                    .await
                    .unwrap();
            assert_eq!(old, (57, 0));
            assert!(
                !store
                    .companion_budget(&world)
                    .await
                    .unwrap()
                    .unwrap()
                    .guarded
            );
        }
    }
}

#[tokio::test]
async fn companion_credential_read_failure_isolates_both_uses_until_the_existing_probe_recovers() {
    use crate::{
        credential_commands::CredentialBackend,
        resource_binding::tests::fixture_with_url,
        resource_driver::ResourceDriver,
        resource_gateway::ResourceGateway,
        resource_model::TokenModelSetting,
        route_consents::RouteConsentService,
        route_policy::{PlaintextConsent, RouteSnapshot},
        transport::{ModelEndpoint, RawWire, TransportFailure},
    };
    use mederium_domain::budget::ClockReading;
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    };
    use zeroize::Zeroizing;

    #[derive(Default)]
    struct Vault {
        available: AtomicBool,
        reads: AtomicUsize,
    }
    impl CredentialBackend for Vault {
        fn read(
            &self,
            _: &str,
            _: i64,
            _: Option<&crate::credentials::StoreBinding>,
        ) -> Result<Zeroizing<String>, Error> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            if !self.available.load(Ordering::Relaxed) {
                return Err(Error::CredentialUnavailable);
            }
            Ok(Zeroizing::new(uuid::Uuid::new_v4().to_string()))
        }
        fn store(
            &self,
            _: &str,
            _: i64,
            _: &str,
            _: Option<&crate::credentials::StoreBinding>,
        ) -> Result<(), Error> {
            panic!("the fixture never mutates the credential store")
        }
        fn delete(
            &self,
            _: &str,
            _: i64,
            _: Option<&crate::credentials::StoreBinding>,
        ) -> Result<(), Error> {
            panic!("the fixture never mutates the credential store")
        }
    }
    #[derive(Default)]
    struct ProbeWire(AtomicUsize);
    impl RawWire for ProbeWire {
        fn respond(
            &self,
            endpoint: ModelEndpoint,
            body: &[u8],
        ) -> Result<(u16, Vec<u8>), TransportFailure> {
            self.0.fetch_add(1, Ordering::Relaxed);
            assert_eq!(endpoint, ModelEndpoint::ChatCompletions);
            let body: serde_json::Value = serde_json::from_slice(body).unwrap();
            assert_eq!(body["messages"][1]["content"], "こんにちは。");
            Ok((200, serde_json::to_vec(&json!({
                "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":"こんにちは。"}}],
                "usage":{"prompt_tokens":30,"completion_tokens":12,"total_tokens":42}
            })).unwrap()))
        }
    }

    let url = "http://127.0.0.1:19876/v1";
    let root = tempfile::tempdir().unwrap();
    let (mut store, signal) =
        fixture_with_url(Generation2Store::open(root.path()).await.unwrap(), url).await;
    let vault = Arc::new(Vault::default());
    store.test_credential_backend = Some(vault.clone());
    let catalog = store.catalog().await.unwrap();
    let profile = &catalog.profiles[0];
    let mut connection = catalog.connections[0].clone();
    connection.auth_mode = "bearer".into();
    store.save_connection(connection.clone()).await.unwrap();
    let pool = &store.resources().pool;
    sqlx::query("INSERT INTO credential_states VALUES (?,2,1,1,'Stored')")
        .bind(&connection.id)
        .execute(pool)
        .await
        .unwrap();
    store
        .save_token_model(
            &uuid::Uuid::new_v4().to_string(),
            TokenModelSetting {
                profile_id: profile.id.clone(),
                profile_revision: profile.revision,
                connection_revision: 2,
                revision: 1,
                model_name: "Fixture".into(),
                adapter: "OpenAIChatCompletions".into(),
                input_method: "Unavailable".into(),
                total_output_confirmed: false,
                evidence_source: "synthetic credential fixture".into(),
                reasoning: Default::default(),
            },
        )
        .await
        .unwrap();
    sqlx::query("UPDATE inference_mode SET mode='Native',revision=revision+1")
        .execute(pool)
        .await
        .unwrap();
    let route = RouteSnapshot::new(
        url,
        &["127.0.0.1:19876".parse().unwrap()],
        "synthetic loopback",
        Some(7),
    )
    .unwrap();
    let consents = RouteConsentService::new();
    let review = consents
        .review(store.native_catalog(), &connection.id, 2, &route, 0)
        .await
        .unwrap();
    consents
        .approve_generation2(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &review.review_id,
            PlaintextConsent::DedicatedKeyAndBody,
            &route,
            1,
        )
        .await
        .unwrap();
    let target = Target {
        world_id: catalog.world.unwrap().id,
        place_id: None,
    };
    let request = || Request::Chat {
        question: "庭の話".into(),
        search: Search::default(),
        source: None,
    };
    let mut preference = store.companion_profile().await.unwrap();
    preference.model_profile_id = Some(profile.id.clone());
    store.save_companion_profile(preference).await.unwrap();
    let store = Arc::new(store);
    let driver = ResourceDriver::new(store.clone(), FixedTime, UnusedRandom)
        .await
        .unwrap();
    driver
        .set_companion_period(&target.world_id, None, 10_000)
        .await
        .unwrap();
    let agent = &catalog.agents[0].id;
    assert!(store
        .prepare_stamina_draft(agent, signal.permit())
        .await
        .is_ok());
    let approval = driver
        .review_companion(target.clone(), request(), &profile.id, true)
        .await
        .unwrap();
    let now = || {
        Ok(ClockReading {
            utc_ms: 1000,
            monotonic_ms: 1000,
        })
    };
    let wire = Arc::new(ProbeWire::default());
    let mut gateway = ResourceGateway::new(
        &store,
        &OfflineLoopback,
        &OfflineLoopback,
        &now,
        crate::resource_fake_wire_tests::limits(),
    );
    gateway.test_wire = Some(wire.clone());
    assert!(driver
        .run_companion_fixture(&approval.id, signal.permit(), &gateway)
        .await
        .is_err());
    assert_eq!(vault.reads.load(Ordering::Relaxed), 1);
    assert_eq!(wire.0.load(Ordering::Relaxed), 0);
    assert!(store
        .companion_usage(&target.world_id)
        .await
        .unwrap()
        .is_empty());
    let budget = store
        .companion_budget(&target.world_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (budget.consumed, budget.held, budget.guarded),
        (0, 0, false)
    );
    let hold = store
        .resources()
        .resource_connection_hold(&connection.id)
        .await
        .unwrap()
        .unwrap();
    assert!(hold.active);
    assert_eq!(hold.reason, "CredentialUnavailable");
    assert!(store
        .prepare_stamina_draft(agent, signal.permit())
        .await
        .is_err());
    assert!(driver
        .review_companion(target.clone(), request(), &profile.id, true)
        .await
        .is_err());
    assert_eq!(wire.0.load(Ordering::Relaxed), 0);

    // Restore the fake vault. The shared hold still requires the existing
    // explicitly approved response check before either use can prepare again.
    vault.available.store(true, Ordering::Relaxed);
    assert!(driver
        .review_companion(target.clone(), request(), &profile.id, true)
        .await
        .is_err());
    let mut clock = store.resources().clock_session().await.unwrap();
    store
        .resources()
        .observe_clock(&mut clock, now().unwrap())
        .await
        .unwrap();
    let probe = store
        .prepare_resource_probe(&profile.id, 4096, signal.permit(), &clock, now().unwrap())
        .await
        .unwrap();
    let (_, approved) = probe
        .approve(
            &store,
            &uuid::Uuid::new_v4().to_string(),
            &clock,
            now().unwrap(),
        )
        .await
        .unwrap();
    let (_keep, receive) = tokio::sync::watch::channel(false);
    gateway
        .execute_probe(approved.unwrap(), &signal.permit(), &mut clock, receive)
        .await
        .unwrap();
    assert_eq!(wire.0.load(Ordering::Relaxed), 1);
    assert!(
        !store
            .resources()
            .resource_connection_hold(&connection.id)
            .await
            .unwrap()
            .unwrap()
            .active
    );
    assert!(store
        .prepare_stamina_draft(agent, signal.permit())
        .await
        .is_ok());
    assert!(driver
        .review_companion(target, request(), &profile.id, true)
        .await
        .is_ok());
}

#[tokio::test]
async fn companion_usage_pages_reach_old_unknown_with_scoped_cursor_and_settlement() {
    let store = Generation2Store::memory().await.unwrap();
    let world = scope(&store, "同名世界").await.world_id;
    let other = scope(&store, "同名世界").await.world_id;
    let new_period = uuid::Uuid::new_v4().to_string();
    let old_period = uuid::Uuid::new_v4().to_string();
    let other_period = uuid::Uuid::new_v4().to_string();
    let old = uuid::Uuid::new_v4().to_string();
    let foreign = uuid::Uuid::new_v4().to_string();
    let pool = &store.resources().pool;
    sqlx::query(
        "INSERT INTO connections VALUES('synthetic',1,json_object('id','synthetic','revision',1))",
    )
    .execute(pool)
    .await
    .unwrap();
    for (id, owner, held, consumed, start, closed) in [
        (&new_period, &world, 0_i64, 420_i64, 10_i64, false),
        (&old_period, &world, 50, 0, 0, true),
        (&other_period, &other, 50, 0, 0, false),
    ] {
        sqlx::query("INSERT INTO companion_periods(id,world_id,capacity,held,consumed,starts_ms,closed) VALUES(?,?,1000,?,?,?,?)")
            .bind(id).bind(owner).bind(held).bind(consumed).bind(start).bind(closed)
            .execute(pool).await.unwrap();
    }
    sqlx::query(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<105)
         INSERT INTO companion_executions(id,world_id,period_id,purpose,connection_id,connection_name,
           profile_id,model,contract_revision,upper,used_ms,communication,result,reported,known,accounted,settlement,coverage)
         SELECT printf('55555555-5555-4555-8555-%012d',i),?,?,'Chat','synthetic','Fixture',
           'fixture','fixture',1,5,10,'Response','Valid',4,4,4,'Settled','[]' FROM n",
    )
    .bind(&world).bind(&new_period).execute(pool).await.unwrap();
    for (id, owner, period) in [
        (&old, &world, &old_period),
        (&foreign, &other, &other_period),
    ] {
        sqlx::query(
            "INSERT INTO companion_executions(id,world_id,period_id,purpose,connection_id,connection_name,
               profile_id,model,contract_revision,upper,used_ms,communication,coverage)
             VALUES(?,?,?,'Diary','synthetic','Fixture','fixture','fixture',1,50,0,'Interrupted','[]')",
        ).bind(id).bind(owner).bind(period).execute(pool).await.unwrap();
    }
    assert!(store
        .companion_usage(&world)
        .await
        .unwrap()
        .iter()
        .all(|row| row.operation_id != old));

    let mut cursor = None;
    let mut seen = std::collections::BTreeSet::new();
    for expected in [20, 20, 20, 20, 20, 6] {
        let page = store
            .companion_usage_page(&world, None, cursor.as_deref())
            .await
            .unwrap();
        assert_eq!(page.rows.len(), expected);
        for row in page.rows {
            assert_eq!(row.world_id, world);
            assert!(seen.insert(row.operation_id));
        }
        cursor = page.next_before_id;
    }
    assert!(cursor.is_none());
    assert_eq!(seen.len(), 106);
    assert!(seen.contains(&old));
    assert!(!seen.contains(&foreign));
    for (period, before) in [
        (Some(other_period.as_str()), None),
        (Some(new_period.as_str()), Some(old.as_str())),
        (None, Some(foreign.as_str())),
        (None, Some("bad-cursor")),
    ] {
        assert!(matches!(
            store.companion_usage_page(&world, period, before).await,
            Err(Error::InvalidInput)
        ));
    }
    let page = store
        .companion_usage_page(&world, Some(&old_period), None)
        .await
        .unwrap();
    assert_eq!(page.rows.len(), 1);
    assert!(page.next_before_id.is_none());
    let row = &page.rows[0];
    assert_eq!(
        (row.operation_id.as_str(), row.period_id.as_str(), row.known),
        (old.as_str(), old_period.as_str(), None)
    );
    assert_eq!(row.settlement, "Held");
    assert!(
        store
            .companion_budget(&world)
            .await
            .unwrap()
            .unwrap()
            .guarded
    );

    let approval = uuid::Uuid::new_v4().to_string();
    let correction = |provider_ended| Correction {
        world_id: world.clone(),
        operation_id: old.clone(),
        approval_id: approval.clone(),
        previously_known: row.known,
        previous_revision: row.usage_revision,
        confirmed_total: 17,
        provider_ended,
    };
    assert!(matches!(
        store.correct_companion_usage(correction(false)).await,
        Err(Error::InvalidInput)
    ));
    store
        .correct_companion_usage(correction(true))
        .await
        .unwrap();
    store
        .correct_companion_usage(correction(true))
        .await
        .unwrap();
    let amounts: (i64, i64) =
        sqlx::query_as("SELECT consumed,held FROM companion_periods WHERE id=?")
            .bind(&old_period)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(amounts, (17, 0));
    let current = store.companion_budget(&world).await.unwrap().unwrap();
    assert_eq!((current.consumed, current.guarded), (420, false));
    let foreign_page = store
        .companion_usage_page(&other, Some(&other_period), None)
        .await
        .unwrap();
    assert_eq!(foreign_page.rows[0].known, None);
    assert_eq!(foreign_page.rows[0].settlement, "Held");
}
