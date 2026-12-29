use super::Database;
use super::time::{milliseconds, timestamp};
use base64::{
    Engine, alphabet,
    engine::general_purpose::{GeneralPurpose, NO_PAD, URL_SAFE_NO_PAD},
};
use serde::Serialize;
use std::collections::HashMap;
use std::time::SystemTime;
use superadmin::{inbox, ledger::UNSET};
use tokio_postgres::Row;

const REGISTER: &str = r#"
    SELECT "id", "consentId", "userId", "email", "updatedAt"
      FROM "superadmin"."ConsentSubject"
     WHERE ($1::text IS NULL OR "email" ILIKE '%' || $1 || '%'
            OR "consentId" LIKE '%' || $1 || '%')
       AND ($2::timestamp IS NULL OR ("updatedAt", "id") < ($2, $3::text))
     ORDER BY "updatedAt" DESC, "id" DESC
     LIMIT $4"#;

const SUBJECT: &str = r#"
    SELECT "id", "consentId", "userId", "email", "updatedAt"
      FROM "superadmin"."ConsentSubject"
     WHERE "id" = $1"#;

const LATEST: &str = r#"
    SELECT MAX("seq")
      FROM "superadmin"."ConsentEvent"
     WHERE "subjectId" = ANY($1)
     GROUP BY "subjectId", "category""#;

const DECISIONS: &str = r#"
    SELECT "subjectId", "category", "granted"
      FROM "superadmin"."ConsentEvent"
     WHERE "seq" = ANY($1) AND "subjectId" = ANY($2)"#;

const HISTORY: &str = r#"
    SELECT "id", "category", "granted", "source", "policyVersion", "createdAt"
      FROM "superadmin"."ConsentEvent"
     WHERE "subjectId" = $1
     ORDER BY "seq" DESC
     LIMIT 500"#;

#[derive(Debug, PartialEq, Eq)]
pub struct Unavailable;

impl From<tokio_postgres::Error> for Unavailable {
    fn from(_: tokio_postgres::Error) -> Self {
        Self
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Cursor<'a> {
    updated_at: i64,
    id: &'a str,
}

impl<'a> Cursor<'a> {
    fn boundary(self) -> Option<(SystemTime, &'a str)> {
        if self.id.is_empty() {
            return None;
        }
        Some((timestamp(self.updated_at)?, self.id))
    }

    fn encode(&self) -> Result<String, Unavailable> {
        let bytes = serde_json::to_vec(self).map_err(|_| Unavailable)?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }
}

fn bookmark(value: &str) -> Option<(SystemTime, String)> {
    // Older links can contain either alphabet, optional padding or whitespace.
    let mut encoded: Vec<_> = value
        .encode_utf16()
        .map(|unit| unit as u8)
        .take_while(|&b| b != b'=')
        .filter_map(|b| match b {
            b'+' | b'-' => Some(b'-'),
            b'/' | b'_' => Some(b'_'),
            _ if b.is_ascii_alphanumeric() => Some(b),
            _ => None,
        })
        .collect();
    if encoded.len() % 4 == 1 {
        encoded.pop();
    }
    let decoder = GeneralPurpose::new(
        &alphabet::URL_SAFE,
        NO_PAD.with_decode_allow_trailing_bits(true),
    );
    let bytes = decoder.decode(encoded).ok()?;
    let fields: serde_json::Value = serde_json::from_str(&String::from_utf8_lossy(&bytes)).ok()?;
    let cursor = Cursor {
        id: fields.get("id")?.as_str()?,
        updated_at: fields.get("updatedAt")?.as_f64()? as i64,
    };
    let (time, id) = cursor.boundary()?;
    Some((time, id.to_owned()))
}

#[derive(Serialize)]
pub struct State {
    pub analytics: &'static str,
    pub marketing: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            analytics: UNSET,
            marketing: UNSET,
        }
    }
}

impl State {
    fn apply(&mut self, category: &str, granted: bool) {
        let label = if granted { "granted" } else { "withdrawn" };
        match category {
            "analytics" => self.analytics = label,
            "marketing" => self.marketing = label,
            _ => {}
        }
    }
}

pub struct Subject {
    pub id: String,
    pub consent_id: String,
    pub user_id: Option<String>,
    pub email: Option<String>,
    pub updated_at: i64,
    pub state: State,
}

pub struct Page {
    pub subjects: Vec<Subject>,
    pub next_cursor: Option<String>,
}

pub struct Event {
    pub id: String,
    pub category: String,
    pub granted: bool,
    pub source: String,
    pub policy_version: Option<String>,
    pub created_at: i64,
}

pub struct Detail {
    pub subject: Subject,
    pub history: Vec<Event>,
}

fn read_time(row: &Row, key: &str) -> Result<i64, Unavailable> {
    milliseconds(row.try_get(key)?).ok_or(Unavailable)
}

impl TryFrom<Row> for Subject {
    type Error = Unavailable;

    fn try_from(row: Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("id")?,
            consent_id: row.try_get("consentId")?,
            user_id: row.try_get("userId")?,
            email: row.try_get("email")?,
            updated_at: read_time(&row, "updatedAt")?,
            state: State::default(),
        })
    }
}

