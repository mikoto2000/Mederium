//! Phase 3e-3a contract checks. No network, credentials, or user datastore.
use mederium_desktop::{
    memory_trait_contract::{parse, RESPONSE_SCHEMA_VERSION, SYSTEM, SYSTEM_V1, VERSION},
    resource_ledger::TokenPurpose,
    resource_payload::FrozenResourcePayload,
    resource_response::parse_responses_resource,
    response_contract::ResultFailure,
};
use mederium_domain::memory::{MemoryLevel, MEMORY_CAPACITY_TABLE_VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

fn phase_files() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../verification/memory-traits-phase3e3a")
}

fn read_json(file: &str) -> Value {
    serde_json::from_slice(&fs::read(phase_files().join(file)).unwrap()).unwrap()
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn adopted_prompt_matches_the_approved_candidate() {
    let adopted = read_json("adoption.json");
    assert_eq!(adopted["status"], "adopted");
    assert_eq!(adopted["prompt_version"], VERSION);
    assert_eq!(adopted["prompt_sha256"], sha(SYSTEM.as_bytes()));
    assert_eq!(adopted["response_schema_version"], RESPONSE_SCHEMA_VERSION);
    assert_eq!(
        adopted["capacity_table_version"],
        MEMORY_CAPACITY_TABLE_VERSION
    );
}

#[test]
fn candidate_prompt_matches_frozen_version_and_hash() {
    let candidate = read_json("candidate-v2.json");
    assert_eq!(candidate["prompt_version"], VERSION);
    assert_eq!(candidate["prompt_sha256"], sha(SYSTEM.as_bytes()));
    let original = read_json("campaign.json");
    assert_eq!(candidate["base_prompt_version"], original["prompt_version"]);
    assert_eq!(candidate["base_prompt_sha256"], sha(SYSTEM_V1.as_bytes()));
    assert_eq!(candidate["base_prompt_sha256"], original["prompt_sha256"]);
    assert_eq!(candidate["contract_version"], RESPONSE_SCHEMA_VERSION);
    assert_eq!(candidate["contract_version"], original["contract_version"]);
    assert_eq!(candidate["capacity_version"], original["capacity_version"]);
    assert_eq!(candidate["manifest_sha256"], original["manifest_sha256"]);
    assert_eq!(candidate["pilot"], original["pilot"]);
    let suffix = SYSTEM.strip_prefix(SYSTEM_V1).unwrap();
    assert_eq!(
        suffix,
        "\nbasisの値は分類コードです。supported、insufficientEvidence、indeterminate のいずれか一つに、綴りと大文字・小文字まで完全に一致させてください。理由、引用、説明、括弧書きは含めないでください。"
    );
}

#[test]
fn phase3e3a_manifest_matches_product_wire_and_capacity_table() {
    let campaign = read_json("campaign.json");
    assert_eq!(campaign["contract_version"], RESPONSE_SCHEMA_VERSION);
    assert_eq!(campaign["prompt_sha256"], sha(SYSTEM_V1.as_bytes()));
    assert_eq!(campaign["capacity_version"], MEMORY_CAPACITY_TABLE_VERSION);
    assert_eq!(
        campaign["manifest_sha256"],
        sha(&fs::read(phase_files().join("fixtures.json")).unwrap())
    );
    let limit = campaign["limits_proposed"]["max_output_tokens"]
        .as_u64()
        .unwrap() as u32;
    let manifest = read_json("fixtures.json");
    let cases = manifest["fixtures"].as_array().unwrap();
    assert_eq!(cases.len(), 30);
    for case in cases {
        let source =
            fs::read_to_string(phase_files().join(case["file"].as_str().unwrap())).unwrap();
        assert_eq!(case["sha256"], sha(source.as_bytes()));
        let source_in_store = source.as_str();
        let responses =
            FrozenResourcePayload::for_memory_traits("offline-fixture", limit, source_in_store)
                .unwrap();
        assert_eq!(responses.version(), VERSION);
        assert!(responses.purpose() == TokenPurpose::MemoryTraits);
        let wire = serde_json::from_slice::<Value>(responses.generation_body()).unwrap();
        let chat = responses.for_chat_completions().unwrap();
        let chat_wire = serde_json::from_slice::<Value>(chat.generation_body()).unwrap();

        for (request, messages, output) in [
            (&wire, "input", "max_output_tokens"),
            (&chat_wire, "messages", "max_tokens"),
        ] {
            assert_eq!(request["model"], "offline-fixture");
            assert_eq!(request[output], limit);
            assert!(request.get("reasoning").is_none());
            assert!(request.get("reasoning_effort").is_none());
            assert!(request.get("temperature").is_none());
            assert!(request.get("top_p").is_none());
            let frame = request[messages].as_array().unwrap();
            assert_eq!(frame.len(), 2);
            assert_eq!(frame[0], json!({"role":"system","content":SYSTEM}));
            assert_eq!(frame[1]["role"], "user");
            let data =
                serde_json::from_str::<Value>(frame[1]["content"].as_str().unwrap()).unwrap();
            assert_eq!(data, json!({"soul":source_in_store}));
        }
    }
    for (level, short, long) in [
        (1, 8000, 4000),
        (2, 10000, 5000),
        (3, 12000, 6000),
        (4, 14000, 7000),
        (5, 16000, 8000),
    ] {
        let level = MemoryLevel::try_from(level).unwrap();
        assert_eq!(
            (level.short_capacity().get(), level.long_capacity().get()),
            (short, long)
        );
    }
}

#[test]
fn phase3e3a_all_frozen_expectations_are_accepted_by_the_product_parser() {
    for case in read_json("fixtures.json")["fixtures"].as_array().unwrap() {
        let expected = &case["expected"];
        for short in expected["short"]["levels"].as_array().unwrap() {
            for long in expected["long"]["levels"].as_array().unwrap() {
                let response = json!({
                    "shortTermMemory":{"level":short,"basis":expected["short"]["basis"]},
                    "longTermMemory":{"level":long,"basis":expected["long"]["basis"]},
                });
                let parsed = parse(&response.to_string()).unwrap();
                assert_eq!(json!(parsed.short.level.get()), *short);
                assert_eq!(json!(parsed.long.level.get()), *long);
            }
        }
    }
}

fn envelope(status: &str, kind: &str, text: &str) -> Value {
    json!({
        "status": status,
        "output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":kind,"text":text}]}],
        "usage":{"input_tokens":40,"output_tokens":25,"total_tokens":65}
    })
}

