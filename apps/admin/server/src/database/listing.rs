use super::{Database, TIMEOUT};
use crate::directory::DirectoryUnavailable;
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use superadmin::directory::{CONFLICT, Listing};
use tokio_postgres::error::SqlState;

const OWNER: &str = r#"SELECT "orgId" FROM "superadmin"."APDirectoryListing"
WHERE "actorUri" = $1"#;

const UNLIST: &str = r#"UPDATE "superadmin"."APDirectoryListing"
SET "listed" = FALSE, "updatedAt" = $2
WHERE "orgId" = $1"#;

const SAVE: &str = r#"INSERT INTO "superadmin"."APDirectoryListing"
("id", "orgId", "instanceHost", "actorUri", "orgName", "handle", "listed", "updatedAt")
VALUES ($1, $2, $3, $4, $5, $6, TRUE, $7)
ON CONFLICT ("orgId") DO UPDATE SET
"instanceHost" = EXCLUDED."instanceHost",
"actorUri" = EXCLUDED."actorUri",
"orgName" = EXCLUDED."orgName",
"handle" = EXCLUDED."handle",
"listed" = TRUE,
"updatedAt" = EXCLUDED."updatedAt""#;

#[derive(Debug, PartialEq, Eq)]
pub enum ListingResult {
    Published,
    Hidden,
    Conflict,
}

impl IntoResponse for ListingResult {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct State {
            listed: bool,
        }

        #[derive(Serialize)]
        struct Failed {
            error: &'static str,
        }

        if self == Self::Conflict {
            (StatusCode::CONFLICT, Json(Failed { error: CONFLICT.1 })).into_response()
        } else {
            Json(State {
                listed: self == Self::Published,
            })
            .into_response()
        }
    }
}

struct Fields {
    uri: String,
    name: String,
    handle: String,
}

impl TryFrom<Listing> for Fields {
    type Error = DirectoryUnavailable;

    fn try_from(value: Listing) -> Result<Self, Self::Error> {
        let text = |units: &[u16]| String::from_utf16(units).map_err(|_| DirectoryUnavailable);
        Ok(Self {
            uri: text(&value.uri)?,
            name: text(&value.name)?,
            handle: text(&value.handle)?,
        })
    }
}

type Outcome = Result<ListingResult, DirectoryUnavailable>;

async fn publish(
    org_id: &str,
    listing: Listing,
    owner: impl AsyncFnOnce(&str) -> Result<Option<String>, DirectoryUnavailable>,
    save: impl AsyncFnOnce(Fields) -> Outcome,
) -> Outcome {
    let fields = Fields::try_from(listing)?;
    if owner(&fields.uri).await?.is_some_and(|id| id != org_id) {
        return Ok(ListingResult::Conflict);
    }
    save(fields).await
}

fn write_failure(code: &SqlState, constraint: Option<&str>) -> Outcome {
    if *code == SqlState::UNIQUE_VIOLATION && constraint == Some("APDirectoryListing_actorUri_key")
    {
        Ok(ListingResult::Conflict)
    } else {
        Err(DirectoryUnavailable)
    }
}

fn updated_at(now: SystemTime) -> Result<SystemTime, DirectoryUnavailable> {
    let elapsed = now
        .duration_since(UNIX_EPOCH)
        .map_err(|_| DirectoryUnavailable)?;
    let millis = u64::try_from(elapsed.as_millis()).map_err(|_| DirectoryUnavailable)?;
    Ok(UNIX_EPOCH + Duration::from_millis(millis))
}

fn hidden(rows: u64) -> Outcome {
    match rows {
        0 | 1 => Ok(ListingResult::Hidden),
        _ => Err(DirectoryUnavailable),
    }
}

impl Database {
    async fn listing_client(&self) -> Result<deadpool_postgres::Client, DirectoryUnavailable> {
        tokio::time::timeout(TIMEOUT, self.0.get())
            .await
            .map_err(|_| DirectoryUnavailable)?
            .map_err(|_| DirectoryUnavailable)
    }

    pub async fn hide_clinic(&self, org_id: &str) -> Outcome {
        let client = self.listing_client().await?;
        let count = client
            .execute(UNLIST, &[&org_id, &updated_at(SystemTime::now())?])
            .await
            .map_err(|_| DirectoryUnavailable)?;
        hidden(count)
    }

