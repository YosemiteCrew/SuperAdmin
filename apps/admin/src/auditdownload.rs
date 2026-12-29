#[derive(Debug, PartialEq, Eq)]
pub enum Filter {
    Action,
    Search,
    Date(&'static str),
}

pub fn query<T, E>(
    mut parse: impl FnMut(&'static str, Filter) -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    Ok(vec![
        ("action", parse("action", Filter::Action)?),
        ("search", parse("search", Filter::Search)?),
        ("from", parse("from", Filter::Date("start"))?),
        ("to", parse("to", Filter::Date("end"))?),
    ])
}

#[derive(Debug, PartialEq, Eq)]
pub enum Cell {
    Timestamp,
    ActionLabel,
    Field(&'static str),
}

pub fn row<C, T, E>(
    context: &mut C,
    mut read: impl FnMut(&mut C, Cell) -> Result<T, E>,
    missing: impl Fn(&mut C, &T) -> bool,
    empty: T,
) -> Result<[T; 6], E> {
    use Cell::{ActionLabel, Field, Timestamp};
    let timestamp = read(context, Timestamp)?;
    let mut action = read(context, ActionLabel)?;
    if missing(context, &action) {
        action = read(context, Field("action"))?;
    }
    let actor = read(context, Field("actorEmail"))?;
    let kind = read(context, Field("targetType"))?;
    let mut target = read(context, Field("targetLabel"))?;
    if missing(context, &target) {
        target = empty;
    }
    Ok([
        timestamp,
        action,
        actor,
        kind,
        target,
        read(context, Field("targetId"))?,
    ])
}
