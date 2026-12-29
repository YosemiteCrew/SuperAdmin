use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Danger,
}

use Severity::{Danger, Info, Warning};

pub const ACTIONS: &[(&str, &str, Severity)] = &[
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

pub const TARGETS: &[(&str, &str)] = &[
    ("user", "User"),
    ("organization", "Business"),
    ("invite", "Invite"),
    ("system", "System"),
    ("ap_token", "AP token"),
    ("contact_request", "Contact request"),
    ("data_request", "Data request"),
    ("social_account", "Social account"),
];

pub fn action_label(action: &str) -> &str {
    ACTIONS
        .iter()
        .find_map(|&(key, label, _)| (key == action).then_some(label))
        .unwrap_or(action)
}