impl TryFrom<Row> for Event {
    type Error = Unavailable;

    fn try_from(row: Row) -> Result<Self, Unavailable> {
        Ok(Self {
            id: row.try_get("id")?,
            category: row.try_get("category")?,
            granted: row.try_get("granted")?,
            source: row.try_get("source")?,
            policy_version: row.try_get("policyVersion")?,
            created_at: read_time(&row, "createdAt")?,
        })
    }
}

fn next(subjects: &mut Vec<Subject>) -> Result<Option<String>, Unavailable> {
    let Some(end) = inbox::page_end(subjects.len()) else {
        return Ok(None);
    };
    subjects.truncate(end);
    let last = subjects.last().ok_or(Unavailable)?;
    Cursor {
        id: &last.id,
        updated_at: last.updated_at,
    }
    .encode()
    .map(Some)
}

impl Database {
    async fn states(&self, subjects: &mut [Subject]) -> Result<(), Unavailable> {
        if subjects.is_empty() {
            return Ok(());
        }
        let ids: Vec<_> = subjects.iter().map(|row| row.id.as_str()).collect();
        let latest = self
            .query_with(LATEST, &[&ids])
            .await
            .map_err(|_| Unavailable)?;
        let mut sequences = Vec::with_capacity(latest.len());
        for row in latest {
            if let Some(seq) = row.try_get::<_, Option<i64>>(0)? {
                sequences.push(seq);
            }
        }
        if sequences.is_empty() {
            return Ok(());
        }
        let rows = self
            .query_with(DECISIONS, &[&sequences, &ids])
            .await
            .map_err(|_| Unavailable)?;
        let mut states: HashMap<_, _> = subjects
            .iter_mut()
            .map(|s| (s.id.as_str(), &mut s.state))
            .collect();
        for row in rows {
            let id: &str = row.try_get("subjectId")?;
            let state = states.get_mut(id).ok_or(Unavailable)?;
            state.apply(row.try_get("category")?, row.try_get("granted")?);
        }
        Ok(())
    }

    async fn register_rows(
        &self,
        search: Option<&str>,
        updated_at: Option<SystemTime>,
        id: Option<&str>,
    ) -> Result<Vec<Row>, Unavailable> {
        let limit = i64::try_from(inbox::TAKE).map_err(|_| Unavailable)?;
        self.query_with(REGISTER, &[&search, &updated_at, &id, &limit])
            .await
            .map_err(|_| Unavailable)
    }

