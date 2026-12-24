use mederium_domain::{
    resources::{
        activity::{Activity, ActivityKind, ActivityUpdate},
        energy::{Energy, Fatigue, StaminaLevel},
    },
    Error,
};
use mederium_engine::{
    resource_turn::{Decision, Outcome, Resident, Scene, Turn},
    turn::Experience,
};

#[test]
fn decision_contexts_keep_the_original_fatigue_after_other_responses_are_recorded() {
    let a = resident("a", 3, 100000);
    let b = resident("b", 3, 100000);
    let mut turn = Turn::new(scene(vec![a.clone(), b])).unwrap();
    turn.record_decision(
        "a",
        Ok(decision(true, 100, None, ActivityKind::Normal)),
        Energy::restore(a.energy.level(), 1, 0).unwrap(),
        true,
    )
    .unwrap();
    assert!(turn
        .decision_contexts()
        .iter()
        .all(|c| c.fatigue == Fatigue::Full));
}
fn resident(id: &str, level: u8, raw: i64) -> Resident {
    Resident {
        id: id.into(),
        name: id.into(),
        soul: format!("private-{id}"),
        activity: Some(Activity::new(format!("old-{id}"), ActivityKind::Normal).unwrap()),
        energy: Energy::restore(StaminaLevel::new(level).unwrap(), raw, 0).unwrap(),
        can_decide: true,
        can_speak: true,
        experiences: vec![],
    }
}
fn scene(residents: Vec<Resident>) -> Scene {
    Scene {
        world: "world".into(),
        place: "place".into(),
        residents,
    }
}
fn decision(wants: bool, desire: u8, text: Option<&str>, kind: ActivityKind) -> Decision {
    Decision::new(
        wants,
        desire,
        "own-reason".into(),
        text.map(|t| ActivityUpdate::Set(Activity::new(t.into(), kind).unwrap()))
            .unwrap_or(ActivityUpdate::Keep),
    )
    .unwrap()
}

