use serde_json::json;
use superadmin::invitations::*;

#[test]
fn import_and_retention_policy() {
    assert_eq!(
        serde_json::to_value(POLICY).unwrap(),
        json!({
            "ttlMs":86400000,"lockId":141,"storeId":"superadmin:invites","key":"invites",
            "marker":"invites","skipDuplicates":true
        })
    );
    let order = json!([{"createdAt":"desc"},{"id":"desc"}]);
    assert_eq!(
        serde_json::to_value(query(false)).unwrap(),
        json!({"orderBy":order,"take":50})
    );
    assert_eq!(
        serde_json::to_value(query(true)).unwrap(),
        json!({"orderBy":order,"skip":50,"select":{"id":true}})
    );
}

#[test]
fn legacy_checks_required_fields_in_order() {
    use Kind::*;
    let mut seen = Vec::new();
    assert_eq!(
        valid_legacy(|k, t| {
            seen.push((k, t));
            Ok::<_, ()>(true)
        }),
        Ok(true)
    );
    assert_eq!(
        seen,
        [
            ("id", Text),
            ("token", Text),
            ("email", Text),
            ("createdBy", Text),
            ("createdByEmail", Text),
            ("createdAt", Time),
            ("expiresAt", Time)
        ]
    );
    assert_eq!(
        valid_legacy(|k, _| match k {
            "id" => Ok(true),
            "token" => Ok(false),
            _ => Err(()),
        }),
        Ok(false)
    );
    assert_eq!(valid_legacy(|_, _| Err("read")), Err("read"));
}

#[test]
fn projections_distinguish_nullish_and_falsy() {
    use Conversion::*;
    use Kind::*;
    assert_eq!(
        FIELDS[7..],
        [
            ("usedAt", OptionalTime),
            ("usedBy", OptionalText),
            ("usedByEmail", OptionalText),
            ("revokedAt", OptionalTime),
            ("revokedBy", OptionalText)
        ]
    );
    for (kind, missing, falsy, present) in [
        (Text, Keep, Keep, Keep),
        (Time, ToDate, ToDate, ToDate),
        (OptionalText, Null, Keep, Keep),
        (OptionalTime, Null, Null, ReadDate),
    ] {
        assert_eq!(legacy_field(kind, false, true), missing);
        assert_eq!(legacy_field(kind, false, false), falsy);
        assert_eq!(legacy_field(kind, true, false), present);
    }
    for (kind, absent, present) in [
        (Text, RecordField::Keep, RecordField::Keep),
        (Time, RecordField::Millis, RecordField::Millis),
        (OptionalText, RecordField::Omit, RecordField::ReadAgain),
        (OptionalTime, RecordField::Omit, RecordField::Millis),
    ] {
        assert_eq!(record_field(kind, false), absent);
        assert_eq!(record_field(kind, true), present);
    }
}

#[test]
fn lookup_stops_at_first_match_or_error() {
    assert_eq!(
        find_match(4, |i| match i {
            0 => Ok(None),
            1 => Ok(Some(1)),
            _ => Err(()),
        }),
        Ok(Some(1))
    );
    assert_eq!(
        find_match(3, |i| if i == 1 { Err(i) } else { Ok(None::<u32>) }),
        Err(1)
    );
    assert_eq!(find_match(2, |_| Ok::<_, ()>(None::<u32>)), Ok(None));
}

#[test]
fn creation_orders_generators_and_uses_one_clock() {
    use Input::*;
    let mut calls = vec![];
    let fields = create(123.0, |input| {
        calls.push(input);
        Ok::<_, ()>(calls.len())
    })
    .unwrap();
    assert_eq!(
        calls,
        [
            Id,
            Id,
            Param("email"),
            Param("createdBy"),
            Param("createdByEmail"),
            Date(123.0),
            Date(86400123.0)
        ]
    );
    assert_eq!(
        fields,
        [
            ("id", 1),
            ("token", 2),
            ("email", 3),
            ("createdBy", 4),
            ("createdByEmail", 5),
            ("createdAt", 6),
            ("expiresAt", 7)
        ]
    );
    assert_eq!(create(0., |_| Err::<(), _>("generator")), Err("generator"));
}

fn plan(change: Change) -> (Update<usize>, Vec<UpdateInput>) {
    let mut calls = Vec::new();
    let result = update(change, |input| {
        calls.push(input);
        Ok::<_, ()>(calls.len())
    })
    .unwrap();
    (result, calls)
}

#[test]
fn claim_only_pending_before_expiry() {
    use Term::*;
    use UpdateInput::*;
    let (op, reads) = plan(Change::Claim);
    assert_eq!(
        reads,
        [
            Param("token"),
            Now,
            Now,
            Param("usedBy"),
            Param("usedByEmail")
        ]
    );
    assert_eq!(
        op.filter,
        [
            ("token", Equals(1)),
            ("usedAt", Null),
            ("revokedAt", Null),
            ("expiresAt", Greater(2))
        ]
    );
    assert_eq!(
        op.data,
        [
            ("usedAt", Value(3)),
            ("usedBy", Value(4)),
            ("usedByEmail", Value(5))
        ]
    );
}

#[test]
fn release_only_matching_claimant_without_clock() {
    use Term::*;
    use UpdateInput::*;
    let (op, reads) = plan(Change::Release);
    assert_eq!(reads, [Param("token"), Param("usedBy")]);
    assert_eq!(
        op.filter,
        [
            ("token", Equals(1)),
            ("usedBy", Equals(2)),
            ("usedAt", NotNull),
            ("revokedAt", Null)
        ]
    );
    assert_eq!(
        op.data,
        [("usedAt", Null), ("usedBy", Null), ("usedByEmail", Null)]
    );
}

#[test]
fn revoke_pending_by_id() {
    use Term::*;
    use UpdateInput::*;
    let (op, reads) = plan(Change::Revoke);
    assert_eq!(reads, [Param("inviteId"), Now, Now, Param("revokedBy")]);
    assert_eq!(
        op.filter,
        [
            ("id", Equals(1)),
            ("usedAt", Null),
            ("revokedAt", Null),
            ("expiresAt", Greater(2))
        ]
    );
    assert_eq!(op.data, [("revokedAt", Value(3)), ("revokedBy", Value(4))]);
}

#[test]
fn only_positive_counts_succeed() {
    for n in [0., -1., f64::NAN] {
        assert!(!has_rows(n));
    }
    assert!(has_rows(1.));
    assert!(has_rows(2.));
}
