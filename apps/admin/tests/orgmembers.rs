use serde_json::{json, to_value};
use superadmin::orgmembers::{avatar_dimension, join_date, members, use_role_code};

#[test]
fn unavailable_is_distinct_from_an_empty_list() {
    assert_eq!(
        to_value(members(false, 0.0, 3.0)).unwrap(),
        json!({
            "kind":"unavailable","message":"Couldn't load the member list. The rest of this page is unaffected."
        })
    );
    for count in [0.0, -1.0, f64::NAN] {
        assert_eq!(
            to_value(members(true, 0.0, count)).unwrap(),
            json!({
                "kind":"empty","message":"No active members.","notice":""
            })
        );
    }
    assert_eq!(
        to_value(members(true, 0.0, 1.0)).unwrap()["notice"],
        " The count above disagrees, which means some memberships were not matched — worth reporting."
    );
}

#[test]
fn populated_rows_keep_key_boundary_and_date_prefix() {
    assert_eq!(
        to_value(members(true, 2.0, 0.0)).unwrap(),
        json!({
            "kind":"list","separator":"\0","since":"Member since "
        })
    );
}

#[test]
fn only_nullish_displays_use_code() {
    assert!(use_role_code(true, false));
    assert!(use_role_code(false, true));
    assert!(!use_role_code(false, false));
}

#[test]
fn invalid_dates_skip_localization() {
    assert_eq!(to_value(join_date(true)).unwrap(), json!({"fallback":"—"}));
    assert_eq!(
        to_value(join_date(false)).unwrap(),
        json!({"locale":"en-US"})
    );
}

#[test]
fn avatar_switches_both_dimensions_at_boundary() {
    for size in [36.0, 43.999, f64::NAN] {
        assert_eq!(
            (avatar_dimension(size, false), avatar_dimension(size, true)),
            (11, 17)
        );
    }
    for size in [44.0, 46.0, f64::INFINITY] {
        assert_eq!(
            (avatar_dimension(size, false), avatar_dimension(size, true)),
            (14, 21)
        );
    }
}
