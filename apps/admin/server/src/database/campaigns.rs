use super::time::{milliseconds, timestamp};
use super::{Database, TIMEOUT};
use serde::Serialize;
use superadmin::compose::HISTORY_LIMIT;
use tokio::time::timeout;
use tokio_postgres::Row;
use uuid::Uuid;

const HISTORY: &str = r#"
    SELECT "id", "subject", "preview", CAST("audience" AS text) AS "audience",
           "sentCount", "failedCount", "sentAt", "sentBy", "sentByEmail"
      FROM "superadmin"."CrmCampaign"
     ORDER BY "sentAt" DESC, "id" DESC
     LIMIT $1"#;

const APPEND: &str = r#"
    INSERT INTO "superadmin"."CrmCampaign"
        ("id", "subject", "preview", "audience", "sentCount",
         "failedCount", "sentAt", "sentBy", "sentByEmail")
    VALUES ($1, $2, $3, CAST($4 AS text)::"superadmin"."CrmCampaignAudience",
            $5, $6, $7, $8, $9)
    RETURNING "id", "subject", "preview", CAST("audience" AS text) AS "audience",
              "sentCount", "failedCount", "sentAt", "sentBy", "sentByEmail""#;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Audience {
    All,
    Admins,
}

impl Audience {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "all" => Some(Self::All),
            "admins" => Some(Self::Admins),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Admins => "admins",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub subject: String,
    pub preview: String,
    pub audience: Audience,
    pub sent_count: i32,
    pub failed_count: i32,
    pub sent_at: i64,
    pub sent_by: String,
    pub sent_by_email: String,
}

#[derive(Serialize)]
pub struct Campaign {
    pub id: String,
    #[serde(flatten)]
    pub delivery: Delivery,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HistoryError {
    Unavailable,
    InvalidDate,
    Unconfirmed,
}

fn decode(row: Row) -> Option<Campaign> {
    Some(Campaign {
        id: row.try_get("id").ok()?,
        delivery: Delivery {
            subject: row.try_get("subject").ok()?,
            preview: row.try_get("preview").ok()?,
            audience: Audience::parse(row.try_get("audience").ok()?)?,
            sent_count: row.try_get("sentCount").ok()?,
            failed_count: row.try_get("failedCount").ok()?,
            sent_at: milliseconds(row.try_get("sentAt").ok()?)?,
            sent_by: row.try_get("sentBy").ok()?,
            sent_by_email: row.try_get("sentByEmail").ok()?,
        },
    })
}

impl TryFrom<Row> for Campaign {
    type Error = HistoryError;

    fn try_from(row: Row) -> Result<Self, Self::Error> {
        decode(row).ok_or(HistoryError::Unavailable)
    }
}

impl Database {
    pub async fn stored_campaigns(&self) -> Result<Vec<Campaign>, HistoryError> {
        const LIMIT: i64 = {
            assert!(HISTORY_LIMIT <= i64::MAX as usize);
            HISTORY_LIMIT as i64
        };
        self.query_with(HISTORY, &[&LIMIT])
            .await
            .map_err(|_| HistoryError::Unavailable)?
            .into_iter()
            .map(Campaign::try_from)
            .collect()
    }

    pub async fn record_campaign(&self, delivery: &Delivery) -> Result<Campaign, HistoryError> {
        let sent_at = timestamp(delivery.sent_at).ok_or(HistoryError::InvalidDate)?;
        let id = Uuid::new_v4().to_string();
        let audience = delivery.audience.name();
        let client = timeout(TIMEOUT, self.0.get())
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or(HistoryError::Unavailable)?;
        // A missing reply does not tell us whether the entry was saved.
        timeout(
            TIMEOUT,
            client.query_one(
                APPEND,
                &[
                    &id,
                    &delivery.subject,
                    &delivery.preview,
                    &audience,
                    &delivery.sent_count,
                    &delivery.failed_count,
                    &sent_at,
                    &delivery.sent_by,
                    &delivery.sent_by_email,
                ],
            ),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .and_then(decode)
        .ok_or(HistoryError::Unconfirmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_closed_pool_does_not_confirm_a_delivery_or_show_an_empty_history() {
        let db = Database::closed_pool();
        let mut delivery = Delivery {
            subject: "News".into(),
            preview: "Preview".into(),
            audience: Audience::Admins,
            sent_count: 2,
            failed_count: 1,
            sent_at: 0,
            sent_by: "sender".into(),
            sent_by_email: "sender@example.invalid".into(),
        };
        assert!(matches!(
            db.stored_campaigns().await,
            Err(HistoryError::Unavailable)
        ));
        assert!(matches!(
            db.record_campaign(&delivery).await,
            Err(HistoryError::Unavailable)
        ));

        delivery.sent_at = i64::MAX;
        assert!(matches!(
            db.record_campaign(&delivery).await,
            Err(HistoryError::InvalidDate)
        ));
    }

    #[test]
    fn stored_audiences_keep_their_meaning() {
        for (audience, wire) in [(Audience::All, "all"), (Audience::Admins, "admins")] {
            assert_eq!(audience.name(), wire);
            assert!(Audience::parse(wire) == Some(audience));
        }
    }

    #[test]
    fn unrecognized_audiences_are_not_widened() {
        for value in ["", "All", "admins ", "admin", "other"] {
            assert!(Audience::parse(value).is_none());
        }
    }
}
