use serde_json::{Value, json};
use superadmin::{consent::parse, csv};

fn fixtures() -> Value {
    serde_json::from_str(include_str!("contracts.json")).unwrap()
}

#[test]
fn normalizes_identity_and_keeps_the_last_value_in_original_order() {
    let case = &fixtures()["consent"];
    let result = parse(&case["input"], case["agent"].as_str()).unwrap();
    assert_eq!(json!(result), case["expected"]);
}

#[test]
fn preserves_optional_fields_and_utf16_boundaries() {
    let mut body = json!({
        "consentId": "🐾".repeat(100),
        "source": "web",
        "decisions": [{"category": "analytics", "granted": false}],
    });
    let expected = body.clone();
    body["email"] = json!(["user@example.test"]);
    body["userId"] = json!(" ");
    body["policyVersion"] = json!("🐾".repeat(26));
    assert_eq!(json!(parse(&body, Some(&"x".repeat(501)))), expected);
    body["consentId"] = json!("🐾".repeat(101));
    assert!(parse(&body, None).is_none());
    body["consentId"] = json!("\u{85}value\u{85}");
    assert_eq!(parse(&body, None).unwrap().consent_id, "\u{85}value\u{85}");
}

#[test]
fn rejects_reserved_identifiers_and_malformed_decisions() {
    for (field, invalid) in [
        ("consentId", json!(" [erased] ")),
        ("email", json!("[ERASED]:id")),
        ("userId", json!("[erased]:id")),
        ("consentId", json!({"value": "id"})),
        ("source", json!("desktop")),
        ("decisions", json!([])),
        ("decisions", json!([null])),
        ("decisions", json!([{"category":"ads","granted":true}])),
        ("decisions", json!([{"category":"analytics","granted":1}])),
        (
            "decisions",
            json!(vec![json!({"category":"marketing","granted":true}); 9]),
        ),
    ] {
        let mut input = fixtures()["consent"]["input"].take();
        input[field] = invalid;
        assert!(parse(&input, None).is_none(), "{field} was accepted");
    }
}

fn rows<const N: usize>(case: &Value) -> impl Iterator<Item = [&str; N]> {
    case["rows"].as_array().unwrap().iter().map(|row| {
        assert_eq!(row.as_array().unwrap().len(), N);
        std::array::from_fn(|i| row[i].as_str().unwrap())
    })
}

#[test]
fn exports_both_download_formats_byte_for_byte() {
    let data = fixtures();
    let users = &data["users"];
    let audit = &data["audit"];
    assert_eq!(csv::users(rows(users)), users["expected"].as_str().unwrap());
    assert_eq!(csv::audit(rows(audit)), audit["expected"].as_str().unwrap());
}

#[test]
fn keeps_headers_for_empty_downloads_and_preserves_every_trigger() {
    let header = "Email,Login methods,Tenants,Joined,User ID";
    assert_eq!(csv::users([]), header);
    for prefix in ["=", "+", "-", "@", "\t", "\r"] {
        let value = format!("{prefix}data");
        assert_eq!(
            csv::users([[value.as_str(), "", "", "", ""]]),
            format!("{header}\n'{value},,,,")
        );
    }
}
