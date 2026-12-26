use serde_json::{Value, json};
use superadmin::webhookpath::allowed;

fn facts() -> Value {
    json!({
        "https": true, "host": "discord", "prefix": true,
        "hasPort": false, "hasUserinfo": false, "hasQuery": false, "hasFragment": false,
        "first": "decimal", "second": "word"
    })
}

#[test]
fn only_current_and_legacy_https_hosts() {
    for host in ["discord", "legacy", "other"] {
        for https in [false, true] {
            let mut v = facts();
            v["host"] = json!(host);
            v["https"] = json!(https);
            assert_eq!(allowed(v), https && host != "other");
        }
    }
}

#[test]
fn each_extra_component_disqualifies() {
    for key in ["hasPort", "hasUserinfo", "hasQuery", "hasFragment"] {
        let mut v = facts();
        v[key] = json!(true);
        assert!(!allowed(v));
    }
}

#[test]
fn exact_prefix_and_segment_classes() {
    let kinds = ["decimal", "word", "empty", "other"];
    for prefix in [true, false] {
        for first in kinds {
            for second in kinds {
                let mut v = facts();
                v["prefix"] = json!(prefix);
                v["first"] = json!(first);
                v["second"] = json!(second);
                assert_eq!(
                    allowed(v),
                    prefix && first == "decimal" && matches!(second, "decimal" | "word")
                );
            }
        }
    }
}

#[test]
fn malformed_facts_are_rejected() {
    let mut extra = facts();
    extra["unknown"] = json!(true);
    assert!(!allowed(extra));
    assert!(!allowed(json!([
        true, "discord", false, false, false, false, true, "decimal", "word"
    ])));
    for key in facts().as_object().unwrap().keys() {
        let mut v = facts();
        v.as_object_mut().unwrap().remove(key);
        assert!(!allowed(v.clone()));
        for bad in [
            json!(1),
            json!(null),
            json!("invalid"),
            json!({"discord":null}),
        ] {
            v[key] = bad;
            assert!(!allowed(v.clone()));
        }
    }
}
