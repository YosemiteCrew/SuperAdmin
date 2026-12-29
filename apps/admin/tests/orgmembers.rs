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

fn member() -> superadmin::orgmembers::Member<&'static str> {
    superadmin::orgmembers::Member {
        key: "team/one\0nurse",
        encoded_id: "team%2Fone".into(),
        user_id: "team/one",
        role: "Nurse",
        prefix: "Member since ",
        joined: "Mar 1, 2024",
    }
}

#[test]
fn roster_links_the_account_and_pairs_the_role_and_join_date() {
    let mut elements = Vec::new();
    let result = member().render(|tag, props, key, children| {
        let handle = ["account", "role", "date", "row"][elements.len()];
        elements.push((tag.to_owned(), props, key, children));
        Ok::<_, ()>(handle)
    });
    assert_eq!(result, Ok("row"));
    let [link, role, date, entry] = elements.as_slice() else {
        panic!("Expected an account, role and date in one row")
    };
    assert_eq!(link.0, "Link");
    assert_eq!(link.1["href"], "/users/team%2Fone");
    assert_eq!(link.3, ["team/one"]);
    assert_eq!(role.0, "span");
    assert_eq!(role.3, ["Nurse"]);
    assert_eq!(date.0, "span");
    assert_eq!(date.3, ["Member since ", "Mar 1, 2024"]);
    assert_eq!(entry.0, "li");
    assert_eq!(entry.2, Some("team/one\0nurse"));
    assert_eq!(entry.3, ["account", "role", "date"]);
    assert!(entry.1["className"].as_str().unwrap().contains("flex-col"));
    for child in [link, role, date] {
        assert_eq!(child.2, None);
        assert!(child.1["className"].as_str().unwrap().contains("text-"));
    }
}

#[test]
fn a_failed_member_element_stops_the_row() {
    for fail in 1..=4 {
        let mut calls = 0;
        let result = member().render(|_, _, _, _| {
            calls += 1;
            if calls == fail {
                Err(fail)
            } else {
                Ok("element")
            }
        });
        assert_eq!(result, Err(fail));
        assert_eq!(calls, fail);
    }
}
