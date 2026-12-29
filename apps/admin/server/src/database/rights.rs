use super::Database;
use super::time::{milliseconds, timestamp};
use serde::Serialize;
use superadmin::caseload::{OPEN, known_status};
use superadmin::deadlines::iso_timestamp;
use tokio_postgres::Row;
use tokio_postgres::types::ToSql;

const LIST: &str = r#"
    SELECT "id", "subjectEmail", "type", "status", "receivedAt", "dueAt"
      FROM "superadmin"."DataRequest"
     ORDER BY "dueAt" ASC"#;

const DETAIL: &str = r#"
    SELECT "id", "subjectEmail", "type", "status", "receivedAt", "dueAt",
           "notes", "fulfilledAt", "handledBy", "createdAt", "updatedAt"
      FROM "superadmin"."DataRequest" WHERE "id" = $1"#;

const HISTORY: &str = r#"
    SELECT "id", "type", "status", "notes", "receivedAt", "dueAt", "fulfilledAt"
      FROM "superadmin"."DataRequest"
     WHERE "subjectEmail" = $1
     ORDER BY "receivedAt" DESC, "id" DESC LIMIT $2"#;

const TOTAL: &str = r#"SELECT COUNT(*) FROM "superadmin"."DataRequest""#;
const ACTIVE: &str = r#"
    SELECT COUNT(*) FROM "superadmin"."DataRequest"
     WHERE "status" IN ($1, $2)"#;
const LATE: &str = r#"
    SELECT COUNT(*) FROM "superadmin"."DataRequest"
     WHERE "status" IN ($1, $2) AND "dueAt" < $3"#;

#[derive(Debug, PartialEq, Eq)]
pub struct Unavailable;

impl From<tokio_postgres::Error> for Unavailable {
    fn from(_: tokio_postgres::Error) -> Self {
        Self
    }
}

pub struct Summary {
    pub id: String,
    pub subject_email: String,
    pub kind: String,
    pub status: String,
    pub received_at: i64,
    pub due_at: i64,
}

pub struct Detail {
    pub request: Summary,
    pub notes: Option<String>,
    pub fulfilled_at: Option<i64>,
    pub handled_by: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Counts {
    pub total: i64,
    pub open: i64,
    pub overdue: i64,
}

pub(super) fn time(row: &Row, name: &str) -> Result<i64, Unavailable> {
    milliseconds(row.try_get(name)?).ok_or(Unavailable)
}

impl TryFrom<&Row> for Summary {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("id")?,
            subject_email: row.try_get("subjectEmail")?,
            kind: row.try_get("type")?,
            status: row.try_get("status")?,
            received_at: time(row, "receivedAt")?,
            due_at: time(row, "dueAt")?,
        })
    }
}

fn completed(row: &Row) -> Result<Option<i64>, Unavailable> {
    let closed: Option<std::time::SystemTime> = row.try_get("fulfilledAt")?;
    closed
        .map(|value| milliseconds(value).ok_or(Unavailable))
        .transpose()
}

impl TryFrom<&Row> for Detail {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        Ok(Self {
            request: Summary::try_from(row)?,
            notes: row.try_get("notes")?,
            fulfilled_at: completed(row)?,
            handled_by: row.try_get("handledBy")?,
            created_at: time(row, "createdAt")?,
            updated_at: time(row, "updatedAt")?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviousRequest {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    status: String,
    notes: Option<String>,
    received_at: String,
    due_at: String,
    fulfilled_at: Option<String>,
}

pub(super) fn iso(ms: i64) -> Result<String, Unavailable> {
    iso_timestamp(ms).ok_or(Unavailable)
}

impl TryFrom<&Row> for PreviousRequest {
    type Error = Unavailable;

    fn try_from(row: &Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("id")?,
            kind: row.try_get("type")?,
            status: row.try_get("status")?,
            notes: row.try_get("notes")?,
            received_at: iso(time(row, "receivedAt")?)?,
            due_at: iso(time(row, "dueAt")?)?,
            fulfilled_at: completed(row)?.map(iso).transpose()?,
        })
    }
}

pub(super) fn address(raw: &str) -> String {
    superadmin::trim(raw).to_lowercase()
}

fn subject_address(raw: &str) -> Option<String> {
    let email = address(raw);
    (!superadmin::subject::is_erased_key(&email)).then_some(email)
}

fn open_first(
    rows: impl Iterator<Item = Result<Summary, Unavailable>>,
) -> Result<Vec<Summary>, Unavailable> {
    let mut active = Vec::with_capacity(rows.size_hint().0);
    let mut closed = Vec::new();
    for row in rows {
        let request = row?;
        if OPEN.contains(&request.status.as_str()) {
            active.push(request);
        } else {
            closed.push(request);
        }
    }
    active.extend(closed);
    Ok(active)
}

impl Database {
    pub async fn data_requests(&self) -> Result<Vec<Summary>, Unavailable> {
        let rows = self.query(LIST).await.map_err(|_| Unavailable)?;
        open_first(rows.iter().map(Summary::try_from))
    }

