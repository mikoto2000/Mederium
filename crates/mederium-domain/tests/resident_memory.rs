use mederium_domain::{
    memory::{capacity_prefix, capacity_summary_goal, MemoryLevel, MemoryUnits},
    Error,
};

#[test]
fn resident_memory_levels_are_independent() {
    for (short_index, short) in [8_000, 10_000, 12_000, 14_000, 16_000]
        .into_iter()
        .enumerate()
    {
        for (long_index, long) in [4_000, 5_000, 6_000, 7_000, 8_000].into_iter().enumerate() {
            let short_level = MemoryLevel::try_from(short_index as u8 + 1).unwrap();
            let long_level = MemoryLevel::try_from(long_index as u8 + 1).unwrap();
            assert_eq!(short_level.short_capacity(), MemoryUnits::new(short));
            assert_eq!(long_level.long_capacity(), MemoryUnits::new(long));
        }
    }
    for level in [0, 6, u8::MAX] {
        assert_eq!(MemoryLevel::try_from(level), Err(Error::InvalidInput));
    }
}

#[test]
fn normal_capacity_selection_keeps_the_smallest_possible_suffix() {
    let limit = MemoryUnits::new(10);
    for (input, selected) in [
        (vec![], 0),
        (vec![0], 0),
        (vec![9], 0),
        (vec![0, 3, 2, 5], 3),
        (vec![11], 1),
        (vec![2, 6, 4], 2),
        (vec![3, 3, 5], 2),
    ] {
        let usage: Vec<_> = input.iter().copied().map(MemoryUnits::new).collect();
        assert_eq!(capacity_prefix(&usage, limit, false), Ok(selected));
        if selected > 0 {
            assert!(input[selected..].iter().sum::<u64>() <= 5);
            assert!(input[selected - 1..].iter().sum::<u64>() > 5);
        }
    }
    assert_eq!(
        capacity_prefix(
            &[MemoryUnits::new(u64::MAX), MemoryUnits::new(1)],
            limit,
            false
        ),
        Err(Error::Overflow)
    );
    assert_eq!(
        capacity_prefix(&[], MemoryUnits::new(0), false),
        Err(Error::InvalidInput)
    );
}

#[test]
fn memory_units_round_utf8_and_check_summary_limits() {
    assert_eq!(MemoryUnits::from_text(""), MemoryUnits::new(0));
    assert_eq!(MemoryUnits::from_text("あ🙂\n"), MemoryUnits::new(2));
    assert_eq!(MemoryUnits::from_text("abc12"), MemoryUnits::new(2));
    assert_eq!(MemoryUnits::from_bytes(u64::MAX).get(), 1 << 62);
    let limit = MemoryUnits::new(15);
    assert_eq!(capacity_summary_goal(limit, limit, false).get(), 13);
    assert_eq!(capacity_summary_goal(limit, limit, true).get(), 12);
    assert_eq!(
        capacity_summary_goal(limit, MemoryUnits::new(0), false).get(),
        1
    );
    assert!(limit.fits_within(limit));
    assert!(!MemoryUnits::new(16).fits_within(limit));
}
