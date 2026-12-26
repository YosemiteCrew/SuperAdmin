pub const PATH: &str = "/crm/requests";
pub const CONFLICT: &str = "Someone else already updated this request. Its current status is shown below - review it and try again.";

#[derive(Debug, PartialEq)]
pub struct Change<T> {
    pub id: T,
    pub status: T,
    pub expected: T,
    pub actor: T,
}

impl<T: Copy> Change<T> {
    pub fn validate<E>(
        &self,
        has_id: bool,
        mut known: impl FnMut(T) -> Result<bool, E>,
    ) -> Result<Option<&'static str>, E> {
        if !has_id {
            return Ok(Some("Invalid request id."));
        }
        if !known(self.status)? || !known(self.expected)? {
            return Ok(Some("Invalid status."));
        }
        Ok(None)
    }

    pub fn conditions(&self) -> [(&'static str, T); 2] {
        [("id", self.id), ("status", self.expected)]
    }

    pub fn updates(&self) -> [(&'static str, T); 2] {
        [("status", self.status), ("handledBy", self.actor)]
    }

    pub fn event(&self, action: T, kind: T) -> [(&'static str, T); 5] {
        [
            ("action", action),
            ("actorId", self.actor),
            ("targetType", kind),
            ("targetId", self.id),
            ("targetLabel", self.status),
        ]
    }
}

pub fn applied(count: f64) -> bool {
    count > 0.0
}
