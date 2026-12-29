use admin_server::{Database, rights::Unavailable};
use serde_json::{Value, json};

pub(super) const DATA: &str = r#"
    INSERT INTO "ContactLead"
        ("id", "email", "name", "company", "phone", "newsletterConsent", "consentAt",
         "consentSource", "createdAt", "updatedAt")
    VALUES
        ('three', 'sender-1@example.invalid', 'André', 'West', 'extension', true,
         timestamp '1969-12-31 23:59:59.999', 'web', timestamp '1970-01-01', now()),
        ('four', 'sender-2@example.invalid', NULL, NULL, NULL, false,
         NULL, NULL, timestamp '1970-01-01', now());
    INSERT INTO "ContactRequest"
        ("id", "leadId", "subject", "message", "sourceUrl", "status", "handledBy", "createdAt", "updatedAt")
    SELECT 'item-' || n, 'three', 'Details', 'Message ' || n, '/about',
           CASE n WHEN 501 THEN 'spam' ELSE 'unknown' END, 'operator',
           timestamp '1970-01-01' + n * interval '1 millisecond', now()
      FROM generate_series(1,501) AS items(n);
    UPDATE "ConsentSubject"
       SET "email" = 'sender-1@example.invalid',
           "createdAt" = timestamp '1970-01-01' + (right("id", 2)::integer * interval '1 millisecond')
     WHERE "id" IN ('row-23','row-24','row-25');
    UPDATE "ConsentEvent" SET "userAgent" = 'sample' WHERE "id" = 'event-1';
    INSERT INTO "ConsentSubject" ("id", "consentId", "email", "createdAt", "updatedAt")
    SELECT 'page-' || n, 'client-' || n, 'sender-3@example.invalid',
           timestamp '1970-01-01' + n * interval '1 millisecond', now()
      FROM generate_series(1,501) AS items(n);
"#;

