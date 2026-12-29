use superadmin::businesses::{Operation, Response, load_message};

#[test]
fn list_copies_options_without_encoding_an_id() {
    let request = Operation::List
        .request::<()>(|| panic!("unexpected id"))
        .unwrap();
    assert_eq!(request.path, "/v1/super-admin/businesses");
    assert!(request.copy_config);
    assert_eq!(request.response, Response::Collection("businesses"));
}

#[test]
fn scoped_requests_encode_once_and_keep_their_response_contract() {
    for (op, suffix, response) in [
        (Operation::Detail, "", Response::Record("business")),
        (
            Operation::Members,
            "/members",
            Response::Collection("members"),
        ),
        (Operation::Update, "", Response::Ignore),
    ] {
        let mut calls = 0;
        let request = op
            .request::<()>(|| {
                calls += 1;
                Ok("a%2Fb%20%F0%9F%98%80".into())
            })
            .unwrap();
        assert_eq!(calls, 1);
        assert!(!request.copy_config);
        assert_eq!(
            request.path,
            format!("/v1/super-admin/businesses/a%2Fb%20%F0%9F%98%80{suffix}")
        );
        assert_eq!(request.response, response);
        assert_eq!(
            op.request(|| Err("URI malformed")).err(),
            Some("URI malformed")
        );
    }
}

#[test]
fn load_errors_identify_the_selected_backend_and_preserve_detail() {
    for (production, variable) in [
        (true, "NEXT_PUBLIC_API_URL"),
        (false, "NEXT_PUBLIC_DEV_API_URL"),
    ] {
        assert_eq!(
            load_message(None, production, None, str::to_owned).concat(),
            format!(
                "Couldn't reach the platform backend at (empty {variable})/v1/super-admin/businesses."
            )
        );
    }
    assert_eq!(
        load_message(
            Some("例/".to_owned()),
            false,
            Some("Δ 🔍".to_owned()),
            str::to_owned
        )
        .concat(),
        "Couldn't reach the platform backend at 例//v1/super-admin/businesses. Error: Δ 🔍"
    );
}

#[test]
fn empty_ids_keep_the_path_segment_for_each_scoped_request() {
    for (operation, expected) in [
        (Operation::Detail, "/v1/super-admin/businesses/"),
        (Operation::Members, "/v1/super-admin/businesses//members"),
        (Operation::Update, "/v1/super-admin/businesses/"),
    ] {
        let request = operation.request::<()>(|| Ok(String::new())).unwrap();
        assert_eq!(request.path, expected);
    }
}

#[test]
fn load_message_keeps_unpaired_utf16_units_and_whitespace() {
    let units = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    let base = vec![0xd800, 32];
    let detail = vec![32, 0xdc00];
    let expected = [
        units("Couldn't reach the platform backend at "),
        base.clone(),
        units("/v1/super-admin/businesses. Error: "),
        detail.clone(),
    ]
    .concat();
    let parts = load_message(Some(base), true, Some(detail), units);
    assert_eq!(parts.concat(), expected);
}

#[test]
fn malformed_id_only_blocks_scoped_operations_and_retry_uses_fresh_encoding() {
    for op in [
        Operation::List,
        Operation::Members,
        Operation::Detail,
        Operation::Update,
    ] {
        for encoding in [Err("bad surrogate"), Ok("%25%2F")] {
            let mut called = false;
            let result = op.request(|| {
                called = true;
                encoding.map(str::to_owned)
            });
            assert_eq!(called, op != Operation::List);
            if op == Operation::List {
                assert_eq!(result.unwrap().path, "/v1/super-admin/businesses");
            } else if let Err(error) = encoding {
                assert_eq!(result.err(), Some(error));
            } else {
                let suffix = if op == Operation::Members {
                    "/members"
                } else {
                    ""
                };
                assert_eq!(
                    result.unwrap().path,
                    format!("/v1/super-admin/businesses/%25%2F{suffix}")
                );
            }
        }
    }
}
