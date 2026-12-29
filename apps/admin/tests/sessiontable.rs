use superadmin::sessiontable::{Body, body, expiry, revoke_all};

#[test]
fn bulk_form_requires_both_visibility_and_rows() {
    for show in [false, true] {
        assert_eq!(revoke_all(0.0, show), None);
    }
    assert_eq!(revoke_all(1.0, false), None);
    assert_eq!(revoke_all(1.0, true), Some("Revoke all"));
}

#[test]
fn rows_replace_empty_message_and_keep_column_order() {
    assert_eq!(
        body(0.0),
        Body::Empty {
            message: "No active sessions."
        }
    );
    assert_eq!(
        body(2.0),
        Body::Table {
            columns: [
                "Session handle",
                "Tenant",
                "Created",
                "Expires in",
                "Actions"
            ],
            prefix: 16,
            suffix: "…",
            revoke: "Revoke",
        }
    );
}

#[test]
fn expiry_floors_at_each_boundary() {
    for (ms, label) in [
        (-1., "expired"),
        (0., "expired"),
        (1., "0 min"),
        (59_999., "0 min"),
        (60_000., "1 min"),
        (3_599_999., "59 min"),
        (3_600_000., "1 hr"),
        (172_799_999., "47 hr"),
        (172_800_000., "2 days"),
        (259_199_999., "2 days"),
    ] {
        assert_eq!(expiry(ms, |n| Ok::<_, ()>(n.to_string())).unwrap(), label);
    }
}

#[test]
fn nonfinite_values_keep_number_formatting_and_errors() {
    assert_eq!(expiry(f64::NEG_INFINITY, |_| Err(())), Ok("expired".into()));
    for ms in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            expiry(ms, |n| {
                assert!(ms == n || ms.is_nan() && n.is_nan());
                Ok::<_, ()>("value".into())
            }),
            Ok("value days".into())
        );
    }
    assert_eq!(expiry(1., |_| Err("format")), Err("format"));
}