#[test]
fn phase3e3a_invalid_and_incomplete_output_cannot_become_a_standard_score() {
    let valid = r#"{"shortTermMemory":{"level":3,"basis":"insufficientEvidence"},"longTermMemory":{"level":3,"basis":"indeterminate"}}"#;
    let complete = parse_responses_resource(
        envelope("completed", "output_text", valid)
            .to_string()
            .as_bytes(),
    );
    assert!(parse(&complete.result.unwrap()).is_ok());
    for status in ["incomplete", "failed", "cancelled"] {
        let response = parse_responses_resource(
            envelope(status, "output_text", valid)
                .to_string()
                .as_bytes(),
        );
        assert!(matches!(
            response.result,
            Err(ResultFailure::Truncated | ResultFailure::Missing)
        ));
    }
    let refused = parse_responses_resource(
        envelope("completed", "refusal", valid)
            .to_string()
            .as_bytes(),
    );
    assert_eq!(refused.result, Err(ResultFailure::Refused));
    for text in [
        "not-json",
        r#"{"shortTermMemory":{"level":4,"basis":"supported"}}"#,
        r#"{"shortTermMemory":{"level":6,"basis":"supported"},"longTermMemory":{"level":3,"basis":"supported"}}"#,
        r#"{"shortTermMemory":{"level":2,"basis":"insufficientEvidence"},"longTermMemory":{"level":3,"basis":"supported"}}"#,
    ] {
        let response = parse_responses_resource(
            envelope("completed", "output_text", text)
                .to_string()
                .as_bytes(),
        );
        assert!(parse(&response.result.unwrap()).is_err());
    }
}
