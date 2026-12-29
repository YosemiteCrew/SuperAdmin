use serde_json::{Value, json};
use superadmin::contact::{filled_website, parse};

fn form() -> Value {
    json!({
        "email": " Contact@Example.Test ",
        "message": " Hello ",
        "type": "DSAR",
        "fullName": " Example ",
        "newsletterConsent": true,
        "sourceRequestId": " request-1 "
    })
}

#[test]
fn displays_the_subject_for_each_form_category() {
    for (kind, label) in [
        ("GENERAL_ENQUIRY", "General Enquiry"),
        ("FEATURE_REQUEST", "Feature Request"),
        ("DSAR", "Data Subject Access Request"),
        ("COMPLAINT", "Complaint"),
    ] {
        let mut body = form();
        body["type"] = json!(kind);
        assert_eq!(json!(parse(&body).unwrap())["subject"], label);
    }
    let mut body = form();
    body["type"] = json!("unknown");
    assert!(json!(parse(&body).unwrap()).get("subject").is_none());
}

#[test]
fn accepts_both_field_names_with_explicit_values_first() {
    let mut body = form();
    let mut expected = json!({
        "email": "contact@example.test", "message": "Hello", "name": "Example",
        "subject": "Data Subject Access Request", "newsletterConsent": true,
        "sourceRequestId": "request-1"
    });
    assert_eq!(json!(parse(&body)), expected);
    body["name"] = json!(" First ");
    body["subject"] = json!("Follow up");
    body["newsletterConsent"] = json!("true");
    expected["name"] = json!("First");
    expected["subject"] = json!("Follow up");
    expected["newsletterConsent"] = json!(false);
    assert_eq!(json!(parse(&body)), expected);
}

#[test]
fn optional_fields_can_be_omitted_but_a_provided_request_id_must_be_valid() {
    let mut body = form();
    body["phone"] = json!("🐾".repeat(26));
    body["sourceRequestId"] = Value::Null;
    let fields = json!(parse(&body).unwrap());
    assert!(fields.get("phone").is_none());
    assert!(fields.get("sourceRequestId").is_none());
    for id in [json!(" "), json!({"equals":"id"}), json!("🐾".repeat(51))] {
        body["sourceRequestId"] = id;
        assert!(parse(&body).is_none());
    }
    body["sourceRequestId"] = json!("🐾".repeat(50));
    assert!(parse(&body).is_some());
}

#[test]
fn preserves_the_address_and_message_boundaries() {
    let mut body = form();
    for invalid in [
        "missing",
        "a@b",
        "a@.com",
        "a@b.",
        "@b.c",
        "a@@b.c",
        "a\u{feff}b@c.d",
    ] {
        body["email"] = json!(invalid);
        assert!(parse(&body).is_none());
    }
    body["email"] = json!(format!("{}@b.c", "x".repeat(251)));
    assert!(parse(&body).is_none());
    body["email"] = json!(format!("{}@b.c", "x".repeat(250)));
    body["message"] = json!("🐾".repeat(2500));
    assert!(parse(&body).is_some());
    body["message"] = json!("🐾".repeat(2501));
    assert!(parse(&body).is_none());
}

#[test]
fn distinguishes_an_empty_website_from_supplied_text() {
    assert!(!filled_website(None));
    assert!(!filled_website(Some(" \u{feff} ")));
    assert!(filled_website(Some(" x ")));
}

#[test]
fn missing_or_non_string_email_cannot_be_replaced_by_a_name() {
    let mut body = json!({"message":"Hello", "name":"a@example.test"});
    assert!(parse(&body).is_none());
    body["email"] = json!(["a@example.test"]);
    assert!(parse(&body).is_none());
}

#[test]
fn missing_or_non_string_type_leaves_subject_unset() {
    let mut body = json!({"email":"a@example.test","message":"Hello"});
    assert!(json!(parse(&body).unwrap()).get("subject").is_none());
    body["type"] = json!(false);
    assert!(json!(parse(&body).unwrap()).get("subject").is_none());
    body["subject"] = json!(" Follow up ");
    assert_eq!(json!(parse(&body).unwrap())["subject"], "Follow up");
}
