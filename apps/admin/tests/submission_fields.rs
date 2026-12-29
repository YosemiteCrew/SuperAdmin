use serde_json::{Value, json};
use superadmin::{consent, contact};

fn consent_form() -> Value {
    json!({
        "consentId":"device", "source":"web",
        "decisions":[{"category":"analytics","granted":true}]
    })
}

fn contact_form() -> Value {
    json!({"email":"box@example.test","message":"text"})
}

#[test]
fn required_fields_reject_non_strings_and_optional_fields_disappear() {
    for value in [
        json!({"not":"x"}),
        json!({"equals":"x"}),
        json!({"startsWith":""}),
        json!({"contains":"@"}),
        json!({"$ne":5}),
        json!({"a":{"b":"c"}}),
        json!(["box@example.test"]),
        json!(5),
        json!(false),
        Value::Null,
    ] {
        let mut consent = consent_form();
        consent["consentId"] = value.clone();
        assert!(
            consent::parse(&consent, None).is_none(),
            "consentId: {value}"
        );
        for key in ["email", "userId", "policyVersion"] {
            let mut body = consent_form();
            body[key] = value.clone();
            assert_eq!(
                json!(consent::parse(&body, None)),
                consent_form(),
                "{key}: {value}"
            );
        }
        for key in ["email", "message", "sourceRequestId"] {
            if key == "sourceRequestId" && value.is_null() {
                continue;
            }
            let mut body = contact_form();
            body[key] = value.clone();
            assert!(contact::parse(&body).is_none(), "{key}: {value}");
        }
        for key in [
            "name",
            "fullName",
            "company",
            "phone",
            "type",
            "subject",
            "sourceUrl",
            "newsletterConsent",
        ] {
            let mut body = contact_form();
            body[key] = value.clone();
            assert_eq!(
                json!(contact::parse(&body)),
                json!({
                    "email":"box@example.test","message":"text","newsletterConsent":false
                }),
                "{key}: {value}"
            );
        }
    }
}

#[test]
fn reserved_identity_matches_only_the_marker_or_its_namespace() {
    for key in ["consentId", "email", "userId"] {
        for marker in ["[erased]", "[erased]:", "[erased]:row"] {
            let mut body = consent_form();
            body[key] = json!(format!(" {marker} "));
            assert!(consent::parse(&body, None).is_none(), "{key}: {marker}");
        }
    }
    for id in [
        "device-[erased]-9",
        "device-[erased]",
        "[erasedish]",
        "[erased]x",
        "device",
    ] {
        let mut body = consent_form();
        body["consentId"] = json!(id);
        assert_eq!(json!(consent::parse(&body, None)), body, "{id}");
    }
}

#[test]
fn consent_requires_exact_source_and_decisions_before_deduplication() {
    for key in ["consentId", "source", "decisions"] {
        let mut body = consent_form();
        body.as_object_mut().unwrap().remove(key);
        assert!(consent::parse(&body, None).is_none(), "missing {key}");
    }
    for (key, value) in [
        ("consentId", json!(" \t")),
        ("source", json!(" web ")),
        ("source", json!("Mobile")),
        ("decisions", json!("analytics")),
        (
            "decisions",
            json!([{"category":{"not":"x"},"granted":true}]),
        ),
        (
            "decisions",
            json!([{"category":"analytics","granted":"yes"}]),
        ),
    ] {
        let mut body = consent_form();
        body[key] = value;
        assert!(
            consent::parse(&body, None).is_none(),
            "{key}: {}",
            body[key]
        );
    }
    let mut body = consent_form();
    body["source"] = json!("mobile");
    let mut items = vec![json!({"category":"marketing","granted":false}); 8];
    items[1] = json!({"category":"analytics","granted":false});
    items[2] = items[1].clone();
    items[1]["granted"] = json!(true);
    items[7]["granted"] = json!(true);
    body["decisions"] = json!(items);
    assert_eq!(
        json!(consent::parse(&body, None)),
        json!({
            "consentId":"device","source":"mobile",
            "decisions":[{"category":"marketing","granted":true},{"category":"analytics","granted":false}]
        })
    );
    body["decisions"][3]["granted"] = Value::Null;
    assert!(
        consent::parse(&body, None).is_none(),
        "invalid intermediate duplicate"
    );
}

