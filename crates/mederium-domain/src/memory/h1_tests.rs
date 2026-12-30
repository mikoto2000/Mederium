use super::*;

#[test]
fn initial_memory_competes_using_its_exact_bytes_without_a_turn_prefix() {
    let local = [(
        Block {
            id: "E001",
            text: "abcde",
            parent: false,
        },
        4,
    )];
    let borrowed_body = "日本🌿\r\n";
    assert_eq!(borrowed_body.len(), 12);
    let both = select_with_initial_memory(&local, (borrowed_body, 5), MemoryUnits::new(7)).unwrap();
    assert_eq!(
        both.iter().map(|block| block.id).collect::<Vec<_>>(),
        [INITIAL_MEMORY_ID, "E001"]
    );
    assert_eq!(
        select_with_initial_memory(&local, (borrowed_body, 5), MemoryUnits::new(6))
            .unwrap()
            .len(),
        1
    );
    let only_initial =
        select_with_initial_memory(&local, (borrowed_body, 5), MemoryUnits::new(3)).unwrap();
    assert_eq!(only_initial.len(), 1);
    assert_eq!(only_initial[0].text, borrowed_body);
    let only_local =
        select_with_initial_memory(&local, (borrowed_body, 1), MemoryUnits::new(3)).unwrap();
    assert_eq!(only_local, vec![local[0].0]);
    let invalid = [(
        Block {
            id: INITIAL_MEMORY_ID,
            ..local[0].0
        },
        4,
    )];
    assert!(select_with_initial_memory(&invalid, (borrowed_body, 5), MemoryUnits::new(6)).is_err());
}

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
