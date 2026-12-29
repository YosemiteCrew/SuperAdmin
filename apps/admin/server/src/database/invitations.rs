use super::time::{milliseconds, timestamp};
use super::{Database, TIMEOUT};
use deadpool_postgres::Client;
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime};
use subtle::ConstantTimeEq;
use superadmin::invitations::{CAP, POLICY, TTL_MS};
use tokio::time::timeout;
use tokio_postgres::{Row, types::ToSql};
use uuid::Uuid;

const IMPORTED: &str = r#"SELECT "id" FROM "superadmin"."InviteImport" WHERE "id" = $1"#;
const MARK: &str = r#"INSERT INTO "superadmin"."InviteImport" ("id") VALUES ($1)
    ON CONFLICT ("id") DO NOTHING"#;
const COPY: &str = r#"INSERT INTO "superadmin"."Invite"
    ("id", "token", "email", "createdBy", "createdByEmail", "createdAt", "expiresAt",
     "usedAt", "usedBy", "usedByEmail", "revokedAt", "revokedBy")
    VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
    ON CONFLICT DO NOTHING"#;

const RECENT: &str = r#"SELECT "id", "token", "email", "createdBy", "createdByEmail",
    "createdAt", "expiresAt", "usedAt", "usedBy", "usedByEmail", "revokedAt", "revokedBy"
    FROM "superadmin"."Invite" ORDER BY "createdAt" DESC, "id" DESC LIMIT $1"#;
const ALL: &str = r#"SELECT "id", "token", "email", "createdBy", "createdByEmail",
    "createdAt", "expiresAt", "usedAt", "usedBy", "usedByEmail", "revokedAt", "revokedBy"
    FROM "superadmin"."Invite""#;
const LOCK: &str = "SELECT pg_advisory_xact_lock($1)";
const CREATE: &str = r#"INSERT INTO "superadmin"."Invite"
    ("id", "token", "email", "createdBy", "createdByEmail", "createdAt", "expiresAt")
    VALUES ($1,$2,$3,$4,$5,$6,$7)
    RETURNING "id", "token", "email", "createdBy", "createdByEmail", "createdAt", "expiresAt",
              "usedAt", "usedBy", "usedByEmail", "revokedAt", "revokedBy""#;
const PRUNE: &str = r#"DELETE FROM "superadmin"."Invite" WHERE "id" IN
    (SELECT "id" FROM "superadmin"."Invite" ORDER BY "createdAt" DESC, "id" DESC OFFSET $1)"#;

const CLAIM: &str = r#"UPDATE "superadmin"."Invite" SET "usedAt" = $3,
    "usedBy" = $4, "usedByEmail" = $5
    WHERE "token" = $1 AND "usedAt" IS NULL AND "revokedAt" IS NULL AND "expiresAt" > $2"#;
const RELEASE: &str = r#"UPDATE "superadmin"."Invite" SET "usedAt" = NULL,
    "usedBy" = NULL, "usedByEmail" = NULL
    WHERE "token" = $1 AND "usedBy" = $2 AND "usedAt" IS NOT NULL AND "revokedAt" IS NULL"#;
const REVOKE: &str = r#"UPDATE "superadmin"."Invite" SET "revokedAt" = $3, "revokedBy" = $4
    WHERE "id" = $1 AND "usedAt" IS NULL AND "revokedAt" IS NULL AND "expiresAt" > $2"#;

#[derive(Debug, PartialEq, Eq)]
pub enum StoreError {
    Unavailable,
    InvalidRecord,
    Unconfirmed,
}

use StoreError::{InvalidRecord, Unavailable, Unconfirmed};

pub struct Invitation {
    pub id: String,
    pub token: String,
    pub email: String,
    pub created_by: String,
    pub created_by_email: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub used_at: Option<i64>,
    pub used_by: Option<String>,
    pub used_by_email: Option<String>,
    pub revoked_at: Option<i64>,
    pub revoked_by: Option<String>,
}

fn read_millis(time: SystemTime) -> Result<i64, StoreError> {
    milliseconds(time).ok_or(InvalidRecord)
}

fn read_text(text: Option<String>) -> Option<String> {
    text.filter(|s| !s.is_empty())
}

impl TryFrom<Row> for Invitation {
    type Error = StoreError;

