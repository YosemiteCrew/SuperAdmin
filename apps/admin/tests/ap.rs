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
