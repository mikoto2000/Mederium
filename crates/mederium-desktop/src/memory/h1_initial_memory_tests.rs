use super::{
    initial_memory::{
        input, organize, validate_mixed, FirstOrganization, MixedResult, MIXED_SELECTION,
    },
    *,
};
use crate::generation2::world_set_storage::initial_memory_tests::store_with_initial_body;

const SEED: &str = "[E001] 合成の初期記憶\r\n📖\r\n";
const KEEP: &str = r#"{"items":[{"id":"E001","importance":4},{"id":"I","importance":5}]}"#;
const PREFER_EXPERIENCE: &str =
    r#"{"items":[{"id":"I","importance":1},{"id":"E001","importance":5}]}"#;

#[tokio::test]
async fn initial_memory_h1_loads_the_unorganized_body_only_for_its_owner() {
    let (store, seed) = store_with_initial_body(SEED).await;
    let owner = seed.origin().resident_id();
    let head = store.native_catalog().memory_head(owner).await.unwrap();
    assert_eq!((head.revision, head.compacted_through), (0, 0));
    assert_eq!(head.summary, SEED);
    let active = store.native_catalog().active_memory(owner).await.unwrap();
    assert_eq!(active.summary, SEED);
    assert!(active.experiences.is_empty());
    let other = sqlx::query_scalar::<_, String>("SELECT id FROM agents WHERE world_id=? AND id<>?")
        .bind(seed.origin().world_id())
        .bind(owner)
        .fetch_one(&store.resources().pool)
        .await
        .unwrap();
    assert!(store
        .native_catalog()
        .active_memory(&other)
        .await
        .unwrap()
        .summary
        .is_empty());
}

fn experience() -> Candidate {
    Candidate {
        turn: 1,
        parent: false,
        text: "新しい経験".into(),
        origins: vec![Origin {
            event: "synthetic-local-event".into(),
            subject: None,
        }],
    }
}

#[tokio::test]
async fn initial_memory_h1_keeps_exact_bytes_and_a_non_experience_origin() {
    let (_, seed) = store_with_initial_body(SEED).await;
    let (_, foreign_seed) = store_with_initial_body(SEED).await;
    let experiences = [experience()];
    let ratings_input: serde_json::Value =
        serde_json::from_str(&input(&seed, &experiences, 1).unwrap()).unwrap();
    assert_eq!(
        ratings_input,
        serde_json::json!([
            {"id":"I","text":SEED},
            {"id":"E001","text":experiences[0].text},
        ])
    );

    let body = format!("{SEED}\n[E001] {}", experiences[0].text);
    let capacity = MemoryUnits::from_text(&body);
    let FirstOrganization::Mixed(mut frozen) =
        organize(&seed, &experiences, 1, KEEP, capacity).unwrap()
    else {
        panic!("both rated candidates fit and should remain");
    };
    assert_eq!(frozen.body, body);
    assert_eq!(frozen.selection, MIXED_SELECTION);
    let sidecar = serde_json::to_value(&frozen).unwrap();
    assert_eq!(sidecar["entries"][0]["source"]["kind"], "initialMemory");
    assert!(sidecar["entries"][0]["source"].get("turn").is_none());
    assert_eq!(sidecar["entries"][1]["source"]["turn"], 1);
    let parsed = serde_json::from_value::<MixedResult>(sidecar.clone()).unwrap();
    validate_mixed(&parsed, &seed, &experiences, 1, capacity).unwrap();
    let mut forged = sidecar.clone();
    forged["entries"][0]["source"]["turn"] = serde_json::json!(1);
    assert!(serde_json::from_value::<MixedResult>(forged).is_err());
    let mut prior_version = sidecar;
    prior_version["selection"] = serde_json::json!(SELECTION);
    let wrong_version = serde_json::from_value::<MixedResult>(prior_version).unwrap();
    assert!(validate_mixed(&wrong_version, &seed, &experiences, 1, capacity).is_err());
    assert!(validate_mixed(&frozen, &foreign_seed, &experiences, 1, capacity).is_err());
    assert!(validate_mixed(&frozen, &seed, &experiences, 0, capacity).is_err());
    frozen.body.push('\n');
    assert!(validate_mixed(&frozen, &seed, &experiences, 1, capacity).is_err());
}

#[tokio::test]
async fn initial_memory_h1_preserves_unprocessed_input_and_can_emit_a_legacy_result() {
    let (store, seed) = store_with_initial_body(SEED).await;
    let experiences = [experience()];
    let legacy_body = format!("[E001] {}", experiences[0].text);
    let legacy_capacity = MemoryUnits::from_text(&legacy_body);
    let FirstOrganization::Legacy { body, entries } =
        organize(&seed, &experiences, 1, PREFER_EXPERIENCE, legacy_capacity).unwrap()
    else {
        panic!("higher-rated experience should replace the initial memory at this capacity");
    };
    assert_eq!(body, legacy_body);
    let mut expected = experiences[0].clone();
    expected.parent = true;
    assert_eq!(read(&body, entries, 1).unwrap(), vec![expected]);

    assert!(matches!(
        organize(&seed, &[], 1, "", MemoryUnits::from_text(SEED)),
        Ok(FirstOrganization::Unchanged)
    ));
    assert!(matches!(
        organize(&seed, &[], 1, "", MemoryUnits::new(1)),
        Err(Error::MemoryCapacityExceeded)
    ));
    assert!(matches!(
        organize(&seed, &experiences, 1, KEEP, MemoryUnits::new(1)),
        Err(Error::MemoryCapacityExceeded)
    ));
    assert!(organize(&seed, &experiences, 1, "{}", legacy_capacity).is_err());
    let current = store
        .read_initial_world_memory(seed.origin().world_id(), seed.origin().resident_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(current.body(), SEED);
    assert_eq!(current.origin(), seed.origin());
}
