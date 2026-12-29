use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub enum Address<T> {
    Selected(T, Range<usize>),
    Shared(&'static str),
}

fn trimmed(units: &[u16]) -> Option<Range<usize>> {
    let keep = |&unit: &u16| !char::from_u32(u32::from(unit)).is_some_and(crate::js_space);
    let end = units.iter().rposition(keep)? + 1;
    let start = units.iter().take_while(|unit| !keep(unit)).count();
    Some(start..end)
}

fn nearest(units: &[u16]) -> Option<Range<usize>> {
    let mut end = units.len();
    for hop in units.rsplit(|&unit| unit == u16::from(b',')) {
        let offset = end - hop.len();
        if let Some(range) = trimmed(hop) {
            return Some(offset + range.start..offset + range.end);
        }
        end = offset.saturating_sub(1);
    }
    None
}

pub fn select<T, E>(
    mut read: impl FnMut(&'static str) -> Result<Option<(T, Vec<u16>)>, E>,
) -> Result<Address<T>, E> {
    if let Some((source, units)) = read("x-forwarded-for")?
        && let Some(range) = nearest(&units)
    {
        return Ok(Address::Selected(source, range));
    }
    if let Some((source, units)) = read("x-real-ip")?
        && let Some(range) = trimmed(&units)
    {
        return Ok(Address::Selected(source, range));
    }
    Ok(Address::Shared("unknown"))
}
