use super::Database;
use super::time::milliseconds;
use std::time::SystemTime;
use superadmin::inbox;
use tokio_postgres::Row;

const BOOKMARK: &str = r#"
    SELECT "createdAt" FROM "superadmin"."ContactRequest" WHERE "id" = $1"#;

const PAGE: &str = r#"
    SELECT r."id", l."email", l."name", l."company", l."phone",
           r."subject", r."message", r."sourceUrl", r."status",
           l."newsletterConsent", l."consentAt", r."createdAt"
      FROM "superadmin"."ContactRequest" r
      JOIN "superadmin"."ContactLead" l ON l."id" = r."leadId"
     WHERE (($1::text IS NULL AND r."status" <> 'spam') OR r."status" = $1)
       AND ($2::timestamp IS NULL OR (r."createdAt", r."id") < ($2, $3::text))
     ORDER BY r."createdAt" DESC, r."id" DESC
     LIMIT $4"#;

const EMAIL: &str = r#"
    SELECT l."email" FROM "superadmin"."ContactRequest" r
      JOIN "superadmin"."ContactLead" l ON l."id" = r."leadId"
     WHERE r."id" = $1"#;

const GROUPS: &str = r#"
    SELECT "status", COUNT(*) FROM "superadmin"."ContactRequest" GROUP BY "status""#;

const UPDATE_STATUS: &str = r#"
    UPDATE "superadmin"."ContactRequest"
       SET "status" = $3, "handledBy" = $4, "updatedAt" = $5
     WHERE "id" = $1 AND "status" = $2
    RETURNING "id""#;

const CURRENT_STATUS: &str = r#"
    SELECT "status" FROM "superadmin"."ContactRequest" WHERE "id" = $1"#;

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Applied,
    Conflict(Option<Status>),
}

async fn outcome(
    changed: usize,
    current: impl AsyncFnOnce() -> Result<Option<String>, Unavailable>,
) -> Result<Update, Unavailable> {
    match changed {
        1 => Ok(Update::Applied),
        0 => Ok(Update::Conflict(
            current().await?.as_deref().and_then(Status::parse),
        )),
        _ => Err(Unavailable),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Unavailable;

impl From<tokio_postgres::Error> for Unavailable {
    fn from(_: tokio_postgres::Error) -> Self {
        Self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    New,
    InProgress,
    Closed,
    Spam,
}

impl Status {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "new" => Some(Self::New),
            "in_progress" => Some(Self::InProgress),
            "closed" => Some(Self::Closed),
            "spam" => Some(Self::Spam),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::InProgress => "in_progress",
            Self::Closed => "closed",
            Self::Spam => "spam",
        }
    }
}

pub struct Request {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub company: Option<String>,
    pub phone: Option<String>,
    pub subject: Option<String>,
    pub message: String,
    pub source_url: Option<String>,
    pub status: Status,
    pub newsletter_consent: bool,
    pub consent_at: Option<i64>,
    pub created_at: i64,
}

fn millis(time: SystemTime) -> Result<i64, Unavailable> {
    milliseconds(time).ok_or(Unavailable)
}

impl TryFrom<Row> for Request {
    type Error = Unavailable;

    fn try_from(row: Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("id")?,
            email: row.try_get("email")?,
            name: row.try_get("name")?,
            company: row.try_get("company")?,
            phone: row.try_get("phone")?,
            subject: row.try_get("subject")?,
            message: row.try_get("message")?,
            source_url: row.try_get("sourceUrl")?,
            status: Status::parse(row.try_get("status")?).unwrap_or(Status::New),
            newsletter_consent: row.try_get("newsletterConsent")?,
            consent_at: row
                .try_get::<_, Option<SystemTime>>("consentAt")?
                .map(millis)
                .transpose()?,
            created_at: millis(row.try_get("createdAt")?)?,
        })
    }
}

pub struct Page {
    pub requests: Vec<Request>,
    pub next_cursor: Option<String>,
}

