use super::Database;
use super::time::{milliseconds, timestamp};
use std::time::SystemTime;
use superadmin::ap::Counts;
use superadmin::licenseaccess::{Check, Decision, authorize};
use superadmin::licenseactions::{Completion, revocation, validate};
use tokio_postgres::Row;

const LIST: &str = r#"
    SELECT "id", "orgId", "instanceDomain", "tier", "issuedAt", "expiresAt", "revokedAt"
      FROM "superadmin"."APLicenseToken"
     ORDER BY "issuedAt" DESC"#;

const BINDING: &str = r#"
    SELECT "orgId", "instanceDomain", "revokedAt" IS NULL AS "unrevoked"
      FROM "superadmin"."APLicenseToken"
     WHERE "id" = $1"#;

const ISSUE: &str = r#"
    INSERT INTO "superadmin"."APLicenseToken"
        ("id", "orgId", "instanceDomain", "token", "keyId", "tier", "issuedAt", "expiresAt")
    VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
    RETURNING "id""#;

const REVOKE: &str = r#"
    UPDATE "superadmin"."APLicenseToken"
       SET "revokedAt" = $1, "revokedBy" = $2
     WHERE "id" = $3 AND "revokedAt" IS NULL
    RETURNING "instanceDomain", "orgId""#;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Unavailable,
    Unconfirmed,
}

#[derive(Debug, PartialEq, Eq)]
pub struct License {
    pub id: String,
    pub org_id: String,
    pub instance_domain: String,
    pub tier: String,
    pub issued_at: i64,
    pub expires_at: i64,
    pub revoked_at: Option<i64>,
}

fn decode(row: Row) -> Option<License> {
    let revoked_at = match row.try_get("revokedAt").ok()? {
        Some(instant) => Some(milliseconds(instant)?),
        None => None,
    };
    Some(License {
        id: row.try_get("id").ok()?,
        org_id: row.try_get("orgId").ok()?,
        instance_domain: row.try_get("instanceDomain").ok()?,
        tier: row.try_get("tier").ok()?,
        issued_at: milliseconds(row.try_get("issuedAt").ok()?)?,
        expires_at: milliseconds(row.try_get("expiresAt").ok()?)?,
        revoked_at,
    })
}

impl TryFrom<Row> for License {
    type Error = Error;

    fn try_from(row: Row) -> Result<Self, Self::Error> {
        decode(row).ok_or(Error::Unavailable)
    }
}

pub fn counts(rows: &[License], mut now: impl FnMut() -> i64) -> Counts {
    let mut totals = Counts::default();
    for row in rows {
        totals.record(
            row.revoked_at
                .is_none()
                .then(|| (row.expires_at as f64, now() as f64)),
        );
    }
    totals
}

pub struct Issued<'a> {
    pub id: &'a str,
    pub org_id: &'a str,
    pub instance_domain: &'a str,
    pub tier: &'a str,
    pub issued_at: i64,
    pub expires_at: i64,
    pub key_id: &'a str,
    pub token: &'a str,
}

impl Issued<'_> {
    fn confirmation(&self, saved_id: Option<&str>) -> Result<Event, Error> {
        if saved_id != Some(self.id) {
            return Err(Error::Unconfirmed);
        }
        Ok(event(
            self.id.to_owned(),
            self.instance_domain,
            self.org_id,
            Completion::issued(),
        ))
    }

    fn dates(&self) -> Result<(SystemTime, SystemTime), Error> {
        validate(
            self.org_id.encode_utf16().count(),
            self.instance_domain,
            self.tier,
        )
        .map_err(|_| Error::Invalid)?;
        Ok((
            timestamp(self.issued_at).ok_or(Error::Invalid)?,
            timestamp(self.expires_at).ok_or(Error::Invalid)?,
        ))
    }
}

#[derive(Debug, PartialEq)]
pub struct Event {
    pub target_id: String,
    pub target_label: String,
    pub completion: Completion,
}

fn event(id: String, host: &str, org: &str, completion: Completion) -> Event {
    Event {
        target_id: id,
        target_label: format!("{host} ({org})"),
        completion,
    }
}

fn revoked(id: String, row: &Row) -> Option<Event> {
    Some(event(
        id,
        row.try_get("instanceDomain").ok()?,
        row.try_get("orgId").ok()?,
        Completion::revoked(true)?,
    ))
}

struct Binding<'a> {
    org: &'a str,
    domain: &'a str,
    unrevoked: bool,
}

impl<'a> TryFrom<&'a Row> for Binding<'a> {
    type Error = tokio_postgres::Error;

    fn try_from(row: &'a Row) -> Result<Self, Self::Error> {
        Ok(Self {
            org: row.try_get("orgId")?,
            domain: row.try_get("instanceDomain")?,
            unrevoked: row.try_get("unrevoked")?,
        })
    }
}

