use serde::{Serialize, Serializer, ser::SerializeMap};
use std::io;

mod labels;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Info,
    Warning,
    Danger,
}

use Severity::{Danger, Info, Warning};

#[derive(Serialize)]
struct Display {
    label: &'static str,
    severity: Severity,
}

const ACTIONS: &[(&str, &str, Severity)] = &[
    ("user.delete", "Deleted user", Danger),
    ("user.disable", "Disabled account", Warning),
    ("user.enable", "Re-enabled account", Info),
    ("user.email_verify", "Marked email verified for", Info),
    (
        "user.email_unverify",
        "Marked email unverified for",
        Warning,
    ),
    ("user.email_change", "Changed own email to", Warning),
    ("user.mfa_reset", "Reset two-factor for", Warning),
    ("user.session_revoke", "Revoked a session for", Info),
    (
        "user.session_revoke_all",
        "Revoked all sessions for",
        Warning,
    ),
    ("role.grant", "Granted super-admin to", Warning),
    ("role.revoke", "Revoked super-admin from", Warning),
    ("org.verify", "Verified business", Info),
    ("org.suspend", "Suspended business", Warning),
    ("org.reactivate", "Reactivated business", Info),
    ("user.data_export", "Exported account data for", Warning),
    ("user.approve", "Approved account", Info),
    ("user.reject", "Rejected account", Warning),
    ("crm.contact_sync", "Synced contacts to", Info),
    ("ap_token.issue", "Issued AP license token for", Info),
    ("ap_token.revoke", "Revoked AP license token for", Warning),
    (
        "contact.status_change",
        "Changed contact request status to",
        Info,
    ),
    (
        "privacy.request_create",
        "Logged a data-subject request for",
        Info,
    ),
    (
        "privacy.request_update",
        "Updated a data-subject request to",
        Info,
    ),
    (
        "privacy.subject_export",
        "Exported the panel record for a data-subject request",
        Warning,
    ),
    (
        "privacy.subject_erase_authorize",
        "Authorized erasure for a data-subject request",
        Danger,
    ),
    (
        "privacy.subject_erase",
        "Erased the panel record for a data-subject request",
        Danger,
    ),
    ("invite.create", "Created invite for", Info),
    ("invite.use", "Accepted super-admin invite", Warning),
    ("invite.revoke", "Revoked invite for", Info),
    ("org.flag_on", "Enabled feature flag on", Info),
    ("org.flag_off", "Disabled feature flag on", Info),
    ("org.note_add", "Added internal note to", Info),
    ("social.connect", "Connected social account", Warning),
    ("social.disconnect", "Disconnected social account", Warning),
    ("social.post", "Published a post to", Warning),
];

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

const TARGETS: &[(&str, &str)] = &[
    ("user", "User"),
    ("organization", "Business"),
    ("invite", "Invite"),
    ("system", "System"),
    ("ap_token", "AP token"),
    ("contact_request", "Contact request"),
    ("data_request", "Data request"),
    ("social_account", "Social account"),
];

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
