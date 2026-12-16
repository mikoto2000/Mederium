use super::*;

#[test]
fn research_order_whitespace_dedup_and_exact_capacity() {
    let a = Block {
        id: "E1000",
        text: "日本",
        parent: false,
    };
    let b = Block {
        id: "E999",
        text: "\u{1c}日本 ",
        parent: true,
    };
    let large = "大".repeat(50);
    let c = Block {
        id: "E101",
        text: &large,
        parent: true,
    };
    let d = Block {
        id: "E102",
        text: "x",
        parent: true,
    };
    let e = Block {
        id: "E103",
        text: "\u{1f}",
        parent: false,
    };
    let chosen = select(
        &[(a, 4), (b, 4), (c, 5), (d, 3), (e, 5)],
        MemoryUnits::new(6),
    )
    .unwrap();
    assert_eq!(render(&chosen), "[E102] x\n[E1000] 日本");
    assert_eq!(
        MemoryUnits::from_text(&render(&chosen)),
        MemoryUnits::new(6)
    );
}

#[test]
fn ranks_invalid_candidate_sets_without_returning_partial_results() {
    let block = Block {
        id: "E001",
        text: "候補",
        parent: false,
    };
    assert_eq!(
        select(&[(block, 0)], MemoryUnits::new(99)).err(),
        Some(Error::InvalidInput)
    );
    assert_eq!(
        select(&[(block, 2), (block, 3)], MemoryUnits::new(99)).err(),
        Some(Error::InvalidInput)
    );
    assert!(select(&[(block, 5)], MemoryUnits::new(1))
        .unwrap()
        .is_empty());
}
