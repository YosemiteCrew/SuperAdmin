const BASE: &str = "/v1/super-admin/businesses";

#[derive(Debug, PartialEq, Eq)]
pub enum Operation {
    List,
    Detail,
    Members,
    Update,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Response {
    Collection(&'static str),
    Record(&'static str),
    Ignore,
}

pub struct Request {
    pub path: String,
    pub response: Response,
    pub copy_config: bool,
}

impl Operation {
    pub fn request<E>(&self, encode_id: impl FnOnce() -> Result<String, E>) -> Result<Request, E> {
        let path = match self {
            Self::List => BASE.to_owned(),
            Self::Members => format!("{BASE}/{}/members", encode_id()?),
            Self::Detail | Self::Update => format!("{BASE}/{}", encode_id()?),
        };
        let response = match self {
            Self::List => Response::Collection("businesses"),
            Self::Members => Response::Collection("members"),
            Self::Detail => Response::Record("business"),
            Self::Update => Response::Ignore,
        };
        Ok(Request {
            path,
            response,
            copy_config: *self == Self::List,
        })
    }
}

// Keep supplied text in its original representation, including unpaired UTF-16 units.
pub fn load_message<T>(
    base: Option<T>,
    production: bool,
    detail: Option<T>,
    mut literal: impl FnMut(&str) -> T,
) -> Vec<T> {
    let url = base.unwrap_or_else(|| {
        literal(if production {
            "(empty NEXT_PUBLIC_API_URL)"
        } else {
            "(empty NEXT_PUBLIC_DEV_API_URL)"
        })
    });
    let mut parts = vec![
        literal("Couldn't reach the platform backend at "),
        url,
        literal(BASE),
        literal("."),
    ];
    if let Some(reason) = detail {
        parts.extend([literal(" Error: "), reason]);
    }
    parts
}
