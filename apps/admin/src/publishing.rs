#[derive(Debug, PartialEq, Eq)]
pub enum Field {
    Text(&'static str),
    Bool(bool),
    Input(&'static str),
}

use Field::{Bool, Input, Text};

#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub fields: &'static [(&'static str, Field)],
}

pub fn outcome(ok: bool, reason: &str) -> Response {
    if ok {
        Response {
            status: 200,
            fields: &[("publishId", Input("publishId")), ("mode", Input("mode"))],
        }
    } else if reason == "not_connected" {
        Response {
            status: 409,
            fields: &[("error", Text("TikTok is not connected"))],
        }
    } else {
        Response {
            status: 422,
            fields: &[
                (
                    "error",
                    Text("This account cannot post at that privacy level right now"),
                ),
                ("allowed", Input("allowed")),
            ],
        }
    }
}

pub fn instagram_outcome<E>(
    ok: bool,
    mut tag: impl FnMut() -> Result<String, E>,
) -> Result<Response, E> {
    Ok(match ok {
        true if tag()? == "published" => Response {
            status: 200,
            fields: &[("state", Text("published")), ("mediaId", Input("mediaId"))],
        },
        true if tag()? == "already_published" => Response {
            status: 200,
            fields: &[
                ("state", Text("published")),
                ("alreadyPublished", Bool(true)),
            ],
        },
        true => Response {
            status: 202,
            fields: &[
                ("state", Text("processing")),
                ("containerId", Input("containerId")),
            ],
        },
        false if tag()? == "not_connected" => Response {
            status: 409,
            fields: &[("error", Text("Instagram is not connected"))],
        },
        false if tag()? == "container_expired" => Response {
            status: 410,
            fields: &[(
                "error",
                Text(
                    "The Instagram container expired before it could be published. Create the post again.",
                ),
            )],
        },
        false => Response {
            status: 502,
            fields: &[
                ("error", Text("Instagram could not process the video")),
                ("detail", Input("detail")),
            ],
        },
    })
}

pub fn failure(api_error: bool) -> Response {
    if api_error {
        Response {
            status: 502,
            fields: &[("error", Input("message")), ("code", Input("code"))],
        }
    } else {
        Response {
            status: 500,
            fields: &[("error", Text("Publishing failed"))],
        }
    }
}
