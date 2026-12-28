use admin_server::{Database, Probe, Revocations, Settings, router};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};
use tokio::net::TcpListener;

struct Store {
    result: Option<Vec<String>>,
    reads: Arc<AtomicUsize>,
}

impl Probe for Store {
    async fn ready(&self) -> bool {
        panic!("discovery must not query health")
    }
}

impl Revocations for Store {
    async fn revoked_ids(&self) -> Option<Vec<String>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.result.clone()
    }
}

async fn launch(result: Option<Vec<String>>) -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let store = Store {
        result,
        reads: reads.clone(),
    };
    let settings = Settings::new("production".into(), None, false, false, None);
    tokio::spawn(async move {
        axum::serve(listener, router(settings, store, SystemTime::now))
            .await
            .unwrap();
    });
    (address, reads)
}

fn request(address: SocketAddr, method: &str) -> (String, String) {
    assert!(address.ip().is_loopback());
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(3)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(stream,"{method} /api/ap/revoked.json?limit=1 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (headers, body) = response.split_once("\r\n\r\n").unwrap();
    assert!(headers.contains("content-security-policy: "));
    (headers.into(), body.into())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn discovery_preserves_order_duplicates_and_escaping() {
    let (address, reads) = launch(Some(vec![
        "z".into(),
        "é🦀".into(),
        "a\"\n".into(),
        "é🦀".into(),
    ]))
    .await;
    let (headers, body) = request(address, "GET");
    assert!(headers.starts_with("HTTP/1.1 200 "));
    assert!(
        headers
            .contains("\r\ncache-control: public, max-age=86400, stale-while-revalidate=3600\r\n")
    );
    assert!(headers.contains("\r\ncontent-type: application/json\r\n"));
    assert_eq!(body, r#"["z","é🦀","a\"\n","é🦀"]"#);
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn an_empty_list_is_distinct_from_a_failed_read() {
    let (empty, _) = launch(Some(vec![])).await;
    assert_eq!(request(empty, "GET").1, "[]");
    let (failed, _) = launch(None).await;
    let (headers, body) = request(failed, "GET");
    assert!(headers.starts_with("HTTP/1.1 500 "));
    assert!(headers.contains("\r\ncache-control: no-store\r\n"));
    assert!(body.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn non_public_methods_do_not_read_the_store() {
    let (address, reads) = launch(Some(vec![])).await;
    for method in ["HEAD", "OPTIONS", "POST", "DELETE"] {
        let (headers, body) = request(address, method);
        assert!(headers.starts_with("HTTP/1.1 503 "));
        assert!(body.is_empty());
    }
    assert_eq!(reads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_stalled_pool_cannot_return_an_empty_list() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let db = Database::open(&format!(
        "postgresql://{address}/probe_marker?schema=superadmin"
    ))
    .unwrap();
    let result = tokio::time::timeout(Duration::from_secs(8), db.revoked_ids())
        .await
        .unwrap();
    assert!(result.is_none());
}
