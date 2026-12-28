#![cfg(target_os = "linux")]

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
        fs::write(
            self.dir.join("extensions"),
            concat!(
                "basicConstraints=critical,CA:FALSE\n",
                "subjectAltName=IP:127.0.0.1\n",
                "extendedKeyUsage=serverAuth\n"
            ),
        )
        .unwrap();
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
        let dir = env::temp_dir().join(format!("admin-{}", Uuid::new_v4()));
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
        fs::write(
            db.dir.join("pg_hba.conf"),
            "hostssl postgres postgres,test_reader 127.0.0.1/32 scram-sha-256\n",
        )
        .unwrap();
        db.started = true;
        run(db
            .command("pg_ctl")
            .args(["-D", ".", "-w", "-t", "15", "-l", "log", "start"]));
        let user_secret = Uuid::new_v4().simple().to_string();
        let mut load = db
            .command("psql")
            .env("TEST_READER_PASSWORD", &user_secret)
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
        let schema = r#"\getenv pass TEST_READER_PASSWORD
            CREATE ROLE test_reader LOGIN NOSUPERUSER NOBYPASSRLS PASSWORD :'pass';
            ALTER ROLE test_reader SET default_transaction_read_only = on;
            CREATE SCHEMA superadmin;
            CREATE TABLE superadmin."APLicenseToken" (id text PRIMARY KEY, "revokedAt" timestamp);
            INSERT INTO superadmin."APLicenseToken" VALUES
                ('older', '2020-01-01'), ('active', NULL), ('newer', '2021-01-01');
            GRANT USAGE ON SCHEMA superadmin TO test_reader;
            GRANT SELECT (id, "revokedAt") ON superadmin."APLicenseToken" TO test_reader;
        "#;
        load.stdin
            .take()
            .unwrap()
            .write_all(schema.as_bytes())
            .unwrap();
        assert!(
            load.wait().unwrap().success(),
            "could not initialize fixture"
        );
        let mut url = Url::parse(&format!(
            "postgresql://{address}/postgres?schema=superadmin"
        ))
        .unwrap();
        url.set_username("test_reader").unwrap();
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
        .env("NODE_ENV", "production")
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

#[test]
fn the_service_reads_only_revoked_ids_in_order_over_verified_tls() {
    let (db, url) = Cluster::start();
    check(&db, &url, false);
    check(&db, &url, true);
}
