use superadmin::campaign::{Campaign, Tally, workers};

#[test]
fn workers_are_bounded_by_available_items_and_eight() {
    for (length, expected) in [(0, 0), (1, 1), (7, 7), (8, 8), (9, 8), (5000, 8)] {
        assert_eq!(workers(length.into()), expected);
    }
}

#[test]
fn cursor_follows_live_length_and_counts_holes_as_items() {
    let run = Campaign::default();
    let mut reads = Vec::new();
    let mut next = |length| {
        run.next(length, |index| {
            reads.push(index);
            Ok::<_, ()>([Some("a"), None, Some("c")][index])
        })
        .unwrap()
    };
    assert_eq!(next(0.0), None);
    assert_eq!(next(2.0), Some(Some("a")));
    assert_eq!(next(1.0), None);
    assert_eq!(next(3.0), Some(None));
    assert_eq!(next(3.0), Some(Some("c")));
    assert_eq!(next(3.0), None);
    assert_eq!(reads, [0, 1, 2]);
}

#[test]
fn failed_read_propagates_without_advancing_or_recording_delivery() {
    let run = Campaign::default();
    assert_eq!(run.next(2.0, |_| Err::<usize, _>("read")), Err("read"));
    assert_eq!(run.tally(), Tally::default());
    assert_eq!(run.next(2.0, Ok::<_, ()>), Ok(Some(0)));
}

#[test]
fn interleaved_runs_keep_separate_cursors_and_completion_counts() {
    let first = Campaign::default();
    let second = Campaign::default();
    for index in 0..3 {
        assert_eq!(first.next(3.0, Ok::<_, ()>), Ok(Some(index)));
    }
    first.record(false);
    assert_eq!(second.next(1.0, Ok::<_, ()>), Ok(Some(0)));
    second.record(true);
    first.record(true);
    first.record(false);
    assert_eq!(first.next(3.0, Ok::<_, ()>), Ok(None));
    assert_eq!(first.tally(), Tally { ok: 1, failed: 2 });
    assert_eq!(second.tally(), Tally { ok: 1, failed: 0 });
}
