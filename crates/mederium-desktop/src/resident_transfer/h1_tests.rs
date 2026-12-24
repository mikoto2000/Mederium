use super::*;
use mederium_domain::{memory::MemoryUnits, Error};
use sha2::{Digest, Sha256};

fn turn() -> ExperienceOrigin {
    ExperienceOrigin {
        store_id: Uuid::new_v4(),
        world_id: Uuid::new_v4(),
        place_id: Uuid::new_v4(),
        resident_id: Uuid::new_v4(),
        turn_id: Uuid::new_v4(),
    }
}

fn event(sequence: i64) -> EventOrigin {
    EventOrigin {
        event_id: Uuid::new_v4(),
        sequence,
        speaker: Some("元の相手".into()),
    }
}

fn committed_head() -> H1Snapshot {
    let mut canonical = String::new();
    let mut blocks = Vec::new();
    for (position, text) in [(1000, "先に保持した経験"), (999, "あとで保持した経験")]
    {
        if !canonical.is_empty() {
            canonical.push('\n');
        }
        let id = format!("E{position:03}");
        canonical.push_str(&format!("[{id}] "));
        let start = canonical.len();
        canonical.push_str(text);
        blocks.push(RetainedBlock {
            position,
            id,
            byte_range: start..canonical.len(),
            checksum: Sha256::digest(text.as_bytes()).into(),
            origin: turn(),
            events: vec![event(1)],
        });
    }
    H1Snapshot {
        revision: crate::memory::h1::REVISION.into(),
        selection: "h1-original-selection-v1".into(),
        canonical,
        blocks,
        compacted_through: 1000,
        high_water: 1003,
        recent: vec![
            ExperienceTurn {
                position: 1001,
                origin: turn(),
                events: vec![],
            },
            ExperienceTurn {
                position: 1003,
                origin: turn(),
                events: vec![ProjectedEvent {
                    origin: event(3),
                    visibility: Projection::SelfOnly,
                    text: "私の経験".into(),
                }],
            },
        ],
    }
}

#[test]
fn transfer_h1_keeps_canonical_order_and_accepts_empty_experienced_turns() {
    let snapshot = committed_head();
    assert!(snapshot.validate(MemoryUnits::new(6000)).is_ok());
    assert_eq!(snapshot.blocks[0].id, "E1000");
    assert_eq!(snapshot.blocks[1].id, "E999");
    assert!(snapshot.recent[0].events.is_empty());
    assert_eq!(snapshot.high_water, 1003);
}

#[test]
fn transfer_h1_rejects_bad_sidecar_provenance_bounds_and_short_order() {
    let long = MemoryUnits::new(6000);
    let mut snapshot = committed_head();
    snapshot.blocks[0].events.clear();
    assert_eq!(snapshot.validate(long), Err(Error::InvalidInput));

    let mut snapshot = committed_head();
    snapshot.blocks[0].byte_range.start += 1;
    assert_eq!(snapshot.validate(long), Err(Error::InvalidInput));

    let mut snapshot = committed_head();
    snapshot.blocks[0].checksum[0] ^= 1;
    assert_eq!(snapshot.validate(long), Err(Error::InvalidInput));

    let mut snapshot = committed_head();
    snapshot.recent.swap(0, 1);
    assert_eq!(snapshot.validate(long), Err(Error::InvalidInput));

    let mut snapshot = committed_head();
    snapshot.high_water = i64::MAX;
    assert_eq!(snapshot.validate(long), Err(Error::InvalidInput));

    assert_eq!(
        committed_head().validate(MemoryUnits::new(1)),
        Err(Error::MemoryCapacityExceeded)
    );
}

#[test]
fn transfer_h1_accepts_empty_head_and_rejects_invented_compaction() {
    let mut snapshot = H1Snapshot {
        revision: crate::memory::h1::REVISION.into(),
        selection: "h1-original-selection-v1".into(),
        canonical: String::new(),
        blocks: Vec::new(),
        compacted_through: 0,
        high_water: 0,
        recent: Vec::new(),
    };
    assert_eq!(snapshot.validate(MemoryUnits::new(6000)), Ok(()));
    snapshot.compacted_through = 1;
    snapshot.high_water = 1;
    assert_eq!(
        snapshot.validate(MemoryUnits::new(6000)),
        Err(Error::InvalidInput)
    );
}
