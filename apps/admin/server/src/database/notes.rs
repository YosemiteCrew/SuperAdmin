use super::Database;
use super::time::{milliseconds, timestamp};
use serde::Serialize;
use serde_json::Value;
use std::time::SystemTime;
use superadmin::{
    orgnotes::{LIMITS, legacy_prefix},
    trim,
};
use tokio_postgres::{Row, types::ToSql};
use uuid::Uuid;

const IMPORTED: &str = r#"
    SELECT 1 FROM "superadmin"."OrgNoteImport" WHERE "orgId" = $1"#;
const PRESENT: &str = r#"
    SELECT 1 FROM "superadmin"."OrgNote" WHERE "orgId" = $1 LIMIT 1"#;
const MARK: &str = r#"
    INSERT INTO "superadmin"."OrgNoteImport" ("orgId") VALUES ($1)
    ON CONFLICT ("orgId") DO NOTHING"#;
const COPY: &str = r#"
    INSERT INTO "superadmin"."OrgNote" ("orgId", "id", "actorId", "actorEmail", "content", "at")
    SELECT $1, n.* FROM unnest($2::text[], $3::text[], $4::text[], $5::text[], $6::timestamp[]) AS n
    ON CONFLICT ("id") DO NOTHING"#;
const RECENT: &str = r#"
    SELECT "id", "actorId", "actorEmail", "content", "at" FROM "superadmin"."OrgNote"
    WHERE "orgId" = $1 ORDER BY "at" DESC, "id" DESC LIMIT $2"#;
const APPEND: &str = r#"
    INSERT INTO "superadmin"."OrgNote" ("orgId", "id", "actorId", "actorEmail", "content", "at")
    VALUES ($1, $2, $3, $4, $5, $6)"#;
const STALE: &str = r#"
    SELECT "id" FROM "superadmin"."OrgNote"
    WHERE "orgId" = $1 ORDER BY "at" DESC, "id" DESC OFFSET $2"#;
const PRUNE: &str = r#"
    DELETE FROM "superadmin"."OrgNote" WHERE "orgId" = $1 AND "id" = ANY($2)"#;

#[derive(Debug, PartialEq, Eq)]
pub enum NoteError {
    Unavailable,
    InvalidRecord,
    Unconfirmed,
}
use NoteError::{InvalidRecord, Unavailable, Unconfirmed};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub actor_id: String,
    pub actor_email: String,
    pub content: String,
    pub at: i64,
}

impl TryFrom<Row> for Note {
    type Error = NoteError;

    fn try_from(row: Row) -> Result<Self, NoteError> {
        let text = |field: &str| row.try_get(field).map_err(|_| InvalidRecord);
        Ok(Self {
            id: text("id")?,
            actor_id: text("actorId")?,
            actor_email: text("actorEmail")?,
            content: text("content")?,
            at: milliseconds(row.try_get("at").map_err(|_| InvalidRecord)?).ok_or(InvalidRecord)?,
        })
    }
}

#[derive(Default)]
struct Batch<'a> {
    ids: Vec<&'a str>,
    actors: Vec<&'a str>,
    emails: Vec<&'a str>,
    contents: Vec<&'a str>,
    dates: Vec<SystemTime>,
}

fn legacy_batch(notes: &Value) -> Result<Batch<'_>, NoteError> {
    let mut batch = Batch::default();
    let Some(rows) = notes.as_array() else {
        return Ok(batch);
    };
    for fields in rows.iter().filter_map(Value::as_object) {
        let text = |name: &str| fields.get(name).and_then(Value::as_str);
        let (Some(id), Some(actor), Some(email), Some(content), Some(at)) = (
            text("id"),
            text("actorId"),
            text("actorEmail"),
            text("content"),
            fields.get("at").and_then(Value::as_f64),
        ) else {
            continue;
        };
        // A stored organization reference is replaced by the current one.
        if fields.keys().any(|key| {
            !matches!(
                key.as_str(),
                "id" | "actorId" | "actorEmail" | "content" | "orgId" | "at"
            )
        }) {
            return Err(InvalidRecord);
        }
        let date = timestamp(at as i64).ok_or(InvalidRecord)?;
        batch.ids.push(id);
        batch.actors.push(actor);
        batch.emails.push(email);
        batch.contents.push(content);
        batch.dates.push(date);
    }
    Ok(batch)
}

pub struct Notes<'a> {
    db: &'a Database,
    org: &'a str,
}

async fn prior_notes(
    org: &str,
    existing: bool,
    load: impl AsyncFnOnce(String) -> Result<Value, NoteError>,
) -> Result<Option<Value>, NoteError> {
    match legacy_prefix(existing) {
        Some(prefix) => load(format!("{prefix}{org}")).await.map(Some),
        None => Ok(None),
    }
}

impl<'a> Notes<'a> {
    async fn exists(&self, sql: &'static str) -> Result<bool, NoteError> {
        self.db
            .query_with(sql, &[&self.org])
            .await
            .map(|rows| !rows.is_empty())
            .map_err(|_| Unavailable)
    }

