use superadmin::directory::{Failure, Listing, clean_string, listing};

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn cleaning_preserves_utf16_and_counts_after_removal() {
    let raw = vec![0xfeff, 32, 31, 0xd800, 0, 127, 0x85, 0xdc00, 0x3000];
    assert_eq!(
        clean_string(raw.clone(), 3),
        Some(vec![0xd800, 0x85, 0xdc00])
    );
    assert_eq!(clean_string(raw, 2), None);
    assert_eq!(clean_string(units(" 🦊 "), 1), None);
    assert_eq!(clean_string(units(" 🦊 "), 2), Some(units("🦊")));
    assert_eq!(clean_string(vec![1, 31, 127, 0xa0], 120), None);
}

fn check(
    name: &str,
    handle: &str,
    uri: &str,
    protocol: &str,
    hostname: &str,
) -> Result<Listing, Failure> {
    listing(
        &mut (),
        units(name),
        units(handle),
        units(uri),
        |_, host| Ok::<_, ()>(host == units("x")),
        |_, _| Ok((!protocol.is_empty()).then(|| (protocol.to_owned(), units(hostname)))),
    )
    .unwrap()
}

#[test]
fn validation_uses_ordered_errors_and_distinct_limits() {
    for (name, handle, uri, status, message) in [
        ("", "", "", 400, "`orgName` is required to list"),
        ("a", "", "", 400, "`handle` is required to list"),
        (
            "a",
            "@a@y",
            "",
            403,
            "`handle` must name an account on this instance domain",
        ),
        ("a", "@a@x", "", 400, "`actorUri` is required to list"),
        ("a", "@a@x", "?", 400, "`actorUri` is not a valid URL"),
    ] {
        assert_eq!(
            check(name, handle, uri, "", ""),
            Err(Failure(status, message))
        );
    }
    for bad in ["a@x", "a@b@x", "@@x", "@a@x@", "@a"] {
        assert_eq!(check("a", bad, "uri", "https:", "x").unwrap_err().0, 403);
    }
    let name = "a".repeat(120);
    let handle = format!("@{}@x", "b".repeat(117));
    let uri = "u".repeat(512);
    let valid = check(&name, &handle, &uri, "https:", "x").unwrap();
    assert_eq!(
        valid,
        Listing {
            name: units(&name),
            handle: units(&handle),
            uri: units(&uri)
        }
    );
    assert_eq!(
        check(&(name.clone() + "a"), &handle, &uri, "https:", "x")
            .unwrap_err()
            .0,
        400
    );
    assert_eq!(
        check(&name, &(handle.clone() + "x"), &uri, "https:", "x")
            .unwrap_err()
            .0,
        400
    );
    assert_eq!(
        check(&name, &handle, &(uri + "a"), "https:", "x")
            .unwrap_err()
            .0,
        400
    );
}

#[test]
fn protocol_precedes_hostname_and_the_original_uri_is_kept() {
    assert_eq!(
        check("a", "@u@x", "http://y", "http:", "y"),
        Err(Failure(400, "`actorUri` must be https"))
    );
    assert_eq!(
        check("a", "@u@x", "https://y", "https:", "y"),
        Err(Failure(
            403,
            "`actorUri` must be hosted on this instance domain"
        ))
    );
    let mut calls = Vec::new();
    let result = listing(
        &mut calls,
        units(" a "),
        units(" @u@X "),
        units(" HTTPS://X:443/a\n "),
        |calls, host| {
            calls.push(host.to_owned());
            Ok::<_, ()>(true)
        },
        |calls, uri| {
            calls.push(uri.to_owned());
            Ok(Some(("https:".to_owned(), units("x"))))
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(calls, [units("X"), units("HTTPS://X:443/a"), units("x")]);
    assert_eq!(result.uri, units("HTTPS://X:443/a"));
}