fn check_record(
    check: Check,
    stored: Option<&Binding<'_>>,
    org: &str,
    domain: &str,
) -> Result<bool, Error> {
    let binding = stored.ok_or(Error::Invalid)?;
    match check {
        Check::Unrevoked => Ok(binding.unrevoked),
        Check::Organization => Ok(!org.is_empty() && binding.org == org),
        Check::Domain => Ok(!domain.is_empty() && binding.domain == domain),
        Check::Bearer | Check::Verify => Err(Error::Invalid),
    }
}

fn compare_binding(
    stored: Option<Binding<'_>>,
    org: &str,
    domain: &str,
) -> Result<Decision, Error> {
    authorize(stored.is_some(), |check| {
        check_record(check, stored.as_ref(), org, domain)
    })
}

fn single<T>(rows: &[T], ambiguous: Error) -> Result<Option<&T>, Error> {
    match rows {
        [] => Ok(None),
        [row] => Ok(Some(row)),
        _ => Err(ambiguous),
    }
}

impl Database {
    pub async fn compare_license_record(
        &self,
        id: &str,
        org: &str,
        domain: &str,
    ) -> Result<Decision, Error> {
        if id.is_empty() {
            return Err(Error::Invalid);
        }
        let rows = self
            .query_with(BINDING, &[&id])
            .await
            .map_err(|_| Error::Unavailable)?;
        let stored = single(&rows, Error::Unavailable)?
            .map(Binding::try_from)
            .transpose()
            .map_err(|_| Error::Unavailable)?;
        compare_binding(stored, org, domain)
    }

    pub async fn licenses(&self) -> Result<Vec<License>, Error> {
        self.query(LIST)
            .await
            .map_err(|_| Error::Unavailable)?
            .into_iter()
            .map(License::try_from)
            .collect()
    }

    pub async fn save_license(&self, issue: &Issued<'_>) -> Result<Event, Error> {
        let (issued, expires) = issue.dates()?;
        let saved = self
            .query_with(
                ISSUE,
                &[
                    &issue.id,
                    &issue.org_id,
                    &issue.instance_domain,
                    &issue.token,
                    &issue.key_id,
                    &issue.tier,
                    &issued,
                    &expires,
                ],
            )
            .await
            .map_err(|_| Error::Unconfirmed)?;
        let saved_id = single(&saved, Error::Unconfirmed)?.and_then(|row| row.try_get("id").ok());
        issue.confirmation(saved_id)
    }

    pub async fn revoke_license(
        &self,
        id: &str,
        caller: &str,
        at_ms: i64,
    ) -> Result<Option<Event>, Error> {
        let Some(active) = revocation(id.to_owned()) else {
            return Ok(None);
        };
        let at = timestamp(at_ms).ok_or(Error::Invalid)?;
        let result = self
            .query_with(REVOKE, &[&at, &caller, &active.id])
            .await
            .map_err(|_| Error::Unconfirmed)?;
        single(&result, Error::Unconfirmed)?
            .map(|row| revoked(active.id, row).ok_or(Error::Unconfirmed))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn ambiguous_records_never_select_a_license_or_confirm_a_change() {
        assert_eq!(single::<&str>(&[], Error::Unavailable), Ok(None));
        assert_eq!(single(&["north"], Error::Unconfirmed), Ok(Some(&"north")));
        for rows in [["north", "south"], ["north", "north"]] {
            assert_eq!(single(&rows, Error::Unavailable), Err(Error::Unavailable));
            assert_eq!(single(&rows, Error::Unconfirmed), Err(Error::Unconfirmed));
        }
    }

    #[tokio::test]
    async fn a_closed_pool_keeps_unconfirmed_changes_distinct_from_a_missing_license() {
        let db = Database::closed_pool();
        assert_eq!(db.licenses().await, Err(Error::Unavailable));
        assert!(matches!(
            db.save_license(&issue()).await,
            Err(Error::Unconfirmed)
        ));
        assert!(matches!(
            db.revoke_license("sample", "operator", 0).await,
            Err(Error::Unconfirmed)
        ));
        assert!(matches!(
            db.revoke_license("sample", "operator", i64::MAX).await,
            Err(Error::Invalid)
        ));
    }

    #[tokio::test]
    async fn lookup_failure_is_distinct_from_a_missing_record() {
        let db = Database::closed_pool();
        assert_eq!(
            db.compare_license_record("", "north", "example.invalid")
                .await,
            Err(Error::Invalid)
        );
        assert_eq!(
            db.compare_license_record("one", "north", "example.invalid")
                .await,
            Err(Error::Unavailable)
        );
    }

    #[test]
    fn record_fields_cannot_substitute_for_verification() {
        let binding = Binding {
            org: "North",
            domain: "north.invalid",
            unrevoked: true,
        };
        for check in [Check::Bearer, Check::Verify] {
            assert_eq!(
                check_record(check, Some(&binding), binding.org, binding.domain),
                Err(Error::Invalid)
            );
        }
        assert_eq!(
            check_record(Check::Unrevoked, None, binding.org, binding.domain),
            Err(Error::Invalid)
        );
    }

    #[test]
    fn only_a_current_exact_record_matches() {
        let org = "Café 北";
        let domain = "example.invalid";
        let denied = Ok(Decision::Deny {
            status: 401,
            error: "Unauthorized",
        });
        assert_eq!(compare_binding(None, org, domain), denied);
        let saved = |unrevoked| {
            Some(Binding {
                org,
                domain,
                unrevoked,
            })
        };
        assert_eq!(
            compare_binding(saved(true), org, domain),
            Ok(Decision::Accept)
        );
        assert_eq!(compare_binding(saved(false), org, domain), denied);
        assert_eq!(
            compare_binding(saved(true), "Cafe\u{301} 北", domain),
            denied
        );
        assert_eq!(compare_binding(saved(true), org, "Example.invalid"), denied);
        for (org, domain) in [("", domain), (org, "")] {
            let empty = Binding {
                org,
                domain,
                unrevoked: true,
            };
            assert_eq!(compare_binding(Some(empty), org, domain), denied);
        }
    }

    #[test]
    fn record_reads_are_bound_to_one_identifier() {
        assert_eq!(
            BINDING.split_whitespace().collect::<Vec<_>>().join(" "),
            concat!(
                r#"SELECT "orgId", "instanceDomain", "revokedAt" IS NULL AS "unrevoked" "#,
                r#"FROM "superadmin"."APLicenseToken" WHERE "id" = $1"#,
            )
        );
    }

    fn issue() -> Issued<'static> {
        Issued {
            id: "sample",
            org_id: "Étude",
            instance_domain: "example.invalid",
            tier: "pro",
            issued_at: -1_000,
            expires_at: 4_000,
            key_id: "edition",
            token: "",
        }
    }