    pub async fn publish_clinic(
        &self,
        org_id: &str,
        instance_host: &str,
        listing: Listing,
        create_id: impl FnOnce() -> String,
    ) -> Outcome {
        let client = self.listing_client().await?;
        publish(
            org_id,
            listing,
            async |uri: &str| {
                let row = client
                    .query_opt(OWNER, &[&uri])
                    .await
                    .map_err(|_| DirectoryUnavailable)?;
                row.map(|r| r.try_get("orgId"))
                    .transpose()
                    .map_err(|_| DirectoryUnavailable)
            },
            async |fields: Fields| {
                let id = create_id();
                if id.is_empty() {
                    return Err(DirectoryUnavailable);
                }
                let result = client
                    .execute(
                        SAVE,
                        &[
                            &id,
                            &org_id,
                            &instance_host,
                            &fields.uri,
                            &fields.name,
                            &fields.handle,
                            &updated_at(SystemTime::now())?,
                        ],
                    )
                    .await;
                match result {
                    Ok(1) => Ok(ListingResult::Published),
                    Ok(_) => Err(DirectoryUnavailable),
                    Err(error) => {
                        let db = error.as_db_error().ok_or(DirectoryUnavailable)?;
                        write_failure(db.code(), db.constraint())
                    }
                }
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn a_closed_pool_does_not_hide_directory_failures() {
        let db = Database::closed_pool();
        assert!(matches!(
            db.clinic_directory(SystemTime::UNIX_EPOCH).await,
            Err(DirectoryUnavailable)
        ));
        assert!(matches!(
            db.hide_clinic("org_test").await,
            Err(DirectoryUnavailable)
        ));
        assert!(matches!(
            db.publish_clinic("org_test", "example.invalid", listing(), String::new)
                .await,
            Err(DirectoryUnavailable)
        ));
    }

    const URI: &str = "https://PIMS.example.com:8443/ap/Caf%C3%A9?x=1&x=2";
    const INDEX: &str = "APDirectoryListing_actorUri_key";

    fn listing() -> Listing {
        Listing {
            name: "North 🐾".encode_utf16().collect(),
            handle: "@North@PIMS.example.com".encode_utf16().collect(),
            uri: URI.encode_utf16().collect(),
        }
    }

    async fn assert_reply(result: ListingResult, status: StatusCode, body: &str) {
        let response = result.into_response();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()["content-type"], "application/json");
        let bytes = to_bytes(response.into_body(), 512).await.unwrap();
        assert_eq!(bytes.as_ref(), body.as_bytes());
    }

    #[tokio::test]
    async fn new_and_repeated_updates_keep_the_original_display_values() {
        for owner in [None, Some("org_test".to_owned())] {
            let result = publish(
                "org_test",
                listing(),
                async |uri: &str| {
                    assert_eq!(uri, URI);
                    Ok(owner)
                },
                async |row: Fields| {
                    assert_eq!(row.uri, URI);
                    assert_eq!(row.name, "North 🐾");
                    assert_eq!(row.handle, "@North@PIMS.example.com");
                    Ok(ListingResult::Published)
                },
            )
            .await
            .unwrap();
            assert_reply(result, StatusCode::OK, r#"{"listed":true}"#).await;
        }
    }

    async fn attempt(
        owner: Result<Option<String>, DirectoryUnavailable>,
        write: Option<Outcome>,
    ) -> Outcome {
        let expected = write.is_some();
        let mut attempted = false;
        let result = publish(
            "org_test",
            listing(),
            async |uri| {
                assert_eq!(uri, URI);
                owner
            },
            async |row| {
                attempted = true;
                assert_eq!(row.uri, URI);
                write.expect("unexpected write")
            },
        )
        .await;
        assert_eq!(attempted, expected);
        result
    }

    #[tokio::test]
    async fn another_owner_and_a_competing_write_produce_the_same_conflict() {
        let early = attempt(Ok(Some("other".to_owned())), None).await.unwrap();
        let late = attempt(
            Ok(None),
            Some(write_failure(&SqlState::UNIQUE_VIOLATION, Some(INDEX))),
        )
        .await
        .unwrap();
        for outcome in [early, late] {
            assert_reply(
                outcome,
                StatusCode::CONFLICT,
                r#"{"error":"`actorUri` is already registered to another organisation"}"#,
            )
            .await;
        }
    }

    #[tokio::test]
    async fn a_failed_lookup_or_write_never_reports_success() {
        let lookup = attempt(Err(DirectoryUnavailable), None).await;
        assert!(lookup.is_err());
        let write = attempt(Ok(None), Some(Err(DirectoryUnavailable))).await;
        assert!(write.is_err());
    }

    #[test]
    fn unrelated_errors_remain_failures() {
        for key in [
            None,
            Some("APDirectoryListing_orgId_key"),
            Some("APDirectoryListing_pkey"),
        ] {
            assert!(write_failure(&SqlState::UNIQUE_VIOLATION, key).is_err());
        }
        assert!(write_failure(&SqlState::NOT_NULL_VIOLATION, Some(INDEX)).is_err());
    }

    #[tokio::test]
    async fn hiding_a_missing_or_present_clinic_returns_the_same_response() {
        for affected in [0, 1] {
            assert_reply(
                hidden(affected).unwrap(),
                StatusCode::OK,
                r#"{"listed":false}"#,
            )
            .await;
        }
        assert!(hidden(2).is_err());
    }

    #[test]
    fn retains_the_timestamp_at_millisecond_precision() {
        let at = UNIX_EPOCH + Duration::from_millis(1_774_746_000_001);
        assert_eq!(updated_at(at + Duration::from_micros(999)).unwrap(), at);
        assert!(updated_at(UNIX_EPOCH - Duration::from_secs(1)).is_err());
    }

    #[test]
    fn never_replaces_invalid_text_with_a_different_address_or_name() {
        for item in [
            Listing {
                uri: vec![0xd800],
                ..listing()
            },
            Listing {
                handle: vec![0xdc00],
                ..listing()
            },
            Listing {
                name: vec![0xdfff],
                ..listing()
            },
        ] {
            assert!(Fields::try_from(item).is_err());
        }
    }
}
