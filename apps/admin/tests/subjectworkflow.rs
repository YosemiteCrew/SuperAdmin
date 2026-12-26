use superadmin::subjectworkflow::{Event, SECTION_LIMIT, Section, counts, valid_request_id};

#[test]
fn ids_require_a_nonempty_string_without_trimming() {
    assert!(!valid_request_id(None));
    assert!(!valid_request_id(Some(0)));
    for id in [" ", "é", "🚀"] {
        assert!(valid_request_id(Some(id.encode_utf16().count())));
    }
}

#[test]
fn authorization_requires_the_exact_stored_type() {
    for kind in [
        None,
        Some("access"),
        Some("Erasure"),
        Some("erasure "),
        Some(""),
    ] {
        assert_eq!(Event::authorization(kind), None);
    }
    assert_eq!(
        Event::authorization(Some("erasure")),
        Some(Event::Authorize)
    );
}

#[test]
fn events_distinguish_authorization_from_completion_and_export() {
    assert_eq!(Event::Authorize.action(), "privacy.subject_erase_authorize");
    assert_eq!(Event::Erased.action(), "privacy.subject_erase");
    assert_eq!(Event::Export.action(), "privacy.subject_export");
}

#[test]
fn export_orders_each_bounded_section_by_its_own_key() {
    assert_eq!(SECTION_LIMIT, 500);
    assert_eq!(Section::Submissions.order_key(), "createdAt");
    assert_eq!(Section::Subjects.order_key(), "createdAt");
    assert_eq!(Section::Events.order_key(), "seq");
    assert_eq!(Section::Requests.order_key(), "receivedAt");
}

#[test]
fn report_separates_removed_rows_from_retained_proof() {
    let (deleted, retained) = counts([1, 3, 2, 9, 4]);
    assert_eq!(deleted, [("contactLeads", 1), ("contactRequests", 3)]);
    assert_eq!(
        retained,
        [
            ("consentSubjects", 2),
            ("consentEvents", 9),
            ("dataRequests", 4)
        ]
    );
}
