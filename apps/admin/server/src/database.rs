pub mod campaigns;
pub mod consent;
pub mod contacts;
pub mod disclosure;
pub mod invitations;
pub mod licenses;
pub(crate) mod listing;
pub mod notes;
pub mod register;
pub mod rights;
mod time;

use crate::Probe;
use crate::directory::{self, Clinic, ClinicDirectory, DirectoryUnavailable};

use deadpool_postgres::{Manager, Pool};
use native_tls::{Certificate, TlsConnector};
use percent_encoding::percent_decode_str;
use postgres_native_tls::MakeTlsConnector;
use std::error::Error;
use std::io::{self, Write};
use std::time::{Duration, SystemTime};
use tokio_postgres::{Config, config::SslMode};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(5);
const CAPACITY: usize = 5;
const SUPABASE_CA: &[u8] = b"-----BEGIN CERTIFICATE-----
MIIDxDCCAqygAwIBAgIUbLxMod62P2ktCiAkxnKJwtE9VPYwDQYJKoZIhvcNAQEL
BQAwazELMAkGA1UEBhMCVVMxEDAOBgNVBAgMB0RlbHdhcmUxEzARBgNVBAcMCk5l
dyBDYXN0bGUxFTATBgNVBAoMDFN1cGFiYXNlIEluYzEeMBwGA1UEAwwVU3VwYWJh
c2UgUm9vdCAyMDIxIENBMB4XDTIxMDQyODEwNTY1M1oXDTMxMDQyNjEwNTY1M1ow
azELMAkGA1UEBhMCVVMxEDAOBgNVBAgMB0RlbHdhcmUxEzARBgNVBAcMCk5ldyBD
YXN0bGUxFTATBgNVBAoMDFN1cGFiYXNlIEluYzEeMBwGA1UEAwwVU3VwYWJhc2Ug
Um9vdCAyMDIxIENBMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAqQXW
QyHOB+qR2GJobCq/CBmQ40G0oDmCC3mzVnn8sv4XNeWtE5XcEL0uVih7Jo4Dkx1Q
DmGHBH1zDfgs2qXiLb6xpw/CKQPypZW1JssOTMIfQppNQ87K75Ya0p25Y3ePS2t2
GtvHxNjUV6kjOZjEn2yWEcBdpOVCUYBVFBNMB4YBHkNRDa/+S4uywAoaTWnCJLUi
cvTlHmMw6xSQQn1UfRQHk50DMCEJ7Cy1RxrZJrkXXRP3LqQL2ijJ6F4yMfh+Gyb4
O4XajoVj/+R4GwywKYrrS8PrSNtwxr5StlQO8zIQUSMiq26wM8mgELFlS/32Uclt
NaQ1xBRizkzpZct9DwIDAQABo2AwXjALBgNVHQ8EBAMCAQYwHQYDVR0OBBYEFKjX
uXY32CztkhImng4yJNUtaUYsMB8GA1UdIwQYMBaAFKjXuXY32CztkhImng4yJNUt
aUYsMA8GA1UdEwEB/wQFMAMBAf8wDQYJKoZIhvcNAQELBQADggEBAB8spzNn+4VU
tVxbdMaX+39Z50sc7uATmus16jmmHjhIHz+l/9GlJ5KqAMOx26mPZgfzG7oneL2b
VW+WgYUkTT3XEPFWnTp2RJwQao8/tYPXWEJDc0WVQHrpmnWOFKU/d3MqBgBm5y+6
jB81TU/RG2rVerPDWP+1MMcNNy0491CTL5XQZ7JfDJJ9CCmXSdtTl4uUQnSuv/Qx
Cea13BX2ZgJc7Au30vihLhub52De4P/4gonKsNHYdbWjg7OWKwNv/zitGDVDB9Y2
CMTyZKG3XEu5Ghl1LEnI3QmEKsqaCLv12BnVjbkSeZsMnevJPs1Ye6TjjJwdik5P
o/bKiIz+Fq8=
-----END CERTIFICATE-----
";

pub struct Database(Pool);

fn decode(s: &str) -> Option<String> {
    percent_decode_str(s)
        .decode_utf8()
        .ok()
        .map(|v| v.into_owned())
}

fn destination(url: &Url) -> Option<(String, bool)> {
    if !matches!(url.scheme(), "postgres" | "postgresql") || url.fragment().is_some() {
        return None;
    }
    let mut hosts = url.query_pairs().filter(|(k, _)| k == "host");
    let name = match hosts.next() {
        Some((_, v)) if !v.is_empty() => v.into_owned(),
        _ => decode(url.host_str()?)?,
    };
    if hosts.next().is_some() {
        return None;
    }
    let name = name.strip_suffix('.').unwrap_or(&name).to_ascii_lowercase();
    let host = match url::Host::parse(&name).ok()? {
        url::Host::Domain(domain)
            if domain.split('.').all(|s| {
                !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }) =>
        {
            domain
        }
        url::Host::Ipv4(ip) => ip.to_string(),
        url::Host::Ipv6(ip) => ip.to_string(),
        _ => return None,
    };
    let pinned = host.ends_with(".supabase.com") || host.ends_with(".supabase.co");
    Some((host, pinned))
}

