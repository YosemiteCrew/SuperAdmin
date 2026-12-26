pub fn push_field(out: &mut String, value: &str) {
    let quote = value.contains([',', '"', '\n']);
    if quote {
        out.push('"');
    }
    if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        out.push('\'');
    }
    if quote {
        out.push_str(&value.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(value);
    }
}

pub fn encode(
    mut output: String,
    rows: impl IntoIterator<Item = impl IntoIterator<Item = impl AsRef<str>>>,
) -> String {
    for row in rows {
        output.push('\n');
        for (column, field) in row.into_iter().enumerate() {
            if column != 0 {
                output.push(',');
            }
            push_field(&mut output, field.as_ref());
        }
    }
    output
}

pub fn users<'a>(rows: impl IntoIterator<Item = [&'a str; 5]>) -> String {
    encode(
        "Email,Login methods,Tenants,Joined,User ID".to_owned(),
        rows,
    )
}

pub fn audit<'a>(rows: impl IntoIterator<Item = [&'a str; 6]>) -> String {
    encode(
        "Timestamp,Action,Actor,Target type,Target,Target ID".to_owned(),
        rows,
    )
}
