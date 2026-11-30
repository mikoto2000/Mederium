use mederium_domain::Error;
use mederium_engine::turn::{AgentInput, Decision, Experience, Outcome, TurnMachine, TurnSnapshot};

fn snapshot() -> TurnSnapshot {
    TurnSnapshot {
        world: "world".into(),
        place: "place".into(),
        agents: vec![
            AgentInput {
                current_activity: None,
                id: "a".into(),
                name: "Alice".into(),
                soul: "ALICE-PRIVATE".into(),
                energy: 100,
                can_decide: true,
                can_speak: true,
                experiences: vec![Experience::Public("Alice heard this".into())],
            },
            AgentInput {
                current_activity: None,
                id: "b".into(),
                name: "Bob".into(),
                soul: "BOB-PRIVATE".into(),
                energy: 100,
                can_decide: true,
                can_speak: true,
                experiences: vec![Experience::Public("Bob was here earlier".into())],
            },
        ],
    }
}
fn yes(reason: &str) -> Decision {
    Decision {
        current_activity: None,
        wants: true,
        desire: 50,
        reason: reason.into(),
    }
}

#[test]
fn prospective_utterances_are_available_only_after_all_decisions_and_before_the_draw() {
    let mut machine = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    assert!(matches!(
        machine.prospective_utterances(),
        Err(Error::Conflict)
    ));
    machine
        .record_decision("a", Ok(yes("only a knows this")), 90, true)
        .unwrap();
    assert!(matches!(
        machine.prospective_utterances(),
        Err(Error::Conflict)
    ));
    machine
        .record_decision("b", Ok(yes("only b knows this")), 80, true)
        .unwrap();
    let candidates = machine.prospective_utterances().unwrap();
    assert_eq!(candidates.len(), 2);
    let a = candidates.iter().find(|c| c.agent_id == "a").unwrap();
    assert_eq!(a.energy, 90);
    assert_eq!(a.soul, "ALICE-PRIVATE");
    assert_eq!(a.own_decision.as_ref().unwrap().reason, "only a knows this");
    assert!(!format!("{a:?}").contains("BOB-PRIVATE"));
    assert!(!format!("{a:?}").contains("only b knows this"));
    assert_eq!(machine.prospective_utterances().unwrap().len(), 2);
    machine.arbitrate(0).unwrap();
    assert!(matches!(
        machine.prospective_utterances(),
        Err(Error::Conflict)
    ));
    let winner = machine.take_utterance().unwrap().unwrap();
    assert_eq!(winner.agent_id, a.agent_id);
    assert_eq!(winner.energy, a.energy);
    assert_eq!(winner.own_decision, a.own_decision);
}

#[test]
fn shared_limits_are_rechecked_before_lottery_without_repeating_decisions_or_rerolling() {
    let mut machine = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    machine
        .record_decision("a", Ok(yes("a")), 90, true)
        .unwrap();
    machine
        .record_decision("b", Ok(yes("b")), 80, true)
        .unwrap();
    // Later decisions spent the shared limit which A previously could afford.
    machine.refresh_candidate_budget("a", 70, false).unwrap();
    machine.refresh_candidate_budget("b", 60, true).unwrap();
    assert_eq!(machine.total_weight().unwrap(), 3000);
    machine.arbitrate(0).unwrap();
    assert_eq!(
        machine.refresh_candidate_budget("a", 100, true),
        Err(Error::Conflict)
    );
    let winner = machine.take_utterance().unwrap().unwrap();
    assert_eq!(winner.agent_id, "b");
    assert_eq!(winner.energy, 60);
    assert_eq!(winner.own_decision.unwrap().reason, "b");
    machine
        .finish_utterance(Err(Error::BudgetInsufficient))
        .unwrap();
    assert!(machine.take_utterance().is_err());
    assert_eq!(machine.outcome(), Some(Outcome::Failed));
}

