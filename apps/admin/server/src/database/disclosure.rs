use super::Database;
use super::rights::{PreviousRequest, Unavailable, address, iso, time};
use super::time::{milliseconds, now};
use serde::Serialize;
use std::time::SystemTime;
use superadmin::accountreport::{SectionFailure, unreadable};
use superadmin::subject::is_erased_key;
use superadmin::subjectworkflow::{Event, SECTION_LIMIT, valid_request_id};
use tokio_postgres::Row;

const LEAD: &str = r#"
    SELECT l."id", l."email", l."name", l."company", l."phone", l."newsletterConsent",
           l."consentAt", l."consentSource", l."createdAt", r."id" AS "requestId",
           r."subject", r."message", r."sourceUrl", r."status", r."createdAt" AS "submittedAt"
      FROM "superadmin"."ContactLead" l
      LEFT JOIN "superadmin"."ContactRequest" r ON r."leadId" = l."id"
     WHERE l."email" = $1
     ORDER BY r."createdAt" DESC LIMIT $2"#;

const CONSENT: &str = r#"
    SELECT s."id", s."consentId", s."userId", s."createdAt",
           e."category", e."granted", e."source", e."policyVersion",
           e."userAgent", e."createdAt" AS "decisionAt"
      FROM (
          SELECT "id", "consentId", "userId", "createdAt",
                 row_number() OVER (ORDER BY "createdAt" DESC) AS ordinal
            FROM "superadmin"."ConsentSubject"
           WHERE "email" = $1
           ORDER BY "createdAt" DESC LIMIT $2
      ) s
      LEFT JOIN LATERAL (
          SELECT "category", "granted", "source", "policyVersion",
                 "userAgent", "createdAt", "seq"
            FROM "superadmin"."ConsentEvent"
           WHERE "subjectId" = s."id"
           ORDER BY "seq" DESC LIMIT $2
      ) e ON true
     ORDER BY s.ordinal, e."seq" DESC"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lead {
    id: String,
    email: String,
    name: Option<String>,
    company: Option<String>,
    phone: Option<String>,
    newsletter_consent: bool,
    consent_at: Option<String>,
    consent_source: Option<String>,
    created_at: String,
    requests: Vec<Submission>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Submission {
    id: String,
    subject: Option<String>,
    message: String,
    source_url: Option<String>,
    status: String,
    created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consent {
    id: String,
    consent_id: String,
    user_id: Option<String>,
    created_at: String,
    events: Vec<Decision>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Decision {
    category: String,
    granted: bool,
    source: String,
    policy_version: Option<String>,
    user_agent: Option<String>,
    at: String,
}

impl TryFrom<&Row> for Lead {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        let consent: Option<SystemTime> = row.try_get("consentAt")?;
        Ok(Self {
            id: row.try_get("id")?,
            email: row.try_get("email")?,
            name: row.try_get("name")?,
            company: row.try_get("company")?,
            phone: row.try_get("phone")?,
            newsletter_consent: row.try_get("newsletterConsent")?,
            consent_at: consent
                .map(|t| iso(milliseconds(t).ok_or(Unavailable)?))
                .transpose()?,
            consent_source: row.try_get("consentSource")?,
            created_at: iso(time(row, "createdAt")?)?,
            requests: Vec::new(),
        })
    }
}

impl TryFrom<&Row> for Submission {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("requestId")?,
            subject: row.try_get("subject")?,
            message: row.try_get("message")?,
            source_url: row.try_get("sourceUrl")?,
            status: row.try_get("status")?,
            created_at: iso(time(row, "submittedAt")?)?,
        })
    }
}

impl TryFrom<&Row> for Consent {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("id")?,
            consent_id: row.try_get("consentId")?,
            user_id: row.try_get("userId")?,
            created_at: iso(time(row, "createdAt")?)?,
            events: Vec::new(),
        })
    }
}

impl TryFrom<&Row> for Decision {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        Ok(Self {
            category: row.try_get("category")?,
            granted: row.try_get("granted")?,
            source: row.try_get("source")?,
            policy_version: row.try_get("policyVersion")?,
            user_agent: row.try_get("userAgent")?,
            at: iso(time(row, "decisionAt")?)?,
        })
    }
}

