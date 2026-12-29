use serde::Serialize;

pub const TTL_MS: u32 = 86_400_000;
pub const CAP: usize = 50;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub ttl_ms: u32,
    pub lock_id: u32,
    pub store_id: &'static str,
    pub key: &'static str,
    pub marker: &'static str,
    pub skip_duplicates: bool,
}

pub const POLICY: Policy = Policy {
    ttl_ms: TTL_MS,
    lock_id: 141,
    store_id: "superadmin:invites",
    key: "invites",
    marker: "invites",
    skip_duplicates: true,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub order_by: [serde_json::Value; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub select: Option<serde_json::Value>,
}

pub fn query(stale: bool) -> Query {
    use serde_json::json;
    Query {
        order_by: [json!({"createdAt":"desc"}), json!({"id":"desc"})],
        take: (!stale).then_some(CAP),
        skip: stale.then_some(CAP),
        select: stale.then(|| json!({"id":true})),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Time,
    OptionalText,
    OptionalTime,
}

pub const FIELDS: [(&str, Kind); 12] = [
    ("id", Kind::Text),
    ("token", Kind::Text),
    ("email", Kind::Text),
    ("createdBy", Kind::Text),
    ("createdByEmail", Kind::Text),
    ("createdAt", Kind::Time),
    ("expiresAt", Kind::Time),
    ("usedAt", Kind::OptionalTime),
    ("usedBy", Kind::OptionalText),
    ("usedByEmail", Kind::OptionalText),
    ("revokedAt", Kind::OptionalTime),
    ("revokedBy", Kind::OptionalText),
];

pub fn valid_legacy<E>(
    mut check: impl FnMut(&'static str, Kind) -> Result<bool, E>,
) -> Result<bool, E> {
    for (name, kind) in FIELDS {
        if matches!(kind, Kind::Text | Kind::Time) && !check(name, kind)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Conversion {
    Keep,
    ToDate,
    ReadDate,
    Null,
}

pub fn legacy_field(kind: Kind, truthy: bool, nullish: bool) -> Conversion {
    match kind {
        Kind::Text => Conversion::Keep,
        Kind::Time => Conversion::ToDate,
        Kind::OptionalText if !nullish => Conversion::Keep,
        Kind::OptionalTime if truthy => Conversion::ReadDate,
        _ => Conversion::Null,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RecordField {
    Keep,
    ReadAgain,
    Millis,
    Omit,
}

pub fn record_field(kind: Kind, truthy: bool) -> RecordField {
    match kind {
        Kind::Text => RecordField::Keep,
        Kind::Time => RecordField::Millis,
        _ if !truthy => RecordField::Omit,
        Kind::OptionalText => RecordField::ReadAgain,
        Kind::OptionalTime => RecordField::Millis,
    }
}

pub fn find_match<T, E>(
    len: u32,
    mut check: impl FnMut(u32) -> Result<Option<T>, E>,
) -> Result<Option<T>, E> {
    for index in 0..len {
        if let Some(row) = check(index)? {
            return Ok(Some(row));
        }
    }
    Ok(None)
}

#[derive(Debug, PartialEq)]
pub enum Input {
    Id,
    Param(&'static str),
    Date(f64),
}

#[derive(Debug, PartialEq)]
pub enum UpdateInput {
    Param(&'static str),
    Now,
}

pub type Fields<T> = Vec<(&'static str, T)>;

pub fn create<T, E>(now: f64, mut get: impl FnMut(Input) -> Result<T, E>) -> Result<Fields<T>, E> {
    use Input::*;
    Ok(vec![
        ("id", get(Id)?),
        ("token", get(Id)?),
        ("email", get(Param("email"))?),
        ("createdBy", get(Param("createdBy"))?),
        ("createdByEmail", get(Param("createdByEmail"))?),
        ("createdAt", get(Date(now))?),
        ("expiresAt", get(Date(now + f64::from(TTL_MS)))?),
    ])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Claim,
    Release,
    Revoke,
}

#[derive(Debug, PartialEq)]
pub enum Term<T> {
    Equals(T),
    Null,
    NotNull,
    Greater(T),
    Value(T),
}

#[derive(Debug, PartialEq)]
pub struct Update<T> {
    pub filter: Fields<Term<T>>,
    pub data: Fields<Term<T>>,
}

pub fn update<T, E>(
    change: Change,
    mut get: impl FnMut(UpdateInput) -> Result<T, E>,
) -> Result<Update<T>, E> {
    use Term::*;
    use UpdateInput::*;
    let key = match change {
        Change::Revoke => ("id", Equals(get(Param("inviteId"))?)),
        _ => ("token", Equals(get(Param("token"))?)),
    };
    if change == Change::Release {
        return Ok(Update {
            filter: vec![
                key,
                ("usedBy", Equals(get(Param("usedBy"))?)),
                ("usedAt", NotNull),
                ("revokedAt", Null),
            ],
            data: vec![("usedAt", Null), ("usedBy", Null), ("usedByEmail", Null)],
        });
    }
    let filter = vec![
        key,
        ("usedAt", Null),
        ("revokedAt", Null),
        ("expiresAt", Greater(get(Now)?)),
    ];
    let data = if change == Change::Claim {
        vec![
            ("usedAt", Value(get(Now)?)),
            ("usedBy", Value(get(Param("usedBy"))?)),
            ("usedByEmail", Value(get(Param("usedByEmail"))?)),
        ]
    } else {
        vec![
            ("revokedAt", Value(get(Now)?)),
            ("revokedBy", Value(get(Param("revokedBy"))?)),
        ]
    };
    Ok(Update { filter, data })
}

pub fn has_rows(count: f64) -> bool {
    count > 0.0
}
