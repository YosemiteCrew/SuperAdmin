/// Zero-based palette index for an administrator email or user id.
pub fn tone(seed: &[u16]) -> u8 {
    let mut hash = 0;
    for unit in char::decode_utf16(seed.iter().copied()) {
        let point = unit.map_or_else(|err| u32::from(err.unpaired_surrogate()), u32::from);
        hash = (hash + point) % 255;
    }
    (hash % 3) as u8
}

/// Uppercase the returned units together.
pub fn user_initials(email: &[u16]) -> Vec<u16> {
    let local = email
        .split(|&c| c == b'@' as u16)
        .next()
        .unwrap_or_default();
    if local.is_empty() {
        return vec!['—' as u16];
    }
    let mut initials = local
        .split(|&c| [b'.' as u16, b'_' as u16, b'-' as u16].contains(&c))
        .filter_map(|part| part.first().copied());
    match (initials.next(), initials.next()) {
        (Some(a), Some(b)) => vec![a, b],
        _ => local.iter().take(2).copied().collect(),
    }
}

fn space(unit: u16) -> bool {
    char::from_u32(unit.into()).is_some_and(crate::js_space)
}

/// Uppercase each returned unit separately.
pub fn admin_initials(name: &[u16], email: &[u16]) -> Vec<u16> {
    // Trailing whitespace can only add empty fields after the last letter.
    let source = match name.iter().position(|&c| !space(c)) {
        Some(start) => &name[start..],
        None => email,
    };
    let letters: Vec<_> = source
        .split(|&c| space(c) || c == b'@' as u16)
        .take(2)
        .filter_map(|part| part.first().copied())
        .collect();
    if letters.is_empty() {
        vec![b'?' as u16]
    } else {
        letters
    }
}