pub fn read_lead(rows: &[Row]) -> Result<Option<Lead>, Unavailable> {
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let mut lead = Lead::try_from(first)?;
    for row in rows {
        if row.try_get::<_, Option<&str>>("requestId")?.is_some() {
            lead.requests.push(Submission::try_from(row)?);
        }
    }
    Ok(Some(lead))
}

pub fn read_consent(rows: &[Row]) -> Result<Vec<Consent>, Unavailable> {
    let mut subjects: Vec<Consent> = Vec::new();
    for row in rows {
        let id: &str = row.try_get("id")?;
        let subject = match subjects.last_mut() {
            Some(last) if last.id == id => last,
            _ => subjects.push_mut(Consent::try_from(row)?),
        };
        if row.try_get::<_, Option<&str>>("category")?.is_some() {
            subject.events.push(Decision::try_from(row)?);
        }
    }
    Ok(subjects)
}

#[derive(Serialize)]
#[serde(untagged)]
enum Section<T> {
    Ready(T),
    Failed(SectionFailure),
}

impl<T> From<Result<T, Unavailable>> for Section<T> {
    fn from(result: Result<T, Unavailable>) -> Self {
        match result {
            Ok(data) => Self::Ready(data),
            Err(_) => Self::Failed(unreadable()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    exported_at: String,
    subject_email: String,
    lead: Section<Option<Lead>>,
    consent: Section<Vec<Consent>>,
    data_requests: Section<Vec<PreviousRequest>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportEvent {
    pub action: &'static str,
    pub actor_id: String,
    pub target_type: &'static str,
    pub target_id: String,
    pub target_label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub json: String,
    pub audit_recorded: bool,
}

struct PreparedExport {
    request_id: String,
    request_type: String,
    json: String,
}

impl PreparedExport {
    async fn finish<E>(
        self,
        actor_id: String,
        record: impl AsyncFnOnce(ExportEvent) -> Result<bool, E>,
    ) -> Result<Download, E> {
        let audit_recorded = record(ExportEvent {
            action: Event::Export.action(),
            actor_id,
            target_type: "data_request",
            target_id: self.request_id,
            target_label: self.request_type,
        })
        .await?;
        Ok(Download {
            json: self.json,
            audit_recorded,
        })
    }
}

impl Database {
    pub async fn export_subject_data<E: From<Unavailable>>(
        &self,
        require_admin: impl AsyncFnOnce() -> Result<String, E>,
        request_id: impl FnOnce() -> Option<String>,
        record: impl AsyncFnOnce(ExportEvent) -> Result<bool, E>,
    ) -> Result<Option<Download>, E> {
        let actor = require_admin().await?;
        let Some(id) = request_id() else {
            return Ok(None);
        };
        let Some(export) = self.prepare_subject_export(&id).await? else {
            return Ok(None);
        };
        export.finish(actor, record).await.map(Some)
    }

    async fn prepare_subject_export(
        &self,
        id: &str,
    ) -> Result<Option<PreparedExport>, Unavailable> {
        if !valid_request_id(Some(id.encode_utf16().count())) {
            return Ok(None);
        }
        let Some(detail) = self.data_request(id).await? else {
            return Ok(None);
        };
        let request = detail.request;
        let report = self.subject_data(&request.subject_email).await?;
        Ok(Some(PreparedExport {
            request_id: request.id,
            request_type: request.kind,
            json: serde_json::to_string_pretty(&report).map_err(|_| Unavailable)?,
        }))
    }

    pub(super) async fn disclosure_rows(
        &self,
        query: &'static str,
        email: &str,
    ) -> Result<Vec<Row>, Unavailable> {
        self.query_with(query, &[&email, &i64::from(SECTION_LIMIT)])
            .await
            .map_err(|_| Unavailable)
    }

    async fn subject_data(&self, raw: &str) -> Result<Report, Unavailable> {
        let email = address(raw);
        let (contact, decisions, requests) = if is_erased_key(&email) {
            (Ok(None), Ok(Vec::new()), Ok(Vec::new()))
        } else {
            tokio::join!(
                async { read_lead(&self.disclosure_rows(LEAD, &email).await?) },
                async { read_consent(&self.disclosure_rows(CONSENT, &email).await?) },
                self.history_for_address(&email),
            )
        };
        Ok(Report {
            exported_at: iso(now().ok_or(Unavailable)?)?,
            subject_email: email,
            lead: contact.into(),
            consent: decisions.into(),
            data_requests: requests.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, to_value};

    #[tokio::test]
    async fn a_denied_download_does_not_read_the_form_or_register_an_event() {
        let result = Database::closed_pool()
            .export_subject_data(
                async || Err(Unavailable),
                || panic!("unexpected form read"),
                async |_| panic!("unexpected event"),
            )
            .await;
        assert!(matches!(result, Err(Unavailable)));
    }

    #[tokio::test]
    async fn a_form_is_read_only_after_access_and_a_failed_lookup_has_no_event() {
        use std::cell::Cell;

        for (input, failure) in [(None, false), (Some(""), false), (Some(" "), true)] {
            let stage = Cell::new(0);
            let result = Database::closed_pool()
                .export_subject_data(
                    async || {
                        assert_eq!(stage.get(), 0);
                        tokio::task::yield_now().await;
                        stage.set(1);
                        Ok::<_, Unavailable>("reader".into())
                    },
                    || {
                        assert_eq!(stage.replace(2), 1);
                        input.map(str::to_owned)
                    },
                    async |_| panic!("unexpected event"),
                )
                .await;
            assert_eq!(stage.get(), 2);
            if failure {
                assert!(matches!(result, Err(Unavailable)));
            } else {
                assert!(matches!(result, Ok(None)));
            }
        }
    }

    fn prepared() -> PreparedExport {
        PreparedExport {
            request_id: "request-9".into(),
            request_type: "erasure".into(),
            json: "{\n  \"subjectEmail\": \"one@example.invalid\"\n}".into(),
        }
    }

    #[tokio::test]
    async fn a_download_waits_for_the_recording_result_and_returns_the_original_bytes() {
        use std::cell::Cell;

        for recorded in [true, false] {
            let completed = Cell::new(false);
            let download = prepared()
                .finish("reader".into(), async |event| {
                    assert_eq!(
                        to_value(event).unwrap(),
                        json!({
                            "action":"privacy.subject_export", "actorId":"reader",
                            "targetType":"data_request", "targetId":"request-9",
                            "targetLabel":"erasure"
                        })
                    );
                    tokio::task::yield_now().await;
                    completed.set(true);
                    Ok::<_, Unavailable>(recorded)
                })
                .await
                .unwrap();
            assert!(completed.get());
            assert_eq!(
                to_value(download).unwrap(),
                json!({"json": prepared().json, "auditRecorded": recorded})
            );
        }
    }

    #[tokio::test]
    async fn a_rejected_recording_call_does_not_resolve_to_a_download() {
        let result = prepared()
            .finish("reader".into(), async |_| Err("interrupted"))
            .await;
        assert!(matches!(result, Err("interrupted")));
    }

    fn selected(query: &str) -> Vec<&str> {
        query
            .trim_start()
            .strip_prefix("SELECT ")
            .unwrap()
            .split_once("FROM ")
            .unwrap()
            .0
            .split(',')
            .map(|column| column.split_whitespace().next().unwrap())
            .collect()
    }

    #[test]
    fn contact_and_consent_reads_only_return_fields_in_the_export() {
        use Projection::{Consent, ContactRequest, Event, Lead};
        use superadmin::subject::{Field, Projection};

        for (query, models) in [
            (LEAD, [("l", Lead), ("r", ContactRequest)]),
            (CONSENT, [("s", Consent), ("e", Event)]),
        ] {
            let mut fields = Vec::new();
            for (prefix, model) in models {
                for field in model.fields() {
                    let key = match field {
                        Field::Date(k, _) | Field::Value(k) | Field::NullableDate(k) => k,
                        Field::Rows(..) => continue,
                    };
                    fields.push(format!(r#"{prefix}."{key}""#));
                }
            }
            assert_eq!(selected(query), fields);
        }
    }

    #[tokio::test]
    async fn only_an_empty_identifier_can_return_early_without_the_register() {
        let db = Database::closed_pool();
        assert!(db.prepare_subject_export("").await.unwrap().is_none());
        for id in [" ", "📚", "example"] {
            assert!(matches!(
                db.prepare_subject_export(id).await,
                Err(Unavailable)
            ));
        }
    }

    #[tokio::test]
    async fn erased_addresses_produce_an_empty_report_even_when_storage_is_down() {
        let db = Database::closed_pool();
        for (input, normalized) in [
            ("[ERASED]", "[erased]"),
            ("\u{feff} [Erased]:earlier \t", "[erased]:earlier"),
            ("[erased]:", "[erased]:"),
        ] {
            let start = iso(now().unwrap()).unwrap();
            let report = db.subject_data(input).await.unwrap();
            let end = iso(now().unwrap()).unwrap();
            assert!(start <= report.exported_at && report.exported_at <= end);
            let expected = json!({
                "exportedAt": report.exported_at, "subjectEmail": normalized,
                "lead": null, "consent": [], "dataRequests": []
            });
            assert_eq!(to_value(report).unwrap(), expected);
        }
    }

    #[tokio::test]
    async fn read_failures_are_reported_without_disclosing_the_cause() {
        let db = Database::closed_pool();
        let failed = json!({"error":"This section could not be read at export time."});
        for (raw, email) in [
            (" \u{feff}MĀRTA@EXAMPLE.INVALID\n", "mārta@example.invalid"),
            ("[Erased]@EXAMPLE.invalid", "[erased]@example.invalid"),
        ] {
            let report = db.subject_data(raw).await.unwrap();
            let expected = json!({
                "exportedAt": report.exported_at, "subjectEmail": email,
                "lead":failed, "consent":failed, "dataRequests":failed
            });
            assert_eq!(to_value(report).unwrap(), expected);
        }
    }

    #[test]
    fn missing_contacts_and_missing_consent_have_different_representations() {
        let absent = read_lead(&[]);
        let empty = read_consent(&[]);
        assert!(matches!(absent, Ok(None)));
        assert!(matches!(&empty, Ok(rows) if rows.is_empty()));
        assert_eq!(to_value(absent.unwrap()).unwrap(), json!(null));
        assert_eq!(to_value(empty.unwrap()).unwrap(), json!([]));
    }

    #[test]
    fn a_partial_report_keeps_every_successful_section_in_display_order() {
        let report = Report {
            exported_at: iso(0).unwrap(),
            subject_email: "one@example.invalid".into(),
            lead: Ok(Some(Lead {
                id: "one".into(),
                email: "one@example.invalid".into(),
                name: None,
                company: Some("東京".into()),
                phone: None,
                newsletter_consent: false,
                consent_at: None,
                consent_source: None,
                created_at: iso(-1).unwrap(),
                requests: vec![Submission {
                    id: "first".into(),
                    subject: None,
                    message: "question".into(),
                    source_url: None,
                    status: "unlisted".into(),
                    created_at: iso(0).unwrap(),
                }],
            }))
            .into(),
            consent: Ok(vec![Consent {
                id: "browser".into(),
                consent_id: "public".into(),
                user_id: None,
                created_at: iso(-1).unwrap(),
                events: vec![Decision {
                    category: "analytics".into(),
                    granted: false,
                    source: "web".into(),
                    policy_version: None,
                    user_agent: Some("sample".into()),
                    at: iso(1).unwrap(),
                }],
            }])
            .into(),
            data_requests: Err(Unavailable).into(),
        };
        assert_eq!(
            serde_json::to_string(&report).unwrap(),
            concat!(
                r#"{"exportedAt":"1970-01-01T00:00:00.000Z","subjectEmail":"one@example.invalid","#,
                r#""lead":{"id":"one","email":"one@example.invalid","name":null,"company":"東京","phone":null,"newsletterConsent":false,"consentAt":null,"consentSource":null,"createdAt":"1969-12-31T23:59:59.999Z","#,
                r#""requests":[{"id":"first","subject":null,"message":"question","sourceUrl":null,"status":"unlisted","createdAt":"1970-01-01T00:00:00.000Z"}]},"#,
                r#""consent":[{"id":"browser","consentId":"public","userId":null,"createdAt":"1969-12-31T23:59:59.999Z","#,
                r#""events":[{"category":"analytics","granted":false,"source":"web","policyVersion":null,"userAgent":"sample","at":"1970-01-01T00:00:00.001Z"}]}],"#,
                r#""dataRequests":{"error":"This section could not be read at export time."}}"#,
            )
        );
    }
}