#[test]
fn contexts_are_frozen_and_contain_only_the_owners_experience() {
    let mut source = snapshot();
    let machine = TurnMachine::new(source.clone(), &[0, 0]).unwrap();
    source.world = "later edit".into();
    let contexts = machine.decision_contexts();
    assert_eq!(contexts.len(), 2);
    let a = &contexts[0];
    assert_eq!(a.world, "world");
    assert_eq!(a.names, vec!["Alice", "Bob"]);
    let a_text = format!("{a:?}");
    assert!(a_text.contains("ALICE-PRIVATE"));
    assert!(a_text.contains("Alice heard this"));
    assert!(!a_text.contains("BOB-PRIVATE"));
    assert!(!a_text.contains("Bob was here earlier"));
    assert!(!a_text.contains("later edit"));
}

#[test]
fn response_order_does_not_change_weighted_selection_and_only_one_generation_is_allowed() {
    let run = |reverse: bool| {
        let mut m = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
        let order = if reverse { ["b", "a"] } else { ["a", "b"] };
        for id in order {
            m.record_decision(id, Ok(yes(id)), 90, true).unwrap();
        }
        assert_eq!(m.total_weight().unwrap(), 9000);
        m.arbitrate(0).unwrap();
        let ctx = m.take_utterance().unwrap().unwrap();
        assert_eq!(ctx.agent_id, "a");
        assert_eq!(ctx.own_decision.unwrap().reason, "a");
        assert!(m.take_utterance().is_err());
        m.finish_utterance(Ok("hello".into())).unwrap();
        assert_eq!(m.outcome(), Some(Outcome::Spoken));
        assert_eq!(m.utterance(), Some(("a", "hello")));
        assert!(m.arbitrate(0).is_err());
        assert!(m.finish_utterance(Ok("second".into())).is_err());
        m
    };
    assert_eq!(run(false).utterance(), run(true).utterance());
}

#[test]
fn silence_and_failed_generation_are_distinct_and_no_reroll_occurs() {
    let mut silent = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    for id in ["a", "b"] {
        silent
            .record_decision(
                id,
                Ok(Decision {
                    current_activity: None,
                    wants: false,
                    desire: 100,
                    reason: "listen".into(),
                }),
                99,
                true,
            )
            .unwrap();
    }
    silent.arbitrate(0).unwrap();
    assert_eq!(silent.outcome(), Some(Outcome::Silent));
    assert!(silent.take_utterance().unwrap().is_none());

    let mut failed = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    for id in ["a", "b"] {
        failed.record_decision(id, Ok(yes(id)), 99, true).unwrap();
    }
    failed.arbitrate(0).unwrap();
    failed.take_utterance().unwrap();
    failed.finish_utterance(Err(Error::Storage)).unwrap();
    assert_eq!(failed.outcome(), Some(Outcome::Failed));
    assert!(failed.utterance().is_none());
    assert!(failed.take_utterance().is_err());
    assert!(failed.arbitrate(1).is_err());
}

#[test]
fn failed_decisions_do_not_become_silence_or_invented_personal_reasons() {
    let mut m = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    assert!(m.arbitrate(0).is_err());
    for id in ["a", "b"] {
        m.record_decision(id, Err(Error::Storage), 100, true)
            .unwrap();
    }
    m.arbitrate(0).unwrap();
    assert_eq!(m.outcome(), Some(Outcome::Failed));
    assert!(m.private_experiences().is_empty());
}

#[test]
fn no_participation_is_silent_and_budget_zero_does_not_receive_a_request() {
    let mut s = snapshot();
    s.agents[0].energy = 0;
    s.agents[1].can_decide = false;
    let mut m = TurnMachine::new(s, &[0, 0]).unwrap();
    assert!(m.decision_contexts().is_empty());
    m.arbitrate(0).unwrap();
    assert_eq!(m.outcome(), Some(Outcome::Silent));
}

#[test]
fn invalid_decisions_are_rejected_and_interrupt_prevents_later_generation() {
    let mut m = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    m.record_decision(
        "a",
        Ok(Decision {
            current_activity: None,
            wants: true,
            desire: 101,
            reason: "bad".into(),
        }),
        99,
        true,
    )
    .unwrap();
    m.record_decision("b", Ok(yes("valid")), 99, true).unwrap();
    assert!(m
        .record_decision("b", Ok(yes("duplicate")), 99, true)
        .is_err());
    assert_eq!(m.total_weight().unwrap(), 4950);
    m.interrupt();
    assert_eq!(m.outcome(), Some(Outcome::Interrupted));
    assert!(m.arbitrate(0).is_err());
    assert!(m.take_utterance().is_err());
    assert!(m.utterance().is_none());
}