    pub async fn consent_register(
        &self,
        search: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<Page, Unavailable> {
        let term = search.map(superadmin::trim).filter(|s| !s.is_empty());
        let edge = cursor.and_then(bookmark);
        let (at, id) = edge.as_ref().map(|(time, id)| (*time, id.as_str())).unzip();
        let mut rows = self.register_rows(term, at, id).await?;
        if inbox::fallback(rows.len(), edge.is_some()) {
            rows = self.register_rows(term, None, None).await?;
        }
        let mut subjects = rows
            .into_iter()
            .map(Subject::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let next_cursor = next(&mut subjects)?;
        self.states(&mut subjects).await?;
        Ok(Page {
            subjects,
            next_cursor,
        })
    }

    async fn consent_history(&self, id: &str) -> Result<Vec<Event>, Unavailable> {
        self.query_with(HISTORY, &[&id])
            .await
            .map_err(|_| Unavailable)?
            .into_iter()
            .map(Event::try_from)
            .collect()
    }

    pub async fn consent_detail(&self, id: &str) -> Result<Option<Detail>, Unavailable> {
        let mut rows = self
            .query_with(SUBJECT, &[&id])
            .await
            .map_err(|_| Unavailable)?;
        let Some(row) = rows.pop() else {
            return Ok(None);
        };
        let mut subject = Subject::try_from(row)?;
        let history_id = subject.id.clone();
        let ((), history) = tokio::try_join!(
            self.states(std::slice::from_mut(&mut subject)),
            self.consent_history(&history_id)
        )?;
        Ok(Some(Detail { subject, history }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[tokio::test]
    async fn a_closed_pool_keeps_a_failed_search_distinct_from_an_empty_register() {
        let db = Database::closed_pool();
        assert!(matches!(
            db.consent_register(Some("subject"), None).await,
            Err(Unavailable)
        ));
        assert!(matches!(
            db.consent_detail("subject").await,
            Err(Unavailable)
        ));
    }

    #[tokio::test]
    async fn losing_the_connection_never_clears_a_previous_decision() {
        let db = Database::closed_pool();
        let mut subjects = [row(1), row(2)];
        subjects[0].state.apply("analytics", true);
        subjects[1].state.apply("marketing", false);
        assert_eq!(db.states(&mut subjects).await, Err(Unavailable));
        assert_eq!(subjects[0].state.analytics, "granted");
        assert_eq!(subjects[1].state.marketing, "withdrawn");
        assert!(matches!(
            db.consent_history(&subjects[1].id).await,
            Err(Unavailable)
        ));
        assert_eq!(db.states(&mut []).await, Ok(()));
    }

    fn row(id: usize) -> Subject {
        Subject {
            id: id.to_string(),
            consent_id: format!("subject-{id}"),
            user_id: None,
            email: None,
            updated_at: 172_800_000,
            state: State::default(),
        }
    }

    #[test]
    fn more_rows_use_the_final_visible_id_even_when_times_are_equal() {
        let mut rows: Vec<_> = (0..26).map(row).collect();
        let cursor = next(&mut rows).unwrap().unwrap();
        assert_eq!(rows.len(), 25);
        assert_eq!(rows.last().unwrap().id, "24");
        assert_eq!(cursor, "eyJ1cGRhdGVkQXQiOjE3MjgwMDAwMCwiaWQiOiIyNCJ9");
        assert_eq!(next(&mut rows), Ok(None));
        assert_eq!(rows.len(), 25);
        assert_eq!(next(&mut vec![]), Ok(None));
    }

    #[test]
    fn cursor_bytes_match_bookmarked_urls_before_the_epoch() {
        let cursor = Cursor {
            id: r#"a"\🐾é"#,
            updated_at: -1,
        };
        assert_eq!(
            cursor.encode().unwrap(),
            "eyJ1cGRhdGVkQXQiOi0xLCJpZCI6ImFcIlxc8J-QvsOpIn0"
        );
    }

    #[test]
    fn invalid_dates_and_empty_ids_leave_the_first_page_unbounded() {
        for (updated_at, id) in [(0, ""), (i64::MAX, "next"), (i64::MIN, "next")] {
            assert_eq!(Cursor { id, updated_at }.boundary(), None);
        }
        assert_eq!(
            Cursor {
                id: " ",
                updated_at: 0
            }
            .boundary(),
            Some((UNIX_EPOCH, " "))
        );
    }

    #[test]
    fn accepts_copied_links_with_either_alphabet_and_stops_at_padding() {
        let expected = Some((
            UNIX_EPOCH - std::time::Duration::from_millis(1),
            r#"a"\🐾é"#.into(),
        ));
        let link = "eyJ1cGRhdGVkQXQiOi0xLCJpZCI6ImFcIlxc8J-QvsOpIn0";
        let copied = link.replace('-', "+");
        for value in [
            link.to_owned(),
            format!("{}3", &link[..link.len() - 1]),
            copied,
            format!("\n{link}=\nignore"),
            format!("{} \r\n{}", &link[..6], &link[6..]),
        ] {
            assert_eq!(bookmark(&value), expected);
        }
        let other = URL_SAFE_NO_PAD.encode(r#"{"updatedAt":0,"id":"𐌿?ÿ"}"#);
        assert!(other.contains('_'));
        assert_eq!(
            bookmark(&(other.clone() + "a")),
            Some((UNIX_EPOCH, "𐌿?ÿ".into()))
        );
        assert_eq!(
            bookmark(&other.replace('_', "/")),
            Some((UNIX_EPOCH, "𐌿?ÿ".into()))
        );
    }

    #[test]
    fn clips_fractional_milliseconds_and_preserves_a_whitespace_id() {
        for (number, ms) in [
            ("-1.9", -1),
            ("0.99", 0),
            ("1.7e1", 17),
            ("-8639999999971000.9", -8_639_999_999_971_001),
            ("8588159999971174.9", 8_588_159_999_971_175),
            ("8640000000000000", 8_640_000_000_000_000),
        ] {
            let input = format!(r#"{{"id":"before","updatedAt":{number},"id":" "}}"#);
            let code = URL_SAFE_NO_PAD.encode(input);
            assert_eq!(bookmark(&code), Some((timestamp(ms).unwrap(), " ".into())));
        }
    }

    #[test]
    fn broken_or_incomplete_bookmarks_fall_back_to_the_start() {
        for value in [
            "",
            "not-a-cursor",
            "?",
            "null",
            "[]",
            "false",
            "{}",
            r#"{"updatedAt":2}"#,
            r#"{"id":"s"}"#,
            r#"{"id":7,"updatedAt":0}"#,
            r#"{"id":"","updatedAt":1}"#,
            r#"{"id":"s","updatedAt":"0"}"#,
            r#"{"id":"s","updatedAt":1e400}"#,
            r#"{"id":"s","updatedAt":8640000000000001}"#,
        ] {
            assert_eq!(bookmark(&URL_SAFE_NO_PAD.encode(value)), None);
        }
        assert_eq!(bookmark("not-a-cursor"), None);
    }

    #[test]
    fn unknown_categories_do_not_change_either_decision() {
        let mut state = State::default();
        assert_eq!((state.analytics, state.marketing), ("unset", "unset"));
        state.apply("analytics", false);
        state.apply("marketing", true);
        state.apply("Analytics", true);
        state.apply("extra", false);
        assert_eq!((state.analytics, state.marketing), ("withdrawn", "granted"));
        state.apply("analytics", true);
        state.apply("marketing", false);
        assert_eq!((state.analytics, state.marketing), ("granted", "withdrawn"));
    }
}
