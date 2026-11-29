use mederium_desktop::dispatch_permit::DispatchPermit;
use mederium_desktop::{route_policy::*, transport::*};
struct CurrentPermit;
impl DispatchPermit for CurrentPermit {
    fn is_current(&self) -> bool {
        true
    }
    fn register_waker(&self, _: &std::task::Waker) {}
}
use std::{net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::watch,
};

fn limits() -> TransportLimits {
    TransportLimits {
        connect: Duration::from_millis(500),
        body_idle: Duration::from_millis(100),
        total: Duration::from_secs(2),
        max_body: 2048,
    }
}

fn transport(address: SocketAddr, limits: TransportLimits) -> PinnedTransport {
    let base = format!("http://does-not-resolve.invalid:{}/v1", address.port());
    let route = RouteSnapshot::new(&base, &[address], "loopback-fixture", None).unwrap();
    let consent =
        RouteApproval::approve(route.clone(), AuthMode::None, PlaintextConsent::BodyOnly, 1)
            .unwrap();
    PinnedTransport::new(&consent, &route, AuthMode::None, 1, limits)
        .unwrap_or_else(|e| panic!("{e:?}"))
}
async fn server(
    headers: &'static [u8],
    body: &'static [u8],
    header_delay: Duration,
    byte_delay: Duration,
) -> (SocketAddr, tokio::task::JoinHandle<usize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let accepted = tokio::time::timeout(Duration::from_secs(1), listener.accept()).await;
        let Ok(Ok((mut stream, _))) = accepted else {
            return 0;
        };
        let mut request = vec![0; 4096];
        let _ = stream.read(&mut request).await;
        tokio::time::sleep(header_delay).await;
        let _ = stream.write_all(headers).await;
        for byte in body {
            let _ = stream.write_all(&[*byte]).await;
            if !byte_delay.is_zero() {
                tokio::time::sleep(byte_delay).await;
            }
        }
        let _ = stream.shutdown().await;
        if tokio::time::timeout(Duration::from_millis(150), listener.accept())
            .await
            .is_ok()
        {
            2
        } else {
            1
        }
    });
    (address, task)
}

#[tokio::test]
async fn approved_fake_hostname_is_pinned_and_headers_wait_is_not_body_idle() {
    pinned_request_case().await;
}
async fn pinned_request_case() {
    let (address, task) = server(
        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n",
        b"{}",
        Duration::from_millis(300),
        Duration::ZERO,
    )
    .await;
    let client = transport(address, limits());
    let (_send, mut cancel) = watch::channel(false);
    let response = client
        .post_chat(b"{}", &mut cancel, &CurrentPermit)
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"{}");
    assert_eq!(task.await.unwrap(), 1);
}

#[tokio::test]
async fn redirect_and_service_errors_never_trigger_another_request() {
    for headers in [b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".as_slice(),b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".as_slice()] {
        let (address,task)=server(headers,b"",Duration::ZERO,Duration::ZERO).await;
        let client=transport(address,limits()); let (_send,mut cancel)=watch::channel(false);
        let response=client.post_chat(b"{}",&mut cancel,&CurrentPermit).await;
        if headers[9..12]==*b"307" { assert!(matches!(response,Err(TransportError { kind: TransportFailure::Redirect, .. }))); }
        else { assert_eq!(response.unwrap_or_else(|e|panic!("{e:?}")).status,503); }
        assert_eq!(task.await.unwrap(),1);
    }
}

#[tokio::test]
async fn stalled_body_and_continuously_progressing_body_have_different_deadlines() {
    for (delay, total, expected) in [
        (
            Duration::from_millis(250),
            Duration::from_secs(2),
            TransportFailure::BodyIdleTimeout,
        ),
        (
            Duration::from_millis(20),
            Duration::from_millis(100),
            TransportFailure::TotalTimeout,
        ),
    ] {
        let (address, task) = server(
            b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n",
            b"1234567890",
            Duration::ZERO,
            delay,
        )
        .await;
        let mut config = limits();
        config.total = total;
        let client = transport(address, config);
        let (_send, mut cancel) = watch::channel(false);
        assert!(
            matches!(client.post_chat(b"{}",&mut cancel,&CurrentPermit).await,Err(e) if e.kind==expected)
        );
        assert_eq!(task.await.unwrap(), 1);
    }
}

