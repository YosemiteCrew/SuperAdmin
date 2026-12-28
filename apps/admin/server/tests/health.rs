use admin_server::{Database, Probe, Settings, router};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const LOCAL: (Ipv4Addr, u16) = (Ipv4Addr::LOCALHOST, 0);
const LIMIT: Duration = Duration::from_secs(8);

struct Readiness {
    available: bool,
    calls: Arc<AtomicUsize>,
}

impl admin_server::Revocations for Readiness {
    async fn revoked_ids(&self) -> Option<Vec<String>> {
        panic!("health must not read revocations")
    }
}

impl Probe for Readiness {
    async fn ready(&self) -> bool {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.available
    }
}

struct Panel {
    address: SocketAddr,
    hits: Arc<AtomicUsize>,
}

impl Panel {
    async fn launch(mode: &str, gate: Option<&str>, online: bool) -> Self {
        let initialized = AtomicBool::new(false);
        Self::with_clock(mode, gate, online, move || {
            let elapsed = if initialized.swap(true, Ordering::Relaxed) {
                3050
            } else {
                51
            };
            UNIX_EPOCH + Duration::from_millis(elapsed)
        })
        .await
    }

    async fn with_clock(
        mode: &str,
        gate: Option<&str>,
        online: bool,
        clock: impl Fn() -> SystemTime + Send + Sync + 'static,
    ) -> Self {
        let socket = tokio::net::TcpListener::bind(LOCAL).await.unwrap();
        let address = socket.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::default());
        let app = router(
            Settings::new(
                mode.to_owned(),
                gate,
                false,
                true,
                Some(" \u{feff}revision\t"),
            ),
            Readiness {
                available: online,
                calls: hits.clone(),
            },
            clock,
        );
        tokio::spawn(async move { axum::serve(socket, app).await.unwrap() });
        Self { address, hits }
    }

    fn request(&self, method: &str, values: &[&str]) -> Reply {
        exchange(self.address, method, values)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn uptime_and_timestamp_use_separate_clock_readings() {
    let readings = [
        UNIX_EPOCH - Duration::from_nanos(1_000_001),
        UNIX_EPOCH + Duration::from_millis(998),
        UNIX_EPOCH - Duration::from_millis(1),
    ];
    let next = AtomicUsize::new(0);
    let panel = Panel::with_clock("production", None, true, move || {
        readings[next.fetch_add(1, Ordering::Relaxed)]
    })
    .await;
    let reply = panel.request("GET", &[]);
    assert_eq!(reply.status, 200);
    assert_eq!(panel.hits.load(Ordering::Relaxed), 1);
    assert_eq!(
        reply.payload,
        r#"{"status":"ok","database":"up","intake":{"contact":"unconfigured","consent":"configured"},"uptime":1,"timestamp":"1969-12-31T23:59:59.999Z","env":"production","buildSha":"revision"}"#
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn an_out_of_range_reading_never_returns_a_misleading_time() {
    for index in 0..3 {
        let next = AtomicUsize::new(0);
        let panel = Panel::with_clock("production", None, true, move || {
            if next.fetch_add(1, Ordering::Relaxed) == index {
                UNIX_EPOCH + Duration::from_millis(8_640_000_000_000_001)
            } else {
                UNIX_EPOCH
            }
        })
        .await;
        let reply = panel.request("GET", &[]);
        assert_eq!(reply.status, 500);
        assert!(reply.payload.is_empty());
        assert_eq!(reply.field("x-content-type-options"), "nosniff");
    }
}

struct Reply {
    status: u16,
    fields: String,
    payload: String,
}

impl Reply {
    fn field(&self, key: &str) -> &str {
        self.fields
            .lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .unwrap()
            .1
    }
}

fn exchange(address: SocketAddr, method: &str, values: &[&str]) -> Reply {
    assert!(address.ip().is_loopback());
    let mut socket = TcpStream::connect_timeout(&address, LIMIT).unwrap();
    socket.set_read_timeout(Some(LIMIT)).unwrap();
    socket.set_write_timeout(Some(LIMIT)).unwrap();
    write!(
        socket,
        "{method} /api/health?probe HTTP/1.1\r\nHost: localhost\r\n"
    )
    .unwrap();
    for value in values {
        write!(socket, "Authorization: {value}\r\n").unwrap();
    }
    socket.write_all(b"Connection: close\r\n\r\n").unwrap();
    let mut wire = String::new();
    socket.read_to_string(&mut wire).unwrap();
    let (fields, payload) = wire.split_once("\r\n\r\n").unwrap();
    Reply {
        status: fields.split_whitespace().nth(1).unwrap().parse().unwrap(),
        fields: fields.to_owned(),
        payload: payload.to_owned(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn get_reports_readiness_with_independent_nonces() {
    let service = Panel::launch("production", None, true).await;
    let first = service.request("GET", &[]);
    let next = service.request("GET", &[]);
    assert_eq!(service.hits.load(Ordering::Relaxed), 2);
    assert_eq!(first.status, 200);
    assert_eq!(
        first.payload,
        r#"{"status":"ok","database":"up","intake":{"contact":"unconfigured","consent":"configured"},"uptime":2,"timestamp":"1970-01-01T00:00:03.050Z","env":"production","buildSha":"revision"}"#
    );
    assert_eq!(first.payload, next.payload);
    assert_eq!(first.field("cache-control"), "no-store, max-age=0");
    assert_eq!(first.field("content-type"), "application/json");
    assert_eq!(first.field("x-content-type-options"), "nosniff");
    assert_eq!(first.field("x-frame-options"), "SAMEORIGIN");
    assert_eq!(
        first.field("strict-transport-security"),
        "max-age=63072000; includeSubDomains; preload"
    );
    let policy = first.field("content-security-policy");
    assert!(policy.contains("frame-ancestors 'self'"));
    assert!(policy.contains("upgrade-insecure-requests"));
    assert!(!policy.contains("unsafe-eval"));
    fn nonce(reply: &Reply) -> Uuid {
        let value = reply
            .field("content-security-policy")
            .split_once("'nonce-")
            .unwrap()
            .1
            .split_once("'")
            .unwrap()
            .0;
        Uuid::try_parse(std::str::from_utf8(&STANDARD.decode(value).unwrap()).unwrap()).unwrap()
    }
    assert_ne!(nonce(&first), nonce(&next));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn only_get_can_skip_the_gate() {
    let pair = format!("{}:{}", Uuid::new_v4(), Uuid::new_v4());
    let accepted = format!("Basic {}", STANDARD.encode(&pair));
    let service = Panel::launch("production", Some(&pair), false).await;
    for verb in ["OPTIONS", "HEAD", "DELETE", "PUT", "PATCH", "POST", "PROBE"] {
        for supplied in [
            &[][..],
            &["invalid"][..],
            &[accepted.as_str(), accepted.as_str()][..],
        ] {
            let denied = service.request(verb, supplied);
            assert_eq!(denied.status, 401);
            assert!(denied.payload.is_empty());
            assert_eq!(denied.field("www-authenticate"), r#"Basic realm="Login""#);
            assert!(denied.field("content-security-policy").contains("'nonce-"));
        }
    }
    let options = service.request("OPTIONS", &[&accepted]);
    assert_eq!(options.status, 204);
    assert_eq!(options.field("allow"), "GET, HEAD, OPTIONS");
    assert_eq!(service.request("POST", &[&accepted]).status, 405);
    assert_eq!(service.hits.load(Ordering::Relaxed), 0);
    let head = service.request("HEAD", &[&accepted]);
    assert_eq!(head.status, 503);
    assert!(head.payload.is_empty());
    assert_eq!(service.hits.load(Ordering::Relaxed), 1);
    assert_eq!(service.request("GET", &[]).status, 503);
    for malformed in [
        None,
        Some(""),
        Some("missing"),
        Some(":right"),
        Some("left:"),
        Some("line\nbreak:marker"),
    ] {
        let closed = Panel::launch("production", malformed, true).await;
        assert_eq!(closed.request("HEAD", &[]).status, 503);
        assert_eq!(closed.request("OPTIONS", &[]).status, 503);
        assert_eq!(closed.hits.load(Ordering::Relaxed), 0);
    }
    let local = Panel::launch("development", None, true).await;
    let response = local.request("HEAD", &[]);
    assert_eq!(response.status, 200);
    assert!(
        response
            .field("content-security-policy")
            .contains("unsafe-eval")
    );
    assert!(!response.fields.contains("strict-transport-security"));
}

fn binary() -> Command {
    let mut process = Command::new(env!("CARGO_BIN_EXE_admin-server"));
    process.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        process.env("LLVM_PROFILE_FILE", profile);
    }
    process
}

fn expect_stop(process: &mut Command, message: &str) {
    let result = process.output().unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(result.stderr, format!("Error: {message:?}\n").as_bytes());
}

fn address_for(peer: SocketAddr) -> String {
    assert!(peer.ip().is_loopback());
    format!(
        "postgresql://{peer}/probe_marker?schema=superadmin&application_name=privacy_marker&sslmode=disable"
    )
}

#[test]
fn startup_validates_configuration_before_listening() {
    let bound = TcpListener::bind(LOCAL).unwrap();
    let address = bound.local_addr().unwrap();
    let mut invocation = binary();
    invocation.env("PORT", "out-of-range");
    expect_stop(&mut invocation, "Database configuration unavailable");
    invocation.env("DATABASE_URL", address_for(address));
    expect_stop(&mut invocation, "Invalid port");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        invocation
            .env("NODE_ENV", std::ffi::OsStr::from_bytes(&[0xfe]))
            .env("PORT", address.port().to_string());
        expect_stop(&mut invocation, "Invalid environment");
    }
}

#[test]
fn port_collision_is_a_safe_startup_error() {
    let reserved = TcpListener::bind(LOCAL).unwrap();
    let address = reserved.local_addr().unwrap();
    let mut invocation = binary();
    invocation
        .env("PORT", address.port().to_string())
        .env("DATABASE_URL", address_for(address));
    expect_stop(&mut invocation, "Listener unavailable");
    invocation
        .env("NODE_ENV", "production")
        .env("CONSENT_INTAKE_KEY", "present");
    expect_stop(&mut invocation, "Listener unavailable");
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn failed_tls_never_sends_startup_or_discloses_metadata() {
    failed_negotiation(
        b"N",
        r#"{"name":"PrismaClientKnownRequestError","code":"P2010"}"#,
    );
}

#[test]
fn interrupted_handshake_keeps_the_public_error_without_a_code() {
    failed_negotiation(b"", r#"{"name":"Error","code":null}"#);
}

fn failed_negotiation(reply: &[u8], reason: &str) {
    let backend = TcpListener::bind(LOCAL).unwrap();
    let db = backend.local_addr().unwrap();
    let port = TcpListener::bind(LOCAL).unwrap().local_addr().unwrap();
    let mut server = Running(
        binary()
            .env("PORT", port.port().to_string())
            .env("DATABASE_URL", address_for(db))
            .env("CONTACT_INTAKE_KEY", "intake_marker")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + LIMIT;
    while TcpStream::connect(port).is_err() {
        assert!(server.0.try_wait().unwrap().is_none() && Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    let request = std::thread::spawn(move || exchange(port, "GET", &[]));
    backend.set_nonblocking(true).unwrap();
    let mut peer = loop {
        match backend.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10))
            }
            Err(_) => panic!("missing TLS negotiation"),
        }
    };
    peer.set_nonblocking(false).unwrap();
    peer.set_read_timeout(Some(LIMIT)).unwrap();
    let mut packet = [0u8; 8];
    peer.read_exact(&mut packet).unwrap();
    assert_eq!(u64::from_be_bytes(packet), (8u64 << 32) | 80877103);
    peer.write_all(reply).unwrap();
    peer.shutdown(std::net::Shutdown::Write).unwrap();
    assert_eq!(peer.read(&mut packet).unwrap(), 0);
    let result = request.join().unwrap();
    assert_eq!(result.status, 503);
    assert_eq!(result.field("cache-control"), "no-store, max-age=0");
    let expected = [
        r#"{"status":"degraded","database":"down","reason":"#,
        reason,
        r#","intake":{"contact":"configured","consent":"unconfigured"},"uptime":"#,
    ]
    .concat();
    assert!(result.payload.starts_with(&expected));
    assert!(result.payload.contains(r#""env":"development""#));
    for forbidden in [
        "probe_marker",
        "privacy_marker",
        "intake_marker",
        &db.ip().to_string(),
    ] {
        assert!(!result.payload.contains(forbidden));
        assert!(!result.fields.contains(forbidden));
    }
    let mut stdout = server.0.stdout.take().unwrap();
    let mut stderr = server.0.stderr.take().unwrap();
    drop(server);
    let mut byte = [0u8];
    assert_eq!(stdout.read(&mut byte).unwrap(), 0);
    let mut diagnostic = String::new();
    stderr.read_to_string(&mut diagnostic).unwrap();
    assert_eq!(diagnostic, "[health] database probe failed: Connection\n");
}

#[tokio::test]
async fn probe_timeout_also_covers_tls_negotiation() {
    let backend = tokio::net::TcpListener::bind(LOCAL).await.unwrap();
    let db = address_for(backend.local_addr().unwrap());
    for stall in [true, false] {
        let probe = Database::open(&db).unwrap();
        let began = Instant::now();
        let pending = tokio::spawn(async move { probe.ready().await });
        let (stream, _) = tokio::time::timeout(LIMIT, backend.accept())
            .await
            .unwrap()
            .unwrap();
        let held = stall.then_some(stream);
        assert!(!tokio::time::timeout(LIMIT, pending).await.unwrap().unwrap());
        if stall {
            assert!(began.elapsed() >= Duration::from_secs(5));
        }
        drop(held);
    }
}
