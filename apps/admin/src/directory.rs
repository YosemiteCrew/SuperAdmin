#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure(pub u16, pub &'static str);

pub(crate) const HTTPS: &str = "https:";
pub const INVALID_JSON: Failure = Failure(400, "Invalid JSON body");
pub const INVALID_LISTED: Failure = Failure(400, "`listed` must be a boolean");
pub const CONFLICT: Failure = Failure(
    409,
    "`actorUri` is already registered to another organisation",
);
const HANDLE_DOMAIN: Failure =
    Failure(403, "`handle` must name an account on this instance domain");

pub fn clean_string(mut value: Vec<u16>, max: usize) -> Option<Vec<u16>> {
    value.retain(|&c| c > 31 && c != 127);
    let visible = |&unit: &u16| !char::from_u32(unit.into()).is_some_and(crate::js_space);
    let start = value.iter().position(visible)?;
    let end = value.iter().rposition(visible)? + 1;
    (end - start <= max).then(|| value[start..end].to_vec())
}

#[derive(Debug, PartialEq, Eq)]
pub struct Listing {
    pub name: Vec<u16>,
    pub handle: Vec<u16>,
    pub uri: Vec<u16>,
}

pub fn listing<C, E>(
    context: &mut C,
    name: Vec<u16>,
    handle: Vec<u16>,
    uri: Vec<u16>,
    mut same_domain: impl FnMut(&mut C, &[u16]) -> Result<bool, E>,
    parse: impl FnOnce(&mut C, &[u16]) -> Result<Option<(String, Vec<u16>)>, E>,
) -> Result<Result<Listing, Failure>, E> {
    let name = clean_string(name, 120);
    let handle = clean_string(handle, 120);
    let uri = clean_string(uri, 512);
    let Some(name) = name else {
        return Ok(Err(Failure(400, "`orgName` is required to list")));
    };
    let Some(handle) = handle else {
        return Ok(Err(Failure(400, "`handle` is required to list")));
    };
    let mut parts = handle.split(|&u| u == u16::from(b'@'));
    let (Some([]), Some(account), Some(host), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Ok(Err(HANDLE_DOMAIN));
    };
    if account.is_empty() || !same_domain(context, host)? {
        return Ok(Err(HANDLE_DOMAIN));
    }
    let Some(uri) = uri else {
        return Ok(Err(Failure(400, "`actorUri` is required to list")));
    };
    let Some((protocol, hostname)) = parse(context, &uri)? else {
        return Ok(Err(Failure(400, "`actorUri` is not a valid URL")));
    };
    if protocol != HTTPS {
        return Ok(Err(Failure(400, "`actorUri` must be https")));
    }
    if !same_domain(context, &hostname)? {
        return Ok(Err(Failure(
            403,
            "`actorUri` must be hosted on this instance domain",
        )));
    }
    Ok(Ok(Listing { name, handle, uri }))
}
