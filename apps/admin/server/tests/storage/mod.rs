pub(super) mod disclosure;
mod records;

use admin_server::Database;
use sha2::{Digest, Sha256};

use std::{
    env, fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use url::Url;
use uuid::Uuid;

const WAIT: Duration = Duration::from_secs(10);

fn free_address() -> SocketAddr {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
}

fn run(command: &mut Command) {
    let output = command.output().expect("fixture command must start");
    assert!(
        output.status.success(),
        "fixture command failed: {:?}",
        command.get_program()
    );
}

fn tool(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C");
    command
}

pub(super) enum Setup {
    Directory,
    Licenses,
    Notes,
    ReadOnly,
    Partial,
    Invitations,
    Campaigns,
    Consent,
    Contacts,
    ContactUpdates,
    Rights,
    RequestRegister,
    RightsUpdates,
    RightsCreation,
}

fn cluster_dir(id: Uuid) -> PathBuf {
    env::temp_dir().join(format!("admin-{id}"))
}

fn migration(directory: &str, digest: &str) -> String {
    let root = option_env!("ADMIN_TEST_MIGRATIONS").unwrap_or(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../packages/database/prisma/migrations"
    ));
    let sql = fs::read_to_string(Path::new(root).join(directory).join("migration.sql"))
        .expect("read the table migration");
    assert_eq!(
        format!("{:x}", Sha256::digest(sql.as_bytes())),
        digest,
        "expected the original schema"
    );
    sql
}

fn license_table() -> String {
    migration(
        "20260630_add_ap_license_token",
        "7fb5f16a86e94d51fe02c9a7a992d5cf5116fffc328803369026fa47533c2673",
    )
}

fn notes_tables() -> String {
    migration(
        "20260906_add_org_notes",
        "c0f8be803ac5d177c789d9d384c9cdfb38f3d0e583edc036ecbd975cca29db38",
    )
}

fn invitation_tables() -> String {
    migration(
        "20260913_add_invite_table",
        "fcd67c05ff9f6298a1e9ab13ad592f8ee49621cab907e8c6d04344ba5ed27646",
    )
}

fn consent_tables() -> String {
    migration(
        "20260703_add_consent_ledger",
        "55ee4112cfa8a3e50658b75a06a9ecd805fdaebca7cd007b2e105f6d795e3a65",
    ) + r#"
    INSERT INTO "ConsentSubject" ("id", "consentId", "email", "userId", "updatedAt")
    SELECT 'row-' || lpad(n::text, 2, '0'), 'Public-' || n,
           CASE WHEN n = 25 THEN 'Alice@example.invalid' END,
           CASE WHEN n = 25 THEN 'linked' END, timestamp '1970-01-01'
      FROM generate_series(0, 25) AS series(n);
    INSERT INTO "ConsentEvent"
      ("id", "seq", "subjectId", "category", "granted", "source", "policyVersion", "createdAt")
    SELECT 'event-' || (502 - n), 9007199254740992 + n, 'row-25', 'analytics',
           n = 501, 'web', CASE WHEN n = 501 THEN 'v2' END,
           timestamp '1969-12-31 23:59:59.999'
      FROM generate_series(1, 501) AS series(n);
    INSERT INTO "ConsentEvent"
      ("id", "seq", "subjectId", "category", "granted", "source")
    VALUES ('early', 0, 'row-25', 'marketing', false, 'mobile'),
           ('other', 700, 'row-24', 'marketing', true, 'web'),
           ('retired', 701, 'row-24', 'unknown', true, 'mobile');
"#
}

