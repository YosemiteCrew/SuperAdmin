use serde_json::{json, to_value};
use superadmin::systemsettings::{system_rows, valid_email};

#[test]
fn separators_require_one_at_and_a_final_domain_dot() {
    for shape in ["XAXDX", "DAXDDX", "XADDX", "XDAXDXDX"] {
        assert!(valid_email(shape));
    }
    for shape in ["", "XXX", "AXDX", "XAXADX", "XAX", "XADXX", "XAXDXD"] {
        assert!(!valid_email(shape));
    }
}

#[test]
fn length_counts_trimmed_units_and_rejects_internal_spaces() {
    assert!(valid_email(&format!("  {}AXDX  ", "X".repeat(250))));
    assert!(!valid_email(&format!("{}AXDX", "X".repeat(251))));
    assert!(!valid_email("X XAXDX"));
}

#[test]
fn rows_keep_order_sources_and_build_width() {
    assert_eq!(
        to_value(system_rows(true, true, true)).unwrap(),
        json!([
            {"label":"Environment","source":"environment"},
            {"label":"Build","source":"build","value":7},
            {"label":"Organizations backend","source":"text","value":"Connected"},
            {"label":"SuperTokens core","source":"host"},
            {"label":"Audit view","source":"text","value":"Complete append-only history"}
        ])
    );
}

#[test]
fn missing_fields_have_independent_defaults() {
    let rows = to_value(system_rows(false, false, false)).unwrap();
    assert_eq!(rows[0]["value"], "development");
    assert_eq!(rows[1]["value"], "local");
    assert_eq!(rows[2]["value"], "Not configured (set NEXT_PUBLIC_API_URL)");
    assert_eq!(
        to_value(system_rows(false, true, false)).unwrap()[1]["source"],
        "build"
    );
    assert_eq!(
        to_value(system_rows(true, false, false)).unwrap()[0]["source"],
        "environment"
    );
}
