use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Directory {
    Roles,
    Users,
}

pub fn directory(audience: Option<&str>) -> Directory {
    match audience {
        Some("admins") => Directory::Roles,
        _ => Directory::Users,
    }
}

pub fn require_role_list(status: Option<&str>) -> Result<(), &'static str> {
    match status {
        Some("OK") => Ok(()),
        _ => Err("Could not resolve the super-admin role holders."),
    }
}

pub struct Page<T, U> {
    pub tenant: T,
    pub limit: u32,
    pub token: U,
}

pub fn page<T, U>(
    tenant: T,
    token: Option<U>,
    present: impl FnOnce(&U) -> bool,
) -> Option<Page<T, Option<U>>> {
    if token.as_ref().is_some_and(|t| !present(t)) {
        return None;
    }
    Some(Page {
        tenant,
        limit: 500,
        token,
    })
}

pub fn first_email<T, E>(
    source: Directory,
    mut read: impl FnMut(usize) -> Result<T, E>,
    present: impl FnOnce(&T) -> bool,
) -> Result<Option<T>, E> {
    let first = read(0)?;
    match source {
        Directory::Roles => Ok(Some(first)),
        Directory::Users if present(&first) => read(0).map(Some),
        Directory::Users => Ok(None),
    }
}

#[derive(Default)]
pub struct Emails(HashSet<Vec<u16>>);

impl Emails {
    pub fn include(&mut self, email: Vec<u16>) -> bool {
        !email.is_empty() && self.0.insert(email)
    }
}

pub fn start_sync(configured: bool) -> Result<&'static str, &'static str> {
    if configured {
        Ok("all")
    } else {
        Err("Plunk is not configured on the server.")
    }
}

pub fn check_contacts(count: Option<f64>) -> Result<(), &'static str> {
    match count {
        None => Err("Failed to fetch the contact list."),
        Some(0.0) => Err("No contacts to sync."),
        Some(_) => Ok(()),
    }
}

pub struct Completion<T, N> {
    pub actor: T,
    pub action: &'static str,
    pub target_type: &'static str,
    pub target_id: &'static str,
    pub label: String,
    pub path: &'static str,
    pub synced: N,
    pub failed: N,
}

pub fn complete<T, N, E>(
    actor: T,
    synced: N,
    failed: N,
    mut display: impl FnMut(&N) -> Result<String, E>,
) -> Result<Completion<T, N>, E> {
    Ok(Completion {
        actor,
        action: "crm.contact_sync",
        target_type: "system",
        target_id: "plunk",
        label: format!(
            "Plunk ({} synced, {} failed)",
            display(&synced)?,
            display(&failed)?
        ),
        path: "/crm",
        synced,
        failed,
    })
}
