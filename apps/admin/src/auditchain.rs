use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    InBounds,
    HasHash,
    AnyHash,
    ContentMatches,
    HasOlder,
    OlderHasHash,
    Genesis,
    LinkMatches,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Failure {
    HeadUnchained,
    ContentAltered,
    LinkBroken,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Status {
    pub length: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Failure>,
}

pub fn verify<E>(mut check: impl FnMut(Check, usize) -> Result<bool, E>) -> Result<Status, E> {
    use Check::*;
    let mut length = 0;
    while check(InBounds, length)? {
        if !check(HasHash, length)? {
            return Ok(Status {
                length: 0,
                reason: check(AnyHash, length)?.then_some(Failure::HeadUnchained),
            });
        }
        if !check(ContentMatches, length)? {
            return Ok(Status {
                length,
                reason: Some(Failure::ContentAltered),
            });
        }
        if check(HasOlder, length + 1)? {
            if !check(OlderHasHash, length + 1)? {
                let genesis = check(Genesis, length)?;
                return Ok(Status {
                    length: length + usize::from(genesis),
                    reason: (!genesis).then_some(Failure::LinkBroken),
                });
            }
            if !check(LinkMatches, length)? {
                return Ok(Status {
                    length,
                    reason: Some(Failure::LinkBroken),
                });
            }
        }
        length += 1;
    }
    Ok(Status {
        length,
        reason: None,
    })
}
