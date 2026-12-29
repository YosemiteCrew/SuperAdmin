use serde_json::json;
use superadmin::consent::parse;

#[test]
fn each_identity_keeps_its_own_normalization_before_the_erasure_check() {
    for name in ["email", "userId", "consentId"] {
        let mut body = json!({
            "consentId":"sample", "source":"web",
            "decisions":[{"category":"analytics", "granted":true}]
        });
        for value in ["[erased]", " [erased]: ", "\u{feff}[erased]:prior"] {
            body[name] = json!(value);
            assert!(parse(&body, None).is_none(), "{name} {value}");
        }
        for value in [
            "[erased]more",
            "[erased]@example.invalid",
            "x[erased]:prior",
        ] {
            body[name] = json!(value);
            assert!(parse(&body, None).is_some(), "{name} {value}");
        }
        body[name] = json!(" [ErAsEd]:prior ");
        assert_eq!(parse(&body, None).is_none(), name == "email");
    }
}

#[test]
fn requires_explicit_source_and_decision_array() {
    for mut body in [
        json!({"decisions":[{"category":"analytics","granted":true}]}),
        json!({"source":false,"decisions":[{"category":"analytics","granted":true}]}),
        json!({"source":"web"}),
        json!({"source":"web","decisions":{"category":"analytics","granted":true}}),
    ] {
        body["consentId"] = json!("sample");
        assert!(parse(&body, None).is_none(), "{body}");
    }
}

#[test]
fn malformed_revocation_rejects_the_entire_batch() {
    for invalid in [
        json!({"category":42,"granted":false}),
        json!({"category":"analytics"}),
        json!({"category":"analytics","granted":"false"}),
    ] {
        let body = json!({
            "consentId": "sample",
            "source": "mobile",
            "decisions": [{"category": "analytics", "granted": true}, invalid]
        });
        assert!(parse(&body, None).is_none(), "{body}");
    }
}
