use superadmin::privacypages::{
    Deadline, STATS, can_erase, consent, deadline, empty_section, newsletter, tone,
};

#[test]
fn stat_order_and_tones_distinguish_positive_overdue_counts() {
    assert_eq!(
        STATS,
        [("total", "Total"), ("open", "Open"), ("overdue", "Overdue")]
    );
    assert_eq!(tone("total", 2.0), None);
    assert_eq!(tone("open", 2.0), Some("blue"));
    for n in [-1.0, 0.0, f64::NAN] {
        assert_eq!(tone("overdue", n), Some("neutral"));
    }
    assert_eq!(tone("overdue", 1.0), Some("danger"));
}

#[test]
fn only_the_exact_request_type_offers_erasure() {
    for kind in [
        None,
        Some("access"),
        Some("erasure "),
        Some("Erasure"),
        Some("objection"),
        Some("rectification"),
    ] {
        assert!(!can_erase(kind));
    }
    assert!(can_erase(Some("erasure")));
}

#[test]
fn empty_history_keeps_the_list_while_empty_consent_has_a_message() {
    assert_eq!(
        empty_section("lead", true, None),
        Some("this address is not a marketing lead")
    );
    assert_eq!(empty_section("lead", false, None), None);
    assert_eq!(
        empty_section("consent", false, Some(0.0)),
        Some("no consent decisions are linked to this address")
    );
    assert_eq!(empty_section("consent", false, Some(1.0)), None);
    assert_eq!(empty_section("dataRequests", false, Some(0.0)), None);
}

#[test]
fn newsletter_labels_distinguish_opt_in() {
    assert_eq!(newsletter(true), "Subscribed");
    assert_eq!(newsletter(false), "Not subscribed");
}

#[test]
fn consent_labels_keep_their_corresponding_colors() {
    assert_eq!(
        consent(true),
        ("granted", "text-[color:var(--avatar-green-ink)]")
    );
    assert_eq!(
        consent(false),
        ("withdrawn", "text-[color:var(--danger-text)]")
    );
}

#[test]
fn closed_or_unknown_requests_do_not_read_a_date() {
    for status in [
        None,
        Some("fulfilled"),
        Some("rejected"),
        Some("received "),
        Some("other"),
    ] {
        assert_eq!(
            deadline(status, 1.0, || -> Result<f64, ()> {
                panic!("closed request")
            }),
            Ok(None)
        );
    }
}

#[test]
fn partial_days_count_on_both_sides_of_the_deadline() {
    let now = 1_783_166_400_000.0;
    let day = 86_400_000.0;
    for (offset, days, tone) in [
        (-day - 1.0, 2.0, "overdue"),
        (-day, 1.0, "overdue"),
        (-1.0, 1.0, "overdue"),
        (0.0, 0.0, "soon"),
        (1.0, 1.0, "soon"),
        (day, 1.0, "soon"),
        (day + 1.0, 2.0, "soon"),
        (7.0 * day - 1.0, 7.0, "soon"),
        (7.0 * day, 7.0, "soon"),
        (7.0 * day + 1.0, 8.0, "later"),
    ] {
        for status in ["received", "in_progress"] {
            assert_eq!(
                deadline(Some(status), now, || Ok::<_, ()>(now + offset)),
                Ok(Some(Deadline { days, tone })),
                "{status} {offset}"
            );
        }
    }
}

#[test]
fn invalid_dates_stay_indeterminate() {
    let badge = deadline(Some("received"), 0.0, || Ok::<_, ()>(f64::NAN))
        .unwrap()
        .unwrap();
    assert!(badge.days.is_nan());
    assert_eq!(badge.tone, "later");
}

#[test]
fn duration_is_read_before_overdue_state_and_date_errors_propagate() {
    for (input, expected) in [
        (
            [Ok(-1.0), Ok(1.0)],
            Ok(Some(Deadline {
                days: -1.0,
                tone: "soon",
            })),
        ),
        (
            [Ok(1.0), Ok(-1.0)],
            Ok(Some(Deadline {
                days: 1.0,
                tone: "overdue",
            })),
        ),
        ([Err("duration"), Err("state")], Err("duration")),
        ([Ok(0.0), Err("state")], Err("state")),
    ] {
        let mut reads = input.into_iter();
        assert_eq!(
            deadline(Some("received"), 0.0, || reads.next().unwrap()),
            expected
        );
    }
}
