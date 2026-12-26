use superadmin::notifications::{Embed, Field, account, bulk, campaign};

const NOW: &str = "2026-04-03T02:01:00.123Z";

#[test]
fn account_decisions_keep_email_and_actor_in_order() {
    for (outcome, title, color) in [
        ("approved", "Account approved", 0x10b981),
        ("rejected", "Account rejected", 0xef4444),
    ] {
        assert_eq!(
            account(outcome, "a@example.invalid", "by@example.invalid", NOW),
            Embed {
                title,
                color,
                fields: [
                    Field {
                        name: "Account",
                        value: "a@example.invalid",
                        inline: true
                    },
                    Field {
                        name: "By",
                        value: "by@example.invalid",
                        inline: true
                    },
                ],
                timestamp: NOW,
            }
        );
    }
}

#[test]
fn bulk_decisions_keep_plural_labels_and_formatted_count() {
    for (outcome, title, color) in [
        ("approved", "Accounts approved", 0x10b981),
        ("rejected", "Accounts rejected", 0xef4444),
    ] {
        assert_eq!(
            bulk(outcome, "1e+21", "actor", NOW),
            Embed {
                title,
                color,
                fields: [
                    Field {
                        name: "Accounts",
                        value: "1e+21",
                        inline: true
                    },
                    Field {
                        name: "By",
                        value: "actor",
                        inline: true
                    },
                ],
                timestamp: NOW,
            }
        );
    }
}

#[test]
fn campaign_preserves_utf16_and_only_subject_is_full_width() {
    let subject: &[u16] = &[0xd800, 0, 0xd83d, 0xde00, 0xdc00];
    let count = "NaN".encode_utf16().collect::<Vec<_>>();
    let sender = "sender".encode_utf16().collect::<Vec<_>>();
    let timestamp = NOW.encode_utf16().collect::<Vec<_>>();
    assert_eq!(
        campaign(subject, &count, &sender, &timestamp),
        Embed {
            title: "Campaign sent",
            color: 0x10b981,
            fields: [
                Field {
                    name: "Subject",
                    value: subject,
                    inline: false
                },
                Field {
                    name: "Recipients",
                    value: &count,
                    inline: true
                },
                Field {
                    name: "Sent by",
                    value: &sender,
                    inline: true
                },
            ],
            timestamp: &timestamp,
        }
    );
}