    pub async fn request_history(&self, raw: &str) -> Result<Vec<PreviousRequest>, Unavailable> {
        let Some(email) = subject_address(raw) else {
            return Ok(Vec::new());
        };
        self.history_for_address(&email).await
    }

    pub(super) async fn history_for_address(
        &self,
        email: &str,
    ) -> Result<Vec<PreviousRequest>, Unavailable> {
        self.disclosure_rows(HISTORY, email)
            .await?
            .iter()
            .map(PreviousRequest::try_from)
            .collect()
    }

    pub async fn data_request(&self, id: &str) -> Result<Option<Detail>, Unavailable> {
        let rows = self
            .query_with(DETAIL, &[&id])
            .await
            .map_err(|_| Unavailable)?;
        rows.first().map(Detail::try_from).transpose()
    }

    async fn request_count(
        &self,
        query: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<i64, Unavailable> {
        let rows = self
            .query_with(query, params)
            .await
            .map_err(|_| Unavailable)?;
        let [row] = rows.as_slice() else {
            return Err(Unavailable);
        };
        Ok(row.try_get(0)?)
    }

    pub async fn data_request_counts(&self, now_ms: i64) -> Result<Counts, Unavailable> {
        let now = timestamp(now_ms).ok_or(Unavailable)?;
        let active: &[&(dyn ToSql + Sync)] = &[&OPEN[0], &OPEN[1]];
        let late: &[&(dyn ToSql + Sync)] = &[&OPEN[0], &OPEN[1], &now];
        let (total, open, overdue) = tokio::join!(
            self.request_count(TOTAL, &[]),
            self.request_count(ACTIVE, active),
            self.request_count(LATE, late),
        );
        Ok(Counts {
            total: total?,
            open: open?,
            overdue: overdue?,
        })
    }
}

const INSERT: &str = r#"
    INSERT INTO "superadmin"."DataRequest"
        ("id", "subjectEmail", "type", "notes", "receivedAt", "dueAt", "createdAt", "updatedAt")
    VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
    RETURNING "id", "subjectEmail", "type", "status", "receivedAt", "dueAt",
              "notes", "fulfilledAt", "handledBy", "createdAt", "updatedAt""#;

pub struct NewRequest<'a> {
    pub subject_email: &'a str,
    pub kind: &'a str,
    pub notes: Option<&'a str>,
    pub received_at: i64,
}

struct Receipt<'a> {
    email: String,
    notes: Option<&'a str>,
    received: std::time::SystemTime,
    due: std::time::SystemTime,
}

impl<'a> NewRequest<'a> {
    fn receipt(&self) -> Result<Receipt<'a>, Unavailable> {
        let received = timestamp(self.received_at).ok_or(Unavailable)?;
        let deadline = superadmin::deadlines::compute_due_at_ms(self.received_at as f64, 1.0);
        if !deadline.is_finite() {
            return Err(Unavailable);
        }
        Ok(Receipt {
            email: address(self.subject_email),
            notes: self
                .notes
                .map(superadmin::trim)
                .filter(|note| !note.is_empty()),
            received,
            due: timestamp(deadline as i64).ok_or(Unavailable)?,
        })
    }
}

impl Database {
    pub async fn create_data_request(
        &self,
        id: &str,
        input: NewRequest<'_>,
    ) -> Result<Detail, Unavailable> {
        let receipt = input.receipt()?;
        let created = super::time::current_timestamp().ok_or(Unavailable)?;
        let rows = self
            .query_with(
                INSERT,
                &[
                    &id,
                    &receipt.email,
                    &input.kind,
                    &receipt.notes,
                    &receipt.received,
                    &receipt.due,
                    &created,
                ],
            )
            .await
            .map_err(|_| Unavailable)?;
        let [row] = rows.as_slice() else {
            return Err(Unavailable);
        };
        Detail::try_from(row)
    }
}

const UPDATE: &str = r#"
    UPDATE "superadmin"."DataRequest"
       SET "status" = $3, "handledBy" = $4, "fulfilledAt" = $5, "updatedAt" = $6
     WHERE "id" = $1 AND "status" = $2
    RETURNING "id""#;