    #[test]
    fn only_a_matching_receipt_completes_an_issue() {
        let issued = issue();
        assert_eq!(issued.confirmation(None), Err(Error::Unconfirmed));
        assert_eq!(issued.confirmation(Some("other")), Err(Error::Unconfirmed));
        let confirmed = issued.confirmation(Some("sample")).unwrap();
        assert_eq!(confirmed.target_id, "sample");
        assert_eq!(confirmed.target_label, "example.invalid (Étude)");
        assert_eq!(confirmed.completion, Completion::issued());
    }

    #[test]
    fn issued_and_expiry_dates_keep_their_order_across_the_epoch() {
        assert_eq!(
            issue().dates(),
            Ok((
                UNIX_EPOCH - Duration::from_secs(1),
                UNIX_EPOCH + Duration::from_secs(4)
            ))
        );
    }

    #[test]
    fn invalid_details_are_rejected_before_storing_a_license() {
        for invalid in [
            Issued {
                issued_at: i64::MIN,
                ..issue()
            },
            Issued {
                expires_at: i64::MAX,
                ..issue()
            },
            Issued {
                org_id: "",
                ..issue()
            },
            Issued {
                tier: "unknown",
                ..issue()
            },
            Issued {
                instance_domain: "invalid/path",
                ..issue()
            },
        ] {
            assert_eq!(invalid.dates(), Err(Error::Invalid));
        }
    }

    #[test]
    fn activity_uses_one_read_per_non_revoked_license_and_excludes_expiry() {
        let rows = [
            (0, None),
            (400, Some(0)),
            (101, None),
            (102, None),
            (9, Some(-1)),
        ]
        .map(|(expires_at, revoked_at)| License {
            id: expires_at.to_string(),
            org_id: "sample".into(),
            instance_domain: "example.invalid".into(),
            tier: "pro".into(),
            issued_at: -1_000,
            expires_at,
            revoked_at,
        });
        let mut clock = [1, 101, 101].into_iter();
        let totals = counts(&rows, || clock.next().unwrap());
        assert_eq!((totals.active, totals.revoked), (1, 2));
        assert_eq!(clock.next(), None);
    }

    #[test]
    fn the_history_uses_the_rendered_columns_in_reverse_issue_order() {
        let columns = LIST.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            columns,
            concat!(
                r#"SELECT "id", "orgId", "instanceDomain", "tier", "issuedAt", "expiresAt", "revokedAt" "#,
                r#"FROM "superadmin"."APLicenseToken" ORDER BY "issuedAt" DESC"#,
            )
        );
    }

    #[test]
    fn a_completed_change_keeps_its_label_and_target_together() {
        let record = event(
            "item".into(),
            "clinic.invalid",
            "Équipe",
            Completion::issued(),
        );
        assert_eq!(record.target_id, "item");
        assert_eq!(record.target_label, "clinic.invalid (Équipe)");
        assert_eq!(record.completion.action, "ap_token.issue");
    }
}
