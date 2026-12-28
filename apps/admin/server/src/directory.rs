use axum::{
    Json,
    http::header,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use std::time::SystemTime;

const ELIGIBLE: &str = r#"SELECT DISTINCT "orgId"
FROM "superadmin"."APLicenseToken"
WHERE "revokedAt" IS NULL AND "expiresAt" > $1"#;

const LISTED: &str = r#"SELECT "actorUri", "orgName", "instanceHost", "handle"
FROM "superadmin"."APDirectoryListing"
WHERE "listed" AND "orgId" = ANY($1::text[])
ORDER BY "orgName" ASC"#;

#[derive(Debug)]
pub struct DirectoryUnavailable;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Clinic {
    actor_uri: String,
    org_name: String,
    instance_host: String,
    handle: String,
}

impl TryFrom<&tokio_postgres::Row> for Clinic {
    type Error = tokio_postgres::Error;

    fn try_from(row: &tokio_postgres::Row) -> Result<Self, Self::Error> {
        Ok(Self {
            actor_uri: row.try_get("actorUri")?,
            org_name: row.try_get("orgName")?,
            instance_host: row.try_get("instanceHost")?,
            handle: row.try_get("handle")?,
        })
    }
}

#[derive(Serialize)]
pub struct ClinicDirectory {
    clinics: Vec<Clinic>,
}

impl IntoResponse for ClinicDirectory {
    fn into_response(self) -> Response {
        ([(header::CACHE_CONTROL, "private, max-age=60")], Json(self)).into_response()
    }
}

pub(crate) async fn read<E>(
    observed_at: SystemTime,
    eligible: impl AsyncFnOnce(&'static str, SystemTime) -> Result<Vec<String>, E>,
    listed: impl AsyncFnOnce(&'static str, Vec<String>) -> Result<Vec<Clinic>, E>,
) -> Result<ClinicDirectory, E> {
    let ids = eligible(ELIGIBLE, observed_at).await?;
    let clinics = listed(LISTED, ids).await?;
    Ok(ClinicDirectory { clinics })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::StatusCode};
    use std::time::{Duration, UNIX_EPOCH};

    fn clinic(name: &str) -> Clinic {
        Clinic {
            actor_uri: format!("https://{name}.example.test/ap"),
            org_name: "Café \"North\" 🐾".into(),
            instance_host: format!("{name}.example.test"),
            handle: format!("@clinic@{name}.example.test"),
        }
    }

    #[tokio::test]
    async fn uses_current_eligibility_and_displays_only_the_ordered_listing() {
        let clock = UNIX_EPOCH + Duration::from_millis(1_774_746_000_001);
        let response = read(
            clock,
            async |sql, at| {
                assert_eq!(at, clock);
                assert_eq!(
                    sql.split_whitespace().collect::<Vec<_>>().join(" "),
                    r#"SELECT DISTINCT "orgId" FROM "superadmin"."APLicenseToken" WHERE "revokedAt" IS NULL AND "expiresAt" > $1"#
                );
                Ok::<_, ()>(vec!["one".into(), "二/+?&".into()])
            },
            async |sql, ids| {
                assert_eq!(ids, ["one", "二/+?&"]);
                assert_eq!(
                    sql.split_whitespace().collect::<Vec<_>>().join(" "),
                    r#"SELECT "actorUri", "orgName", "instanceHost", "handle" FROM "superadmin"."APDirectoryListing" WHERE "listed" AND "orgId" = ANY($1::text[]) ORDER BY "orgName" ASC"#
                );
                Ok(vec![clinic("z"), clinic("a")])
            },
        )
        .await
        .unwrap()
        .into_response();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "private, max-age=60"
        );
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(
            body.as_ref(),
            concat!(
                r#"{"clinics":[{"actorUri":"https://z.example.test/ap","orgName":"Café \"North\" 🐾","#,
                r#""instanceHost":"z.example.test","handle":"@clinic@z.example.test"},"#,
                r#"{"actorUri":"https://a.example.test/ap","orgName":"Café \"North\" 🐾","#,
                r#""instanceHost":"a.example.test","handle":"@clinic@a.example.test"}]}"#,
            ).as_bytes()
        );
    }

    #[tokio::test]
    async fn queries_listings_even_when_no_clinic_is_eligible() {
        let mut queried = false;
        let response = read(
            UNIX_EPOCH,
            async |_, _| Ok::<_, ()>(vec![]),
            async |_, ids| {
                assert!(ids.is_empty());
                queried = true;
                Ok(vec![])
            },
        )
        .await
        .unwrap()
        .into_response();
        assert!(queried);
        let body = to_bytes(response.into_body(), 32).await.unwrap();
        assert_eq!(body.as_ref(), br#"{"clinics":[]}"#);
    }

    #[tokio::test]
    async fn stops_after_an_eligibility_error() {
        for eligible in [false, true] {
            let mut query = None;
            let result = read(
                UNIX_EPOCH,
                async |_, _| {
                    if eligible {
                        Ok(vec![String::from("first")])
                    } else {
                        Err("eligibility")
                    }
                },
                async |sql, ids| {
                    query = Some((sql, ids));
                    Ok(vec![clinic("first")])
                },
            )
            .await;
            if eligible {
                assert_eq!(query, Some((LISTED, vec![String::from("first")])));
                let page = result.unwrap();
                assert_eq!(page.clinics.len(), 1);
                assert_eq!(page.clinics[0].actor_uri, "https://first.example.test/ap");
            } else {
                assert!(query.is_none());
                assert!(matches!(result, Err("eligibility")));
            }
        }
    }

    #[tokio::test]
    async fn propagates_a_listing_error() {
        let result = read(
            UNIX_EPOCH,
            async |_, _| Ok(vec!["first".into()]),
            async |_, _| Err("listing"),
        )
        .await;
        assert!(matches!(result, Err("listing")));
    }

    #[tokio::test]
    async fn a_delayed_license_read_preserves_the_request_organization_ids() {
        let mut first = std::pin::pin!(read(
            UNIX_EPOCH,
            async |_, _| {
                tokio::task::yield_now().await;
                Ok::<_, ()>(vec!["first".into()])
            },
            async |_, ids| {
                assert_eq!(ids, ["first"]);
                Ok(vec![clinic("first")])
            },
        ));
        tokio::select! {
            biased;
            _ = &mut first => panic!("listings completed before eligibility"),
            () = std::future::ready(()) => {}
        }
        let second = read(
            UNIX_EPOCH,
            async |_, _| Ok::<_, ()>(vec!["second".into()]),
            async |_, ids| {
                assert_eq!(ids, ["second"]);
                Ok(vec![clinic("second")])
            },
        )
        .await
        .unwrap();
        assert_eq!(second.clinics[0].instance_host, "second.example.test");
        assert_eq!(
            first.await.unwrap().clinics[0].instance_host,
            "first.example.test"
        );
    }
}