fn contact_tables() -> String {
    let mut schema = migration(
        "20260703_add_contact_leads",
        "20927c3f9bc2e661bde01b9d79b01bb4486e49d469ba1e95be2a4d2da7c45f58",
    );
    schema += &migration(
        "20260811_add_contact_lead_phone",
        "49242c95660c2137e9162587e99870aefe18961ebca1914813dce0a34be37d17",
    );
    schema += &migration(
        "20260909_add_contact_source_request_id",
        "21d574c127bc8439ed596d0e65a9c5c8ad9f3b8fb11bf9432a7ea7b8e2010202",
    );
    schema
        + r#"
        INSERT INTO "ContactLead"
            ("id", "email", "name", "company", "phone", "newsletterConsent", "consentAt", "updatedAt")
        VALUES
            ('one', 'sender@example.invalid', 'Mārta', 'North', 'extension', true, timestamp '1969-12-31 23:59:59.999', now()),
            ('two', 'other@example.invalid', NULL, NULL, NULL, false, NULL, now());
        INSERT INTO "ContactRequest"
            ("id", "leadId", "subject", "message", "sourceUrl", "status", "createdAt", "updatedAt")
        SELECT 'request-' || lpad(n::text,2,'0'), CASE n WHEN 0 THEN 'two' ELSE 'one' END,
               CASE WHEN n > 0 THEN 'Appointment' END, 'message-' || n,
               CASE WHEN n > 0 THEN '/contact' END,
               CASE n WHEN 27 THEN 'spam' WHEN 26 THEN 'in_progress' WHEN 25 THEN 'unknown'
                      WHEN 24 THEN 'closed' ELSE 'new' END,
               CASE WHEN n = 0 THEN timestamp '1969-12-31 23:59:59.999'
                    ELSE timestamp '1970-01-01 00:00:00.001' END, now()
          FROM generate_series(0, 27) AS items(n);
    "#
}

