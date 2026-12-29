#![cfg(target_os = "linux")]

mod storage;
use admin_server::{
    Database, Probe, Revocations,
    campaigns::{Audience, Campaign, Delivery, HistoryError},
    invitations::{Invitation, Store, StoreError},
};
use storage::{Setup, in_cluster};
use uuid::Uuid;

#[test]
fn the_service_reads_only_revoked_ids_in_order_over_verified_tls() {
    storage::check_service();
}

#[test]
fn incomplete_records_never_become_saved_results() {
    storage::check_records("incomplete_records_never_become_saved_results");
}

fn legacy(index: usize) -> Invitation {
    Invitation {
        id: format!("entry-{index:03}"),
        token: format!("example-{index}"),
        email: format!("guest{index}@example.invalid"),
        created_by: "inviter".into(),
        created_by_email: "inviter@example.invalid".into(),
        created_at: 5_000,
        expires_at: 7_000,
        used_at: None,
        used_by: None,
        used_by_email: None,
        revoked_at: None,
        revoked_by: None,
    }
}

async fn failed_import(db: &Database) {
    let result = db
        .invitations(|_, _| async { Err(StoreError::Unavailable) })
        .await;
    assert!(matches!(result, Err(StoreError::Unavailable)));
    let mut rejected = legacy(200);
    rejected.email.clear();
    let result = db
        .invitations(|_, _| async move { Ok(vec![legacy(199), rejected]) })
        .await;
    assert!(matches!(result, Err(StoreError::Unavailable)));
    for invalid in [
        Invitation {
            created_at: i64::MIN,
            ..legacy(200)
        },
        Invitation {
            expires_at: i64::MAX,
            ..legacy(200)
        },
        Invitation {
            used_at: Some(i64::MAX),
            ..legacy(200)
        },
        Invitation {
            revoked_at: Some(i64::MIN),
            ..legacy(200)
        },
    ] {
        let result = db
            .invitations(|_, _| async move { Ok(vec![legacy(199), invalid]) })
            .await;
        assert!(matches!(result, Err(StoreError::InvalidRecord)));
    }
}

async fn import_history(db: &Database) -> Store<'_> {
    let store = db
        .invitations(|source, key| async move {
            assert_eq!((source, key), ("superadmin:invites", "invites"));
            let mut entries: Vec<_> = (0..53).map(legacy).collect();
            entries[51].used_by_email = Some(String::new());
            entries[51].used_at = Some(0);
            entries[51].used_by = Some("previous".into());
            entries[50].revoked_at = Some(-1);
            entries[50].revoked_by = Some("staff".into());
            let mut same_id = legacy(52);
            same_id.token = "different".into();
            let mut same_token = legacy(90);
            same_token.token = entries[52].token.clone();
            entries.extend([same_id, same_token]);
            Ok(entries)
        })
        .await
        .unwrap();
    let recent = store.recent().await.unwrap();
    assert_eq!(recent.len(), 50);
    assert_eq!(recent.first().unwrap().id, "entry-052");
    assert_eq!(recent.last().unwrap().id, "entry-003");
    assert!(store.find("different").await.unwrap().is_none());
    assert!(store.find("example-199").await.unwrap().is_none());
    assert!(store.find("example-0").await.unwrap().is_some());
    let first = store.find("example-52").await.unwrap().unwrap();
    assert_eq!(
        (first.id.as_str(), first.email.as_str()),
        ("entry-052", "guest52@example.invalid")
    );
    assert_eq!(
        (first.created_by.as_str(), first.created_by_email.as_str()),
        ("inviter", "inviter@example.invalid")
    );
    assert_eq!((first.created_at, first.expires_at), (5000, 7000));
    assert_eq!(recent[1].used_at, Some(0));
    assert_eq!(recent[1].used_by.as_deref(), Some("previous"));
    assert_eq!(recent[1].used_by_email, None);
    assert_eq!(recent[2].revoked_at, Some(-1));
    assert_eq!(recent[2].revoked_by.as_deref(), Some("staff"));
    assert!(
        !store
            .claim(&first.token, "later", "later@example.invalid")
            .await
            .unwrap()
    );
    assert!(!store.revoke(&first.id, "later").await.unwrap());
    db.invitations(|_, _| async { panic!("import ran twice") })
        .await
        .unwrap()
}

async fn fresh_links(store: &Store<'_>) -> (Invitation, Invitation) {
    let rejected = store
        .create("", "author", "one-author@example.invalid")
        .await;
    assert!(matches!(rejected, Err(StoreError::Unavailable)));
    assert!(store.find("example-0").await.unwrap().is_some());

    let (a, b) = tokio::join!(
        store.create(
            "one@example.invalid",
            "author",
            "one-author@example.invalid"
        ),
        store.create("two@example.invalid", "owner", "two-owner@example.invalid"),
    );
    let (one, two) = (a.unwrap(), b.unwrap());
    assert_ne!(one.id, two.id);
    assert_eq!(
        store.revoke(&one.id, "").await,
        Err(StoreError::Unconfirmed)
    );
    let pending = store.find(&one.token).await.unwrap().unwrap();
    assert!(pending.revoked_at.is_none() && pending.revoked_by.is_none());
    assert!(one.token != two.token && one.token != one.id && two.token != two.id);
    for link in [&one, &two] {
        assert_eq!(link.expires_at - link.created_at, 86_400_000);
        assert!(link.used_at.is_none() && link.revoked_at.is_none());
        assert_eq!(store.find(&link.token).await.unwrap().unwrap().id, link.id);
    }
    assert_eq!(one.email, "one@example.invalid");
    assert_eq!(two.created_by, "owner");
    assert_eq!(two.created_by_email, "two-owner@example.invalid");
    assert_eq!(store.recent().await.unwrap().len(), 50);
    for index in 0..5 {
        assert!(store.find(&legacy(index).token).await.unwrap().is_none());
    }
    assert!(store.find("example-5").await.unwrap().is_some());
    (one, two)
}

