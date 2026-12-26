pub const SUBJECT: &[&str] = &["id", "consentId", "userId", "email", "updatedAt"];
pub const HISTORY: &[&str] = &[
    "id",
    "category",
    "granted",
    "source",
    "policyVersion",
    "createdAt",
];
pub const UNSET: &str = "unset";

pub fn project<T, E>(
    keys: &'static [&'static str],
    mut read: impl FnMut(&'static str) -> Result<T, E>,
) -> Result<Vec<(&'static str, T)>, E> {
    keys.iter().map(|&key| Ok((key, read(key)?))).collect()
}

pub fn decision<K, E>(
    categories: &[String],
    category: Option<&str>,
    read: impl FnOnce() -> Result<(K, bool), E>,
) -> Result<Option<(K, &'static str)>, E> {
    if categories.iter().any(|key| Some(key.as_str()) == category) {
        let (key, granted) = read()?;
        Ok(Some((key, if granted { "granted" } else { "withdrawn" })))
    } else {
        Ok(None)
    }
}