#[test]
fn every_eligible_resident_gets_an_independent_context_without_a_participation_draw() {
    let mut skipped = resident("c", 3, 0);
    skipped.can_decide = false;
    let turn = Turn::new(scene(vec![
        resident("b", 5, 1),
        skipped,
        resident("a", 1, 30000),
    ]))
    .unwrap();
    let contexts = turn.decision_contexts();
    assert_eq!(
        contexts
            .iter()
            .map(|c| c.agent_id.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b"]
    );
    assert_eq!(contexts[0].soul, "private-a");
    assert_eq!(contexts[0].fatigue, Fatigue::Ordinary);
    assert_eq!(contexts[1].soul, "private-b");
    assert_eq!(contexts[1].fatigue, Fatigue::VeryTired);
    assert_eq!(
        contexts[0]
            .participants
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b", "c"]
    );
    assert!(contexts.iter().all(|c| c.own_decision.is_none()));
}

#[test]
fn one_required_decision_failure_fails_the_entire_turn_without_repick_or_normal_updates() {
    let a = resident("a", 1, 60000);
    let b = resident("b", 5, 140000);
    let mut turn = Turn::new(scene(vec![a.clone(), b.clone()])).unwrap();
    turn.record_decision(
        "a",
        Ok(decision(true, 100, Some("new-a"), ActivityKind::Rest)),
        a.energy,
        true,
    )
    .unwrap();
    turn.record_decision("b", Err(Error::InvalidInput), b.energy, true)
        .unwrap();
    assert_eq!(turn.total_weight().unwrap(), 0);
    assert!(turn.prospective_utterances().unwrap().is_empty());
    turn.arbitrate(0).unwrap();
    assert_eq!(turn.outcome(), Some(Outcome::Failed));
    assert!(turn.activity_updates().is_empty());
    assert!(turn.private_experiences().is_empty());
    assert!(turn.take_utterance().unwrap().is_none());
    assert!(turn.arbitrate(0).is_err());
}

#[test]
fn own_staged_action_and_post_decision_fatigue_do_not_publish_other_staged_actions_or_kinds() {
    let a = resident("a", 1, 60000);
    let b = resident("b", 5, 140000);
    let mut turn = Turn::new(scene(vec![b.clone(), a.clone()])).unwrap();
    turn.record_decision(
        "b",
        Ok(decision(false, 0, Some("new-b"), ActivityKind::Maintenance)),
        b.energy,
        true,
    )
    .unwrap();
    let after = Energy::restore(a.energy.level(), 100, 0).unwrap();
    turn.record_decision(
        "a",
        Ok(decision(true, 100, Some("new-a"), ActivityKind::Rest)),
        after,
        true,
    )
    .unwrap();
    let contexts = turn.prospective_utterances().unwrap();
    assert_eq!(contexts.len(), 1);
    let own = &contexts[0];
    assert_eq!(own.current_activity.as_deref(), Some("new-a"));
    assert_eq!(own.fatigue, Fatigue::VeryTired);
    assert_eq!(own.soul, "private-a");
    assert_eq!(
        own.participants[1].current_activity.as_deref(),
        Some("old-b")
    );
    assert!(turn.activity_updates().is_empty());
    turn.arbitrate(0).unwrap();
    let output = turn.take_utterance().unwrap().unwrap();
    assert_eq!(output.current_activity.as_deref(), Some("new-a"));
    assert!(turn.take_utterance().is_err());
    turn.finish_utterance(Ok("a：こんにちは".into())).unwrap();
    assert_eq!(turn.utterance(), Some(("a", "こんにちは")));
    assert_eq!(
        turn.activity_updates()
            .iter()
            .map(|(id, a)| (id.as_str(), a.kind()))
            .collect::<Vec<_>>(),
        vec![("a", ActivityKind::Rest), ("b", ActivityKind::Maintenance)]
    );
}

#[test]
fn exact_lottery_uses_refreshed_energy_and_the_same_stable_intervals_for_response_order() {
    let a = resident("a", 1, 60000);
    let b = resident("b", 5, 140000);
    for reverse in [false, true] {
        let mut turn = Turn::new(scene(vec![b.clone(), a.clone()])).unwrap();
        for r in if reverse { [&b, &a] } else { [&a, &b] } {
            turn.record_decision(
                &r.id,
                Ok(decision(true, 100, None, ActivityKind::Normal)),
                r.energy,
                true,
            )
            .unwrap();
        }
        turn.refresh_candidate("a", Energy::restore(a.energy.level(), 1, 0).unwrap(), true)
            .unwrap();
        turn.refresh_candidate("b", Energy::restore(b.energy.level(), 1, 0).unwrap(), true)
            .unwrap();
        let weights = turn.lottery_weights().unwrap();
        assert_eq!(weights[0].1 * 3, weights[1].1 * 7);
        turn.arbitrate(weights[0].1).unwrap();
        assert_eq!(turn.take_utterance().unwrap().unwrap().agent_id, "b");
    }
}

#[test]
fn valid_all_false_is_normal_silence_but_invalid_utterance_or_interruption_publish_nothing() {
    let a = resident("a", 3, 100000);
    let mut silent = Turn::new(scene(vec![a.clone()])).unwrap();
    silent
        .record_decision(
            "a",
            Ok(decision(
                false,
                100,
                Some("静かに庭を眺める"),
                ActivityKind::Normal,
            )),
            a.energy,
            true,
        )
        .unwrap();
    silent.arbitrate(0).unwrap();
    assert_eq!(silent.outcome(), Some(Outcome::Silent));
    assert_eq!(silent.activity_updates().len(), 1);
    assert_eq!(silent.private_experiences().len(), 1);
    for interrupted in [false, true] {
        let mut turn = Turn::new(scene(vec![a.clone()])).unwrap();
        turn.record_decision(
            "a",
            Ok(decision(true, 100, Some("new-a"), ActivityKind::Rest)),
            a.energy,
            true,
        )
        .unwrap();
        turn.arbitrate(0).unwrap();
        turn.take_utterance().unwrap();
        turn.finish_utterance(Ok(if interrupted {
            "valid".into()
        } else {
            "a：  ".into()
        }))
        .unwrap();
        if interrupted {
            turn.interrupt_unpublished();
        }
        assert_eq!(
            turn.outcome(),
            Some(if interrupted {
                Outcome::Interrupted
            } else {
                Outcome::Failed
            })
        );
        assert!(turn.activity_updates().is_empty());
        assert!(turn.private_experiences().is_empty());
        assert!(turn.utterance().is_none());
    }
}

#[test]
fn duplicate_or_missing_responses_and_kind_only_changes_cannot_overwrite_the_frozen_turn() {
    let a = resident("a", 3, 100000);
    let b = resident("b", 3, 100000);
    let mut turn = Turn::new(scene(vec![a.clone(), b.clone()])).unwrap();
    turn.record_decision(
        "a",
        Ok(decision(true, 100, None, ActivityKind::Normal)),
        a.energy,
        true,
    )
    .unwrap();
    assert!(turn.total_weight().is_err());
    assert!(turn.arbitrate(0).is_err());
    assert!(turn
        .record_decision(
            "a",
            Ok(decision(false, 0, None, ActivityKind::Normal)),
            a.energy,
            true
        )
        .is_err());
    turn.record_decision(
        "b",
        Ok(decision(true, 100, Some("old-b"), ActivityKind::Rest)),
        b.energy,
        true,
    )
    .unwrap();
    turn.arbitrate(0).unwrap();
    assert_eq!(turn.outcome(), Some(Outcome::Failed));
    assert!(Turn::new(scene(vec![a.clone(), a])).is_err());
}

#[test]
fn fixed_synthetic_two_turns_report() {
    const FIRST_ACTIVITY: &str = "花壇に水をやる";
    const SECOND_ACTIVITY: &str = "花壇のそばで休む";
    const SPEECH: &str = "芽が出ました。";

    let mut gardener = resident("gardener", 3, 100000);
    gardener.name = "庭番".into();
    gardener.soul = "花壇の世話をする。".into();
    let mut garden = Scene {
        world: "静かな庭のある架空の世界。".into(),
        place: "芽が出た花壇。".into(),
        residents: vec![gardener],
    };
    let energy = garden.residents[0].energy;
    let mut first = Turn::new(garden.clone()).unwrap();
    let contexts = first.decision_contexts();
    let [initial] = contexts.as_slice() else {
        panic!("fixture requires one resident");
    };
    assert_eq!(initial.world, garden.world);
    assert_eq!(initial.place, garden.place);
    assert!(initial.experiences.is_empty());
    first
        .record_decision(
            &initial.agent_id,
            Ok(decision(
                true,
                100,
                Some(FIRST_ACTIVITY),
                ActivityKind::Normal,
            )),
            energy,
            true,
        )
        .unwrap();
    first.arbitrate(0).unwrap();
    let speaker = first.take_utterance().unwrap().unwrap();
    assert_eq!(speaker.agent_id, initial.agent_id);
    assert!(first.activity_updates().is_empty());
    first
        .finish_utterance(Ok(format!("{}：{SPEECH}", speaker.name)))
        .unwrap();
    assert_eq!(first.outcome(), Some(Outcome::Spoken));
    let (speaker_id, body) = first.utterance().unwrap();
    assert_eq!((speaker_id, body), (initial.agent_id.as_str(), SPEECH));
    let actions = first.activity_updates();
    let [(id, first_activity)] = actions.as_slice() else {
        panic!("expected one public activity on turn one");
    };
    assert_eq!(id, &initial.agent_id);
    assert_eq!(first_activity.text(), FIRST_ACTIVITY);

    // Carry committed facts in memory as the caller of the pure turn engine.
    let gardener = &mut garden.residents[0];
    gardener.activity = Some(first_activity.clone());
    gardener.experiences = first
        .private_experiences()
        .into_iter()
        .map(|record| {
            assert_eq!(record.agent_id, speaker_id);
            record.experience
        })
        .collect();
    gardener
        .experiences
        .push(Experience::Public(body.to_owned()));

    let mut second = Turn::new(garden).unwrap();
    let contexts = second.decision_contexts();
    let [following] = contexts.as_slice() else {
        panic!("fixture requires one resident");
    };
    assert_eq!(
        following.participants[0].current_activity.as_deref(),
        Some(FIRST_ACTIVITY)
    );
    let reply = match following.experiences.as_slice() {
        [Experience::OwnDecision(previous), Experience::OwnLottery { won: true }, Experience::Public(public)]
            if previous.wants
                && previous.current_activity.as_deref() == Some(FIRST_ACTIVITY)
                && public == body =>
        {
            decision(false, 0, Some(SECOND_ACTIVITY), ActivityKind::Rest)
        }
        _ => panic!("turn two Fake response requires turn one's committed experiences and speech"),
    };
    second
        .record_decision(&following.agent_id, Ok(reply), energy, true)
        .unwrap();
    second.arbitrate(0).unwrap();
    assert_eq!(second.outcome(), Some(Outcome::Silent));
    assert!(second.take_utterance().unwrap().is_none());
    assert!(second.utterance().is_none());
    assert_eq!(second.arbitrate(0), Err(Error::Conflict));
    let actions = second.activity_updates();
    let [(id, second_activity)] = actions.as_slice() else {
        panic!("expected one public activity on turn two");
    };
    assert_eq!(id, &following.agent_id);
    assert_eq!(second_activity.text(), SECOND_ACTIVITY);

    #[cfg(windows)]
    write_garden_test_result(&first, &second);

    println!(
        "固定合成テスト結果 v1\n\
         対象=mederium_engine::resource_turn::Turn {} / fixture=庭 v1 / 応答=決定的 Fake\n\
         世界={} / 場所={}\n\
         ターン1={:?} / 住人={} / 発話={} / 公開行動={}\n\
         ターン2={:?} / 発話なし / 公開行動={} / 前ターン経験を入力に反映\n\
         正常=2 / 発話=1 / 沈黙=1 / 終了理由=固定2ターン完了\n\
         対象範囲=エンジンの合成回帰 / 実モデル品質・Native 永続化・会計・#224 NR は対象外",
        env!("CARGO_PKG_VERSION"),
        initial.world,
        initial.place,
        first.outcome().unwrap(),
        speaker.name,
        body,
        first_activity.text(),
        second.outcome().unwrap(),
        second_activity.text()
    );
}

#[cfg(windows)]
fn write_garden_test_result(first: &Turn, second: &Turn) {
    use std::{
        io::Write,
        os::windows::io::{AsHandle, AsRawHandle, RawHandle},
    };

    if std::env::var("MEDERIUM_GARDEN_RESULT_PIPE").as_deref() != Ok("1") {
        return;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileType(handle: RawHandle) -> u32;
    }

    let input = std::io::stdin();
    let handle = input.as_handle();
    // The handle is borrowed from stdin and remains live during the query.
    assert_eq!(
        unsafe { GetFileType(handle.as_raw_handle()) },
        3,
        "expected a pipe"
    );
    let mut output = std::fs::File::from(handle.try_clone_to_owned().unwrap());
    let record = |number, turn: &Turn| {
        let public = turn.activity_updates();
        let [(_, activity)] = public.as_slice() else {
            panic!("expected one confirmed public activity");
        };
        serde_json::json!({
            "number": number,
            "outcome": format!("{:?}", turn.outcome().unwrap()).to_ascii_lowercase(),
            "speech": turn.utterance().map(|(_, body)| body),
            "activity": activity.text(),
        })
    };
    let result = serde_json::json!({
        "formatVersion": 1,
        "fixture": {"name": "庭", "version": 1},
        "producer": {"name": "mederium_engine::resource_turn::Turn", "version": env!("CARGO_PKG_VERSION")},
        "turns": [record(1, first), record(2, second)],
        "completion": {"state": "completed", "reason": "FixedTurnLimitReached"},
    });
    let data = serde_json::to_vec(&result).unwrap();
    assert!(data.len() <= 4096);
    output.write_all(&data).unwrap();
}

// Ported before retiring the old fixed-energy TurnMachine.
fn spoken_body(raw: String, second: bool) -> (Option<String>, Outcome) {
    let mut a = resident("a", 3, 100000);
    a.name = "Alice".into();
    let mut b = resident("b", 3, 100000);
    b.name = "Bob".into();
    let mut turn = Turn::new(scene(vec![a.clone(), b.clone()])).unwrap();
    for r in [&a, &b] {
        turn.record_decision(
            &r.id,
            Ok(decision(true, 100, None, ActivityKind::Normal)),
            r.energy,
            true,
        )
        .unwrap();
    }
    let draw = if second {
        turn.lottery_weights().unwrap()[0].1
    } else {
        0
    };
    turn.arbitrate(draw).unwrap();
    assert_eq!(
        turn.take_utterance().unwrap().unwrap().name,
        if second { "Bob" } else { "Alice" }
    );
    turn.finish_utterance(Ok(raw)).unwrap();
    assert!(!matches!(turn.take_utterance(), Ok(Some(_))));
    assert_eq!(
        turn.finish_utterance(Ok("second generation".into())),
        Err(Error::Conflict)
    );
    (
        turn.utterance().map(|(_, body)| body.to_owned()),
        turn.outcome().unwrap(),
    )
}

#[test]
fn speech_body_excludes_only_the_selected_speakers_leading_name_label() {
    for (raw, expected) in [
        ("Alice: hello", Some("hello")),
        ("  Alice ：\n hello  ", Some("hello")),
        ("Alice:\t", None),
        ("Alice：", None),
        ("Bob: hello", Some("Bob: hello")),
        ("Aliceさん: hello", Some("Aliceさん: hello")),
        ("Alice、こんにちは", Some("Alice、こんにちは")),
        ("私はAlice: と書いた", Some("私はAlice: と書いた")),
        ("「Alice: hello」", Some("「Alice: hello」")),
        ("hello\nAlice: goodbye", Some("hello\nAlice: goodbye")),
        (" hello ", Some("hello")),
    ] {
        let (body, outcome) = spoken_body(raw.into(), false);
        assert_eq!(body.as_deref(), expected, "{raw:?}");
        assert_eq!(
            outcome,
            if expected.is_some() {
                Outcome::Spoken
            } else {
                Outcome::Failed
            }
        );
    }
}

#[test]
fn selected_speaker_label_cannot_bypass_complete_response_limits() {
    for (second, raw, expected) in [
        (true, "Bob: hello".to_owned(), Some("hello")),
        (true, "Alice: hello".to_owned(), Some("Alice: hello")),
        (false, format!("Alice:{}", "x".repeat(3995)), None),
    ] {
        let (body, outcome) = spoken_body(raw, second);
        assert_eq!(body.as_deref(), expected);
        assert_eq!(
            outcome,
            if expected.is_some() {
                Outcome::Spoken
            } else {
                Outcome::Failed
            }
        );
    }
}
