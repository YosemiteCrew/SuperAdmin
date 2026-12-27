use serde::{Serialize, Serializer, ser::SerializeMap};
use std::io;
use superadmin::audit::labels::{ACTIONS, Severity, TARGETS};

mod labels;

#[derive(Serialize)]
struct Display {
    label: &'static str,
    severity: Severity,
}

struct Actions;

impl Serialize for Actions {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(ACTIONS.len()))?;
        for &(key, label, severity) in ACTIONS {
            map.serialize_entry(key, &Display { label, severity })?;
        }
        map.end()
    }
}

#[derive(Serialize)]
struct Words {
    info: &'static str,
    warning: &'static str,
    danger: &'static str,
}

#[derive(Serialize)]
struct Labels {
    severities: Words,
    actions: Actions,
    targets: labels::Ordered<&'static str>,
}

fn vocabulary() -> Labels {
    Labels {
        severities: Words {
            info: "Info",
            warning: "Warning",
            danger: "High risk",
        },
        actions: Actions,
        targets: labels::Ordered(TARGETS),
    }
}

fn main() -> io::Result<()> {
    labels::emit(&vocabulary())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use superadmin::audit::labels::action_label;

    #[test]
    fn native_action_labels_match_the_display_model() {
        let display: serde_json::Value =
            serde_json::from_str(include_str!("../app/features/audit/labels.json")).unwrap();
        let actions = display["actions"].as_object().unwrap();
        assert_eq!(actions.len(), 35);
        for (name, entry) in actions {
            let label = entry["label"].as_str().unwrap();
            assert_eq!(action_label(name), label, "{name}");
        }
    }

    #[test]
    fn unknown_actions_keep_their_original_text() {
        for name in [
            "future.event",
            "",
            " \t",
            " user.disable ",
            "USER.DISABLE",
            "更新.😀",
            "constructor",
            "toString",
            "hasOwnProperty",
            "__proto__",
        ] {
            assert_eq!(action_label(name), name);
        }
    }

    #[test]
    fn unique_actions_follow_the_action_union() {
        let types = include_str!("../app/features/audit/types.ts");
        let (_, union) = types.split_once("export type AuditAction =").unwrap();
        let (union, _) = union.split_once(';').unwrap();
        let expected: Vec<_> = union
            .split('|')
            .skip(1)
            .map(|s| s.trim().trim_matches('\''))
            .collect();
        let names: Vec<_> = ACTIONS.iter().map(|entry| entry.0).collect();
        assert_eq!(names.len(), 35);
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len());
        assert_eq!(names, expected);
    }

    #[test]
    fn all_severities_have_distinct_words() {
        let data: serde_json::Value = serde_json::to_value(vocabulary()).unwrap();
        let words = &data["severities"];
        assert_eq!(
            words,
            &serde_json::json!({"info":"Info","warning":"Warning","danger":"High risk"})
        );
        let mut used = HashSet::new();
        for item in data["actions"].as_object().unwrap().values() {
            assert!(!item["label"].as_str().unwrap().trim().is_empty());
            let level = item["severity"].as_str().unwrap();
            assert!(words.get(level).is_some());
            used.insert(level);
        }
        assert_eq!(used.len(), 3);
    }

    #[test]
    fn target_words_follow_the_validation_tuple() {
        let types = include_str!("../app/features/audit/types.ts");
        let (_, tuple) = types
            .split_once("export const AUDIT_TARGET_TYPES = [")
            .unwrap();
        let (tuple, _) = tuple.split_once("] as const").unwrap();
        let expected: Vec<_> = tuple
            .trim()
            .trim_end_matches(',')
            .split(',')
            .map(|key| key.trim().trim_matches('\''))
            .collect();
        let keys: Vec<_> = TARGETS.iter().map(|entry| entry.0).collect();
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len());
        assert_eq!(keys, expected);
        let words = serde_json::to_value(vocabulary()).unwrap();
        let actual: Vec<_> = keys
            .iter()
            .map(|&key| words["targets"][key].as_str().unwrap())
            .collect();
        assert_eq!(
            actual,
            [
                "User",
                "Business",
                "Invite",
                "System",
                "AP token",
                "Contact request",
                "Data request",
                "Social account"
            ]
        );
    }

    #[test]
    fn checked_in_labels_match_in_order() {
        assert_eq!(
            labels::projection(&vocabulary()).unwrap(),
            include_str!("../app/features/audit/labels.json")
        );
    }
}
