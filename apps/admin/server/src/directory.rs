use crate::{Database, LicenseAccess, Settings};
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::time::SystemTime;
use superadmin::{
    deadlines::epoch_millis,
    directory::{self, Failure, Listing},
};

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

type Reply = Result<Response, DirectoryUnavailable>;

fn failure(Failure(status, message): Failure) -> Reply {
    let code = StatusCode::from_u16(status).map_err(|_| DirectoryUnavailable)?;
    Ok((code, Json(json!({"error":message}))).into_response())
}

fn listing(body: &Value, domain: &str) -> Result<Option<Listing>, Failure> {
    match body.get("listed").and_then(Value::as_bool) {
        Some(false) => return Ok(None),
        None => return Err(directory::INVALID_LISTED),
        Some(true) => {}
    }
    let field = |key: &str| {
        body[key]
            .as_str()
            .unwrap_or_default()
            .encode_utf16()
            .collect()
    };
    let expected = domain.to_lowercase();
    let Ok(result) = directory::listing::<_, std::convert::Infallible>(
        &mut (),
        field("orgName"),
        field("handle"),
        field("actorUri"),
        |_, units| Ok(String::from_utf16(units).is_ok_and(|s| s.to_lowercase() == expected)),
        |_, units| {
            let parsed = String::from_utf16(units)
                .ok()
                .and_then(|s| url::Url::parse(&s).ok());
            Ok(parsed.map(|url| {
                (
                    format!("{}:", url.scheme()),
                    url.host_str().unwrap_or_default().encode_utf16().collect(),
                )
            }))
        },
    );
    result.map(Some)
}

impl Settings {
    pub async fn read_clinics(
        &self,
        db: &Database,
        authorization: Option<&str>,
        clock: impl Fn() -> SystemTime,
    ) -> Reply {
        let now = epoch_millis(clock()).ok_or(DirectoryUnavailable)?;
        match self
            .authenticate_license(db, authorization, now)
            .await
            .map_err(|_| DirectoryUnavailable)?
        {
            LicenseAccess::Denied { status, error } => failure(Failure(status, error)),
            LicenseAccess::Active { .. } => db
                .clinic_directory(clock())
                .await
                .map(IntoResponse::into_response),
        }
    }

