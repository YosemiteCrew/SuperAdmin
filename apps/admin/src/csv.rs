pub const USERS_HEADER: &str = "Email,Login methods,Tenants,Joined,User ID";
pub const AUDIT_HEADER: &str = "Timestamp,Action,Actor,Target type,Target,Target ID";

pub fn push_field(out: &mut String, value: &str) {
    append(out, value.chars());
}

pub fn append<T>(out: &mut impl Extend<T>, value: impl Clone + Iterator<Item = T>)
where
    T: From<u8> + Copy + Eq,
{
    let quote = T::from(b'"');
    let quoted = value
        .clone()
        .any(|c| c == quote || c == T::from(b',') || c == T::from(b'\n'));
    if quoted {
        out.extend([quote]);
    }
    if let Some(first) = value.clone().next()
        && b"=+-@\t\r".iter().any(|&c| first == T::from(c))
    {
        out.extend([T::from(b'\'')]);
    }
    if quoted {
        for c in value {
            out.extend([c]);
            if c == quote {
                out.extend([c]);
            }
        }
        out.extend([quote]);
    } else {
        out.extend(value);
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
    encode(USERS_HEADER.to_owned(), rows)
}

pub fn audit<'a>(rows: impl IntoIterator<Item = [&'a str; 6]>) -> String {
    encode(AUDIT_HEADER.to_owned(), rows)
}