    fn try_from(row: Row) -> Result<Self, StoreError> {
        let optional_date = |column: &str| {
            row.try_get::<_, Option<SystemTime>>(column)
                .map_err(|_| InvalidRecord)?
                .map(read_millis)
                .transpose()
        };
        Ok(Self {
            id: row.try_get("id").map_err(|_| InvalidRecord)?,
            token: row.try_get("token").map_err(|_| InvalidRecord)?,
            email: row.try_get("email").map_err(|_| InvalidRecord)?,
            created_by: row.try_get("createdBy").map_err(|_| InvalidRecord)?,
            created_by_email: row.try_get("createdByEmail").map_err(|_| InvalidRecord)?,
            created_at: read_millis(row.try_get("createdAt").map_err(|_| InvalidRecord)?)?,
            expires_at: read_millis(row.try_get("expiresAt").map_err(|_| InvalidRecord)?)?,
            used_at: optional_date("usedAt")?,
            used_by: read_text(row.try_get("usedBy").map_err(|_| InvalidRecord)?),
            used_by_email: read_text(row.try_get("usedByEmail").map_err(|_| InvalidRecord)?),
            revoked_at: optional_date("revokedAt")?,
            revoked_by: read_text(row.try_get("revokedBy").map_err(|_| InvalidRecord)?),
        })
    }
}

fn date(ms: i64) -> Result<SystemTime, StoreError> {
    timestamp(ms).ok_or(InvalidRecord)
}

fn lifetime(now: i64) -> Result<(SystemTime, SystemTime), StoreError> {
    let end = now.checked_add(i64::from(TTL_MS)).ok_or(InvalidRecord)?;
    Ok((date(now)?, date(end)?))
}

struct NewLink {
    id: String,
    token: String,
    start: SystemTime,
    end: SystemTime,
}

fn new_link(now: Option<i64>) -> Result<NewLink, StoreError> {
    let (start, end) = lifetime(now.ok_or(InvalidRecord)?)?;
    Ok(NewLink {
        id: Uuid::new_v4().to_string(),
        token: Uuid::new_v4().to_string(),
        start,
        end,
    })
}

fn event_times(
    mut clock: impl FnMut() -> Option<i64>,
) -> Result<(SystemTime, SystemTime), StoreError> {
    let mut sample = || date(clock().ok_or(InvalidRecord)?);
    Ok((sample()?, sample()?))
}

const LIMIT: i64 = {
    assert!(CAP <= i64::MAX as usize);
    CAP as i64
};

async fn write_within<C, E, T>(
    budget: Duration,
    acquire: impl Future<Output = Result<C, E>>,
    operation: impl AsyncFnOnce(C) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let Ok(Ok(client)) = timeout(budget, acquire).await else {
        return Err(Unavailable);
    };
    timeout(budget, operation(client))
        .await
        .unwrap_or(Err(Unconfirmed))
}

async fn copy_rows(client: &mut Client, rows: Vec<Invitation>) -> Result<(), StoreError> {
    if rows.is_empty() {
        return Ok(());
    }
    let tx = client.transaction().await.map_err(|_| Unavailable)?;
    let insert = tx.prepare(COPY).await.map_err(|_| Unavailable)?;
    for item in rows {
        tx.execute(
            &insert,
            &[
                &item.id,
                &item.token,
                &item.email,
                &item.created_by,
                &item.created_by_email,
                &date(item.created_at)?,
                &date(item.expires_at)?,
                &item.used_at.map(date).transpose()?,
                &item.used_by,
                &item.used_by_email,
                &item.revoked_at.map(date).transpose()?,
                &item.revoked_by,
            ],
        )
        .await
        .map_err(|_| Unavailable)?;
    }
    tx.commit().await.map_err(|_| Unconfirmed)
}

pub struct Store<'a> {
    db: &'a Database,
}

impl Database {
    pub async fn invitations<F>(
        &self,
        legacy: impl FnOnce(&'static str, &'static str) -> F,
    ) -> Result<Store<'_>, StoreError>
    where
        F: Future<Output = Result<Vec<Invitation>, StoreError>>,
    {
        let marker = POLICY.marker;
        if self
            .query_with(IMPORTED, &[&marker])
            .await
            .map_err(|_| Unavailable)?
            .is_empty()
        {
            let rows = legacy(POLICY.store_id, POLICY.key).await?;
            write_within(TIMEOUT, self.0.get(), async |mut client| {
                copy_rows(&mut client, rows).await?;
                client
                    .execute(MARK, &[&marker])
                    .await
                    .map(|_| ())
                    .map_err(|_| Unconfirmed)
            })
            .await?;
        }
        Ok(Store { db: self })
    }
}

fn changed(count: u64) -> Result<bool, StoreError> {
    match count {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Unconfirmed),
    }
}

