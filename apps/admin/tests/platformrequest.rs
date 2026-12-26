use superadmin::platformrequest::{DEFAULT, environment, error_prefix, parameter, plan};

#[test]
fn first_query_value() {
    assert_eq!(DEFAULT, 0);
    for repeated in [false, true] {
        for (index, selected) in [(-1., 0), (0., 0), (1., 1), (2., 0), (f64::NAN, 0)] {
            assert_eq!(
                environment(repeated, |key| {
                    assert_eq!(key, if repeated { Some(0) } else { None });
                    Ok::<_, ()>(index)
                }),
                Ok(selected)
            );
        }
    }
    assert_eq!(environment(true, |_| Err("read")), Err("read"));
}

#[test]
fn link_parameter() {
    assert_eq!(parameter(0.), None);
    assert_eq!(parameter(1.), Some("env"));
    assert_eq!(parameter(-1.), Some("env"));
}

#[test]
fn method_and_body() {
    for verb in ["get", "post", "put", "patch", "delete"] {
        for has_body in [false, true] {
            let request = plan(verb, true, has_body).unwrap();
            assert_eq!(request.method, verb.to_uppercase());
            assert_eq!(request.content_type, "application/json");
            assert_eq!(
                request.serialize,
                has_body && !matches!(verb, "get" | "delete")
            );
        }
    }
    assert_eq!(plan("unknown", false, true), None);
}

#[test]
fn backend_override() {
    assert!(plan("get", false, false).unwrap().use_default);
    assert!(!plan("patch", true, true).unwrap().use_default);
}

#[test]
fn http_errors() {
    assert_eq!(error_prefix(true), None);
    assert_eq!(error_prefix(false), Some("HTTP "));
}
