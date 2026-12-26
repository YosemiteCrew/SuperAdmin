use std::ops::Range;

pub const TENANT: &str = "public";
pub const LIMIT: usize = 5;
pub const ORDER: [&str; 2] = ["users", "organizations"];

pub fn query_range(raw: &[u16]) -> Option<Range<usize>> {
    let non_space = |&unit: &u16| !char::from_u32(unit.into()).is_some_and(crate::js_space);
    let start = raw.iter().position(non_space)?;
    let end = (raw.iter().rposition(non_space)? + 1).min(start + 100);
    (end - start >= 2).then_some(start..end)
}

#[derive(Clone, Copy)]
pub enum Kind {
    User,
    Organization,
}

#[derive(Debug, PartialEq)]
pub enum Field {
    Id,
    FirstEmail,
    Name,
    Href(&'static str),
}

pub struct Hit<T> {
    pub id: T,
    pub kind: &'static str,
    pub title: T,
    pub href: T,
}

impl Kind {
    pub fn project<T, E>(self, mut read: impl FnMut(Field) -> Result<T, E>) -> Result<Hit<T>, E> {
        let (kind, title, path) = match self {
            Self::User => ("user", Field::FirstEmail, "/users/"),
            Self::Organization => ("organization", Field::Name, "/organizations/"),
        };
        Ok(Hit {
            id: read(Field::Id)?,
            kind,
            title: read(title)?,
            href: read(Field::Href(path))?,
        })
    }
}