impl Store<'_> {
    pub async fn recent(&self) -> Result<Vec<Invitation>, StoreError> {
        self.db
            .query_with(RECENT, &[&LIMIT])
            .await
            .map_err(|_| Unavailable)?
            .into_iter()
            .map(Invitation::try_from)
            .collect()
    }

    pub async fn find(&self, candidate: &str) -> Result<Option<Invitation>, StoreError> {
        let expected = Sha256::digest(candidate.as_bytes());
        let rows = self.db.query(ALL).await.map_err(|_| Unavailable)?;
        for row in rows {
            let stored: &str = row.try_get("token").map_err(|_| InvalidRecord)?;
            if bool::from(expected.ct_eq(&Sha256::digest(stored.as_bytes()))) {
                return Invitation::try_from(row).map(Some);
            }
        }
        Ok(None)
    }

    pub async fn create(
        &self,
        email: &str,
        created_by: &str,
        created_by_email: &str,
    ) -> Result<Invitation, StoreError> {
        write_within(TIMEOUT, self.db.0.get(), async |mut client| {
            let tx = client.transaction().await.map_err(|_| Unavailable)?;
            tx.query_one(LOCK, &[&i64::from(POLICY.lock_id)])
                .await
                .map_err(|_| Unavailable)?;
            let link = new_link(super::time::now())?;
            let row = tx
                .query_one(
                    CREATE,
                    &[
                        &link.id,
                        &link.token,
                        &email,
                        &created_by,
                        &created_by_email,
                        &link.start,
                        &link.end,
                    ],
                )
                .await
                .map_err(|_| Unavailable)?;
            let invitation = Invitation::try_from(row)?;
            tx.execute(PRUNE, &[&LIMIT])
                .await
                .map_err(|_| Unavailable)?;
            tx.commit()
                .await
                .map(|()| invitation)
                .map_err(|_| Unconfirmed)
        })
        .await
    }

    async fn change(
        &self,
        sql: &'static str,
        values: &[&(dyn ToSql + Sync)],
    ) -> Result<bool, StoreError> {
        write_within(TIMEOUT, self.db.0.get(), async |client| {
            let count = client.execute(sql, values).await.map_err(|_| Unconfirmed)?;
            changed(count)
        })
        .await
    }

    pub async fn claim(&self, token: &str, user: &str, email: &str) -> Result<bool, StoreError> {
        let (check, used) = event_times(super::time::now)?;
        self.change(CLAIM, &[&token, &check, &used, &user, &email])
            .await
    }

    pub async fn release(&self, token: &str, user: &str) -> Result<bool, StoreError> {
        self.change(RELEASE, &[&token, &user]).await
    }

    pub async fn revoke(&self, id: &str, actor: &str) -> Result<bool, StoreError> {
        let (check, revoked) = event_times(super::time::now)?;
        self.change(REVOKE, &[&id, &check, &revoked, &actor]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[tokio::test]
    async fn a_closed_pool_does_not_turn_invitation_failures_into_rejected_actions() {
        let db = Database::closed_pool();
        let unopened = db
            .invitations(|_, _| async { panic!("import before reading its marker") })
            .await;
        assert!(matches!(unopened, Err(Unavailable)));
        let store = Store { db: &db };
        assert!(matches!(store.recent().await, Err(Unavailable)));
        assert!(matches!(store.find("missing").await, Err(Unavailable)));
        assert!(matches!(
            store
                .create("new@example.invalid", "author", "author@example.invalid")
                .await,
            Err(Unavailable)
        ));
        assert_eq!(
            store.claim("missing", "guest", "new@example.invalid").await,
            Err(Unavailable)
        );
        assert_eq!(store.release("missing", "guest").await, Err(Unavailable));
        assert_eq!(store.revoke("missing", "author").await, Err(Unavailable));
    }

    #[tokio::test]
    async fn a_timeout_before_and_after_acquiring_the_writer_has_distinct_outcomes() {
        use std::future::pending;

        for (pool, expected) in [
            (None, Unavailable),
            (Some(Err(())), Unavailable),
            (Some(Ok("writer")), Unconfirmed),
        ] {
            let started = std::cell::Cell::new(false);
            let acquire = async {
                match pool {
                    Some(result) => result,
                    None => pending().await,
                }
            };
            let result = timeout(
                Duration::from_secs(1),
                write_within(Duration::ZERO, acquire, async |writer| {
                    assert_eq!(writer, "writer");
                    started.set(true);
                    pending::<Result<(), StoreError>>().await
                }),
            )
            .await
            .unwrap();
            assert_eq!(started.get(), pool == Some(Ok("writer")));
            assert_eq!(result, Err(expected));
        }
    }

    #[tokio::test]
    async fn a_completed_write_returns_its_receipt_or_the_original_failure() {
        async fn complete(result: Result<u64, StoreError>) -> Result<u64, StoreError> {
            write_within(
                TIMEOUT,
                std::future::ready(Ok::<_, ()>(result)),
                async |outcome| outcome,
            )
            .await
        }
        assert_eq!(complete(Ok(47)).await, Ok(47));
        assert_eq!(complete(Err(InvalidRecord)).await, Err(InvalidRecord));
        assert_eq!(complete(Err(Unavailable)).await, Err(Unavailable));
        assert_eq!(complete(Err(Unconfirmed)).await, Err(Unconfirmed));
    }

    #[test]
    fn simultaneously_issued_links_have_separate_identities_and_the_same_expiry() {
        let first = new_link(Some(-1)).unwrap();
        let other = new_link(Some(-1)).unwrap();
        let values = [&first.id, &first.token, &other.id, &other.token];
        for (index, value) in values.iter().enumerate() {
            let parsed = Uuid::parse_str(value).unwrap();
            assert_eq!(parsed.get_version_num(), 4);
            assert_eq!(&parsed.to_string(), *value);
            assert!(!values[..index].contains(value));
        }
        assert_eq!(first.start, UNIX_EPOCH - Duration::from_millis(1));
        assert_eq!(first.end, UNIX_EPOCH + Duration::from_millis(86_399_999));
        assert_eq!(first.start, other.start);
        assert_eq!(first.end, other.end);
    }

    #[test]
    fn a_missing_or_invalid_clock_cannot_issue_a_link() {
        for now in [None, Some(i64::MAX), Some(-8_640_000_000_000_001)] {
            assert!(matches!(new_link(now), Err(InvalidRecord)));
        }
    }

    #[test]
    fn new_invites_expire_after_one_day_at_millisecond_precision() {
        let start = 1_786_499_099_123;
        let (created, expires) = lifetime(start).unwrap();
        assert_eq!(read_millis(created), Ok(start));
        assert_eq!(read_millis(expires), Ok(start + 86_400_000));
        assert_eq!(
            expires.duration_since(created).unwrap(),
            Duration::from_secs(86_400)
        );
    }

    #[test]
    fn both_ends_of_the_invitation_must_fit_the_calendar() {
        let last = 8_640_000_000_000_000;
        let day = 86_400_000;
        for start in [-last, -day, last - day] {
            let (issued, expires) = lifetime(start).unwrap();
            assert_eq!(read_millis(issued), Ok(start));
            assert_eq!(read_millis(expires), Ok(start + day));
        }
        assert_eq!(lifetime(last - day + 1), Err(InvalidRecord));
        assert_eq!(lifetime(-last - 1), Err(InvalidRecord));
        let outside = Duration::from_millis(last as u64 + 1);
        for at in [UNIX_EPOCH - outside, UNIX_EPOCH + outside] {
            assert_eq!(read_millis(at), Err(InvalidRecord));
        }
    }

    #[test]
    fn invalid_expiration_fails_before_a_row_is_created() {
        for start in [i64::MAX, i64::MIN, 8_640_000_000_000_000] {
            assert_eq!(lifetime(start), Err(InvalidRecord));
        }
    }

    #[test]
    fn transition_checks_and_writes_read_the_clock_in_order() {
        let mut ticks = [-1, 0].into_iter();
        let times = event_times(|| ticks.next()).unwrap();
        assert_eq!(times, (UNIX_EPOCH - Duration::from_millis(1), UNIX_EPOCH));
        assert_eq!(ticks.next(), None);
    }

    #[test]
    fn an_invalid_check_time_aborts_the_transition() {
        let mut ticks = [i64::MAX, 7].into_iter();
        assert_eq!(event_times(|| ticks.next()), Err(InvalidRecord));
        assert_eq!(ticks.next(), Some(7));
        let mut ticks = [0, i64::MAX].into_iter();
        assert_eq!(event_times(|| ticks.next()), Err(InvalidRecord));
    }

    #[test]
    fn missing_clock_readings_never_complete_a_transition() {
        for mut ticks in [vec![], vec![0]] {
            assert_eq!(event_times(|| ticks.pop()), Err(InvalidRecord));
        }
    }

    #[test]
    fn missing_text_is_omitted_but_supplied_text_is_preserved() {
        assert_eq!(read_text(None), None);
        assert_eq!(read_text(Some(String::new())), None);
        for value in [" ", "0", "Zoë"] {
            assert_eq!(read_text(Some(value.into())).as_deref(), Some(value));
        }
    }

    #[test]
    fn only_a_single_updated_row_is_a_confirmed_transition() {
        assert_eq!(changed(0), Ok(false));
        assert_eq!(changed(1), Ok(true));
        assert_eq!(changed(2), Err(Unconfirmed));
        assert_eq!(changed(u64::MAX), Err(Unconfirmed));
    }
}
