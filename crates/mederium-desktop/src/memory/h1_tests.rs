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
