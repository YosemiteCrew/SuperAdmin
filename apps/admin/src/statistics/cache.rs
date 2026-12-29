/// The last successful signup statistics fetch, timed from request start.
pub struct Cache<T> {
    entry: Option<(f64, T)>,
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Cache<T> {
    pub fn new() -> Self {
        Self { entry: None }
    }

    pub fn get(&self, now: f64) -> Option<&T> {
        let (fetched_at, value) = self.entry.as_ref()?;
        (!super::expired(now - fetched_at)).then_some(value)
    }

    /// Publish on successful completion, even if another request started later.
    pub fn put(&mut self, fetched_at: f64, value: T) -> Option<T> {
        self.entry.replace((fetched_at, value)).map(|(_, old)| old)
    }

    pub fn clear(&mut self) -> Option<T> {
        self.entry.take().map(|(_, old)| old)
    }
}