fn check_contact(lead: &Value) {
    assert_eq!(lead.as_object().unwrap().len(), 10);
    assert_eq!(lead["id"], "three");
    assert_eq!(lead["email"], "sender-1@example.invalid");
    assert_eq!(lead["name"], "André");
    assert_eq!(lead["company"], "West");
    assert_eq!(lead["phone"], "extension");
    assert_eq!(lead["newsletterConsent"], true);
    assert_eq!(lead["consentAt"], "1969-12-31T23:59:59.999Z");
    assert_eq!(lead["consentSource"], "web");
    assert_eq!(lead["createdAt"], "1970-01-01T00:00:00.000Z");
    let requests = lead["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 500);
    assert_eq!(
        requests[0],
        json!({
            "id":"item-501", "subject":"Details", "message":"Message 501",
            "sourceUrl":"/about", "status":"spam", "createdAt":"1970-01-01T00:00:00.501Z"
        })
    );
    assert_eq!(requests[499]["id"], "item-2");
    assert_eq!(requests[499]["status"], "unknown");
}

fn check_consent(consent: &Value) {
    let browsers = consent.as_array().unwrap();
    assert_eq!(browsers.len(), 3);
    let linked = &browsers[0];
    assert_eq!(linked.as_object().unwrap().len(), 5);
    assert_eq!(linked["id"], "row-25");
    assert_eq!(linked["consentId"], "Public-25");
    assert_eq!(linked["userId"], "linked");
    assert_eq!(linked["createdAt"], "1970-01-01T00:00:00.025Z");
    let decisions = linked["events"].as_array().unwrap();
    assert_eq!(decisions.len(), 500);
    assert_eq!(
        decisions[0],
        json!({
            "category":"analytics", "granted":true, "source":"web", "policyVersion":"v2",
            "userAgent":"sample", "at":"1969-12-31T23:59:59.999Z"
        })
    );
    assert_eq!(
        decisions[499],
        json!({
            "category":"analytics", "granted":false, "source":"web", "policyVersion":null,
            "userAgent":null, "at":"1969-12-31T23:59:59.999Z"
        })
    );
    assert_eq!(browsers[1]["id"], "row-24");
    assert_eq!(browsers[1]["events"].as_array().unwrap().len(), 2);
    assert_eq!(browsers[1]["events"][0]["category"], "unknown");
    assert_eq!(browsers[1]["events"][1]["category"], "marketing");
    assert_eq!(
        browsers[2],
        json!({
            "id":"row-23", "consentId":"Public-23", "userId":null,
            "createdAt":"1970-01-01T00:00:00.023Z", "events":[]
        })
    );
}

async fn download(db: &Database, id: &str, kind: &str) -> Value {
    let recorded = id != "right-2";
    let exported = db
        .export_subject_data(
            async || Ok::<_, Unavailable>(format!("reader-{id}")),
            || Some(id.to_owned()),
            async |event| {
                assert_eq!(event.actor_id, format!("reader-{id}"));
                assert_eq!(event.action, "privacy.subject_export");
                assert_eq!(event.target_type, "data_request");
                assert_eq!(event.target_id, id);
                assert_eq!(event.target_label, kind);
                tokio::task::yield_now().await;
                Ok(recorded)
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exported.audit_recorded, recorded);
    assert!(exported.json.starts_with("{\n  \"exportedAt\": \""));
    serde_json::from_str(&exported.json).unwrap()
}

pub(crate) async fn check(db: &Database) {
    for id in ["missing", "sender-1@example.invalid"] {
        let absent = db
            .export_subject_data(
                async || Ok::<_, Unavailable>("reader".into()),
                || Some(id.to_owned()),
                async |_| panic!("unexpected event"),
            )
            .await
            .unwrap();
        assert!(absent.is_none());
    }
    let (report, other) = tokio::join!(
        download(db, "right-1", "access"),
        download(db, "right-2", "access"),
    );
    assert_eq!(report["subjectEmail"], "sender-1@example.invalid");
    check_contact(&report["lead"]);
    check_consent(&report["consent"]);
    assert_eq!(report["dataRequests"].as_array().unwrap().len(), 1);
    assert_eq!(report["dataRequests"][0]["id"], "right-1");
    assert!(report["dataRequests"][0].get("handledBy").is_none());

    assert_eq!(
        other["lead"],
        json!({
            "id":"four", "email":"sender-2@example.invalid", "name":null, "company":null, "phone":null,
            "newsletterConsent":false, "consentAt":null, "consentSource":null,
            "createdAt":"1970-01-01T00:00:00.000Z", "requests":[]
        })
    );
    assert_eq!(other["consent"], json!([]));
    assert_eq!(other["dataRequests"].as_array().unwrap().len(), 1);
    assert_eq!(other["dataRequests"][0]["id"], "right-2");

    let many = download(db, "right-3", "custom").await;
    assert_eq!(many["lead"], Value::Null);
    let records = many["consent"].as_array().unwrap();
    assert_eq!(records.len(), 500);
    assert_eq!(records[0]["id"], "page-501");
    assert_eq!(records[499]["id"], "page-2");
    assert!(records.iter().all(|record| record["events"] == json!([])));
}

pub(crate) async fn tied_requests(db: &Database) {
    let before = download(db, "tie-002", "access").await;
    let history = before["dataRequests"].as_array().unwrap();
    assert_eq!(history.len(), 500);
    assert_eq!(history[0]["id"], "a-newest");
    for (row, n) in history[1..].iter().zip((3..=501).rev()) {
        assert_eq!(row["id"], format!("tie-{n:03}"));
    }

    assert_eq!(
        db.update_data_request_status("tie-002", "rejected", "received", "first", 0)
            .await
            .unwrap(),
        admin_server::rights::Update::Applied
    );
    let after = download(db, "tie-002", "access").await;
    assert_eq!(after["dataRequests"], before["dataRequests"]);
}

pub(crate) async fn requests_only(db: &Database) {
    let report = download(db, "right-1", "access").await;
    let error = json!({"error":"This section could not be read at export time."});
    assert_eq!(report["consent"], error);
    assert_eq!(report["lead"], error);
    assert_eq!(report["dataRequests"].as_array().unwrap().len(), 1);
    assert_eq!(report["dataRequests"][0]["id"], "right-1");
}