async fn competing_claims(store: &Store<'_>, link: &Invitation) {
    let (a, b) = tokio::join!(
        store.claim(&link.token, "one", "one@example.invalid"),
        store.claim(&link.token, "two", "two@example.invalid"),
    );
    let (winner, other) = match (a.unwrap(), b.unwrap()) {
        (true, false) => ("one", "two"),
        (false, true) => ("two", "one"),
        _ => panic!("expected exactly one claimant"),
    };
    let saved = store.find(&link.token).await.unwrap().unwrap();
    assert!(saved.used_at.is_some());
    assert_eq!(saved.used_by.as_deref(), Some(winner));
    assert_eq!(
        saved.used_by_email,
        Some(format!("{winner}@example.invalid"))
    );
    assert!(!store.revoke(&link.id, "author").await.unwrap());
    assert!(!store.release(&link.token, other).await.unwrap());
    assert!(store.release(&link.token, winner).await.unwrap());
    let pending = store.find(&link.token).await.unwrap().unwrap();
    assert!(
        pending.used_at.is_none() && pending.used_by.is_none() && pending.used_by_email.is_none()
    );
    assert!(!store.release(&link.token, winner).await.unwrap());
    assert!(
        store
            .claim(&link.token, other, "next@example.invalid")
            .await
            .unwrap()
    );
}

async fn competing_revocations(store: &Store<'_>, link: &Invitation) {
    let (a, b) = tokio::join!(store.revoke(&link.id, "one"), store.revoke(&link.id, "two"));
    let first = a.unwrap();
    assert_ne!(first, b.unwrap());
    let saved = store.find(&link.token).await.unwrap().unwrap();
    assert!(saved.revoked_at.is_some());
    assert_eq!(
        saved.revoked_by.as_deref(),
        Some(if first { "one" } else { "two" })
    );
    assert!(
        !store
            .claim(&link.token, "one", "one@example.invalid")
            .await
            .unwrap()
    );
    assert!(!store.release(&link.token, "one").await.unwrap());
}

#[test]
fn persisted_invitation_changes() {
    in_cluster(
        "persisted_invitation_changes",
        Setup::Invitations,
        async |db| {
            failed_import(db).await;
            let store = import_history(db).await;
            let (one, two) = fresh_links(&store).await;
            competing_claims(&store, &one).await;
            competing_revocations(&store, &two).await;
        },
    );
}

fn delivery(audience: Audience, sent_at: i64) -> Delivery {
    Delivery {
        subject: "Café — updates".into(),
        preview: "Notes 🐾\nSecond line".into(),
        audience,
        sent_count: 21,
        failed_count: 3,
        sent_at,
        sent_by: "sender".into(),
        sent_by_email: "sender@example.invalid".into(),
    }
}

