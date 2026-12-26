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
