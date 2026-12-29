use superadmin::systemstatus::{
    Field::{self, *},
    Users, latest, report,
};

#[test]
fn query_selects_only_the_latest_timestamp() {
    assert_eq!(
        serde_json::to_value(latest()).unwrap(),
        serde_json::json!({"_max":{"createdAt":true}})
    );
}

fn get<'a>(row: &'a Field, key: &str) -> &'a Field {
    let Group(fields) = row else { panic!() };
    &fields.iter().find(|(name, _)| *name == key).unwrap().1
}

#[test]
fn healthy_report_preserves_order_and_defaults() {
    assert_eq!(
        report(Users::Available, true, true),
        Group(vec![
            (
                "supertokens",
                Group(vec![
                    ("status", Sample("status")),
                    ("latencyMs", Sample("latencyMs"))
                ])
            ),
            (
                "contactIntake",
                Group(vec![
                    ("keyConfigured", Sample("contactConfigured")),
                    ("newestSubmissionAt", Sample("newest"))
                ])
            ),
            (
                "consentIntake",
                Group(vec![("keyConfigured", Sample("consentConfigured"))])
            ),
            ("totalUsers", Sample("totalUsers")),
            ("adminCount", Sample("adminCount")),
            ("memory", Sample("memory")),
            ("uptimeSec", Sample("uptimeSec")),
            ("nodeVersion", Sample("nodeVersion")),
            ("env", Default("env", "development")),
            ("buildSha", Default("buildSha", "local")),
        ])
    );
}

#[test]
fn failed_count_distinguishes_errors_from_other_throws() {
    for (failure, message) in [
        (Users::Failed, Sample("message")),
        (Users::Unknown, Text("Unknown error")),
    ] {
        let row = report(failure, true, true);
        assert_eq!(get(get(&row, "supertokens"), "error"), &message);
        assert_eq!(get(&row, "totalUsers"), &Zero);
        assert_eq!(get(&row, "adminCount"), &Sample("adminCount"));
    }
}

#[test]
fn partial_failures_are_independent() {
    for (roles, intake) in [(true, false), (false, true), (false, false)] {
        let row = report(Users::Available, roles, intake);
        assert_eq!(get(&row, "totalUsers"), &Sample("totalUsers"));
        assert_eq!(
            get(&row, "adminCount"),
            &if roles { Sample("adminCount") } else { Zero }
        );
        let contact = get(&row, "contactIntake");
        assert_eq!(get(contact, "keyConfigured"), &Sample("contactConfigured"));
        assert_eq!(
            get(contact, "newestSubmissionAt"),
            &if intake {
                Sample("newest")
            } else {
                Text("unavailable")
            }
        );
    }
}
