use superadmin::corroboration::{
    Signal, aggregate, has_address, plausibility_details, structural_checks,
};

#[test]
fn structural_rows_preserve_order_and_copy_for_every_field_combination() {
    let keys = [
        "phoneNo",
        "addressLine",
        "city",
        "country",
        "taxId",
        "healthAndSafetyCertNo",
        "animalWelfareComplianceCertNo",
        "fireAndEmergencyCertNo",
        "googlePlacesId",
    ];
    let rows = [
        (
            "phone",
            "Phone",
            "Contact number on file.",
            "No phone number.",
        ),
        (
            "address",
            "Address",
            "Postal address on file.",
            "Address incomplete.",
        ),
        ("taxId", "Tax ID", "Tax ID provided.", "No tax ID."),
        (
            "certs",
            "Compliance certs",
            "At least one compliance certificate.",
            "No compliance certificates.",
        ),
        (
            "places",
            "Google Places",
            "Linked to a Google Places listing.",
            "Not linked to Google Places.",
        ),
    ];
    for mask in 0..512 {
        let read = |key: &str| {
            Ok::<_, ()>(mask & (1 << keys.iter().position(|k| *k == key).unwrap()) != 0)
        };
        let checks = structural_checks(|key| {
            if key == "address" {
                has_address(read)
            } else {
                read(key)
            }
        })
        .unwrap();
        let present = [
            mask & 1 != 0,
            matches!(mask & 14, 10 | 12 | 14),
            mask & 16 != 0,
            mask & 224 != 0,
            mask & 256 != 0,
        ];
        for ((check, (id, label, yes, no)), pass) in checks.iter().zip(rows).zip(present) {
            assert_eq!((check.id, check.label), (id, label));
            assert_eq!(
                (check.status, check.detail),
                if pass { ("pass", yes) } else { ("warn", no) }
            );
        }
    }
}

#[test]
fn reads_short_circuit_and_propagate_errors() {
    let mut keys = Vec::new();
    let result = structural_checks(|key| {
        keys.push(key.to_owned());
        match key {
            "healthAndSafetyCertNo" => Ok(true),
            "phoneNo" => Ok(false),
            _ => Err("missing"),
        }
    });
    assert_eq!(
        keys,
        ["healthAndSafetyCertNo", "phoneNo", "phoneNo", "address"]
    );
    assert_eq!(result, Err("missing"));
    assert_eq!(
        has_address(|key| match key {
            "addressLine" => Ok(true),
            "country" => Err("country"),
            _ => panic!(),
        }),
        Err("country")
    );
    assert_eq!(
        has_address(|key| {
            assert_ne!(key, "country");
            Ok::<_, ()>(false)
        }),
        Ok(false)
    );
}

#[test]
fn structural_errors_stop_before_any_later_field_is_read() {
    let fields = [
        "healthAndSafetyCertNo",
        "animalWelfareComplianceCertNo",
        "fireAndEmergencyCertNo",
        "phoneNo",
        "phoneNo",
        "address",
        "address",
        "taxId",
        "taxId",
        "googlePlacesId",
        "googlePlacesId",
    ];
    for fail_at in (0..fields.len()).map(Some).chain([None]) {
        for present in [false, true] {
            let mut reads = Vec::new();
            let result = structural_checks(|key| {
                let index = reads.len();
                reads.push(key.to_owned());
                if Some(index) == fail_at {
                    Err(index)
                } else {
                    // Only the last certificate can satisfy this fixture.
                    Ok(present
                        && !matches!(
                            key,
                            "healthAndSafetyCertNo" | "animalWelfareComplianceCertNo"
                        ))
                }
            });
            if let Some(index) = fail_at {
                assert_eq!(result, Err(index));
                assert_eq!(reads, fields[..=index]);
            } else {
                assert_eq!(reads, fields);
                let status = if present { "pass" } else { "warn" };
                assert_eq!(result.unwrap().map(|check| check.status), [status; 5]);
            }
        }
    }
}

#[test]
fn address_lookup_errors_are_distinct_from_absent_fields() {
    let fields = ["addressLine", "city", "country"];
    for (index, &missing) in fields.iter().enumerate() {
        let mut reads = Vec::new();
        let result = has_address(|key| {
            reads.push(key.to_owned());
            if key == missing {
                Err(key.to_owned())
            } else {
                Ok(key == "city")
            }
        });
        assert_eq!(result, Err(missing.to_owned()));
        assert_eq!(reads, fields[..=index]);
    }
}

#[test]
fn plausibility_verdicts_preserve_status_and_copy() {
    let details = plausibility_details();
    assert_eq!(details.len(), 4);
    for (level, status, detail) in [
        (
            "placeholder",
            "fail",
            "The submitted details read as placeholder text.",
        ),
        (
            "thin",
            "warn",
            "The submitted details are thin for an operating business.",
        ),
        (
            "consistent",
            "pass",
            "The submitted details read as a real business.",
        ),
        (
            "strongly-consistent",
            "pass",
            "The submitted details corroborate one another.",
        ),
    ] {
        assert_eq!(
            (details[level].status, details[level].detail),
            (status, detail)
        );
    }
}

fn signal(id: &str, status: &str) -> Signal {
    Signal {
        id: id.into(),
        status: Some(status.into()),
    }
}

#[test]
fn website_and_three_structural_passes_are_independent_and_plausibility_only_caps() {
    let statuses = [
        None,
        Some("pass"),
        Some("warn"),
        Some("fail"),
        Some("skipped"),
    ];
    for website in statuses {
        for verdict in statuses {
            for count in 0..=5 {
                let mut checks = vec![
                    signal("other", "warn"),
                    signal("other", "fail"),
                    signal("other", "skipped"),
                ];
                checks.extend((0..count).map(|_| signal("other", "pass")));
                if let Some(value) = website {
                    checks.push(signal("website", value));
                }
                if let Some(value) = verdict {
                    checks.push(signal("plausibility", value));
                }
                let expected = if verdict == Some("fail") {
                    "unverified"
                } else {
                    ["unverified", "partial", "corroborated"]
                        [usize::from(website == Some("pass")) + usize::from(count > 2)]
                };
                assert_eq!(aggregate(&checks), expected);
            }
        }
    }
}

#[test]
fn first_special_rows_win_and_duplicates_never_count_as_structure() {
    let mut checks = [
        signal("website", "fail"),
        signal("website", "pass"),
        signal("plausibility", "pass"),
        signal("plausibility", "fail"),
        signal("a", "pass"),
        signal("b", "pass"),
        signal("c", "pass"),
    ];
    assert_eq!(aggregate(&checks[..6]), "unverified");
    assert_eq!(aggregate(&checks), "partial");
    checks.swap(0, 1);
    assert_eq!(aggregate(&checks), "corroborated");
    checks.swap(2, 3);
    assert_eq!(aggregate(&checks), "unverified");
}
