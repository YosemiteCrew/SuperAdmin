use serde_json::json;
use superadmin::licenseactions::{Completion, lifetime, revocation, validate};

#[test]
fn validation_priority_and_tiers() {
    assert_eq!(validate(0, "", ""), Err("orgId is required"));
    assert_eq!(
        validate(1, "", ""),
        Err("instanceDomain must be a valid hostname (no scheme, no path)")
    );
    for tier in ["", "Free", "pro ", "ENTERPRISE", "ｐｒｏ"] {
        assert_eq!(
            validate(1, "A", tier),
            Err("tier must be one of: free, pro, enterprise")
        );
    }
    for tier in ["free", "pro", "enterprise"] {
        assert!(validate(1, "A-9.z", tier).is_ok());
    }
}

#[test]
fn ascii_labels_and_total_length() {
    let label = "a".repeat(63);
    let max = format!("{label}.{label}.{label}.{}", "1".repeat(61));
    for host in ["0", "a--b", &label, &max] {
        assert!(validate(1, host, "free").is_ok());
    }
    for host in [
        "-a",
        "a-",
        ".a",
        "a.",
        "a..b",
        "a:b",
        "a/b",
        "a_b",
        "é",
        "a\n",
        "a\0",
        "K",
        &format!("{label}a"),
        &format!("{max}1"),
    ] {
        assert!(validate(1, host, "free").is_err());
    }
}

#[test]
fn floors_before_expiry() {
    for (ms, issued) in [(-1., -1.), (0., 0.), (999., 0.), (1000., 1.), (1999., 1.)] {
        let time = lifetime(ms, 17.);
        assert_eq!(time.issued, issued);
        assert_eq!(time.expires, issued + 17.);
    }
}

#[test]
fn revoke_only_active_exact_ids() {
    for id in ["", " x", "x\n", "é", "K", "x.y", "_", &"A".repeat(65)] {
        assert!(revocation(id.into()).is_none());
    }
    for id in ["-", "1", "Ab-9", &"A".repeat(64)] {
        assert_eq!(
            serde_json::to_value(revocation(id.into())).unwrap(),
            json!({"id":id,"revokedAt":null})
        );
    }
}

#[test]
fn only_completed_changes_refresh() {
    assert_eq!(Completion::revoked(false), None);
    for (plan, action) in [
        (Completion::issued(), "ap_token.issue"),
        (Completion::revoked(true).unwrap(), "ap_token.revoke"),
    ] {
        assert_eq!(
            serde_json::to_value(plan).unwrap(),
            json!({"action":action,"targetType":"ap_token","path":"/ap"})
        );
    }
}