impl Setup {
    fn role(&self) -> &'static str {
        match self {
            Self::Directory => "test_directory",
            Self::Licenses => "test_licenses",
            Self::Notes => "test_notes",
            Self::ReadOnly => "test_reader",
            Self::Partial => "test_partial",
            Self::Rights => "test_rights",
            Self::RequestRegister => "test_register",
            Self::RightsUpdates => "test_resolutions",
            Self::RightsCreation => "test_submissions",
            Self::Invitations => "test_invitations",
            Self::Campaigns => "test_campaigns",
            Self::Consent => "test_consent",
            Self::Contacts => "test_contacts",
            Self::ContactUpdates => "test_contact_updates",
        }
    }

    fn connections(&self) -> String {
        let mut rules = String::from("hostssl postgres postgres 127.0.0.1/32 scram-sha-256\n");
        rules.push_str(&format!(
            "hostssl postgres {} 127.0.0.1/32 scram-sha-256\n",
            self.role()
        ));
        rules
    }

    fn schema(&self) -> String {
        let tables = match self {
            Self::Rights | Self::RequestRegister | Self::RightsUpdates | Self::RightsCreation => {
                migration(
                    "20260704_add_data_requests",
                    "1155709b77af6bb35c9657fc6e30acd82239bf49b74dee397f5e2665e4e698a6",
                ) + r#"
                INSERT INTO "DataRequest"
                    ("id", "subjectEmail", "type", "status", "notes", "receivedAt",
                     "dueAt", "fulfilledAt", "handledBy", "createdAt", "updatedAt")
                SELECT 'right-' || n, 'sender-' || n || '@example.invalid',
                       CASE WHEN n = 3 THEN 'custom' ELSE 'access' END, state,
                       CASE WHEN n = 1 THEN 'résumé' END,
                       timestamp '1969-12-01',
                       timestamp '1970-01-01' + (n-3) * interval '1 millisecond',
                       CASE WHEN n = 1 THEN timestamp '1969-12-31 23:59:59.999' END,
                       CASE WHEN n = 1 THEN 'operator' END,
                       timestamp '1970-01-02', timestamp '1970-01-03'
                  FROM (VALUES (5, 'received'), (4, 'rejected'), (3, 'in_progress'),
                               (2, 'received'), (1, 'fulfilled'), (0, 'unrecognized')) AS r(n, state);
            "#
            }
            Self::ReadOnly => {
                return r#"\getenv pass TEST_WRITER_PASSWORD
            CREATE ROLE test_reader LOGIN NOSUPERUSER NOBYPASSRLS PASSWORD :'pass';
            ALTER ROLE test_reader SET default_transaction_read_only = on;
            CREATE SCHEMA superadmin;
            CREATE TABLE superadmin."APLicenseToken" (id text PRIMARY KEY, "revokedAt" timestamp);
            INSERT INTO superadmin."APLicenseToken" VALUES
                ('older', '2020-01-01'), ('active', NULL), ('newer', '2021-01-01');
            GRANT USAGE ON SCHEMA superadmin TO test_reader;
            GRANT SELECT (id, "revokedAt") ON superadmin."APLicenseToken" TO test_reader;
        "#
                .to_owned();
            }
            Self::Licenses => license_table(),
            Self::Directory => {
                license_table()
                    + &migration(
                        "20260820_add_ap_directory_listing",
                        "e34e4c288f3e2e883dd2a6f2bc08397abee99cd113c88283feb46ef7e73c3c7c",
                    )
                    + r#"
        INSERT INTO "APLicenseToken"
            ("id", "orgId", "instanceDomain", "token", "keyId", "tier", "issuedAt", "expiresAt", "revokedAt")
        SELECT n::text, org, 'clinic.invalid', '', '', 'basic', timestamp '1999-12-01',
               timestamp '2000-01-01' + remaining * interval '1 millisecond',
               CASE WHEN inactive THEN timestamp '1999-12-25' END
          FROM (VALUES (1,'north',1,false), (2,'north',100,false),
                       (3,'east',1,false), (4,'west',0,false),
                       (5,'retired',10,true), (6,'south',1,false)) AS test(n,org,remaining,inactive);
    "#
            }
            Self::Notes => notes_tables(),
            Self::Invitations => {
                invitation_tables()
                    + r#"ALTER TABLE "Invite" ADD CHECK ("email" <> '' AND "revokedBy" IS DISTINCT FROM '');"#
            }
            Self::Partial => invitation_tables() + &notes_tables() + &consent_tables(),
            Self::Contacts | Self::ContactUpdates => contact_tables(),
            Self::Consent => consent_tables(),
            Self::Campaigns => {
                migration(
                    "20260913_add_crm_campaigns",
                    "cd2370cf6acb5bc50a5d5847b5fc89eca1d829a33b9728e3351a6a0933339dae",
                ) + r#"
                INSERT INTO "CrmCampaign"
                    ("id", "subject", "preview", "audience", "sentCount", "failedCount", "sentAt", "sentBy", "sentByEmail")
                SELECT 'prior-' || lpad(n::text, 3, '0'), 'Old', 'Prior entry', 'admins'::"CrmCampaignAudience",
                       n, 0, timestamp '1969-12-31 23:59:58', 'staff', 'staff@example.invalid'
                FROM generate_series(0, 50) AS series(n);
            "#
            }
        };
        let tables = if matches!(self, Self::RequestRegister) {
            tables + &contact_tables() + &consent_tables() + disclosure::DATA
        } else {
            tables
        };
        let role = self.role();
        let create_role = format!(
            r#"\getenv pass TEST_WRITER_PASSWORD
            CREATE ROLE {role} LOGIN NOSUPERUSER NOBYPASSRLS PASSWORD :'pass';"#
        );
        if matches!(self, Self::Partial) {
            return format!(
                r#"{create_role}
                ALTER ROLE {role} SET default_transaction_read_only = on;
                CREATE SCHEMA superadmin;
                SET search_path = superadmin;
                {tables}
                GRANT USAGE ON SCHEMA superadmin TO {role};
                GRANT SELECT ON "InviteImport", "OrgNoteImport", "OrgNote", "ConsentSubject" TO {role};
                GRANT SELECT ("seq", "subjectId", "category") ON "ConsentEvent" TO {role};
                "#
            );
        }
        if matches!(self, Self::Licenses) {
            return format!(
                r#"{create_role}
                CREATE SCHEMA superadmin;
                SET search_path = superadmin;
                {tables}
                ALTER TABLE "APLicenseToken" ADD CHECK (
                    "token" = ('fixture-' || "id") AND "keyId" = 'edition' AND
                    (("revokedAt" IS NULL AND "revokedBy" IS NULL) OR
                     ("revokedAt" IS NOT NULL AND "revokedBy" IS NOT NULL AND
                      ("revokedAt", "revokedBy") IN (
                        (timestamp '1970-01-01 00:00:00.123', 'one'),
                        (timestamp '1970-01-01 00:00:00.456', 'two'),
                        (timestamp '1970-01-01 00:00:00.555', 'three')
                      )))
                );
                GRANT USAGE ON SCHEMA superadmin TO {role};
                GRANT SELECT ("id", "orgId", "instanceDomain", "tier", "issuedAt", "expiresAt", "revokedAt"),
                      INSERT ("id", "orgId", "instanceDomain", "token", "keyId", "tier", "issuedAt", "expiresAt"),
                      UPDATE ("revokedAt", "revokedBy") ON "APLicenseToken" TO {role};
                "#
            );
        }
        if matches!(self, Self::RightsCreation) {
            return format!(
                r#"{create_role}
                CREATE SCHEMA superadmin;
                SET search_path = superadmin;
                {tables}
                GRANT USAGE ON SCHEMA superadmin TO {role};
                GRANT SELECT, INSERT ("id", "subjectEmail", "type", "notes",
                    "receivedAt", "dueAt", "createdAt", "updatedAt")
                    ON "DataRequest" TO {role};
                "#
            );
        }
        if matches!(self, Self::RightsUpdates) {
            return format!(
                r#"{create_role}
                CREATE SCHEMA superadmin;
                SET search_path = superadmin;
                {tables}
                INSERT INTO "DataRequest"
                    ("id", "subjectEmail", "type", "status", "receivedAt", "dueAt", "updatedAt")
                SELECT CASE n WHEN 0 THEN 'a-newest' WHEN 502 THEN 'z-oldest'
                            ELSE 'tie-' || lpad(n::text, 3, '0') END,
                       'ties@example.invalid', 'access', 'rejected',
                       timestamp '1970-01-01' + CASE n WHEN 0 THEN interval '1 millisecond'
                           WHEN 502 THEN interval '-1 millisecond' ELSE interval '0' END,
                       timestamp '1970-02-01', timestamp '1970-01-03'
                  FROM generate_series(0, 502) AS items(n);
                ALTER TABLE "DataRequest" ADD CONSTRAINT recorded_status CHECK (
                    "handledBy" IN ('first', 'second', 'third')
                    AND "updatedAt" > timestamp '1970-01-03'
                    AND ("status" = 'fulfilled') = ("fulfilledAt" IS NOT NULL)
                ) NOT VALID;
                GRANT USAGE ON SCHEMA superadmin TO {role};
                GRANT SELECT, UPDATE ("status", "handledBy", "updatedAt", "fulfilledAt")
                    ON "DataRequest" TO {role};
                "#
            );
        }
        if matches!(self, Self::ContactUpdates) {
            return format!(
                r#"{create_role}
                CREATE SCHEMA superadmin;
                SET search_path = superadmin;
                {tables}
                UPDATE "ContactRequest" SET "updatedAt" = timestamp '1970-01-01';
                ALTER TABLE "ContactRequest" ADD CONSTRAINT recorded_editor CHECK (
                    "handledBy" IS NOT NULL AND "updatedAt" > timestamp '1970-01-01'
                    AND ("status", "handledBy") IN (('closed','first'),('in_progress','second'),('new','third'))
                ) NOT VALID;
                GRANT USAGE ON SCHEMA superadmin TO {role};
                GRANT SELECT ("id", "status"), UPDATE ("status", "handledBy", "updatedAt")
                    ON "ContactRequest" TO {role};
                "#
            );
        }
        let defaults = match self {
            Self::Consent | Self::Contacts | Self::Rights | Self::RequestRegister => {
                format!("ALTER ROLE {role} SET default_transaction_read_only = on;")
            }
            _ => String::new(),
        };
        format!(
            r#"{create_role}
            {defaults}
            CREATE SCHEMA superadmin AUTHORIZATION {role};
            SET ROLE {role};
            SET search_path = superadmin;
            {tables}
            RESET ROLE;
            "#
        )
    }
}

