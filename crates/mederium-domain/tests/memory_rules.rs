use mederium_domain::memory::{split_range, Fragment, JobLimits};

#[test]
fn recursive_scalar_splits_cover_original_bytes_without_token_assumptions() {
    for text in [
        "庭で話す。",
        "👩‍💻🌷",
        "e\u{301}\u{301}\u{301}",
        "```rust\nlet s = \"花\";\n```",
    ] {
        let mut pending = vec![Fragment {
            start: 0,
            end: text.len(),
        }];
        let mut pieces = vec![];
        while let Some(range) = pending.pop() {
            if text[range.start..range.end].chars().count() <= 1 {
                pieces.push(range);
                continue;
            }
            let [left, right] = split_range(text, range, None).unwrap();
            assert_eq!(left.end, right.start);
            assert!(left.end > left.start && right.end > right.start);
            pending.extend([right, left]);
        }
        pieces.sort_by_key(|r| r.start);
        assert_eq!(
            pieces
                .iter()
                .map(|r| &text[r.start..r.end])
                .collect::<String>(),
            text
        );
    }
    let whole = Fragment {
        start: 0,
        end: "花と庭".len(),
    };
    assert_eq!(split_range("花と庭", whole, Some(3)).unwrap()[0].end, 3);
    assert!(split_range("花と庭", whole, Some(1)).is_err());
    assert!(split_range("🌷", Fragment { start: 0, end: 4 }, None).is_err());
}

#[test]
fn every_job_has_finite_depth_steps_without_mandatory_size_reduction() {
    let mut limits = JobLimits::new(16, 128).unwrap();
    assert!(limits.accept_summary(10, 512).is_ok());
    assert!(limits.accept_summary(11, 512).is_ok());
    assert!(limits.accept_summary(513, 512).is_err());
    assert!(limits.accept_summary(1, 0).is_err());
    assert!(limits.start_step(17).is_err());
    for _ in 0..128 {
        limits.start_step(16).unwrap();
    }
    assert!(limits.start_step(1).is_err());
    assert_eq!(limits.accept_summary(9, 512), Ok(()));
    assert!(JobLimits::new(17, 128).is_err());
    assert!(JobLimits::new(16, 129).is_err());
}

#[test]
fn planner_preserves_turn_groups_before_refining_to_events_and_fragments() {
    use mederium_domain::memory::{next_window, refine_window, NodeState};
    let nodes = vec![
        NodeState {
            ready: false,
            group: 1,
            depth: 0,
        },
        NodeState {
            ready: false,
            group: 1,
            depth: 0,
        },
        NodeState {
            ready: false,
            group: 1,
            depth: 0,
        },
        NodeState {
            ready: false,
            group: 2,
            depth: 0,
        },
    ];
    let window = next_window(&nodes).unwrap().unwrap();
    assert_eq!((window.start, window.length, window.depth), (0, 4, 1));
    assert_eq!(refine_window(&nodes, 0, 4), Ok(Some(3)));
    assert_eq!(refine_window(&nodes, 0, 3), Ok(Some(1)));
    assert_eq!(refine_window(&nodes, 0, 1), Ok(None));
    let finished = vec![NodeState {
        ready: true,
        group: 0,
        depth: 2,
    }];
    assert!(next_window(&finished).unwrap().is_none());
    let waiting = vec![
        finished[0],
        NodeState {
            ready: false,
            group: 2,
            depth: 0,
        },
    ];
    assert_eq!(next_window(&waiting).unwrap().unwrap().start, 1);
}

#[test]
fn summary_goals_are_bounded_by_capacity_and_source() {
    use mederium_domain::memory::{capacity_summary_goal, MemoryUnits};
    let cap = MemoryUnits::new(6000);
    assert_eq!(
        capacity_summary_goal(cap, MemoryUnits::new(9900), false).get(),
        5400
    );
    assert_eq!(
        capacity_summary_goal(cap, MemoryUnits::new(9900), true).get(),
        4800
    );
    assert_eq!(
        capacity_summary_goal(cap, MemoryUnits::new(1200), true).get(),
        1200
    );
    assert_eq!(
        capacity_summary_goal(cap, MemoryUnits::new(0), false).get(),
        1
    );
}

#[test]
fn capacity_selects_the_minimum_ordered_prefix() {
    use mederium_domain::memory::{capacity_prefix, MemoryUnits};
    for (values, limit, expected) in [
        (vec![], 10, 0),
        (vec![0, 0], 10, 0),
        (vec![0, 8], 10, 0),
        (vec![0, 4, 2, 4], 10, 3),
        (vec![7, 4], 10, 1),
        (vec![0, 100], 10, 2),
        (vec![1], 1, 1),
    ] {
        let turns: Vec<_> = values.into_iter().map(MemoryUnits::new).collect();
        assert_eq!(
            capacity_prefix(&turns, MemoryUnits::new(limit), false),
            Ok(expected)
        );
    }
    assert_eq!(
        capacity_prefix(
            &[MemoryUnits::new(u64::MAX), MemoryUnits::new(1)],
            MemoryUnits::new(1),
            false
        ),
        Err(mederium_domain::Error::Overflow)
    );
}

#[test]
fn capacity_units_round_once_across_the_projected_bytes() {
    use mederium_domain::memory::MemoryUnits;
    for (text, n) in [
        ("", 0),
        ("a", 1),
        ("abc\n", 1),
        ("花", 1),
        ("花🌷", 2),
        ("🌷\n", 2),
    ] {
        assert_eq!(MemoryUnits::from_text(text).get(), n);
    }
}