impl Database {
    pub fn open(input: &str) -> Option<Self> {
        let url = Url::parse(input).ok()?;
        let (host, pinned) = destination(&url)?;
        let mut tls = TlsConnector::builder();
        if pinned {
            tls.disable_built_in_roots(true)
                .add_root_certificate(Certificate::from_pem(SUPABASE_CA).ok()?);
        }
        let mut config = Config::new();
        config
            .host(&host)
            .port(url.port().unwrap_or(5432))
            .connect_timeout(TIMEOUT)
            .ssl_mode(SslMode::Require);
        if !url.username().is_empty() {
            config.user(decode(url.username())?);
        }
        if let Some(password) = url.password() {
            config.password(decode(password)?);
        }
        if let Some(db) = url.path().strip_prefix('/').filter(|db| !db.is_empty()) {
            config.dbname(decode(db)?);
        }
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "host" | "schema" | "sslmode" | "ssl" => {}
                "application_name" => {
                    config.application_name(value.into_owned());
                }
                _ if pinned && key.to_ascii_lowercase().starts_with("ssl") => {}
                _ => return None,
            }
        }
        let manager = Manager::new(config, MakeTlsConnector::new(tls.build().ok()?));
        Pool::builder(manager)
            .max_size(CAPACITY)
            .build()
            .ok()
            .map(Self)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProbeFailure {
    Connection,
    Interrupted,
    Query,
    Timeout,
}

fn connection_failure(error: deadpool_postgres::PoolError) -> ProbeFailure {
    if let deadpool_postgres::PoolError::Backend(driver) = error
        && let Some(io) = driver.source().and_then(|e| e.downcast_ref::<io::Error>())
        && io.kind() == io::ErrorKind::UnexpectedEof
    {
        return ProbeFailure::Interrupted;
    }
    ProbeFailure::Connection
}

fn report(result: Result<(), ProbeFailure>, mut log: impl Write) -> Result<(), ProbeFailure> {
    if let Err(error) = &result {
        let stage = match error {
            ProbeFailure::Interrupted => &ProbeFailure::Connection,
            other => other,
        };
        let _ = writeln!(log, "[health] database probe failed: {stage:?}");
    }
    result
}

impl Database {
    pub async fn clinic_directory(
        &self,
        observed_at: SystemTime,
    ) -> Result<ClinicDirectory, DirectoryUnavailable> {
        directory::read(
            observed_at,
            async |sql, at| {
                self.query_with(sql, &[&at])
                    .await?
                    .iter()
                    .map(|row| row.try_get("orgId").map_err(|_| ProbeFailure::Query))
                    .collect::<Result<_, _>>()
            },
            async |sql, ids| {
                self.query_with(sql, &[&ids])
                    .await?
                    .iter()
                    .map(Clinic::try_from)
                    .collect::<Result<_, _>>()
                    .map_err(|_| ProbeFailure::Query)
            },
        )
        .await
        .map_err(|_| DirectoryUnavailable)
    }

    async fn query(&self, sql: &'static str) -> Result<Vec<tokio_postgres::Row>, ProbeFailure> {
        self.query_with(sql, &[]).await
    }

    async fn query_with(
        &self,
        sql: &'static str,
        params: &[&(dyn tokio_postgres::types::ToSql + Sync)],
    ) -> Result<Vec<tokio_postgres::Row>, ProbeFailure> {
        tokio::time::timeout(TIMEOUT, async {
            let client = self.0.get().await.map_err(connection_failure)?;
            client
                .query(sql, params)
                .await
                .map_err(|_| ProbeFailure::Query)
        })
        .await
        .unwrap_or(Err(ProbeFailure::Timeout))
    }
}