impl Page {
    fn new(mut requests: Vec<Request>) -> Self {
        let next_cursor = inbox::page_end(requests.len()).and_then(|limit| {
            requests.truncate(limit);
            requests.last().map(|request| request.id.clone())
        });
        Self {
            requests,
            next_cursor,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub new: i64,
    pub in_progress: i64,
    pub closed: i64,
    pub spam: i64,
}

impl Counts {
    fn set(&mut self, status: &str, count: i64) {
        match Status::parse(status) {
            Some(Status::New) => self.new = count,
            Some(Status::InProgress) => self.in_progress = count,
            Some(Status::Closed) => self.closed = count,
            Some(Status::Spam) => self.spam = count,
            None => (),
        }
    }
}

impl Database {
    pub async fn set_request_status(
        &self,
        id: &str,
        expected: Status,
        status: Status,
        actor: &str,
    ) -> Result<Update, Unavailable> {
        let now = super::time::current_timestamp().ok_or(Unavailable)?;
        let rows = self
            .query_with(
                UPDATE_STATUS,
                &[&id, &expected.as_str(), &status.as_str(), &actor, &now],
            )
            .await
            .map_err(|_| Unavailable)?;
        outcome(rows.len(), async || {
            let current = self
                .query_with(CURRENT_STATUS, &[&id])
                .await
                .map_err(|_| Unavailable)?;
            Ok(current.first().map(|row| row.try_get(0)).transpose()?)
        })
        .await
    }

    async fn contact_bookmark(
        &self,
        cursor: Option<&str>,
    ) -> Result<Option<SystemTime>, Unavailable> {
        let Some(id) = cursor.filter(|id| !id.is_empty()) else {
            return Ok(None);
        };
        let rows = self
            .query_with(BOOKMARK, &[&id])
            .await
            .map_err(|_| Unavailable)?;
        Ok(rows.first().map(|row| row.try_get(0)).transpose()?)
    }

    async fn contact_rows(
        &self,
        status: Option<Status>,
        at: Option<SystemTime>,
        id: Option<&str>,
    ) -> Result<Vec<Row>, Unavailable> {
        let filter = status.map(Status::as_str);
        let limit = i64::try_from(inbox::TAKE).map_err(|_| Unavailable)?;
        self.query_with(PAGE, &[&filter, &at, &id, &limit])
            .await
            .map_err(|_| Unavailable)
    }

    pub async fn contact_requests(
        &self,
        status: Option<Status>,
        cursor: Option<&str>,
    ) -> Result<Page, Unavailable> {
        let at = self.contact_bookmark(cursor).await?;
        let mut rows = self.contact_rows(status, at, cursor).await?;
        if inbox::fallback(rows.len(), at.is_some()) {
            rows = self.contact_rows(status, None, None).await?;
        }
        let requests = rows
            .into_iter()
            .map(Request::try_from)
            .collect::<Result<_, _>>()?;
        Ok(Page::new(requests))
    }

    pub async fn contact_email(&self, id: &str) -> Result<Option<String>, Unavailable> {
        if id.is_empty() {
            return Ok(None);
        }
        let rows = self
            .query_with(EMAIL, &[&id])
            .await
            .map_err(|_| Unavailable)?;
        Ok(rows.first().map(|row| row.try_get(0)).transpose()?)
    }

    pub async fn contact_counts(&self) -> Result<Counts, Unavailable> {
        let rows = self.query(GROUPS).await.map_err(|_| Unavailable)?;
        let mut counts = Counts::default();
        for row in rows {
            counts.set(row.try_get(0)?, row.try_get(1)?);
        }
        Ok(counts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[tokio::test]
    async fn a_closed_pool_never_turns_a_failed_contact_read_into_a_missing_contact() {
        let db = Database::closed_pool();
        assert_eq!(db.contact_email("").await, Ok(None));
        assert_eq!(db.contact_email("record").await, Err(Unavailable));
        for cursor in [None, Some("record")] {
            assert!(matches!(
                db.contact_requests(Some(Status::New), cursor).await,
                Err(Unavailable)
            ));
        }
        assert!(matches!(db.contact_counts().await, Err(Unavailable)));
        assert_eq!(
            db.set_request_status("record", Status::New, Status::Closed, "operator")
                .await,
            Err(Unavailable)
        );
    }

    async fn observe_change(
        changed: usize,
        saved: Result<Option<String>, Unavailable>,
    ) -> Result<Update, Unavailable> {
        let mut reads = 0;
        let result = outcome(changed, async || {
            assert_eq!(changed, 0, "unexpected status lookup");
            reads += 1;
            saved
        })
        .await;
        assert_eq!(reads, usize::from(changed == 0));
        result
    }

    #[tokio::test]
    async fn successful_changes_do_not_read_the_current_status() {
        let result = observe_change(1, Ok(Some("new".into()))).await;
        assert_eq!(result, Ok(Update::Applied));
    }

    #[tokio::test]
    async fn conflicts_show_the_saved_status_only_if_it_is_known() {
        for (value, status) in [
            (Some("closed"), Some(Status::Closed)),
            (Some("spam"), Some(Status::Spam)),
            (Some("in_progress"), Some(Status::InProgress)),
            (Some("new"), Some(Status::New)),
            (Some("unknown"), None),
            (None, None),
        ] {
            let mut reads = 0;
            let result = outcome(0, async || {
                reads += 1;
                Ok(value.map(str::to_owned))
            })
            .await;
            assert_eq!(result, Ok(Update::Conflict(status)));
            assert_eq!(reads, 1);
        }
    }

    #[tokio::test]
    async fn failures_do_not_look_like_a_completed_change_or_a_deleted_request() {
        assert_eq!(observe_change(0, Err(Unavailable)).await, Err(Unavailable));
        assert_eq!(observe_change(2, Err(Unavailable)).await, Err(Unavailable));
    }

    fn request(index: usize) -> Request {
        Request {
            id: format!("item-{index}"),
            email: "sender@example.invalid".into(),
            name: None,
            company: None,
            phone: None,
            subject: None,
            message: String::new(),
            source_url: None,
            status: Status::New,
            newsletter_consent: false,
            consent_at: None,
            created_at: 20,
        }
    }

    #[test]
    fn statuses_keep_their_exact_filter_names() {
        for (status, name) in [
            (Status::New, "new"),
            (Status::InProgress, "in_progress"),
            (Status::Closed, "closed"),
            (Status::Spam, "spam"),
        ] {
            assert_eq!(Status::parse(name), Some(status));
            assert_eq!(status.as_str(), name);
        }
        for unknown in ["", "new ", "in-progress", "CLOSED", "Spam", "constructor"] {
            assert_eq!(Status::parse(unknown), None);
        }
    }

    #[test]
    fn empty_or_exactly_full_pages_have_no_next_link() {
        for size in [0, 1, 24, 25] {
            let page = Page::new((0..size).map(request).collect());
            assert_eq!(page.requests.len(), size);
            assert_eq!(page.next_cursor, None);
        }
    }

    #[test]
    fn extra_record_indicates_another_page_but_is_not_its_cursor() {
        let page = Page::new((0..26).rev().map(request).collect());
        assert_eq!(page.requests.len(), 25);
        assert_eq!(page.requests[0].id, "item-25");
        assert_eq!(page.requests[24].id, "item-1");
        assert_eq!(page.next_cursor.as_deref(), Some("item-1"));
    }

    #[test]
    fn status_totals_ignore_unknown_groups_and_leave_absent_groups_at_zero() {
        let mut counts = Counts::default();
        counts.set("in_progress", 13);
        counts.set("closed", 9);
        counts.set("other", 30);
        assert_eq!(
            counts,
            Counts {
                new: 0,
                in_progress: 13,
                closed: 9,
                spam: 0
            }
        );
        counts.set("new", 17);
        counts.set("spam", 3);
        counts.set("not_spam", 40);
        assert_eq!(
            counts,
            Counts {
                new: 17,
                in_progress: 13,
                closed: 9,
                spam: 3
            }
        );
    }

    #[test]
    fn timestamps_keep_milliseconds_on_both_sides_of_the_epoch() {
        let offset = Duration::from_millis(1001);
        assert_eq!(millis(UNIX_EPOCH - offset), Ok(-1001));
        assert_eq!(millis(UNIX_EPOCH + offset), Ok(1001));
    }

    #[tokio::test]
    async fn empty_lookups_need_no_connection() {
        let db = Database::open("postgresql://127.0.0.1:0/local").unwrap();
        assert_eq!(db.contact_email("").await, Ok(None));
        assert_eq!(db.contact_bookmark(None).await, Ok(None));
        assert_eq!(db.contact_bookmark(Some("")).await, Ok(None));
    }
}
