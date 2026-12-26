use superadmin::subject::{Field, Projection};

fn columns(projection: Projection) -> Vec<String> {
    projection
        .fields()
        .iter()
        .map(|field| match field {
            Field::Value(key) => key.to_string(),
            Field::Date(source, target) => format!("{target}=iso({source})"),
            Field::NullableDate(key) => format!("{key}=iso?({key})"),
            Field::Rows(key, child) => format!("{key}=[{}]", columns(*child).join(",")),
        })
        .collect()
}

#[test]
fn lead_includes_submissions_without_handler_metadata() {
    assert_eq!(
        columns(Projection::Lead),
        [
            "id",
            "email",
            "name",
            "company",
            "phone",
            "newsletterConsent",
            "consentAt=iso?(consentAt)",
            "consentSource",
            "createdAt=iso(createdAt)",
            "requests=[id,subject,message,sourceUrl,status,createdAt=iso(createdAt)]",
        ]
    );
}

#[test]
fn consent_includes_event_user_agent_and_renames_event_time() {
    assert_eq!(
        columns(Projection::Consent),
        [
            "id",
            "consentId",
            "userId",
            "createdAt=iso(createdAt)",
            "events=[category,granted,source,policyVersion,userAgent,at=iso(createdAt)]",
        ]
    );
}

#[test]
fn prior_requests_keep_notes_and_nullable_fulfillment_without_handler_metadata() {
    assert_eq!(
        columns(Projection::DataRequest),
        [
            "id",
            "type",
            "status",
            "notes",
            "receivedAt=iso(receivedAt)",
            "dueAt=iso(dueAt)",
            "fulfilledAt=iso?(fulfilledAt)",
        ]
    );
}