    async fn change(
        &self,
        sql: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Vec<Row>, NoteError> {
        self.db
            .query_with(sql, params)
            .await
            .map_err(|_| Unconfirmed)
    }

    pub async fn open(
        db: &'a Database,
        org: &'a str,
        load: impl AsyncFnOnce(String) -> Result<Value, NoteError>,
    ) -> Result<Self, NoteError> {
        let notes = Self { db, org };
        if notes.exists(IMPORTED).await? {
            return Ok(notes);
        }
        let existing = notes.exists(PRESENT).await?;
        if let Some(legacy) = prior_notes(org, existing, load).await? {
            let rows = legacy_batch(&legacy)?;
            if !rows.ids.is_empty() {
                notes
                    .change(
                        COPY,
                        &[
                            &org,
                            &rows.ids,
                            &rows.actors,
                            &rows.emails,
                            &rows.contents,
                            &rows.dates,
                        ],
                    )
                    .await?;
            }
        }
        notes.change(MARK, &[&org]).await?;
        Ok(notes)
    }

    pub async fn recent(&self) -> Result<Vec<Note>, NoteError> {
        self.db
            .query_with(RECENT, &[&self.org, &LIMITS.history])
            .await
            .map_err(|_| Unavailable)?
            .into_iter()
            .map(Note::try_from)
            .collect()
    }

    pub async fn add(&self, actor: &str, email: &str, content: &str) -> Result<(), NoteError> {
        let id = Uuid::new_v4().to_string();
        let at = super::time::current_timestamp().ok_or(InvalidRecord)?;
        self.change(
            APPEND,
            &[&self.org, &id, &actor, &email, &trim(content), &at],
        )
        .await?;
        let stale = self
            .change(STALE, &[&self.org, &LIMITS.history])
            .await?
            .into_iter()
            .map(|row| row.try_get::<_, String>("id").map_err(|_| Unconfirmed))
            .collect::<Result<Vec<_>, _>>()?;
        if !stale.is_empty() {
            self.change(PRUNE, &[&self.org, &stale]).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn a_closed_pool_distinguishes_unavailable_notes_from_unconfirmed_writes() {
        let db = Database::closed_pool();
        let unopened = Notes::open(&db, "north", async |_| panic!("unexpected import")).await;
        assert!(matches!(unopened, Err(Unavailable)));
        let notes = Notes {
            db: &db,
            org: "north",
        };
        assert!(matches!(notes.recent().await, Err(Unavailable)));
        assert_eq!(
            notes.add("author", "a@example.invalid", "note").await,
            Err(Unconfirmed)
        );
    }

    fn sample() -> Value {
        json!({"id":"x","actorId":"author","actorEmail":"author@example.invalid","content":"  原文  ","at":-1.8})
    }

    #[tokio::test]
    async fn only_an_empty_history_can_read_prior_notes_for_the_requested_organization() {
        let mut keys = Vec::new();
        for existing in [true, false] {
            let result = prior_notes("東京:North/2", existing, async |key| {
                keys.push(key);
                Ok(json!([sample()]))
            })
            .await
            .unwrap();
            if existing {
                assert!(result.is_none());
                assert!(keys.is_empty());
            } else {
                assert_eq!(keys, ["superadmin:org-notes:東京:North/2"]);
                assert_eq!(result, Some(json!([sample()])));
            }
        }
    }

    #[tokio::test]
    async fn a_failed_history_read_cannot_look_like_a_completed_empty_import() {
        let result = prior_notes("North", false, async |_| Err(Unavailable)).await;
        assert_eq!(result, Err(Unavailable));
        let result = prior_notes("North", false, async |_| Ok(json!([]))).await;
        assert_eq!(result, Ok(Some(json!([]))));
    }

    #[test]
    fn imports_preserve_order_text_and_duplicate_ids_until_insertion() {
        let first = sample();
        let mut second = sample();
        second["orgId"] = json!("other");
        second["at"] = json!(2.9);
        second["actorId"] = json!("later");
        second["actorEmail"] = json!("updated@example.invalid");
        second["content"] = json!("later note");
        let rows = json!([first, null, second]);
        let batch = legacy_batch(&rows).unwrap();
        assert_eq!(batch.ids, ["x", "x"]);
        assert_eq!(batch.actors, ["author", "later"]);
        assert_eq!(
            batch.emails,
            ["author@example.invalid", "updated@example.invalid"]
        );
        assert_eq!(batch.contents, ["  原文  ", "later note"]);
        assert_eq!(batch.dates, [timestamp(-1).unwrap(), timestamp(2).unwrap()]);
    }

    #[test]
    fn invalid_entries_never_create_partial_rows() {
        for name in ["id", "actorId", "actorEmail", "content", "at"] {
            let mut item = sample();
            item[name] = if name == "at" {
                json!("123")
            } else {
                json!(12)
            };
            let rows = json!([item, sample()]);
            assert_eq!(legacy_batch(&rows).unwrap().ids, ["x"]);
        }
        for value in [Value::Null, json!([null, true, [], 42, {}]), sample()] {
            assert!(legacy_batch(&value).unwrap().ids.is_empty());
        }
    }

    #[test]
    fn bad_dates_and_unknown_columns_reject_the_batch() {
        for at in [-8_640_000_000_000_000i64, 8_640_000_000_000_000] {
            let mut note = sample();
            note["at"] = json!(at);
            assert_eq!(
                legacy_batch(&json!([note])).unwrap().dates,
                [timestamp(at).unwrap()]
            );
            note["at"] = json!(at + at.signum());
            assert!(matches!(
                legacy_batch(&json!([sample(), note])),
                Err(InvalidRecord)
            ));
        }
        let mut item = sample();
        item["extra"] = json!("unsupported");
        assert!(matches!(legacy_batch(&json!([item])), Err(InvalidRecord)));
    }

    #[test]
    fn response_shape_matches_the_panel() {
        let note = Note {
            id: "x".into(),
            actor_id: "author".into(),
            actor_email: "author@example.invalid".into(),
            content: "  原文  ".into(),
            at: -1,
        };
        let mut expected = sample();
        expected["at"] = json!(-1);
        assert_eq!(serde_json::to_value(note).unwrap(), expected);
    }
}