#[test]
fn activities_are_staged_independently_and_only_complete_turns_publish() {
    let mut machine = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
    let mut decision = yes("PRIVATE-REASON");
    decision.wants = false;
    decision.current_activity = Some("本を読んでいる".into());
    machine
        .record_decision("a", Ok(decision), 90, true)
        .unwrap();
    assert!(machine.activity_updates().is_empty());
    let bob = machine
        .decision_contexts()
        .into_iter()
        .find(|c| c.agent_id == "b")
        .unwrap();
    assert!(!format!("{bob:?}").contains("本を読んでいる"));
    machine
        .record_decision("b", Err(Error::InvalidInput), 90, true)
        .unwrap();
    machine.arbitrate(0).unwrap();
    assert_eq!(machine.outcome(), Some(Outcome::Silent));
    assert_eq!(
        machine.activity_updates(),
        vec![("a".into(), "本を読んでいる".into())]
    );
    machine.interrupt_unpublished();
    assert!(machine.activity_updates().is_empty());
}

#[test]
fn activities_continue_without_events_and_losers_keep_their_own_proposal() {
    let mut p = snapshot();
    p.agents[0].current_activity = Some("本を読んでいる".into());
    let mut m = TurnMachine::new(p, &[0, 0]).unwrap();
    let mut a = yes("A-PRIVATE");
    a.current_activity = Some("本を読んでいる".into());
    let mut b = yes("B-PRIVATE");
    b.current_activity = Some("紅茶を飲んでいる".into());
    m.record_decision("b", Ok(b), 90, true).unwrap();
    m.record_decision("a", Ok(a), 90, true).unwrap();
    m.arbitrate(0).unwrap();
    let c = m.take_utterance().unwrap().unwrap();
    assert_eq!(c.current_activity.as_deref(), Some("本を読んでいる"));
    assert_eq!(c.participants[1].1, None);
    assert!(!format!("{c:?}").contains("B-PRIVATE"));
    m.finish_utterance(Ok("こんにちは".into())).unwrap();
    assert_eq!(
        m.activity_updates(),
        vec![("b".into(), "紅茶を飲んでいる".into())]
    );
}

#[test]
fn speech_body_excludes_only_the_winners_leading_name_label() {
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
        let mut machine = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
        machine
            .record_decision("a", Ok(yes("a")), 99, true)
            .unwrap();
        machine
            .record_decision("b", Ok(yes("b")), 99, true)
            .unwrap();
        machine.arbitrate(0).unwrap();
        assert_eq!(machine.take_utterance().unwrap().unwrap().name, "Alice");
        machine.finish_utterance(Ok(raw.into())).unwrap();
        assert_eq!(
            machine.utterance().map(|(_, body)| body),
            expected,
            "{raw:?}"
        );
        assert_eq!(
            machine.outcome(),
            Some(if expected.is_some() {
                Outcome::Spoken
            } else {
                Outcome::Failed
            })
        );
        assert!(machine.take_utterance().is_err());
    }
}

#[test]
fn speaker_label_uses_the_selected_agent_and_cannot_bypass_response_limits() {
    for (draw, raw, expected) in [
        (4950, "Bob: hello".to_owned(), Some("hello")),
        (4950, "Alice: hello".to_owned(), Some("Alice: hello")),
        (0, format!("Alice:{}", "x".repeat(3995)), None),
    ] {
        let mut machine = TurnMachine::new(snapshot(), &[0, 0]).unwrap();
        machine
            .record_decision("a", Ok(yes("a")), 99, true)
            .unwrap();
        machine
            .record_decision("b", Ok(yes("b")), 99, true)
            .unwrap();
        machine.arbitrate(draw).unwrap();
        machine.take_utterance().unwrap().unwrap();
        machine.finish_utterance(Ok(raw)).unwrap();
        assert_eq!(machine.utterance().map(|(_, body)| body), expected);
    }
}
