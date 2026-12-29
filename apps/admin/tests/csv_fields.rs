use superadmin::csv::{audit, encode, push_field, users};

#[test]
fn appends_fields_without_changing_existing_text() {
    let mut out = String::from("α,");
    push_field(&mut out, "");
    assert_eq!(out, "α,");
    push_field(&mut out, "plain🙂");
    push_field(&mut out, "a,b");
    push_field(&mut out, "a\"b");
    push_field(&mut out, "a\nb");
    assert_eq!(out, "α,plain🙂\"a,b\"\"a\"\"b\"\"a\nb\"");
}

#[test]
fn leading_triggers_are_protected_inside_quotes() {
    for trigger in ['=', '+', '-', '@', '\t', '\r'] {
        for (tail, expected) in [
            ("a,b", "a,b"),
            ("a\"b", "a\"\"b"),
            ("a\nb", "a\nb"),
            ("雪,\"α\"\n🙂", "雪,\"\"α\"\"\n🙂"),
        ] {
            let mut out = String::new();
            push_field(&mut out, &format!("{trigger}{tail}"));
            assert_eq!(out, format!("\"'{trigger}{expected}\""));
        }
    }
}

#[test]
fn embedded_triggers_do_not_add_a_prefix() {
    for trigger in ['=', '+', '-', '@', '\t', '\r'] {
        let value = format!("雪{trigger}x");
        let mut out = String::new();
        push_field(&mut out, &value);
        assert_eq!(out, value);
        let mut quoted = String::new();
        push_field(&mut quoted, &format!(" {trigger}x,🙂"));
        assert_eq!(quoted, format!("\" {trigger}x,🙂\""));
    }
}

#[test]
fn encode_preserves_header_and_row_boundaries() {
    let header = "\"A,B\",C,D";
    assert_eq!(encode(header.into(), Vec::<[&str; 3]>::new()), header);
    let rows = [["", "x\r\ny", ""], ["a", "", "b"], ["", "", ""]];
    assert_eq!(
        encode(header.into(), rows),
        "\"A,B\",C,D\n,\"x\r\ny\",\na,,b\n,,"
    );
}

#[test]
fn directory_rows_keep_five_columns() {
    let rows = [
        ["", "=α,b", "+\"x\"", "-a\nb", ""],
        ["@a,b", "", "\tx\ny", "", "\r\"z\""],
    ];
    assert_eq!(
        users(rows),
        concat!(
            "Email,Login methods,Tenants,Joined,User ID",
            "\n,\"'=α,b\",\"'+\"\"x\"\"\",\"'-a\nb\",",
            "\n\"'@a,b\",,\"'\tx\ny\",,\"'\r\"\"z\"\"\""
        )
    );
}

#[test]
fn audit_rows_keep_six_columns() {
    assert_eq!(
        audit([]),
        "Timestamp,Action,Actor,Target type,Target,Target ID"
    );
    let rows = [
        ["\rx,y", "unknown.action", "\t\"雪\"", "@a\nb", "", "=x,y"],
        ["", "-\"x\"", "", "", "+x\ny", "end"],
    ];
    assert_eq!(
        audit(rows),
        concat!(
            "Timestamp,Action,Actor,Target type,Target,Target ID",
            "\n\"'\rx,y\",unknown.action,\"'\t\"\"雪\"\"\",\"'@a\nb\",,\"'=x,y\"",
            "\n,\"'-\"\"x\"\"\",,,\"'+x\ny\",end"
        )
    );
}

#[test]
fn rows_keep_split_character_units_and_protect_leading_triggers() {
    let source = [0x40_u16, 0xd800, 0x22, 0x2c, 0xdfff];
    let mut output = vec![0x0a];
    superadmin::csv::append(&mut output, source.iter().copied());
    assert_eq!(
        output,
        [
            0x0a, 0x22, 0x27, 0x40, 0xd800, 0x22, 0x22, 0x2c, 0xdfff, 0x22
        ]
    );
}
