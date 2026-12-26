use superadmin::intake::{FIELDS, Step::*, Stored::*, valid_email};

#[test]
fn email_uses_trimmed_utf16_length_and_domain_boundaries() {
    let local = "😀".repeat(125);
    assert!(valid_email(&format!("\u{feff}{local}@x.y\n")));
    assert!(!valid_email(&format!("{local}a@x.y")));
    assert!(valid_email("A\u{85}@..x"));
    for bad in [
        "@x.y",
        "a@x",
        "a@.y",
        "a@x.",
        "a@@x.y",
        "a@x.y@z",
        "a\u{feff}b@x.y",
    ] {
        assert!(!valid_email(bad));
    }
}

#[test]
fn legacy_fills_only_supplied_fields_in_order() {
    assert_eq!(FIELDS, ["name", "company", "phone"]);
    for mask in 0..8 {
        let fields = [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0];
        let mut step = Upsert;
        for (i, present) in fields.into_iter().enumerate() {
            if present {
                step = step.next(false, fields, Missing);
                assert_eq!(step, Fill(i));
            }
        }
        assert_eq!(step.next(false, fields, Missing), Done);
    }
}

#[test]
fn sourced_fills_before_duplicate_check() {
    for fields in [[false; 3], [true; 3]] {
        assert_eq!(Upsert.next(true, fields, Missing), Backdate);
        assert_eq!(Backdate.next(true, fields, Missing), ParallelFills);
        assert_eq!(ParallelFills.next(true, fields, Missing), Lookup);
        assert_eq!(Lookup.next(true, fields, Same), Done);
        assert_eq!(Lookup.next(true, fields, Different), Conflict);
    }
}

#[test]
fn oldest_match_ends_the_write_after_claim() {
    let next = |step: superadmin::intake::Step, row| step.next(true, [false; 3], row);
    assert_eq!(next(Lookup, Missing), FindOldest);
    assert_eq!(next(FindOldest, Same), Claim);
    assert_eq!(next(Claim, Missing), Done);
}

#[test]
fn concurrent_insert_verifies_winner_even_after_a_skipped_write() {
    let fields = [false; 3];
    assert_eq!(FindOldest.next(true, fields, Missing), Insert);
    assert_eq!(Insert.next(true, fields, Missing), Verify);
    assert_eq!(Verify.next(true, fields, Same), Done);
    assert_eq!(Verify.next(true, fields, Different), Conflict);
    assert_eq!(Verify.next(true, fields, Missing), Conflict);
}
