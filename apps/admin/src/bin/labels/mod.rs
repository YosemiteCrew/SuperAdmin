use serde::{Serialize, Serializer};
use std::io::{self, Write};

pub struct Ordered<T: 'static>(pub &'static [(&'static str, T)]);

impl<T: Serialize> Serialize for Ordered<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(key, value)| (key, value)))
    }
}

pub fn projection(value: &impl Serialize) -> serde_json::Result<String> {
    Ok(format!("{}\n", serde_json::to_string_pretty(value)?))
}

pub fn emit(value: &impl Serialize) -> io::Result<()> {
    io::stdout().lock().write_all(projection(value)?.as_bytes())
}
