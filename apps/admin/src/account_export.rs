pub const ADMIN_ROLE: &str = "super-admin";

pub fn audit_row<T, E>(
    as_target: bool,
    mut read: impl FnMut(&'static str) -> Result<T, E>,
    role: T,
) -> Result<Vec<(&'static str, T)>, E> {
    let mut fields = vec![
        ("id", read("id")?),
        ("action", read("action")?),
        ("at", read("at")?),
        ("targetType", read("targetType")?),
    ];
    if as_target {
        fields.push(("subjectLabel", read("targetLabel")?));
        fields.push(("performedBy", role));
    }
    Ok(fields)
}

pub fn actor_reference(key: &[u16], is_null: bool) -> bool {
    !is_null && key.ends_with(&[u16::from(b'B'), u16::from(b'y')])
}