struct Cluster {
    pg: PathBuf,
    dir: PathBuf,
    started: bool,
}

impl Drop for Cluster {
    fn drop(&mut self) {
        if self.started {
            let stopped = self
                .command("pg_ctl")
                .args(["-D", ".", "-w", "-t", "15", "-m", "fast", "stop"])
                .output()
                .is_ok_and(|output| output.status.success());
            if !stopped {
                if thread::panicking() {
                    return;
                }
                panic!("could not stop the temporary cluster");
            }
        }
        fs::remove_dir_all(&self.dir).expect("remove the test directory");
    }
}

impl Cluster {
    fn command(&self, name: &str) -> Command {
        let mut cmd = tool(&self.pg.join(name));
        cmd.current_dir(&self.dir);
        cmd
    }

    fn certificate(&self) {
        let openssl = || {
            let mut cmd = tool(Path::new("openssl"));
            cmd.current_dir(&self.dir);
            cmd
        };
        run(openssl().args([
            "req",
            "-new",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-subj",
            "/CN=Test CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-keyout",
            "root.key",
            "-out",
            "root.crt",
        ]));
        run(openssl().args([
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-subj",
            "/CN=localhost",
            "-keyout",
            "server.key",
            "-out",
            "server.csr",
        ]));
        fs::set_permissions(
            self.dir.join("server.key"),
            fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        fs::write(self.dir.join("extensions"),"basicConstraints=critical,CA:FALSE\nsubjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n").unwrap();
        run(openssl().args([
            "x509",
            "-req",
            "-in",
            "server.csr",
            "-CA",
            "root.crt",
            "-CAkey",
            "root.key",
            "-CAcreateserial",
            "-days",
            "1",
            "-extfile",
            "extensions",
            "-out",
            "server.crt",
        ]));
    }

    fn start() -> (Self, Url) {
        Self::start_with(Uuid::new_v4(), Setup::ReadOnly)
    }

    fn start_with(id: Uuid, setup: Setup) -> (Self, Url) {
        let config = tool(Path::new("pg_config"))
            .arg("--bindir")
            .output()
            .expect("pg_config required");
        assert!(config.status.success());
        let pg = PathBuf::from(std::str::from_utf8(&config.stdout).unwrap().trim());
        assert!(pg.is_absolute());
        for program in ["postgres", "initdb", "pg_ctl", "psql"] {
            assert!(
                pg.join(program).is_file(),
                "missing fixture program {program}"
            );
        }
        let dir = cluster_dir(id);
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let mut db = Self {
            pg,
            dir,
            started: false,
        };
        let secret = Uuid::new_v4().simple().to_string();
        let mut init = db
            .command("initdb")
            .args([
                "-D",
                ".",
                "-U",
                "postgres",
                "-A",
                "scram-sha-256",
                "--pwfile=/dev/stdin",
                "--no-sync",
                "--no-locale",
                "--encoding=UTF8",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        writeln!(init.stdin.take().unwrap(), "{secret}").unwrap();
        assert!(init.wait().unwrap().success());
        db.certificate();
        let address = free_address();
        let port = address.port().to_string();
        fs::write(
            db.dir.join("postgresql.auto.conf"),
            format!(
                "listen_addresses='127.0.0.1'\nport={port}\nunix_socket_directories=''\nssl=on\n"
            ),
        )
        .unwrap();
        fs::write(db.dir.join("pg_hba.conf"), setup.connections()).unwrap();
        db.started = true;
        run(db
            .command("pg_ctl")
            .args(["-D", ".", "-w", "-t", "15", "-l", "log", "start"]));
        let user_secret = Uuid::new_v4().simple().to_string();
        let mut load = db
            .command("psql")
            .env("TEST_WRITER_PASSWORD", &user_secret)
            .env("PGPASSWORD", &secret)
            .env("PGSSLMODE", "verify-full")
            .env("PGSSLROOTCERT", db.dir.join("root.crt"))
            .args([
                "-X",
                "-w",
                "-h",
                "127.0.0.1",
                "-p",
                &port,
                "-U",
                "postgres",
                "-d",
                "postgres",
                "-v",
                "ON_ERROR_STOP=1",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        writeln!(load.stdin.take().unwrap(), "{}", setup.schema()).unwrap();
        assert!(
            load.wait().unwrap().success(),
            "could not initialize fixture"
        );
        let mut url = Url::parse(&format!(
            "postgresql://{address}/postgres?schema=superadmin"
        ))
        .unwrap();
        url.set_username(setup.role()).unwrap();
        url.set_password(Some(&user_secret)).unwrap();
        (db, url)
    }
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn request(addr: SocketAddr, path: &str) -> (u16, String) {
    let mut socket = TcpStream::connect_timeout(&addr, WAIT).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    write!(
        socket,
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut result = String::new();
    socket.read_to_string(&mut result).unwrap();
    let (headers, body) = result.split_once("\r\n\r\n").unwrap();
    (
        headers.split_whitespace().nth(1).unwrap().parse().unwrap(),
        body.to_owned(),
    )
}

fn check(db: &Cluster, url: &Url, trusted: bool) {
    let addr = free_address();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_admin-server"));
    cmd.env_clear()
        .env("DATABASE_URL", url.as_str())
        .env("PORT", addr.port().to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(profile) = env::var_os("LLVM_PROFILE_FILE") {
        cmd.env("LLVM_PROFILE_FILE", profile);
    }
    if trusted {
        cmd.env("SSL_CERT_FILE", db.dir.join("root.crt"));
    }
    let mut server = Server(cmd.spawn().unwrap());
    let deadline = Instant::now() + WAIT;
    while TcpStream::connect(addr).is_err() {
        assert!(server.0.try_wait().unwrap().is_none() && Instant::now() < deadline);
        thread::sleep(Duration::from_millis(20));
    }
    let (status, health) = request(addr, "/api/health");
    let (code, ids) = request(addr, "/api/ap/revoked.json");
    if trusted {
        assert_eq!(status, 200);
        assert!(health.contains(r#""database":"up""#));
        assert_eq!(code, 200);
        assert_eq!(ids, r#"["newer","older"]"#);
    } else {
        assert_eq!(status, 503);
        assert!(health.contains(r#""database":"down""#));
        assert_eq!(code, 500);
        assert!(ids.is_empty());
    }
}

pub(super) fn check_service() {
    let (db, url) = Cluster::start();
    check(&db, &url, false);
    check(&db, &url, true);
}

pub(super) fn in_cluster(name: &str, setup: Setup, check: impl AsyncFnOnce(&Database)) {
    run_fixture(name, setup, async |url| {
        let db = Database::open(url.as_str()).expect("open storage fixture");
        check(&db).await;
    });
}

pub(super) fn check_records(name: &str) {
    run_fixture(name, Setup::ReadOnly, records::check);
}

fn run_fixture(name: &str, setup: Setup, check: impl AsyncFnOnce(Url)) {
    const CASE: &str = "STORAGE_TEST_ID";
    if let Ok(value) = env::var(CASE) {
        let (_cluster, url) = Cluster::start_with(Uuid::parse_str(&value).unwrap(), setup);
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(check(url));
        return;
    }
    // A separate process keeps the test certificate local to this fixture.
    let id = Uuid::new_v4();
    let mut child = Command::new(env::current_exe().unwrap());
    child
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("TMPDIR", env::temp_dir())
        .env(CASE, id.to_string())
        .env("SSL_CERT_FILE", cluster_dir(id).join("root.crt"))
        .args(["--exact", name]);
    if let Some(profile) = env::var_os("LLVM_PROFILE_FILE") {
        child.env("LLVM_PROFILE_FILE", profile);
    }
    let output = child.output().unwrap();
    assert!(output.status.success(), "{name} fixture failed");
    let summary = String::from_utf8_lossy(&output.stdout);
    assert!(summary.contains("1 passed; 0 failed"));
}
