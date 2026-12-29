use std::collections::HashSet;

pub fn lookups(keys: &[u32]) -> Vec<usize> {
    let mut seen = HashSet::new();
    (0..keys.len()).filter(|&i| seen.insert(keys[i])).collect()
}

pub fn matches(wanted: u32, candidate: Option<u32>) -> bool {
    candidate == Some(wanted)
}

pub fn select<C, E>(
    context: &mut C,
    find: impl FnOnce(&mut C) -> Result<bool, E>,
    project: impl FnOnce(&mut C) -> Result<(), E>,
) -> Result<(), E> {
    if find(context)? {
        project(context)?;
    }
    Ok(())
}

pub fn linked(present: &[bool]) -> Vec<usize> {
    (0..present.len()).filter(|&i| present[i]).collect()
}
