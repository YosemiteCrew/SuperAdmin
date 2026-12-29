use serde_json::{json, to_value};
use superadmin::ap;

const CACHE: &str = "public, max-age=86400, stale-while-revalidate=3600";

#[test]
fn selects_only_revoked_identifiers_newest_first() {
    assert_eq!(
        to_value(ap::revocations()).unwrap(),
        json!({
            "query": {
                "where": { "revokedAt": { "not": null } },
                "select": { "id": true },
                "orderBy": { "revokedAt": "desc" }
            },
            "headers": { "Cache-Control": CACHE }
        })
    );
}

#[test]
fn list_contains_only_table_fields_and_orders_by_issue_date() {
    assert_eq!(
        to_value(ap::listing()).unwrap(),
        json!({
            "select": {
                "id": true, "orgId": true, "instanceDomain": true, "tier": true,
                "issuedAt": true, "expiresAt": true, "revokedAt": true
            },
            "orderBy": { "issuedAt": "desc" }
        })
    );
}

#[test]
fn active_requires_a_future_expiry_and_no_revocation() {
    let mut counts = ap::Counts::default();
    assert_eq!((counts.active, counts.revoked), (0, 0));
    for expiry in [9.0, 10.0, f64::NAN] {
        counts.record(Some((expiry, 10.0)));
        assert_eq!((counts.active, counts.revoked), (0, 0));
    }
    counts.record(Some((11.0, 10.0)));
    counts.record(None);
    counts.record(Some((12.0, 11.0)));
    assert_eq!(
        to_value(counts).unwrap(),
        json!({"active": 2, "revoked": 1})
    );
}

#[test]
fn only_successful_key_discovery_is_cacheable() {
    assert_eq!(
        to_value(ap::signing_key(true)).unwrap(),
        json!({
            "action": "exportPublicKey", "headers": { "Cache-Control": CACHE }
        })
    );
    assert_eq!(
        to_value(ap::signing_key(false)).unwrap(),
        json!({
            "action": "unavailable", "status": 503, "error": "AP signing not configured"
        })
    );
}

#[test]
fn the_summary_reports_issued_active_and_revoked_before_the_table() {
    let labels = ap::SUMMARY_LABELS.map(serde_json::Value::from);
    let render =
        |tag, props: serde_json::Value, children| Ok::<_, ()>(json!([tag, props, children]));
    let page = ap::overview(
        12,
        ap::Counts {
            active: 3,
            revoked: 4,
        },
        labels,
        json!("instances"),
        render,
    )
    .unwrap();
    let header = &page[2][0];
    assert_eq!(header[0], "header");
    let heading = &header[2][0][2];
    assert_eq!(heading[0][0], "h1");
    assert_eq!(heading[0][1]["children"], "AP Federation");
    assert_eq!(heading[1][0], "p");
    let pills = header[2][1][2].as_array().unwrap();
    let expected = [
        ("Total issued", 12, "bg-[var(--pill-raised)]"),
        ("Active", 3, "bg-[var(--avatar-green-bg)]"),
        ("Revoked", 4, "bg-[var(--danger-bg)]"),
    ];
    assert_eq!(pills.len(), expected.len());
    for (pill, (label, count, tint)) in pills.iter().zip(expected) {
        assert_eq!(pill[0], "span");
        assert!(
            pill[1]["className"]
                .as_str()
                .unwrap()
                .split_ascii_whitespace()
                .any(|token| token == tint)
        );
        assert_eq!(pill[2][0], label);
        assert_eq!(pill[2][1][1]["children"], count);
    }
    assert_eq!(page[2][1], "instances");
}

#[test]
fn an_unavailable_element_stops_the_overview_at_that_element() {
    for failed in 1..=12 {
        let mut calls = 0;
        let result = ap::overview(0, ap::Counts::default(), [(); 3], (), |_, _, _| {
            calls += 1;
            if calls == failed { Err(failed) } else { Ok(()) }
        });
        assert_eq!(result, Err(failed));
        assert_eq!(calls, failed);
    }
}