    pub async fn update_clinic(
        &self,
        db: &Database,
        authorization: Option<&str>,
        now_ms: i64,
        read: impl AsyncFnOnce() -> Option<Value>,
        create_id: impl FnOnce() -> String,
    ) -> Reply {
        let (org, domain) = match self
            .authenticate_license(db, authorization, now_ms)
            .await
            .map_err(|_| DirectoryUnavailable)?
        {
            LicenseAccess::Denied { status, error } => return failure(Failure(status, error)),
            LicenseAccess::Active {
                org_id,
                instance_domain,
            } => (org_id, instance_domain),
        };
        let Some(body) = read().await else {
            return failure(directory::INVALID_JSON);
        };
        if body.is_null() {
            return Err(DirectoryUnavailable);
        }
        match listing(&body, &domain) {
            Err(error) => return failure(error),
            Ok(None) => db.hide_clinic(&org).await,
            Ok(Some(entry)) => db.publish_clinic(&org, &domain, entry, create_id).await,
        }
        .map(IntoResponse::into_response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::StatusCode};
    use std::time::{Duration, UNIX_EPOCH};

    #[tokio::test]
    async fn denied_requests_do_not_read_the_directory_or_consume_the_body() {
        let db = Database::closed_pool();
        let settings = Settings::new("test".into(), None, false, false, None);
        let reads = std::cell::Cell::new(0);
        let response = settings
            .read_clinics(&db, None, || {
                reads.set(reads.get() + 1);
                UNIX_EPOCH
            })
            .await
            .unwrap();
        assert_eq!(reads.get(), 1);
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(!response.headers().contains_key(header::CACHE_CONTROL));
        let body = to_bytes(response.into_body(), 256).await.unwrap();
        assert_eq!(&body[..], br#"{"error":"AP signing not configured"}"#);

        let settings = settings.with_signing_key("invalid", None);
        let response = blocked_update(&settings, &db, "Bearer a.b.c", 0)
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let body = to_bytes(response.into_body(), 256).await.unwrap();
        assert_eq!(&body[..], br#"{"error":"Unauthorized"}"#);
    }

    async fn blocked_update(settings: &Settings, db: &Database, value: &str, now: i64) -> Reply {
        let consumed = std::cell::Cell::new(false);
        let response = settings
            .update_clinic(
                db,
                Some(value),
                now,
                async || {
                    consumed.set(true);
                    None
                },
                || panic!("unexpected identifier"),
            )
            .await;
        assert!(!consumed.get());
        response
    }

    #[tokio::test]
    async fn a_failed_record_read_stops_both_directory_operations() {
        let db = Database::closed_pool();
        let (settings, value) = crate::signing_key::tests::directory_sample();
        let reads = std::cell::Cell::new(0);
        let read = settings
            .read_clinics(&db, Some(&value), || {
                reads.set(reads.get() + 1);
                UNIX_EPOCH + Duration::from_millis(3999)
            })
            .await;
        assert!(read.is_err());
        assert_eq!(reads.get(), 1);
        assert!(blocked_update(&settings, &db, &value, 3999).await.is_err());
        let expired = blocked_update(&settings, &db, &value, 4000).await.unwrap();
        assert_eq!(expired.status(), StatusCode::UNAUTHORIZED);
        let body = to_bytes(expired.into_body(), 256).await.unwrap();
        assert_eq!(&body[..], br#"{"error":"Unauthorized"}"#);
    }

    #[tokio::test]
    async fn directory_errors_preserve_the_status_and_message_without_caching() {
        for status in [400, 401, 403, 503] {
            let response = failure(Failure(status, "No listing for \"北\"")).unwrap();
            assert_eq!(response.status().as_u16(), status);
            assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
            assert!(!response.headers().contains_key(header::CACHE_CONTROL));
            let body = to_bytes(response.into_body(), 128).await.unwrap();
            assert_eq!(
                serde_json::from_slice::<Value>(&body).unwrap(),
                json!({"error":"No listing for \"北\""})
            );
        }
        for status in [0, 99, 1000, u16::MAX] {
            assert!(failure(Failure(status, "invalid response")).is_err());
        }
    }

    #[tokio::test]
    async fn an_invalid_clock_cannot_turn_into_a_directory_response() {
        let settings = Settings::new("test".into(), None, false, false, None);
        let db = Database::closed_pool();
        let beyond = Duration::from_millis(8_640_000_000_000_001);
        for at in [UNIX_EPOCH - beyond, UNIX_EPOCH + beyond] {
            let reads = std::cell::Cell::new(0);
            let result = settings
                .read_clinics(&db, None, || {
                    reads.set(reads.get() + 1);
                    at
                })
                .await;
            assert!(result.is_err());
            assert_eq!(reads.get(), 1);
        }
    }

    #[test]
    fn only_a_boolean_decides_whether_to_list() {
        for body in [
            json!({"listed":1}),
            json!({"listed":"false"}),
            json!([]),
            json!({}),
        ] {
            assert_eq!(
                listing(&body, "clinic.invalid"),
                Err(directory::INVALID_LISTED)
            );
        }
        assert_eq!(
            listing(&json!({"listed":false,"actorUri":false}), "clinic.invalid"),
            Ok(None)
        );
        assert_eq!(
            listing(&json!({"listed":true,"orgName":42}), "clinic.invalid"),
            Err(Failure(400, "`orgName` is required to list"))
        );
    }

    #[test]
    fn listing_checks_both_domains_and_retains_the_original_cleaned_fields() {
        let mut body = json!({
            "listed":true,
            "orgName":"\u{feff} 東京 \n🐾  ",
            "handle":" @North@CLINIC.invalid ",
            "actorUri":" HTTPS://Clinic.invalid:443/北?x=1 "
        });
        let domain = "Clinic.INVALID";
        let result = listing(&body, domain).unwrap().unwrap();
        assert_eq!(String::from_utf16(&result.name).unwrap(), "東京 🐾");
        assert_eq!(
            String::from_utf16(&result.handle).unwrap(),
            "@North@CLINIC.invalid"
        );
        assert_eq!(
            String::from_utf16(&result.uri).unwrap(),
            "HTTPS://Clinic.invalid:443/北?x=1"
        );
        for (uri, expected) in [
            ("nonsense", Failure(400, "`actorUri` is not a valid URL")),
            (
                "http://clinic.invalid/",
                Failure(400, "`actorUri` must be https"),
            ),
            (
                "https://other.invalid/",
                Failure(403, "`actorUri` must be hosted on this instance domain"),
            ),
        ] {
            body["actorUri"] = json!(uri);
            assert_eq!(listing(&body, domain), Err(expected));
        }
        body["handle"] = json!("@North@other.invalid");
        assert_eq!(
            listing(&body, domain),
            Err(Failure(
                403,
                "`handle` must name an account on this instance domain"
            ))
        );
    }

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