fn check_saved(saved: &Campaign, expected: &Delivery) {
    assert_eq!(Uuid::parse_str(&saved.id).unwrap().get_version_num(), 4);
    assert_eq!(
        serde_json::to_value(&saved.delivery).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
}

async fn campaign_history(db: &Database) {
    let previous = db.stored_campaigns().await.unwrap();
    assert_eq!(previous.len(), 50);
    for (offset, row) in previous.iter().enumerate() {
        let n = 50 - offset;
        assert_eq!(row.id, format!("prior-{n:03}"));
        assert_eq!(row.delivery.sent_at, -2_000);
        assert_eq!(row.delivery.sent_count, i32::try_from(n).unwrap());
        assert!(row.delivery.audience == Audience::Admins);
    }
    let invalid = delivery(Audience::All, i64::MAX);
    assert!(matches!(
        db.record_campaign(&invalid).await,
        Err(HistoryError::InvalidDate)
    ));
    let mut rejected = delivery(Audience::Admins, 1_779_005_607_124);
    rejected.subject.push('\0');
    assert!(matches!(
        db.record_campaign(&rejected).await,
        Err(HistoryError::Unconfirmed)
    ));
    let untouched = db.stored_campaigns().await.unwrap();
    assert_eq!(
        serde_json::to_value(&untouched).unwrap(),
        serde_json::to_value(&previous).unwrap()
    );
    let older = delivery(Audience::Admins, -1);
    let newer = delivery(Audience::All, 1_779_005_607_123);
    let (a, b) = tokio::join!(db.record_campaign(&older), db.record_campaign(&newer));
    let (first, second) = (a.unwrap(), b.unwrap());
    check_saved(&first, &older);
    check_saved(&second, &newer);
    assert_ne!(first.id, second.id);
    let history = db.stored_campaigns().await.unwrap();
    assert_eq!(history.len(), 50);
    for (row, saved) in history.iter().zip([&second, &first]) {
        assert_eq!(row.id, saved.id);
        check_saved(row, &saved.delivery);
    }
    for (row, prior) in history[2..].iter().zip(&previous) {
        assert_eq!(row.id, prior.id);
    }
}

#[test]
fn persisted_campaigns_preserve_both_sends_and_history_order() {
    in_cluster(
        "persisted_campaigns_preserve_both_sends_and_history_order",
        Setup::Campaigns,
        campaign_history,
    );
}

async fn register(db: &Database) {
    let first = db.consent_register(None, None).await.unwrap();
    let rows = &first.subjects;
    assert_eq!(rows.len(), 25);
    for (offset, row) in rows.iter().enumerate() {
        assert_eq!(row.id, format!("row-{:02}", 25 - offset));
    }
    assert_eq!(
        first.next_cursor.as_deref(),
        Some("eyJ1cGRhdGVkQXQiOjAsImlkIjoicm93LTAxIn0")
    );
    assert_eq!(
        (rows[0].state.analytics, rows[0].state.marketing),
        ("granted", "withdrawn")
    );
    assert_eq!(
        (rows[1].state.analytics, rows[1].state.marketing),
        ("unset", "granted")
    );
    assert!(rows[1].user_id.is_none());
    assert!(rows[1].email.is_none());

    let last = db
        .consent_register(None, first.next_cursor.as_deref())
        .await
        .unwrap();
    assert_eq!(last.subjects.len(), 1);
    assert_eq!(last.subjects[0].id, "row-00");
    assert_eq!(last.subjects[0].state.marketing, "unset");
    assert_eq!(last.next_cursor, None);

    let stale = db
        .consent_register(
            Some(" \u{feff}ALICE "),
            Some("eyJ1cGRhdGVkQXQiOjAsImlkIjoicm93LTAwIn0"),
        )
        .await
        .unwrap();
    assert_eq!(stale.subjects.len(), 1);
    assert_eq!(stale.subjects[0].id, "row-25");
    let wrong_case = db.consent_register(Some("public-24"), None).await.unwrap();
    assert!(wrong_case.subjects.is_empty());
    let by_id = db.consent_register(Some("Public-24"), None).await.unwrap();
    assert_eq!(by_id.subjects.len(), 1);
    assert_eq!(by_id.subjects[0].id, "row-24");
}

async fn decision_history(db: &Database) {
    let (missing, detail) = tokio::join!(db.consent_detail("absent"), db.consent_detail("row-25"));
    assert!(missing.unwrap().is_none());
    let detail = detail.unwrap().unwrap();
    let row = detail.subject;
    assert_eq!(row.consent_id, "Public-25");
    assert_eq!(row.updated_at, 0);
    assert_eq!(row.user_id.as_deref(), Some("linked"));
    assert_eq!(row.email.as_deref(), Some("Alice@example.invalid"));
    assert_eq!(
        (row.state.analytics, row.state.marketing),
        ("granted", "withdrawn")
    );
    assert_eq!(detail.history.len(), 500);
    for (i, event) in detail.history.iter().enumerate() {
        assert_eq!(event.id, format!("event-{}", i + 1));
        assert_eq!(event.category, "analytics");
        assert_eq!(event.granted, i == 0);
        assert_eq!(event.source, "web");
        assert_eq!(event.policy_version.as_deref(), (i == 0).then_some("v2"));
        assert_eq!(event.created_at, -1);
    }
    let empty = db.consent_detail("row-00").await.unwrap().unwrap();
    assert!(empty.history.is_empty());
    assert_eq!(
        (empty.subject.state.analytics, empty.subject.state.marketing),
        ("unset", "unset")
    );
}

#[test]
fn persisted_consent_uses_insertion_order_for_tied_decisions() {
    in_cluster(
        "persisted_consent_uses_insertion_order_for_tied_decisions",
        Setup::Consent,
        async |db| {
            register(db).await;
            decision_history(db).await;
        },
    );
}

async fn check_contact_records(db: &Database) {
    use admin_server::contacts::{Counts, Status};
    let (page, stats, address) = tokio::join!(
        db.contact_requests(None, None),
        db.contact_counts(),
        db.contact_email("request-26"),
    );
    let page = page.unwrap();
    assert_eq!(page.requests.len(), 25);
    assert_eq!(page.next_cursor.as_deref(), Some("request-02"));
    let first = &page.requests[0];
    assert_eq!(first.id, "request-26");
    assert_eq!(first.email, "sender@example.invalid");
    assert_eq!(first.name.as_deref(), Some("Mārta"));
    assert_eq!(first.company.as_deref(), Some("North"));
    assert_eq!(first.phone.as_deref(), Some("extension"));
    assert_eq!(first.source_url.as_deref(), Some("/contact"));
    assert_eq!(first.subject.as_deref(), Some("Appointment"));
    assert_eq!(first.message, "message-26");
    assert_eq!(first.created_at, 1);
    assert!(first.newsletter_consent);
    assert_eq!(first.consent_at, Some(-1));
    assert_eq!(first.status, Status::InProgress);
    assert_eq!(page.requests[1].status, Status::New);
    assert_eq!(address.unwrap().as_deref(), Some(first.email.as_str()));
    assert_eq!(db.contact_email("absent").await.unwrap(), None);
    assert_eq!(
        db.contact_email("request-00").await.unwrap().as_deref(),
        Some("other@example.invalid")
    );
    assert_eq!(
        stats.unwrap(),
        Counts {
            new: 24,
            in_progress: 1,
            closed: 1,
            spam: 1
        }
    );

    let next = db
        .contact_requests(None, page.next_cursor.as_deref())
        .await
        .unwrap();
    assert_eq!(next.requests.len(), 2);
    assert_eq!(next.next_cursor, None);
    let last = &next.requests[1];
    assert_eq!(last.id, "request-00");
    assert_eq!(last.created_at, -1);
    assert_eq!(last.email, "other@example.invalid");
    assert!(!last.newsletter_consent);
    assert_eq!(last.consent_at, None);
    for value in [
        &last.subject,
        &last.name,
        &last.phone,
        &last.company,
        &last.source_url,
    ] {
        assert_eq!(value, &None);
    }
}

async fn check_contact_filters(db: &Database) {
    use admin_server::contacts::Status;
    for (status, size, first) in [
        (Status::New, 24, "request-23"),
        (Status::Closed, 1, "request-24"),
        (Status::InProgress, 1, "request-26"),
        (Status::Spam, 1, "request-27"),
    ] {
        for cursor in [None, Some("absent"), Some("request-00")] {
            let page = db.contact_requests(Some(status), cursor).await.unwrap();
            assert_eq!(page.requests.len(), size);
            assert_eq!(page.requests[0].id, first);
            assert_eq!(page.next_cursor, None);
            assert!(page.requests.iter().all(|row| row.status == status));
        }
    }
    let page = db.contact_requests(None, Some("request-27")).await.unwrap();
    assert_eq!(page.requests[0].id, "request-26");
    let page = db.contact_requests(None, Some("request-25")).await.unwrap();
    assert_eq!(page.requests[0].id, "request-24");
    assert_eq!(page.requests.len(), 25);
    assert_eq!(page.next_cursor, None);
}

#[test]
fn persisted_contact_requests_keep_filters_and_order() {
    in_cluster(
        "persisted_contact_requests_keep_filters_and_order",
        Setup::Contacts,
        async |db| {
            check_contact_records(db).await;
            check_contact_filters(db).await;
        },
    );
}

async fn unavailable_tables(db: &Database) {
    use admin_server::notes::{NoteError, Notes};

    let invitations = db
        .invitations(|_, _| async { panic!("no invitation marker") })
        .await;
    assert!(matches!(invitations, Err(StoreError::Unavailable)));
    let notes = Notes::open(db, "north", async |_| panic!("no note marker")).await;
    assert!(matches!(notes, Err(NoteError::Unavailable)));

    assert!(db.hide_clinic("north").await.is_err());
    let published = db
        .publish_clinic("north", "clinic.invalid", clinic("north", "Old"), || {
            panic!("unknown owner")
        })
        .await;
    assert!(published.is_err());
}

async fn restricted_imports(db: &Database) {
    use admin_server::notes::{NoteError, Notes};
    use serde_json::json;

    let first = db.invitations(|_, _| async { Ok(vec![]) }).await;
    assert!(matches!(first, Err(StoreError::Unconfirmed)));
    let second = db.invitations(|_, _| async { Ok(vec![legacy(1)]) }).await;
    assert!(matches!(second, Err(StoreError::Unavailable)));

    let item = json!({
        "id": "record", "actorId": "author", "actorEmail": "author@example.invalid",
        "content": "entry", "at": 1
    });
    let mut loads = 0;
    for batch in [json!([]), json!([item])] {
        let notes = Notes::open(db, "north", async |key| {
            assert_eq!(key, "superadmin:org-notes:north");
            loads += 1;
            Ok(batch)
        })
        .await;
        assert!(matches!(notes, Err(NoteError::Unconfirmed)));
    }
    assert_eq!(loads, 2);
}

#[test]
fn incomplete_access_preserves_retries_and_never_returns_partial_decisions() {
    in_cluster(
        "incomplete_access_preserves_retries_and_never_returns_partial_decisions",
        Setup::Partial,
        async |db| {
            restricted_imports(db).await;
            let no_events = db.consent_register(Some("Public-0"), None).await.unwrap();
            assert_eq!(no_events.subjects.len(), 1);
            assert_eq!(no_events.subjects[0].id, "row-00");
            assert_eq!(no_events.subjects[0].state.marketing, "unset");
            assert!(db.consent_register(Some("Public-25"), None).await.is_err());
            assert!(db.consent_detail("row-00").await.is_err());
            assert!(db.consent_detail("missing").await.unwrap().is_none());
        },
    );
}

#[test]
fn the_database_probe_and_revocation_read_use_the_same_connection_settings() {
    in_cluster(
        "the_database_probe_and_revocation_read_use_the_same_connection_settings",
        Setup::ReadOnly,
        async |db| {
            assert!(db.ready().await);
            assert_eq!(db.revoked_ids().await.unwrap(), ["newer", "older"]);
            unavailable_tables(db).await;
            assert_eq!(
                db.licenses().await,
                Err(admin_server::licenses::Error::Unavailable)
            );
        },
    );
}

#[test]
fn competing_contact_edits_report_the_winner_and_reject_stale_changes() {
    use admin_server::contacts::{Status, Update};
    in_cluster(
        "competing_contact_edits_report_the_winner_and_reject_stale_changes",
        Setup::ContactUpdates,
        async |db| {
            let change = |id, status, actor| db.set_request_status(id, Status::New, status, actor);
            let (a, b) = tokio::join!(
                change("request-00", Status::Closed, "first"),
                change("request-00", Status::InProgress, "second"),
            );
            let saved = match (a.unwrap(), b.unwrap()) {
                (Update::Applied, Update::Conflict(Some(Status::Closed))) => Status::Closed,
                (Update::Conflict(Some(Status::InProgress)), Update::Applied) => Status::InProgress,
                _ => panic!("expected exactly one matching change"),
            };
            assert_eq!(
                change("request-00", Status::New, "third").await.unwrap(),
                Update::Conflict(Some(saved))
            );
            for id in ["missing", "request-25"] {
                assert_eq!(
                    change(id, Status::Closed, "first").await.unwrap(),
                    Update::Conflict(None)
                );
            }
            assert!(change("request-01", Status::Closed, "wrong").await.is_err());
            assert_eq!(
                change("request-01", Status::New, "third").await.unwrap(),
                Update::Applied
            );
            assert_eq!(
                change("request-01", Status::Closed, "first").await.unwrap(),
                Update::Applied
            );
            assert_eq!(
                db.set_request_status("request-00", saved, Status::New, "third")
                    .await
                    .unwrap(),
                Update::Applied
            );
        },
    );
}

async fn imported_notes(db: &Database) {
    use admin_server::notes::{NoteError, Notes};
    use serde_json::json;

    let org = "north";
    let failed = Notes::open(db, org, async |_| Err(NoteError::Unavailable)).await;
    assert!(matches!(failed, Err(NoteError::Unavailable)));
    let item = |n: usize| {
        json!({
            "id":format!("record-{n:03}"), "actorId":"author", "actorEmail":"author@example.invalid",
            "content":format!("  item-{n}  "), "at":-1, "orgId":"south"
        })
    };
    let mut invalid = item(100);
    invalid["at"] = json!(8_640_000_000_000_001i64);
    let broken = Notes::open(db, org, async |_| Ok(json!([item(0), invalid]))).await;
    assert!(matches!(broken, Err(NoteError::InvalidRecord)));
    let north = Notes::open(db, org, async |key| {
        assert_eq!(key, "superadmin:org-notes:north");
        let mut batch: Vec<_> = (0..51).map(item).collect();
        let mut duplicate = item(50);
        duplicate["content"] = json!("duplicate");
        batch.extend([json!(null), duplicate, json!({"id":"ignored"})]);
        Ok(batch.into())
    })
    .await
    .unwrap();
    let rows = north.recent().await.unwrap();
    assert_eq!(rows.len(), 50);
    for (row, n) in rows.iter().zip((1..=50).rev()) {
        assert_eq!(row.id, format!("record-{n:03}"));
        assert_eq!(row.actor_id, "author");
        assert_eq!(row.actor_email, "author@example.invalid");
        assert_eq!(row.content, format!("  item-{n}  "));
        assert_eq!(row.at, -1);
    }
    let south = Notes::open(db, "south", async |key| {
        assert_eq!(key, "superadmin:org-notes:south");
        Ok(json!([item(50), item(100)]))
    })
    .await
    .unwrap();
    south
        .add("other", "other@example.invalid", "   Unrelated   ")
        .await
        .unwrap();
    let untouched = south.recent().await.unwrap();
    assert_eq!(untouched.len(), 2);
    assert_eq!(untouched[0].content, "Unrelated");
    assert_eq!(untouched[1].id, "record-100");
    let (a, b) = tokio::join!(
        north.add("one", "first@example.invalid", "\u{feff}原文 \n"),
        north.add("two", "second@example.invalid", "   café\u{a0}")
    );
    a.unwrap();
    b.unwrap();
    let again = Notes::open(db, org, async |_| panic!("metadata already imported"))
        .await
        .unwrap();
    let saved = again.recent().await.unwrap();
    assert_eq!(saved.len(), 50);
    assert_eq!(saved[2].id, "record-050");
    assert_eq!(saved[49].id, "record-003");
    for (actor, email, content) in [
        ("one", "first@example.invalid", "原文"),
        ("two", "second@example.invalid", "café"),
    ] {
        let added = saved.iter().find(|row| row.actor_id == actor).unwrap();
        assert_eq!(Uuid::parse_str(&added.id).unwrap().get_version_num(), 4);
        assert!(added.at > 0);
        assert_eq!(added.actor_email, email);
        assert_eq!(added.content, content);
    }
    assert_eq!(south.recent().await.unwrap()[0].id, untouched[0].id);
    // Only the three pruned ids can now be inserted again.
    let probe = Notes::open(db, "archive", async |_| {
        Ok(json!([item(0), item(1), item(2), item(3)]))
    })
    .await
    .unwrap();
    let recovered = probe.recent().await.unwrap();
    assert_eq!(
        recovered.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        ["record-002", "record-001", "record-000"]
    );
    let empty = Notes::open(db, "empty", async |_| Ok(json!([])))
        .await
        .unwrap();
    assert!(empty.recent().await.unwrap().is_empty());
    let marked = Notes::open(db, "empty", async |_| panic!("empty imports also finish"))
        .await
        .unwrap();
    assert!(marked.recent().await.unwrap().is_empty());
}

#[test]
fn persisted_notes_keep_the_newest_fifty_per_organization() {
    in_cluster(
        "persisted_notes_keep_the_newest_fifty_per_organization",
        Setup::Notes,
        imported_notes,
    );
}

fn clinic(key: &str, name: &str) -> superadmin::directory::Listing {
    superadmin::directory::Listing {
        name: name.encode_utf16().collect(),
        handle: format!("@{key}@clinic.invalid").encode_utf16().collect(),
        uri: format!("https://clinic.invalid/{key}")
            .encode_utf16()
            .collect(),
    }
}

async fn directory_at(db: &Database, after: u64) -> serde_json::Value {
    use std::time::{Duration, UNIX_EPOCH};
    let now = UNIX_EPOCH + Duration::from_millis(946_684_800_000 + after);
    let list = db.clinic_directory(now).await.unwrap();
    serde_json::to_value(list).unwrap()
}

async fn public_entries(db: &Database) {
    use admin_server::ListingResult::{Conflict, Hidden, Published};
    use serde_json::json;
    let host = "clinic.invalid";
    assert_eq!(db.hide_clinic("missing").await.unwrap(), Hidden);
    assert_eq!(directory_at(db, 0).await, json!({"clinics":[]}));
    for (org, name) in [
        ("west", "Expired"),
        ("north", "Old"),
        ("east", "Arrow"),
        ("retired", "Retired"),
        ("none", "Missing"),
    ] {
        assert_eq!(
            db.publish_clinic(org, host, clinic(org, name), || format!("record-{org}"))
                .await
                .unwrap(),
            Published
        );
    }
    for id in ["", "record-north"] {
        let listing = clinic("south", "Other");
        assert!(
            db.publish_clinic("south", host, listing, || id.into())
                .await
                .is_err()
        );
    }
    assert_eq!(
        db.publish_clinic("south", host, clinic("east", "Other"), || panic!(
            "already owned"
        ))
        .await
        .unwrap(),
        Conflict
    );
    assert_eq!(
        db.publish_clinic("north", host, clinic("north", "Zürich 🐾"), || "unused"
            .into())
            .await
            .unwrap(),
        Published
    );
    let north = json!({"actorUri":"https://clinic.invalid/north","orgName":"Zürich 🐾","instanceHost":host,"handle":"@north@clinic.invalid"});
    let east = json!({"actorUri":"https://clinic.invalid/east","orgName":"Arrow","instanceHost":host,"handle":"@east@clinic.invalid"});
    assert_eq!(directory_at(db, 0).await, json!({"clinics":[east,north]}));
    assert_eq!(directory_at(db, 1).await, json!({"clinics":[north]}));
    assert_eq!(directory_at(db, 100).await, json!({"clinics":[]}));
    assert_eq!(db.hide_clinic("north").await.unwrap(), Hidden);
    assert_eq!(directory_at(db, 0).await, json!({"clinics":[east]}));
    assert_eq!(
        db.publish_clinic("south", host, clinic("north", "Other"), || panic!(
            "hidden entry still owned"
        ))
        .await
        .unwrap(),
        Conflict
    );
    let (a, b) = tokio::join!(
        db.publish_clinic("east", host, clinic("shared", "First"), || "east-id".into()),
        db.publish_clinic("south", host, clinic("shared", "Second"), || "south-id"
            .into())
    );
    let pair = (a.unwrap(), b.unwrap());
    assert!(matches!(
        pair,
        (Published, Conflict) | (Conflict, Published)
    ));
    let directory = directory_at(db, 0).await;
    let clinics = directory["clinics"].as_array().unwrap();
    let matches: Vec<_> = clinics
        .iter()
        .filter(|row| row["actorUri"] == "https://clinic.invalid/shared")
        .collect();
    assert_eq!(matches.len(), 1);
    assert_eq!(
        matches[0]["orgName"],
        if pair.0 == Published {
            "First"
        } else {
            "Second"
        }
    );
}

async fn directory_reply(response: axum::response::Response, status: u16) -> serde_json::Value {
    assert_eq!(response.status().as_u16(), status);
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

async fn licensed_directory(db: &Database) {
    use serde_json::json;
    use std::time::{Duration, UNIX_EPOCH};

    let now = 946_684_800_000;
    let mut row = sample_license("fixture-2", now);
    row.org_id = "north";
    row.instance_domain = "clinic.invalid";
    row.expires_at = now + 1_000;
    let (settings, value) = signed_sample(row);
    let header = Some(value.as_str());
    let unused = || panic!("unexpected identifier");
    let invalid = settings
        .update_clinic(db, header, now, async || None, unused)
        .await
        .unwrap();
    assert_eq!(
        directory_reply(invalid, 400).await,
        json!({"error":"Invalid JSON body"})
    );
    assert!(
        settings
            .update_clinic(db, header, now, async || Some(json!(null)), unused)
            .await
            .is_err()
    );
    let invalid = settings
        .update_clinic(db, header, now, async || Some(json!({"listed":1})), unused)
        .await
        .unwrap();
    assert_eq!(
        directory_reply(invalid, 400).await,
        json!({"error":"`listed` must be a boolean"})
    );

    let show = json!({"listed":true,"actorUri":"https://clinic.invalid/north","orgName":" North 🎉 ","handle":"@north@clinic.invalid"});
    let updated = settings
        .update_clinic(db, header, now, async || Some(show), || "new-north".into())
        .await
        .unwrap();
    assert_eq!(directory_reply(updated, 200).await, json!({"listed":true}));
    let clock = std::cell::Cell::new(0);
    let result = settings
        .read_clinics(db, header, || {
            let elapsed = clock.get();
            clock.set(elapsed + 1);
            UNIX_EPOCH + Duration::from_millis(now as u64 + elapsed)
        })
        .await
        .unwrap();
    assert_eq!(clock.get(), 2);
    assert_eq!(result.headers()["cache-control"], "private, max-age=60");
    assert_eq!(
        directory_reply(result, 200).await,
        json!({"clinics":[{
            "orgName":"North 🎉","handle":"@north@clinic.invalid","instanceHost":"clinic.invalid","actorUri":"https://clinic.invalid/north"
        }]})
    );
    let hidden = settings
        .update_clinic(
            db,
            header,
            now,
            async || Some(json!({"listed":false})),
            unused,
        )
        .await
        .unwrap();
    assert_eq!(directory_reply(hidden, 200).await, json!({"listed":false}));
    assert_eq!(directory_at(db, 1).await, json!({"clinics":[]}));

    let expired = settings
        .update_clinic(
            db,
            header,
            now + 1_000,
            async || panic!("expired request consumed"),
            unused,
        )
        .await
        .unwrap();
    assert_eq!(
        directory_reply(expired, 401).await,
        json!({"error":"Unauthorized"})
    );
}

#[test]
fn persisted_directory_observes_eligibility_ownership_and_visibility() {
    in_cluster(
        "persisted_directory_observes_eligibility_ownership_and_visibility",
        Setup::Directory,
        async |db| {
            public_entries(db).await;
            licensed_directory(db).await;
        },
    );
}

async fn check_rights_register(db: &Database) {
    use admin_server::rights::Counts;

    let (page, stats) = tokio::join!(db.data_requests(), db.data_request_counts(0));
    let requests = page.unwrap();
    let ids = requests.iter().map(|r| r.id.as_str()).collect::<Vec<_>>();
    assert_eq!(
        ids,
        [
            "right-2", "right-3", "right-5", "right-0", "right-1", "right-4"
        ]
    );
    assert_eq!(requests[3].status, "unrecognized");
    assert_eq!(requests[1].kind, "custom");
    assert_eq!(requests[1].subject_email, "sender-3@example.invalid");
    assert_eq!(requests[1].received_at, -2_678_400_000);
    assert_eq!(requests[1].due_at, 0);
    assert_eq!(
        stats.unwrap(),
        Counts {
            total: 6,
            open: 3,
            overdue: 1
        }
    );
    for (time, overdue) in [(-1, 0), (1, 2), (2, 2), (3, 3)] {
        assert_eq!(db.data_request_counts(time).await.unwrap().overdue, overdue);
    }
    assert!(db.data_request_counts(i64::MAX).await.is_err());
}

async fn check_subject_history(db: &Database) {
    use serde_json::{json, to_value};
    let (one, three) = tokio::join!(
        db.request_history("\u{feff} Sender-1@EXAMPLE.INVALID "),
        db.request_history("sender-3@example.invalid"),
    );
    assert_eq!(
        to_value(one.unwrap()).unwrap(),
        json!([{
            "id":"right-1", "type":"access", "status":"fulfilled", "notes":"résumé",
            "receivedAt":"1969-12-01T00:00:00.000Z", "dueAt":"1969-12-31T23:59:59.998Z",
            "fulfilledAt":"1969-12-31T23:59:59.999Z"
        }])
    );
    assert_eq!(
        to_value(three.unwrap()).unwrap(),
        json!([{
            "id":"right-3", "type":"custom", "status":"in_progress", "notes":null,
            "receivedAt":"1969-12-01T00:00:00.000Z", "dueAt":"1970-01-01T00:00:00.000Z",
            "fulfilledAt":null
        }])
    );
    assert!(
        db.request_history("absent@example.invalid")
            .await
            .unwrap()
            .is_empty()
    );
}

async fn check_rights_record(db: &Database) {
    let closed = db.data_request("right-1").await.unwrap().unwrap();
    assert_eq!(closed.request.id, "right-1");
    assert_eq!(closed.request.kind, "access");
    assert_eq!(closed.request.due_at, -2);
    assert_eq!(closed.created_at, 86_400_000);
    assert_eq!(closed.updated_at, 172_800_000);
    assert_eq!(closed.notes.as_deref(), Some("résumé"));
    assert_eq!(closed.handled_by.as_deref(), Some("operator"));
    assert_eq!(closed.fulfilled_at, Some(-1));
    let open = db.data_request("right-3").await.unwrap().unwrap();
    assert_eq!(open.request.status, "in_progress");
    assert_eq!(open.request.kind, "custom");
    assert_eq!(open.request.subject_email, "sender-3@example.invalid");
    assert_eq!(open.notes, None);
    assert_eq!(open.handled_by, None);
    assert_eq!(open.fulfilled_at, None);
    assert!(db.data_request("missing").await.unwrap().is_none());
}

#[test]
fn the_rights_register_counts_open_requests_before_the_chosen_instant() {
    in_cluster(
        "the_rights_register_counts_open_requests_before_the_chosen_instant",
        Setup::Rights,
        async |db| {
            check_rights_register(db).await;
            check_rights_record(db).await;
            check_subject_history(db).await;
            storage::disclosure::requests_only(db).await;
        },
    );
}

async fn competing_updates(db: &Database) {
    use admin_server::rights::Update;
    let (a, b) = tokio::join!(
        db.update_data_request_status("right-2", "received", "fulfilled", "first", -1),
        db.update_data_request_status("right-2", "received", "rejected", "second", 0),
    );
    let (status, actor, time) = match (a.unwrap(), b.unwrap()) {
        (Update::Applied, Update::Conflict(Some(s))) if s == "fulfilled" => {
            ("fulfilled", "first", Some(-1))
        }
        (Update::Conflict(Some(s)), Update::Applied) if s == "rejected" => {
            ("rejected", "second", None)
        }
        _ => panic!("expected exactly one matching change"),
    };
    assert_eq!(
        db.update_data_request_status("right-2", "received", "in_progress", "third", 123)
            .await
            .unwrap(),
        Update::Conflict(Some(status.to_owned())),
    );
    let saved = db.data_request("right-2").await.unwrap().unwrap();
    assert_eq!(saved.request.status, status);
    assert_eq!(saved.fulfilled_at, time);
    assert_eq!(saved.handled_by.as_deref(), Some(actor));
    assert!(saved.updated_at > 172_800_000);
    assert_eq!(db.data_request_counts(0).await.unwrap().overdue, 0);
}

async fn reopen_and_close(db: &Database) {
    use admin_server::rights::Update;
    for id in ["missing", "right-0"] {
        assert_eq!(
            db.update_data_request_status(id, "received", "fulfilled", "first", 9)
                .await
                .unwrap(),
            Update::Conflict(None)
        );
    }
    assert!(
        db.update_data_request_status("right-1", "fulfilled", "rejected", "unlisted", 1)
            .await
            .is_err()
    );
    let before = db.data_request("right-1").await.unwrap().unwrap();
    assert_eq!(before.fulfilled_at, Some(-1));
    assert_eq!(
        db.update_data_request_status("right-1", "fulfilled", "received", "third", 18)
            .await
            .unwrap(),
        Update::Applied
    );
    let active = db.data_request("right-1").await.unwrap().unwrap();
    assert_eq!(active.fulfilled_at, None);
    assert_eq!(active.notes, before.notes);
    assert_eq!(active.request.status, "received");
    assert_eq!(active.handled_by.as_deref(), Some("third"));
    assert_eq!(
        db.update_data_request_status("right-1", "received", "fulfilled", "first", 597)
            .await
            .unwrap(),
        Update::Applied
    );
    let fulfilled = db.data_request("right-1").await.unwrap().unwrap();
    assert_eq!(fulfilled.fulfilled_at, Some(597));
    assert_eq!(fulfilled.request.due_at, before.request.due_at);
}

#[test]
fn competing_rights_decisions_preserve_the_recorded_outcome() {
    in_cluster(
        "competing_rights_decisions_preserve_the_recorded_outcome",
        Setup::RightsUpdates,
        async |db| {
            competing_updates(db).await;
            reopen_and_close(db).await;
            storage::disclosure::tied_requests(db).await;
        },
    );
}

fn incoming<'a>(kind: &'a str, notes: Option<&'a str>) -> admin_server::rights::NewRequest<'a> {
    admin_server::rights::NewRequest {
        subject_email: "\u{feff}Request@example.INVALID \t",
        kind,
        notes,
        received_at: 1_706_745_599_999,
    }
}

async fn recording_requests(db: &Database) {
    for (kind, notes, expected) in [
        ("access", None, None),
        ("rectification", Some(" \t\u{feff}"), None),
        ("objection", Some(" \tKeep\n two  "), Some("Keep\n two")),
        ("erasure", Some("  L'été  "), Some("L'été")),
    ] {
        let id = format!("new-{kind}");
        let created = db
            .create_data_request(&id, incoming(kind, notes))
            .await
            .unwrap();
        assert_eq!(created.request.id, id);
        assert_eq!(created.request.kind, kind);
        assert_eq!(created.request.subject_email, "request@example.invalid");
        assert_eq!(created.request.received_at, 1_706_745_599_999);
        assert_eq!(created.request.due_at, 1_709_251_199_999);
        assert_eq!(created.request.status, "received");
        assert_eq!(created.notes.as_deref(), expected);
        assert_eq!(created.fulfilled_at, None);
        assert_eq!(created.handled_by, None);
        assert_eq!(created.created_at, created.updated_at);
        assert!(created.created_at > created.request.received_at);
        assert!(
            db.create_data_request(&id, incoming("access", Some("duplicate")))
                .await
                .is_err()
        );
        let stored = db.data_request(&id).await.unwrap().unwrap();
        assert_eq!(stored.notes, created.notes);
        assert_eq!(stored.request.kind, created.request.kind);
        assert_eq!(stored.request.due_at, created.request.due_at);
    }
    assert_eq!(db.data_request_counts(0).await.unwrap().total, 10);
}

#[test]
fn the_register_preserves_receipt_dates_and_rejects_duplicate_ids() {
    in_cluster(
        "the_register_preserves_receipt_dates_and_rejects_duplicate_ids",
        Setup::RightsCreation,
        async |db| {
            recording_requests(db).await;
            let mut last = incoming("access", None);
            last.received_at += 1;
            db.create_data_request("latest", last).await.unwrap();
            let rows = db.request_history("request@example.invalid").await.unwrap();
            let history = serde_json::to_value(rows).unwrap();
            assert_eq!(history.as_array().unwrap().len(), 5);
            assert_eq!(history[0]["id"], "latest");
        },
    );
}

#[test]
fn the_register_resolves_the_selected_contact_before_counting_due_requests() {
    in_cluster(
        "the_register_resolves_the_selected_contact_before_counting_due_requests",
        Setup::RequestRegister,
        async |db| {
            let clock =
                || superadmin::deadlines::epoch_millis(std::time::SystemTime::now()).unwrap();
            let start = clock();
            let page = db
                .request_register("fromContact=request-00&type=erasure&subjectEmail=ignored")
                .await
                .unwrap();
            assert!((start..=clock()).contains(&page.observed_at_ms));
            assert_eq!(page.subject_email.as_deref(), Some("other@example.invalid"));
            assert_eq!(page.kind.as_deref(), Some("erasure"));
            assert_eq!(page.requests.len(), 6);
            assert_eq!(page.requests[0].id, "right-2");
            assert_eq!(page.requests[5].id, "right-4");
            assert_eq!(page.counts.total, 6);
            assert_eq!(page.counts.open, 3);
            assert_eq!(page.counts.overdue, 3);
            let repeated = db
                .request_register("fromContact=request-00&fromContact=request-01&type=access")
                .await
                .unwrap();
            assert_eq!(repeated.subject_email, None);
            assert_eq!(repeated.kind.as_deref(), Some("access"));
            let missing = db
                .request_register("fromContact=absent&type=access&type=access")
                .await
                .unwrap();
            assert_eq!(missing.subject_email, None);
            assert_eq!(missing.kind, None);
            storage::disclosure::check(db).await;
        },
    );
}

fn sample_license(sample: &str, issued_at: i64) -> admin_server::licenses::Issued<'_> {
    admin_server::licenses::Issued {
        id: sample.strip_prefix("fixture-").unwrap(),
        org_id: "Équipe (北)",
        instance_domain: "example.invalid",
        tier: "pro",
        issued_at,
        expires_at: 4_000,
        key_id: "edition",
        token: sample,
    }
}

async fn saved_licenses(db: &Database) {
    use admin_server::licenses::{Error, License};
    assert!(db.licenses().await.unwrap().is_empty());
    let latest = sample_license("fixture-recent", 2_000);
    let issued = db.save_license(&latest).await.unwrap();
    assert_eq!(issued.target_id, "recent");
    assert_eq!(issued.target_label, "example.invalid (Équipe (北))");
    assert_eq!(issued.completion.action, "ap_token.issue");
    let mut past = sample_license("fixture-past", -3_000);
    past.instance_domain = "old.invalid";
    past.org_id = "First";
    past.tier = "free";
    past.expires_at = -1_000;
    db.save_license(&past).await.unwrap();
    assert_eq!(
        db.save_license(&sample_license("fixture-recent", 3_000))
            .await,
        Err(Error::Unconfirmed)
    );
    assert_eq!(
        db.licenses().await.unwrap(),
        [
            License {
                id: "recent".into(),
                org_id: latest.org_id.into(),
                instance_domain: latest.instance_domain.into(),
                tier: latest.tier.into(),
                issued_at: 2_000,
                expires_at: 4_000,
                revoked_at: None,
            },
            License {
                id: "past".into(),
                org_id: "First".into(),
                instance_domain: "old.invalid".into(),
                tier: "free".into(),
                issued_at: -3_000,
                expires_at: -1_000,
                revoked_at: None,
            },
        ]
    );
}

fn signed_sample(row: admin_server::licenses::Issued<'_>) -> (admin_server::Settings, String) {
    use admin_server::Settings;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use openssl::{hash::MessageDigest, pkey::PKey, rsa::Rsa, sign::Signer};
    use serde_json::json;

    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let pem = String::from_utf8(key.public_key_to_pem().unwrap()).unwrap();
    let settings = Settings::new("test".into(), None, false, false, None)
        .with_signing_key(&pem, Some("edition"));
    let header = json!({"kid":row.key_id,"alg":"RS256","typ":"JWT"});
    let claims = json!({
        "iss":"yosemitecrew.com","aud":"activitypub","exp":row.expires_at / 1_000,
        "jti":row.id,"orgId":row.org_id,"instanceDomain":row.instance_domain
    });
    let head = URL_SAFE_NO_PAD.encode(header.to_string());
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    let input = format!("{head}.{payload}");
    let mut signer = Signer::new(MessageDigest::sha256(), &key).unwrap();
    signer.update(input.as_bytes()).unwrap();
    let signature = URL_SAFE_NO_PAD.encode(signer.sign_to_vec().unwrap());
    (settings, format!("Bearer {input}.{signature}"))
}

async fn compare_license_records(db: &Database) {
    use superadmin::licenseaccess::Decision;
    let active = sample_license("fixture-recent", 2_000);
    let org = active.org_id;
    let host = active.instance_domain;
    let denied = Ok(Decision::Deny {
        status: 401,
        error: "Unauthorized",
    });
    let (active_record, absent) = tokio::join!(
        db.compare_license_record(active.id, org, host),
        db.compare_license_record("missing", org, host)
    );
    assert_eq!(active_record, Ok(Decision::Accept));
    assert_eq!(absent, denied);
    for (id, org, domain) in [
        ("past", org, host),
        (active.id, "First", host),
        (active.id, org, "old.invalid"),
    ] {
        assert_eq!(db.compare_license_record(id, org, domain).await, denied);
    }
}

async fn competing_license_changes(db: &Database) {
    use admin_server::licenses::Error;
    assert_eq!(
        db.revoke_license("recent", "one", i64::MAX).await,
        Err(Error::Invalid)
    );
    assert_eq!(db.revoke_license("bad/id", "one", i64::MAX).await, Ok(None));
    assert_eq!(db.revoke_license("missing", "one", 123).await, Ok(None));
    assert_eq!(
        db.revoke_license("recent", "two", 123).await,
        Err(Error::Unconfirmed)
    );
    assert!(db.revoked_ids().await.unwrap().is_empty());

    let (a, b) = tokio::join!(
        db.revoke_license("recent", "one", 123),
        db.revoke_license("recent", "two", 456),
    );
    let (event, at) = match (a.unwrap(), b.unwrap()) {
        (Some(event), None) => (event, 123),
        (None, Some(event)) => (event, 456),
        _ => panic!("expected exactly one change"),
    };
    assert_eq!(event.completion.action, "ap_token.revoke");
    assert_eq!(event.target_id, "recent");
    assert_eq!(event.target_label, "example.invalid (Équipe (北))");
    assert_eq!(db.revoke_license("recent", "two", 456).await, Ok(None));
    assert_eq!(db.revoked_ids().await.unwrap(), ["recent"]);
    let rows = db.licenses().await.unwrap();
    assert_eq!(rows[0].revoked_at, Some(at));
    assert_eq!(rows[1].revoked_at, None);

    let expired = db
        .revoke_license("past", "three", 555)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(expired.target_label, "old.invalid (First)");
    assert_eq!(db.revoked_ids().await.unwrap(), ["past", "recent"]);
}

#[test]
fn the_license_register_keeps_only_the_first_revocation() {
    in_cluster(
        "the_license_register_keeps_only_the_first_revocation",
        Setup::Licenses,
        async |db| {
            use admin_server::LicenseAccess;
            saved_licenses(db).await;
            compare_license_records(db).await;
            let (settings, value) = signed_sample(sample_license("fixture-recent", 2_000));
            assert_eq!(
                settings.authenticate_license(db, Some(&value), 3_999).await,
                Ok(LicenseAccess::Active {
                    org_id: "Équipe (北)".into(),
                    instance_domain: "example.invalid".into()
                })
            );
            competing_license_changes(db).await;
            assert_eq!(
                settings.authenticate_license(db, Some(&value), 3_999).await,
                Ok(LicenseAccess::Denied {
                    status: 401,
                    error: "Unauthorized"
                })
            );
            let changed = sample_license("fixture-recent", 2_000);
            assert_eq!(
                db.compare_license_record(changed.id, changed.org_id, changed.instance_domain)
                    .await,
                Ok(superadmin::licenseaccess::Decision::Deny {
                    status: 401,
                    error: "Unauthorized"
                })
            );
        },
    );
}
