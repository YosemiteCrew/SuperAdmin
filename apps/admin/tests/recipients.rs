use superadmin::recipients::*;

#[test]
fn directory_and_role_failure() {
    assert_eq!(directory(Some("admins")), Directory::Roles);
    for other in [Some("all"), Some("Admins"), None] {
        assert_eq!(directory(other), Directory::Users);
    }
    assert_eq!(require_role_list(Some("OK")), Ok(()));
    for status in [None, Some("ok"), Some("UNKNOWN_ROLE_ERROR")] {
        assert_eq!(
            require_role_list(status),
            Err("Could not resolve the super-admin role holders.")
        );
    }
}

#[test]
fn page_preserves_tenant_and_cursor() {
    assert!(page("tenant", Some(""), |s| !s.is_empty()).is_none());
    for token in [None, Some("opaque+é")] {
        let request = page("tenant", token, |s| !s.is_empty()).unwrap();
        assert_eq!(
            (request.tenant, request.limit, request.token),
            ("tenant", 500, token)
        );
    }
}

#[test]
fn first_email_observes_reads_and_exceptions() {
    for (source, initial, expected, reads) in [
        (Directory::Roles, "", Some(""), 1),
        (Directory::Roles, "a", Some("a"), 1),
        (Directory::Users, "", None, 1),
        (Directory::Users, "a", Some("b"), 2),
    ] {
        let mut calls = vec![];
        let result = first_email(
            source,
            |i| {
                calls.push(i);
                Ok::<_, ()>(if calls.len() == 1 { initial } else { "b" })
            },
            |s| !s.is_empty(),
        );
        assert_eq!(result, Ok(expected));
        assert_eq!(calls, vec![0; reads]);
    }
    let mut values = [Ok("x"), Err("read")].into_iter();
    assert_eq!(
        first_email(Directory::Users, |_| values.next().unwrap(), |_| true),
        Err("read")
    );
}

#[test]
fn exact_first_occurrence() {
    let mut seen = Emails::default();
    let mut inputs: Vec<Vec<u16>> = ["", "B", "b", " B", "B", "é", "e\u{301}", " "]
        .map(|s| s.encode_utf16().collect())
        .into();
    inputs.extend([vec![0xd800], vec![0xd801], vec![0xd800], vec![0xfffd]]);
    assert_eq!(
        inputs
            .into_iter()
            .map(|s| seen.include(s))
            .collect::<Vec<_>>(),
        [
            false, true, true, true, false, true, true, true, true, true, false, true
        ]
    );
}

#[test]
fn sync_preconditions() {
    assert_eq!(
        start_sync(false),
        Err("Plunk is not configured on the server.")
    );
    assert_eq!(start_sync(true), Ok("all"));
    assert_eq!(
        check_contacts(None),
        Err("Failed to fetch the contact list.")
    );
    assert_eq!(check_contacts(Some(0.0)), Err("No contacts to sync."));
    assert_eq!(check_contacts(Some(1.0)), Ok(()));
}

#[test]
fn completion_includes_all_failed() {
    for (synced, failed, label) in [
        (0, 3, "Plunk (0 synced, 3 failed)"),
        (2, 1, "Plunk (2 synced, 1 failed)"),
        (3, 0, "Plunk (3 synced, 0 failed)"),
    ] {
        let plan = complete("actor", synced, failed, |n| Ok::<_, ()>(n.to_string())).unwrap();
        assert_eq!(plan.action, "crm.contact_sync");
        assert_eq!(plan.actor, "actor");
        assert_eq!((plan.target_type, plan.target_id), ("system", "plunk"));
        assert_eq!(plan.label, label);
        assert_eq!(plan.path, "/crm");
        assert_eq!((plan.synced, plan.failed), (synced, failed));
    }
}
