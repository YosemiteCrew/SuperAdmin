#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    Stored,
    Public,
}

pub fn project<C, T, E>(
    context: &mut C,
    projection: Projection,
    mut read: impl FnMut(&mut C, &'static str) -> Result<T, E>,
    truthy: impl FnOnce(&mut C, T) -> Result<bool, E>,
    get_time: impl FnOnce(&mut C, T) -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    let mut fields = Vec::with_capacity(10);
    for key in [
        "id",
        "action",
        "actorId",
        "actorEmail",
        "targetType",
        "targetId",
    ] {
        fields.push((key, read(context, key)?));
    }
    let label = read(context, "targetLabel")?;
    if truthy(context, label)? {
        fields.push(("targetLabel", read(context, "targetLabel")?));
    }
    let at = read(context, "at")?;
    match projection {
        Projection::Stored => {
            fields.push(("at", get_time(context, at)?));
            fields.push(("prevHash", read(context, "prevHash")?));
            fields.push(("hash", read(context, "hash")?));
        }
        Projection::Public => fields.push(("at", at)),
    }
    Ok(fields)
}
