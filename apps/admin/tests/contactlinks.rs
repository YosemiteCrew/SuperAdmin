use superadmin::contactlinks::{linked, lookups, matches, select};

#[test]
fn distinct_keys_keep_first_position() {
    assert_eq!(lookups(&[9, 9, 3, 0, 3, 9]), [0, 2, 3]);
    assert!(lookups(&[]).is_empty());
}

#[test]
fn only_exact_keys_match() {
    assert!(matches(0, Some(0)));
    assert!(!matches(0, None));
    assert!(!matches(2, Some(1)));
}

#[test]
fn projection_requires_a_match() {
    for found in [true, false] {
        let mut calls = Vec::new();
        select(
            &mut calls,
            |calls| {
                calls.push("find");
                Ok::<_, ()>(found)
            },
            |calls| {
                calls.push("project");
                Ok(())
            },
        )
        .unwrap();
        if found {
            assert_eq!(calls, ["find", "project"]);
        } else {
            assert_eq!(calls, ["find"]);
        }
    }
}

#[test]
fn projection_failure_is_returned() {
    let result = select(&mut (), |_| Ok(true), |_| Err(7));
    assert_eq!(result, Err(7));
}

#[test]
fn lookup_failure_stops_projection() {
    let result = select(&mut (), |_| Err(3), |_| panic!());
    assert_eq!(result, Err(3));
}

#[test]
fn omissions_preserve_input_order() {
    assert_eq!(linked(&[false, true, false, true]), [1, 3]);
    assert!(linked(&[false]).is_empty());
}
