use admin_server::{
    campaigns, consent, contacts, disclosure, invitations, licenses, notes, rights,
};
use postgres_native_tls::MakeTlsConnector;
use std::fmt::Debug;
use tokio_postgres::{Client, Config, Row, config::SslMode};
use url::Url;

fn sample(column: &str) -> &'static str {
    match column {
        "at" | "dueAt" | "receivedAt" | "sentAt" | "consentAt" | "fulfilledAt" | "createdAt"
        | "updatedAt" | "submittedAt" | "decisionAt" | "expiresAt" | "issuedAt" | "revokedAt"
        | "usedAt" => "timestamp '1970-01-01'",
        "newsletterConsent" | "granted" => "true",
        "sentCount" | "failedCount" => "1::integer",
        "audience" => "'admins'::text",
        "status" => "'new'::text",
        _ => "'sample'::text",
    }
}

async fn check_fields<T, E: Debug + PartialEq>(
    client: &Client,
    fields: &'static [&'static str],
    decode: impl Fn(Row) -> Result<T, E>,
    expected: E,
) {
    let columns = fields
        .iter()
        .map(|name| {
            assert!(name.bytes().all(|byte| byte.is_ascii_alphabetic()));
            format!(r#"{} AS "{name}""#, sample(name))
        })
        .collect::<Vec<_>>();
    let select = async |projection: &[String]| {
        let sql = format!("SELECT {}", projection.join(", "));
        client.query_one(&sql, &[]).await.unwrap()
    };
    assert_eq!(decode(select(&columns).await).err(), None);
    for (index, field) in fields.iter().enumerate() {
        let mut projection = columns.clone();
        projection[index] = format!(r#"1::smallint AS "{field}""#);
        assert_eq!(
            decode(select(&projection).await).err().as_ref(),
            Some(&expected),
            "wrong type for {field}"
        );
        projection.remove(index);
        assert_eq!(
            decode(select(&projection).await).err().as_ref(),
            Some(&expected),
            "missing {field}"
        );
    }
}

async fn check_registers(client: &Client) {
    check_fields(
        client,
        &["id", "consentId", "userId", "email", "updatedAt"],
        consent::Subject::try_from,
        consent::Unavailable,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "category",
            "granted",
            "source",
            "policyVersion",
            "createdAt",
        ],
        consent::Event::try_from,
        consent::Unavailable,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "email",
            "name",
            "company",
            "phone",
            "subject",
            "message",
            "sourceUrl",
            "status",
            "newsletterConsent",
            "consentAt",
            "createdAt",
        ],
        contacts::Request::try_from,
        contacts::Unavailable,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "subjectEmail",
            "type",
            "status",
            "receivedAt",
            "dueAt",
            "notes",
            "fulfilledAt",
            "handledBy",
            "createdAt",
            "updatedAt",
        ],
        |row| rights::Detail::try_from(&row),
        rights::Unavailable,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "type",
            "status",
            "notes",
            "receivedAt",
            "dueAt",
            "fulfilledAt",
        ],
        |row| rights::PreviousRequest::try_from(&row),
        rights::Unavailable,
    )
    .await;
}

async fn check_disclosure(client: &Client) {
    check_fields(
        client,
        &[
            "id",
            "email",
            "name",
            "company",
            "phone",
            "newsletterConsent",
            "consentAt",
            "consentSource",
            "createdAt",
            "requestId",
            "subject",
            "message",
            "sourceUrl",
            "status",
            "submittedAt",
        ],
        |row| disclosure::read_lead(&[row]),
        rights::Unavailable,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "consentId",
            "userId",
            "createdAt",
            "category",
            "granted",
            "source",
            "policyVersion",
            "userAgent",
            "decisionAt",
        ],
        |row| disclosure::read_consent(&[row]),
        rights::Unavailable,
    )
    .await;
}

async fn check_history(client: &Client) {
    check_fields(
        client,
        &[
            "id",
            "token",
            "email",
            "createdBy",
            "createdByEmail",
            "createdAt",
            "expiresAt",
            "usedAt",
            "usedBy",
            "usedByEmail",
            "revokedAt",
            "revokedBy",
        ],
        invitations::Invitation::try_from,
        invitations::StoreError::InvalidRecord,
    )
    .await;
    check_fields(
        client,
        &["id", "actorId", "actorEmail", "content", "at"],
        notes::Note::try_from,
        notes::NoteError::InvalidRecord,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "subject",
            "preview",
            "audience",
            "sentCount",
            "failedCount",
            "sentAt",
            "sentBy",
            "sentByEmail",
        ],
        campaigns::Campaign::try_from,
        campaigns::HistoryError::Unavailable,
    )
    .await;
    check_fields(
        client,
        &[
            "id",
            "orgId",
            "instanceDomain",
            "tier",
            "issuedAt",
            "expiresAt",
            "revokedAt",
        ],
        licenses::License::try_from,
        licenses::Error::Unavailable,
    )
    .await;
}

pub(super) async fn check(mut url: Url) {
    assert_eq!(url.query(), Some("schema=superadmin"));
    url.set_query(None);
    let mut config = url.as_str().parse::<Config>().unwrap();
    config
        .ssl_mode(SslMode::Require)
        .connect_timeout(super::WAIT);
    let tls = MakeTlsConnector::new(native_tls::TlsConnector::new().unwrap());
    let (client, connection) = config.connect(tls).await.unwrap();
    let task = tokio::spawn(connection);
    let mode = client
        .query_one("SHOW transaction_read_only", &[])
        .await
        .unwrap();
    assert_eq!(mode.get::<_, &str>(0), "on");
    check_registers(&client).await;
    check_history(&client).await;
    check_disclosure(&client).await;
    drop(client);
    task.await.unwrap().unwrap();
}