#[tokio::test]
async fn response_and_request_hard_caps_and_pre_send_cancel_are_enforced() {
    let (address, task) = server(
        b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n",
        b"",
        Duration::ZERO,
        Duration::ZERO,
    )
    .await;
    let mut config = limits();
    config.max_body = 8;
    let client = transport(address, config);
    let (_send, mut cancel) = watch::channel(false);
    assert!(matches!(
        client.post_chat(b"{}", &mut cancel, &CurrentPermit).await,
        Err(TransportError {
            kind: TransportFailure::BodyTooLarge,
            ..
        })
    ));
    assert_eq!(task.await.unwrap(), 1);
    let (address, task) = server(b"", b"", Duration::ZERO, Duration::ZERO).await;
    let client = transport(address, limits());
    let (_send, mut cancel) = watch::channel(true);
    assert!(matches!(
        client.post_chat(b"{}", &mut cancel, &CurrentPermit).await,
        Err(TransportError {
            kind: TransportFailure::Cancelled,
            ..
        })
    ));
    assert_eq!(task.await.unwrap(), 0);
    let (address, task) = server(b"", b"", Duration::ZERO, Duration::ZERO).await;
    let client = transport(address, limits());
    let (_send, mut cancel) = watch::channel(false);
    assert!(matches!(
        client
            .post_chat(&vec![b'x'; 1024 * 1024 + 1], &mut cancel, &CurrentPermit)
            .await,
        Err(TransportError {
            kind: TransportFailure::BodyTooLarge,
            ..
        })
    ));
    assert_eq!(task.await.unwrap(), 0);
}

#[tokio::test]
async fn chunked_body_cannot_bypass_the_limit_and_inflight_cancel_stops_reading() {
    let (address, task) = server(
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
        b"a\r\n1234567890\r\n0\r\n\r\n",
        Duration::ZERO,
        Duration::ZERO,
    )
    .await;
    let mut config = limits();
    config.max_body = 8;
    let client = transport(address, config);
    let (_send, mut cancel) = watch::channel(false);
    assert!(matches!(
        client.post_chat(b"{}", &mut cancel, &CurrentPermit).await,
        Err(TransportError {
            kind: TransportFailure::BodyTooLarge,
            ..
        })
    ));
    assert_eq!(task.await.unwrap(), 1);
    let (address, task) = server(
        b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n",
        b"1234567890",
        Duration::ZERO,
        Duration::from_millis(100),
    )
    .await;
    let mut config = limits();
    config.body_idle = Duration::from_secs(1);
    let client = transport(address, config);
    let (send, mut cancel) = watch::channel(false);
    let signal = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        send.send(true).unwrap();
    });
    assert!(matches!(
        client.post_chat(b"{}", &mut cancel, &CurrentPermit).await,
        Err(TransportError {
            kind: TransportFailure::Cancelled,
            ..
        })
    ));
    signal.await.unwrap();
    assert_eq!(task.await.unwrap(), 1);
}

#[tokio::test]
async fn environment_proxy_is_not_used() {
    const CHILD: &str = "MEDERIUM_LOOPBACK_PROXY_CHILD";
    if std::env::var(CHILD).as_deref() == Ok("1") {
        pinned_request_case().await;
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy = format!("http://{}", listener.local_addr().unwrap());
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "environment_proxy_is_not_used", "--nocapture"])
        .env(CHILD, "1")
        .env("HTTP_PROXY", &proxy)
        .env("http_proxy", &proxy)
        .env("HTTPS_PROXY", &proxy)
        .env("https_proxy", &proxy)
        .env("ALL_PROXY", &proxy)
        .env("all_proxy", &proxy)
        .env("NO_PROXY", "")
        .env("no_proxy", "")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "isolated proxy child failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(100), listener.accept())
            .await
            .is_err()
    );
}
