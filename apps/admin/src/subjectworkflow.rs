pub const SECTION_LIMIT: u32 = 500;

pub fn valid_request_id(length: Option<usize>) -> bool {
    length.is_some_and(|n| n > 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Export,
    Authorize,
    Erased,
}

impl Event {
    pub fn action(self) -> &'static str {
        match self {
            Self::Export => "privacy.subject_export",
            Self::Authorize => "privacy.subject_erase_authorize",
            Self::Erased => "privacy.subject_erase",
        }
    }

    pub fn authorization(request_type: Option<&str>) -> Option<Self> {
        (request_type == Some("erasure")).then_some(Self::Authorize)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Submissions,
    Subjects,
    Events,
    Requests,
}

impl Section {
    pub fn order_key(self) -> &'static str {
        match self {
            Self::Submissions | Self::Subjects => "createdAt",
            Self::Events => "seq",
            Self::Requests => "receivedAt",
        }
    }
}

pub fn counts<T>(
    [leads, contacts, subjects, events, requests]: [T; 5],
) -> (Counts<T, 2>, Counts<T, 3>) {
    (
        [("contactLeads", leads), ("contactRequests", contacts)],
        [
            ("consentSubjects", subjects),
            ("consentEvents", events),
            ("dataRequests", requests),
        ],
    )
}

pub type Counts<T, const N: usize> = [(&'static str, T); N];
