use superadmin::organizations::{
    Business, Counts, approval_queue, counts, matching, oldest_first, parse_filter, state,
    waiting_label,
};

fn directory() -> [Business; 4] {
    [
        ("Oak", true, false),
        ("Åland", true, true),
        ("Oak West", false, true),
        ("Oak East", false, false),
    ]
    .map(|(name, is_active, is_verified)| Business {
        name: name.into(),
        is_active,
        is_verified,
    })
}

#[test]
fn suspension_takes_precedence_in_badges_and_totals() {
    assert_eq!(state(false, true), "suspended");
    assert_eq!(state(false, false), "suspended");
    assert_eq!(state(true, false), "pending");
    assert_eq!(state(true, true), "verified");
    assert_eq!(
        counts(&directory()),
        Counts {
            all: 4,
            pending: 1,
            verified: 1,
            suspended: 2
        }
    );
    assert_eq!(counts(&[]), Counts::default());
}

#[test]
fn limits_filters_to_known_choices_and_preserves_input_order() {
    let rows = directory();
    for choice in ["pending", "verified", "suspended", "all"] {
        assert_eq!(parse_filter(choice), choice);
    }
    assert_eq!(parse_filter("Verified"), "all");
    assert_eq!(parse_filter(""), "all");
    assert_eq!(matching(&rows, "all", ""), [0, 1, 2, 3]);
    assert_eq!(matching(&rows, "suspended", " \tOAK\u{feff}"), [2, 3]);
    assert_eq!(matching(&rows, "verified", "åla"), [1]);
    assert_eq!(matching(&rows, "pending", ""), [0]);
    assert!(matching(&rows, "verified", "Oak").is_empty());
}

#[test]
fn keeps_equal_dates_stable_and_unreadable_dates_last() {
    assert_eq!(
        oldest_first(&[None, Some(99), Some(-1), None, Some(99), Some(0)]),
        [2, 5, 1, 4, 0, 3]
    );
    assert!(oldest_first(&[]).is_empty());
}

#[test]
fn counts_only_complete_days_in_the_waiting_label() {
    let created = 100_000_000.0;
    for (elapsed, label) in [
        (-1.0, "Waiting less than a day"),
        (0.0, "Waiting less than a day"),
        (86_399_999.0, "Waiting less than a day"),
        (86_400_000.0, "Waiting 1 day"),
        (172_799_999.0, "Waiting 1 day"),
        (172_800_000.0, "Waiting 2 days"),
        (f64::INFINITY, "Waiting Infinity days"),
    ] {
        assert_eq!(waiting_label(created, created + elapsed), label);
    }
    assert_eq!(waiting_label(f64::NAN, created), "Waiting");
}

#[test]
fn directory_keys_cover_the_full_unit_range_without_collisions() {
    use superadmin::organizations::directory_key;
    assert_eq!(directory_key(&[]), "");
    let units: Vec<_> = (0..=u16::MAX).collect();
    let key = directory_key(&units);
    let chars: Vec<_> = key.chars().collect();
    assert_eq!(chars.len(), units.len());
    assert_eq!(
        &chars[..128],
        &(0_u8..=127).map(char::from).collect::<Vec<_>>()
    );
    assert_eq!(chars[128], '\u{f0000}');
    assert_eq!(chars.last(), Some(&'\u{fff7f}'));
    assert!(chars.is_sorted_by(|left, right| left < right));
}

#[test]
fn split_characters_can_match_either_unit_without_matching_the_replacement_symbol() {
    use superadmin::organizations::directory_key;
    let rows = [&[0xd83d, 0xde01][..], &[0xfffd], &[0xd83d], &[0xde01]].map(|name| Business {
        name: directory_key(name),
        is_active: true,
        is_verified: false,
    });
    for (needle, want) in [
        (vec![0xd83d], vec![0, 2]),
        (vec![0xde01], vec![0, 3]),
        (vec![0xd83d, 0xde01], vec![0]),
        (vec![0xfffd], vec![1]),
        (vec![0xde01, 0xd83d], vec![]),
    ] {
        assert_eq!(matching(&rows, "pending", &directory_key(&needle)), want);
    }
}

#[test]
fn approval_dates_are_read_once_in_input_order_before_sorting() {
    let dates = [f64::NAN, 0.0, 1.0, -1.0, 1.0, f64::NAN];
    let mut seen = Vec::new();
    let pending = [0, 1, 2, 3, 4, 5];
    let queue = approval_queue(&pending, |entry| {
        seen.push(entry);
        Ok::<_, ()>(dates[entry])
    })
    .unwrap();
    assert_eq!(seen, pending);
    assert_eq!(queue, [3, 1, 2, 4, 0, 5]);
}

#[test]
fn a_failed_date_read_stops_before_the_next_business() {
    let mut seen = Vec::new();
    let result = approval_queue(&["first", "missing", "last"], |id| {
        seen.push(id);
        if id == "missing" { Err(id) } else { Ok(4.0) }
    });
    assert_eq!(result, Err("missing"));
    assert_eq!(seen, ["first", "missing"]);
}