const CURRENT: &str = r#"
    SELECT "status" FROM "superadmin"."DataRequest" WHERE "id" = $1"#;

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Applied,
    Conflict(Option<String>),
}

fn fulfillment(
    expected: &str,
    status: &str,
    now_ms: i64,
) -> Result<Option<std::time::SystemTime>, Unavailable> {
    if !known_status(expected) || !known_status(status) {
        return Err(Unavailable);
    }
    if status == "fulfilled" {
        return Ok(Some(timestamp(now_ms).ok_or(Unavailable)?));
    }
    Ok(None)
}

async fn outcome(
    count: usize,
    current: impl AsyncFnOnce() -> Result<Option<String>, Unavailable>,
) -> Result<Update, Unavailable> {
    match count {
        1 => Ok(Update::Applied),
        0 => Ok(Update::Conflict(
            current().await?.filter(|s| known_status(s)),
        )),
        _ => Err(Unavailable),
    }
}

impl Database {
    pub async fn update_data_request_status(
        &self,
        id: &str,
        expected: &str,
        status: &str,
        handler: &str,
        now_ms: i64,
    ) -> Result<Update, Unavailable> {
        let fulfilled = fulfillment(expected, status, now_ms)?;
        let updated = super::time::current_timestamp().ok_or(Unavailable)?;
        let rows = self
            .query_with(
                UPDATE,
                &[&id, &expected, &status, &handler, &fulfilled, &updated],
            )
            .await
            .map_err(|_| Unavailable)?;
        outcome(rows.len(), async || {
            let current = self
                .query_with(CURRENT, &[&id])
                .await
                .map_err(|_| Unavailable)?;
            Ok(current.first().map(|row| row.try_get(0)).transpose()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disclosure_uses_the_same_address_as_the_saved_request() {
        for (raw, expected) in [
            ("\u{feff}Álice@EXAMPLE.invalid \n", "álice@example.invalid"),
            ("[Erased]more", "[erased]more"),
            ("[erased]@EXAMPLE.INVALID", "[erased]@example.invalid"),
            ("\u{85}Case", "\u{85}case"),
        ] {
            assert_eq!(subject_address(raw).as_deref(), Some(expected));
        }
    }

    #[tokio::test]
    async fn erased_keys_do_not_read_another_history_even_during_an_outage() {
        let db = Database::closed_pool();
        for key in ["[ERASED]", " [erased]:", "[erased]:subject-2\n"] {
            assert!(matches!(db.request_history(key).await, Ok(rows) if rows.is_empty()));
        }
        assert!(matches!(
            db.request_history("active@example.invalid").await,
            Err(Unavailable)
        ));
    }

    #[test]
    fn history_uses_the_download_fields_in_display_order() {
        let row = PreviousRequest {
            id: "request".into(),
            kind: "rectification".into(),
            status: "rejected".into(),
            notes: Some("東京".into()),
            received_at: iso(-1).unwrap(),
            due_at: iso(0).unwrap(),
            fulfilled_at: None,
        };
        assert_eq!(
            serde_json::to_string(&row).unwrap(),
            r#"{"id":"request","type":"rectification","status":"rejected","notes":"東京","receivedAt":"1969-12-31T23:59:59.999Z","dueAt":"1970-01-01T00:00:00.000Z","fulfilledAt":null}"#
        );
        assert_eq!(iso(i64::MAX), Err(Unavailable));
    }

    #[test]
    fn subject_history_reads_only_disclosed_fields_in_a_bounded_query() {
        use superadmin::subject::{Field, Projection};
        let columns = Projection::DataRequest
            .fields()
            .iter()
            .map(|field| match field {
                Field::Value(k) | Field::Date(k, _) | Field::NullableDate(k) => format!(r#""{k}""#),
                Field::Rows(..) => panic!("unexpected nested field"),
            })
            .collect::<Vec<_>>()
            .join(", ");
        assert_eq!(
            HISTORY.split_whitespace().collect::<Vec<_>>().join(" "),
            format!(
                r#"SELECT {columns} FROM "superadmin"."DataRequest" WHERE "subjectEmail" = $1 ORDER BY "receivedAt" DESC, "id" DESC LIMIT $2"#
            )
        );
        assert_eq!(superadmin::subjectworkflow::SECTION_LIMIT, 500);
    }

    #[tokio::test]
    async fn a_closed_pool_never_reports_an_empty_queue_or_a_saved_request() {
        let db = Database::closed_pool();
        assert!(matches!(db.data_requests().await, Err(Unavailable)));
        assert!(matches!(db.data_request("record").await, Err(Unavailable)));
        assert!(matches!(db.data_request_counts(0).await, Err(Unavailable)));
        assert!(matches!(
            db.create_data_request("record", submission(0, None)).await,
            Err(Unavailable)
        ));
        assert_eq!(
            db.update_data_request_status("record", "received", "fulfilled", "operator", 0)
                .await,
            Err(Unavailable)
        );
    }

    #[test]
    fn only_a_fulfillment_records_a_completion_time() {
        let values = ["received", "in_progress", "fulfilled", "rejected"];
        for from in values {
            for to in values {
                let result = fulfillment(from, to, -1).unwrap();
                assert_eq!(result, (to == "fulfilled").then(|| timestamp(-1).unwrap()));
            }
        }
        assert_eq!(
            fulfillment("received", "fulfilled", i64::MAX),
            Err(Unavailable)
        );
        assert_eq!(fulfillment("other", "fulfilled", 0), Err(Unavailable));
        assert_eq!(fulfillment("received", "other", 0), Err(Unavailable));
    }

    #[tokio::test]
    async fn only_a_stale_write_looks_up_the_current_status() {
        let check = async |count| {
            let mut consulted = false;
            let response = outcome(count, async || {
                assert_eq!(count, 0, "unexpected status lookup");
                consulted = true;
                Err(Unavailable)
            })
            .await;
            assert_eq!(consulted, count == 0);
            response
        };
        assert_eq!(check(1).await, Ok(Update::Applied));
        assert_eq!(check(2).await, Err(Unavailable));
        assert_eq!(check(0).await, Err(Unavailable));
        for current in [None, Some("custom"), Some("received"), Some("fulfilled")] {
            let result = outcome(0, async || Ok(current.map(String::from))).await;
            let known = current.filter(|s| *s != "custom");
            assert_eq!(result, Ok(Update::Conflict(known.map(String::from))));
        }
    }

    fn submission(received_at: i64, notes: Option<&str>) -> NewRequest<'_> {
        NewRequest {
            subject_email: "\u{feff} \tİ.ΟΣ@EXAMPLE.INVALID\u{a0}",
            kind: "rectification",
            notes,
            received_at,
        }
    }

    #[test]
    fn recording_a_request_preserves_the_received_time_and_calendar_deadline() {
        for (start, end) in [
            (-1, 2_678_399_999),
            (1_706_745_599_999, 1_709_251_199_999),
            (1_738_359_600_001, 1_740_778_800_001),
        ] {
            let item = submission(start, None).receipt().unwrap();
            assert_eq!(milliseconds(item.received), Some(start));
            assert_eq!(milliseconds(item.due), Some(end));
        }
    }

    #[test]
    fn a_request_cannot_be_recorded_with_an_unrepresentable_date() {
        for start in [i64::MIN, 8_640_000_000_000_000, i64::MAX] {
            assert!(submission(start, None).receipt().is_err());
        }
    }

    #[test]
    fn recording_preserves_internal_whitespace_and_omits_blank_notes() {
        for (original, expected) in [
            (None, None),
            (Some(""), None),
            (Some(" \u{feff}\u{2029}\t"), None),
            (Some("\u{a0} Résumé \n № 2  "), Some("Résumé \n № 2")),
            (Some("\u{85}Case\u{85}"), Some("\u{85}Case\u{85}")),
        ] {
            let item = submission(0, original).receipt().unwrap();
            assert_eq!(item.email, "i\u{307}.ος@example.invalid");
            assert_eq!(item.notes, expected);
        }
    }

    fn record(id: &str, status: &str) -> Summary {
        Summary {
            id: id.into(),
            subject_email: "sender@example.invalid".into(),
            kind: "other".into(),
            status: status.into(),
            received_at: -100,
            due_at: 5,
        }
    }

    #[test]
    fn equal_deadlines_keep_their_relative_order_and_unknown_statuses() {
        let input = [
            record("a", "rejected"),
            record("b", "in_progress"),
            record("c", "custom"),
            record("d", "received"),
            record("e", "fulfilled"),
            record("f", "in_progress"),
        ];
        let ordered = open_first(input.into_iter().map(Ok)).unwrap();
        assert_eq!(
            ordered.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            ["b", "d", "f", "a", "c", "e"]
        );
        assert_eq!(ordered[4].status, "custom");
    }

    #[test]
    fn a_failed_row_prevents_both_parts_of_the_list_from_being_returned() {
        let input = [
            Ok(record("a", "fulfilled")),
            Ok(record("b", "received")),
            Err(Unavailable),
        ];
        assert!(open_first(input.into_iter()).is_err());
    }
}