async fn check_health<R, F: Future<Output = Result<Vec<R>, ProbeFailure>>>(
    fetch: impl FnOnce(&'static str) -> F,
) -> Result<(), ProbeFailure> {
    let rows = fetch("SELECT 1").await?;
    if rows.len() == 1 {
        Ok(())
    } else {
        Err(ProbeFailure::Query)
    }
}

impl Probe for Database {
    async fn ready(&self) -> bool {
        self.check().await.is_ok()
    }

    async fn check(&self) -> Result<(), ProbeFailure> {
        let result = check_health(|sql| self.query(sql)).await;
        report(result, io::stderr().lock())
    }
}

const REVOKED_IDS: &str = r#"SELECT "id" FROM "superadmin"."APLicenseToken" WHERE "revokedAt" IS NOT NULL ORDER BY "revokedAt" DESC"#;

async fn read_ids<R, E, F: Future<Output = Result<Vec<R>, ProbeFailure>>>(
    fetch: impl FnOnce(&'static str) -> F,
    column: fn(&R, usize) -> Result<String, E>,
) -> Option<Vec<String>> {
    let rows = fetch(REVOKED_IDS).await.ok()?;
    let mut ids = Vec::with_capacity(rows.len());
    for row in &rows {
        ids.push(column(row, 0).ok()?);
    }
    Some(ids)
}

impl crate::Revocations for Database {
    async fn revoked_ids(&self) -> Option<Vec<String>> {
        read_ids(|sql| self.query(sql), |row, index| row.try_get(index)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Database {
        pub(crate) fn closed_pool() -> Self {
            let db = Self::open("postgresql://localhost/unused").unwrap();
            db.0.close();
            assert!(db.0.is_closed());
            db
        }
    }

    #[tokio::test]
    async fn health_still_requires_exactly_one_row() {
        for count in [0, 1, 2] {
            let result = check_health(|sql| async move {
                assert_eq!(sql, "SELECT 1");
                Ok(vec![(); count])
            })
            .await;
            if count == 1 {
                result.unwrap();
            } else {
                assert!(matches!(result, Err(ProbeFailure::Query)));
            }
        }
    }

    #[tokio::test]
    async fn reads_only_revoked_ids_newest_first() {
        let result = read_ids(
            |sql| async move {
                assert_eq!(
                    sql.split_whitespace().collect::<Vec<_>>(),
                    [
                        "SELECT",
                        r#""id""#,
                        "FROM",
                        r#""superadmin"."APLicenseToken""#,
                        "WHERE",
                        r#""revokedAt""#,
                        "IS",
                        "NOT",
                        "NULL",
                        "ORDER",
                        "BY",
                        r#""revokedAt""#,
                        "DESC"
                    ]
                );
                Ok(vec!["recent", "old", "old"])
            },
            |row, index| {
                assert_eq!(index, 0);
                Ok::<_, ()>(row.to_string())
            },
        )
        .await
        .unwrap();
        assert_eq!(result, ["recent", "old", "old"]);
    }

    #[tokio::test]
    async fn discards_partial_results_on_decode_or_query_failure() {
        let decode = |row: &Option<&str>, _: usize| row.map(str::to_owned).ok_or(());
        assert_eq!(
            read_ids(|_| async { Ok(vec![Some("first"), None]) }, decode).await,
            None
        );
        assert_eq!(
            read_ids(|_| async { Err(ProbeFailure::Query) }, decode).await,
            None
        );
    }

    #[test]
    fn reports_only_the_failed_stage_and_keeps_the_probe_result() {
        let mut log = Vec::new();
        assert_eq!(report(Ok(()), &mut log), Ok(()));
        assert!(log.is_empty());
        for (error, stage) in [
            (ProbeFailure::Connection, "Connection"),
            (ProbeFailure::Interrupted, "Connection"),
            (ProbeFailure::Query, "Query"),
            (ProbeFailure::Timeout, "Timeout"),
        ] {
            assert!(report(Err(error), &mut log).is_err());
            assert_eq!(
                log,
                format!("[health] database probe failed: {stage}\n").as_bytes()
            );
            log.clear();
        }
        assert_eq!(
            report(Err(ProbeFailure::Timeout), &mut [][..]),
            Err(ProbeFailure::Timeout)
        );
    }

    #[test]
    fn an_empty_host_option_keeps_the_address_from_the_url() {
        for suffix in [
            "host",
            "host=",
            "application_name=panel&host=&schema=superadmin",
        ] {
            let url = Url::parse(&format!("postgresql://Store%2EInvalid./db?{suffix}")).unwrap();
            assert_eq!(destination(&url), Some(("store.invalid".into(), false)));
            assert!(Database::open(url.as_str()).is_some());
        }
        for uri in [
            "postgresql:///db?host=",
            "postgresql://store.invalid/db?host=&host=other.invalid",
            "postgresql://store.invalid/db?host=other.invalid&host=",
        ] {
            let url = Url::parse(uri).unwrap();
            assert_eq!(destination(&url), None);
            assert!(Database::open(uri).is_none());
        }
    }

    #[test]
    fn host_selection_and_trust() {
        for (uri, expected, pin) in [
            (
                "postgres://local/db?host=Pool.Supabase.com.&sslmode=disable&schema=superadmin",
                "pool.supabase.com",
                true,
            ),
            (
                "postgres://db%2Esupabase.co/db?sslrootcert=ignored",
                "db.supabase.co",
                true,
            ),
            (
                "postgres://db.supabase.co/db?host=other.invalid",
                "other.invalid",
                false,
            ),
            (
                "postgres://db.supabase.co.invalid/db",
                "db.supabase.co.invalid",
                false,
            ),
            ("postgresql://[::1]/db?application_name=probe", "::1", false),
        ] {
            assert_eq!(
                destination(&Url::parse(uri).unwrap()),
                Some((expected.into(), pin))
            );
            assert!(Database::open(uri).is_some());
        }
        for invalid in [
            "",
            "https://db.invalid",
            "postgres:///db",
            "postgres://%FF/db",
            "postgres://%FF@db/db",
            "postgres://user:%FF@db/db",
            "postgres://db/%FF",
            "postgres://db?host=a&host=b",
            "postgres://db?host=%2Ftmp",
            "postgres://db?host=bad_name",
            "postgres://db?hostaddr=other",
            "postgres://db?sslrootcert=ignored",
        ] {
            assert!(Database::open(invalid).is_none());
        }
    }
}
