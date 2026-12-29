#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Lead,
    ContactRequest,
    Consent,
    Event,
    DataRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Value(&'static str),
    Date(&'static str, &'static str),
    NullableDate(&'static str),
    Rows(&'static str, Projection),
}

pub fn is_erased_key(value: &str) -> bool {
    value == "[erased]" || value.starts_with("[erased]:")
}

impl Projection {
    pub fn fields(self) -> &'static [Field] {
        use Field::*;
        match self {
            Self::Lead => &[
                Value("id"),
                Value("email"),
                Value("name"),
                Value("company"),
                Value("phone"),
                Value("newsletterConsent"),
                NullableDate("consentAt"),
                Value("consentSource"),
                Date("createdAt", "createdAt"),
                Rows("requests", Self::ContactRequest),
            ],
            Self::ContactRequest => &[
                Value("id"),
                Value("subject"),
                Value("message"),
                Value("sourceUrl"),
                Value("status"),
                Date("createdAt", "createdAt"),
            ],
            Self::Consent => &[
                Value("id"),
                Value("consentId"),
                Value("userId"),
                Date("createdAt", "createdAt"),
                Rows("events", Self::Event),
            ],
            Self::Event => &[
                Value("category"),
                Value("granted"),
                Value("source"),
                Value("policyVersion"),
                Value("userAgent"),
                Date("createdAt", "at"),
            ],
            Self::DataRequest => &[
                Value("id"),
                Value("type"),
                Value("status"),
                Value("notes"),
                Date("receivedAt", "receivedAt"),
                Date("dueAt", "dueAt"),
                NullableDate("fulfilledAt"),
            ],
        }
    }
}
