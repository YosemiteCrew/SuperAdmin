use serde_json::json;
use superadmin::consent::parse;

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
