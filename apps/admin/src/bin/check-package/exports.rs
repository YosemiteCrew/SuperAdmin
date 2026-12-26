use serde_json::{Value, json};
use std::io;

// Each object contributes its ordered own keys followed by its values in depth-first order.
pub struct Check {
    label: &'static str,
    call: Value,
    expected: Value,
}

fn check(label: &'static str, call: Value, expected: Value) -> Check {
    Check {
        label,
        call,
        expected,
    }
}

fn invalid(label: &'static str, call: Value) -> Check {
    check(
        label,
        call,
        json!({"name":"RangeError","message":"Invalid time value"}),
    )
}

fn metadata() -> Check {
    const DEPTH: usize = 12_000;
    let leaf = json!({
        "approvedBy": {"id":"hidden"}, "createdBy": null, "nearByName":"keep",
        "rows":[{"By":false,"changedBy":"hidden","changedby":"keep"}, "text"]
    });
    let mut expected = vec![json!(["next"]); DEPTH];
    expected.extend([
        json!(["approvedBy", "createdBy", "nearByName", "rows"]),
        json!("super-admin"),
        Value::Null,
        json!("keep"),
        json!({"array":["0","1","length"]}),
        json!(["By", "changedBy", "changedby"]),
        json!("super-admin"),
        json!("super-admin"),
        json!("keep"),
        json!("text"),
        json!(2),
    ]);
    check(
        "nested actor metadata",
        json!([
            "reduceActorsToRole", {"$depth":DEPTH,"key":"next","leaf":leaf}, {"$spread":true}
        ]),
        Value::Array(expected),
    )
}

pub fn checks() -> Vec<Check> {
    let audit = json!({
        "id":"a","action":"update","at":1,"targetType":"entry",
        "targetLabel":"label","targetId":"hidden","actorEmail":"hidden","actorId":"hidden",
        "performedBy":"hidden","subjectLabel":"hidden"
    });
    let mut lead = json!({
        "id":"l","email":"a@example.test","name":"sample","company":"example","phone":null,
        "newsletterConsent":false,"consentSource":"web","createdAt":{"$date":1},"notes":"hidden",
        "requests":[{"id":"r","subject":"topic","message":"body","sourceUrl":"/sample",
            "status":"open","createdAt":{"$date":2},"handledBy":"hidden","notes":"hidden"}]
    });
    let mut consent = json!({
        "id":"c","consentId":"choice","userId":"u","createdAt":{"$date":1},"email":"hidden",
        "events":[{"category":"analytics","granted":false,"source":"form","policyVersion":"v1",
            "userAgent":"sample","createdAt":{"$date":2},"at":"hidden","ip":"hidden","seq":5}]
    });
    let mut request = json!({
        "id":"d","type":"access","status":"open","notes":"visible",
        "receivedAt":{"$date":1},"dueAt":{"$date":2},"handledBy":"hidden","email":"hidden"
    });
    let first = "1970-01-01T00:00:00.001Z";
    let second = "1970-01-01T00:00:00.002Z";
    let mut checks = vec![
        check(
            "audit as actor",
            json!(["projectAccountAudit", false, audit]),
            json!([
                ["id", "action", "at", "targetType"],
                "a",
                "update",
                first,
                "entry"
            ]),
        ),
        check(
            "audit as subject",
            json!(["projectAccountAudit", true, audit]),
            json!([
                [
                    "id",
                    "action",
                    "at",
                    "targetType",
                    "subjectLabel",
                    "performedBy"
                ],
                "a",
                "update",
                first,
                "entry",
                "label",
                "super-admin"
            ]),
        ),
        check(
            "audit without label",
            json!(["projectAccountAudit", true, {"id":"a","action":"update","at":1,"targetType":"entry"}]),
            json!([
                ["id","action","at","targetType","subjectLabel","performedBy"],
                "a","update",first,"entry",{"type":"undefined"},"super-admin"
            ]),
        ),
        metadata(),
        check(
            "consent events",
            json!(["projectSubjectConsent", consent]),
            json!([
                ["id","consentId","userId","createdAt","events"],"c","choice","u",first,
                {"array":["0","length"]},
                ["category","granted","source","policyVersion","userAgent","at"],
                "analytics",false,"form","v1","sample",second,1
            ]),
        ),
    ];
    for (date, iso) in [
        (Value::Null, Value::Null),
        (json!({"$date":3}), json!("1970-01-01T00:00:00.003Z")),
    ] {
        let mut row = lead.clone();
        row["consentAt"] = date.clone();
        checks.push(check(
            "lead requests",
            json!(["projectSubjectLead", row]),
            json!([
                ["id","email","name","company","phone","newsletterConsent","consentAt",
                 "consentSource","createdAt","requests"],
                "l","a@example.test","sample","example",null,false,iso,"web",first,
                {"array":["0","length"]},
                ["id","subject","message","sourceUrl","status","createdAt"],
                "r","topic","body","/sample","open",second,1
            ]),
        ));
        let mut row = request.clone();
        row["fulfilledAt"] = date;
        checks.push(check(
            "data request",
            json!(["projectSubjectRequest", row]),
            json!([
                [
                    "id",
                    "type",
                    "status",
                    "notes",
                    "receivedAt",
                    "dueAt",
                    "fulfilledAt"
                ],
                "d",
                "access",
                "open",
                "visible",
                first,
                second,
                iso
            ]),
        ));
    }
    let bad = json!({"$date":"invalid"});
    lead["consentAt"] = bad.clone();
    consent["events"][0]["createdAt"] = bad.clone();
    request["fulfilledAt"] = bad;
    checks.extend([
        invalid(
            "invalid audit time",
            json!(["projectAccountAudit",true,{"at":"invalid"}]),
        ),
        invalid("invalid consent time", json!(["projectSubjectLead", lead])),
        invalid(
            "invalid event time",
            json!(["projectSubjectConsent", consent]),
        ),
        invalid(
            "invalid fulfillment time",
            json!(["projectSubjectRequest", request]),
        ),
    ]);
    checks
}

pub fn calls(checks: &[Check]) -> serde_json::Result<String> {
    serde_json::to_string(&checks.iter().map(|c| &c.call).collect::<Vec<_>>())
}

pub fn verify(checks: &[Check], reports: &[Value]) -> io::Result<()> {
    if checks.len() != reports.len() {
        return Err(io::Error::other("Unexpected packaged export count"));
    }
    for (check, actual) in checks.iter().zip(reports) {
        if actual != &check.expected {
            return Err(io::Error::other(format!(
                "Unexpected packaged export: {}",
                check.label
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_or_extra_reports() {
        let checks = [check("sample", json!([]), json!([]))];
        assert!(verify(&checks, &[]).is_err());
        assert!(verify(&checks, &[json!([]), json!([])]).is_err());
    }

    #[test]
    fn compares_own_keys_in_order_and_distinguishes_null_from_missing() {
        let checks = [check("sample", json!([]), json!([["x", "y"], null, null]))];
        for report in [
            json!([["y", "x"], null, null]),
            json!([["x"], null]),
            json!([["x", "y", "z"], null, null, null]),
            json!([["x", "y"], null, {"type":"undefined"}]),
        ] {
            assert!(verify(&checks, &[report]).is_err());
        }
    }
}
