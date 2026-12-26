const MAX_NAME_LEN: usize = 100;

fn non_space(unit: &u16) -> bool {
    !char::from_u32(u32::from(*unit)).is_some_and(crate::js_space)
}

fn name(value: &[u16]) -> &[u16] {
    let Some(start) = value.iter().position(non_space) else {
        return &[];
    };
    let end = value.iter().rposition(non_space).unwrap();
    let trimmed = &value[start..=end];
    // JavaScript slices UTF-16 code units, including a possible unpaired surrogate.
    &trimmed[..trimmed.len().min(MAX_NAME_LEN)]
}

pub fn names<'a>(
    first: Option<&'a [u16]>,
    last: Option<&'a [u16]>,
) -> Option<(&'a [u16], &'a [u16])> {
    let first = name(first?);
    let last = name(last.unwrap_or_default());
    (!first.is_empty()).then_some((first, last))
}
