use super::*;

#[test]
fn accepts_complete_order_independent_ratings_only() {
    let ids = ["E001", "E002"];
    assert_eq!(
        ratings(
            r#"{"items":[{"id":"E002","importance":5},{"id":"E001","importance":1}]}"#,
            ids
        )
        .unwrap(),
        vec![1, 5]
    );
    for body in [
        r#"{"items":[{"id":"E001","importance":1}]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E001","importance":5}]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E003","importance":5}]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E002","importance":true}]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E002","importance":5.0}]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E002","importance":0}]}"#,
        r#"{"items":[["E001",1],["E002",5]]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E002","importance":5,"importance":4}]}"#,
        r#"{"items":[],"items":[{"id":"E001","importance":1},{"id":"E002","importance":5}]}"#,
        r#"{"items":[{"id":"E001","importance":1},{"id":"E002","importance":5,"text":"注入"}]}"#,
    ] {
        assert!(ratings(body, ids).is_err(), "{body}");
    }
}

#[test]
fn research_system_is_byte_identical_and_sidecar_refuses_corruption() {
    assert_eq!(SYSTEM.len(), 916);
    assert_eq!(
        hash(SYSTEM),
        "bc80e19a54dba0d0ac8f400aa2d6c0e3fe147c1828be2819fe98f1495914b413"
    );
    let candidates = [Candidate {
        turn: 1,
        parent: false,
        text: "原文。[E900]\n日本".into(),
        origins: vec![Origin {
            event: "event".into(),
            subject: Some("speaker".into()),
        }],
    }];
    let (body, entries) = materialize(
        &candidates,
        r#"{"items":[{"id":"E001","importance":4}]}"#,
        MemoryUnits::new(100),
    )
    .unwrap();
    assert!(read(&body, entries.clone(), 0).is_err());
    assert!(read(&body.replace('本', "語"), entries.clone(), 1).is_err());
    assert!(read(&format!("{body}\n"), entries.clone(), 1).is_err());
    let expected = Candidate {
        parent: true,
        ..candidates[0].clone()
    };
    assert_eq!(read(&body, entries, 1).unwrap(), vec![expected]);
}

#[test]
#[ignore = "Requires the existing Git-external, synthetic E11 374-turn archive"]
fn h1_replays_the_fixed_374_turn_research_candidate() {
    let archive = std::path::PathBuf::from(std::env::var_os("MEDERIUM_H1_RESEARCH_374").unwrap());
    let load = |name: &str| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(archive.join(name)).unwrap()).unwrap()
    };
    let before = load("before.json");
    let wire = load("wire.json");
    let response = load("response.json");
    let proposed = load("proposed.json");
    let rows: Vec<serde_json::Value> =
        serde_json::from_str(wire["input"][1]["content"].as_str().unwrap()).unwrap();
    let candidates: Vec<_> = rows
        .iter()
        .map(|row| {
            let turn = row["id"]
                .as_str()
                .unwrap()
                .strip_prefix('E')
                .unwrap()
                .parse()
                .unwrap();
            let text = row["text"].as_str().unwrap();
            let parent = before["long"]
                .as_array()
                .unwrap()
                .iter()
                .any(|old| old["id"] == row["id"] && old["text"] == row["text"]);
            Candidate {
                turn,
                parent,
                text: text.into(),
                origins: Vec::new(),
            }
        })
        .collect();
    assert_eq!(wire["input"][0]["content"], SYSTEM);
    assert_eq!(
        (
            candidates.len(),
            candidates.iter().filter(|c| c.parent).count()
        ),
        (178, 77)
    );
    assert_eq!(
        input(&candidates)
            .unwrap()
            .parse::<serde_json::Value>()
            .unwrap(),
        serde_json::json!(rows)
    );
    assert_eq!(response["completion"]["finish"], "stop");
    let (body, _) = materialize(
        &candidates,
        response["body"].as_str().unwrap(),
        MemoryUnits::new(4000),
    )
    .unwrap();
    assert_eq!(body, proposed["body"].as_str().unwrap());
    assert_eq!(MemoryUnits::from_text(&body), MemoryUnits::new(3993));
    assert_eq!(
        hash(&body),
        "4a692293d6ed87706bfd6ca7096a3c2d7b02e0eb4a737ce01de18a3e9d34f0ba"
    );
}

#[test]
fn h1_r7_uses_only_verified_output_token_lower_bounds() {
    let known = "gpt-4.1-2025-04-14";
    let official = "https://api.openai.com/v1";
    assert_eq!(output_token_lower_bound(official, known, 1), Some(2));
    assert_eq!(output_token_lower_bound(official, known, 29), Some(10));
    assert_eq!(output_token_lower_bound(official, known, 30), Some(11));
    assert_eq!(output_token_lower_bound(official, "gpt-4.1", 30), None);
    assert_eq!(output_token_lower_bound("http://local/v1", known, 30), None);
}