#[test]
fn consent_normalizes_and_omits_each_oversized_field() {
    let mut body = consent_form();
    body["consentId"] = json!(" Device ");
    body["email"] = json!(" BOX@Example.Test ");
    body["userId"] = json!(" User ");
    body["policyVersion"] = json!(" v3 ");
    assert_eq!(
        json!(consent::parse(&body, Some(" Agent "))),
        json!({
            "consentId":"Device","email":"box@example.test","userId":"User","source":"web",
            "userAgent":"Agent","policyVersion":"v3","decisions":[{"category":"analytics","granted":true}]
        })
    );
    for (key, max) in [
        ("userId", 200),
        ("email", 254),
        ("policyVersion", 50),
        ("userAgent", 500),
    ] {
        let exact = "😀".repeat(max / 2);
        for suffix in ["", "x"] {
            let mut input = consent_form();
            let text = format!(" {exact}{suffix} ");
            let mut expected = input.clone();
            if suffix.is_empty() {
                expected[key] = json!(exact);
            }
            let agent = if key == "userAgent" {
                Some(text.as_str())
            } else {
                input[key] = json!(text);
                None
            };
            assert_eq!(
                json!(consent::parse(&input, agent)),
                expected,
                "{key} +{}",
                suffix.len()
            );
        }
    }
}

#[test]
fn contact_requires_an_address_and_nonblank_message() {
    for key in ["email", "message"] {
        let mut body = contact_form();
        body.as_object_mut().unwrap().remove(key);
        assert!(contact::parse(&body).is_none(), "missing {key}");
    }
    for email in [
        "[erased]",
        "[erased]:row",
        "box.test",
        "x@",
        "x@y@z.test",
        "a b@c.test",
        "a\tb@c.test",
    ] {
        let mut body = contact_form();
        body["email"] = json!(email);
        assert!(contact::parse(&body).is_none(), "{email:?}");
    }
    let mut body = contact_form();
    body["email"] = json!(format!("{}@a.b", "İ".repeat(126)));
    assert!(contact::parse(&body).is_none(), "lowercase expansion");
    for message in [" \u{3000}".to_owned(), "x".repeat(5001)] {
        let mut body = contact_form();
        body["message"] = json!(message);
        assert!(
            contact::parse(&body).is_none(),
            "message length {}",
            message.len()
        );
    }
}

#[test]
fn contact_preserves_field_placement_and_strict_opt_in() {
    let mut body = json!({
        "email":" BOX@Example.Test ","message":" text ","fullName":" Alias ","name":" ",
        "company":" Co ","phone":" ext ","subject":" ","type":"GENERAL_ENQUIRY",
        "sourceUrl":" /form ","newsletterConsent":true
    });
    assert_eq!(
        json!(contact::parse(&body)),
        json!({
            "email":"box@example.test","message":"text","name":"Alias","company":"Co","phone":"ext",
            "subject":"General Enquiry","sourceUrl":"/form","newsletterConsent":true
        })
    );
    body["type"] = json!("__proto__");
    body["newsletterConsent"] = json!("yes");
    let fields = json!(contact::parse(&body).unwrap());
    assert!(fields.get("subject").is_none());
    assert_eq!(fields["newsletterConsent"], false);
    for (key, max) in [
        ("name", 200),
        ("fullName", 200),
        ("company", 200),
        ("phone", 50),
        ("subject", 300),
        ("sourceUrl", 500),
    ] {
        let exact = "😀".repeat(max / 2);
        let output = if key == "fullName" { "name" } else { key };
        for (value, keep) in [
            (format!(" {exact} "), true),
            (format!("{exact}x"), false),
            (" ".into(), false),
        ] {
            let mut input = contact_form();
            input[key] = json!(value);
            let fields = json!(contact::parse(&input).unwrap());
            assert_eq!(
                fields.get(output),
                keep.then_some(&json!(exact)),
                "{key} length {}",
                value.len()
            );
        }
    }
}

#[test]
fn website_uses_javascript_whitespace() {
    for (text, filled) in [
        ("", false),
        ("\u{a0}\t\u{3000}", false),
        ("\u{85}", true),
        (" 😀 ", true),
    ] {
        assert_eq!(contact::filled_website(Some(text)), filled, "{text:?}");
    }
}
