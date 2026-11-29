//! Explicit local toolchain verification. This entire module is cfg(test).
use super::*;
use std::os::windows::process::CommandExt;
use std::{
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    process::{Child, ChildStdout, Command, Stdio},
};
use tokio::net::TcpListener;

pub(crate) struct Certificates {
    pub(crate) directory: PathBuf,
}
impl Certificates {
    fn create() -> Self {
        Self::create_for_host("does-not-resolve.invalid")
    }
    pub(crate) fn create_for_host(host: &str) -> Self {
        assert!(matches!(
            host,
            "api.openai.com" | "does-not-resolve.invalid"
        ));
        let directory = std::env::temp_dir().join(format!("mederium-tls-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let fixture = Self { directory };
        fixture.openssl(&[
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-noenc",
            "-keyout",
            "ca.key",
            "-out",
            "ca.pem",
            "-days",
            "2",
            "-subj",
            "/CN=Mederium loopback test CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
        ]);
        fixture.openssl(&[
            "req",
            "-new",
            "-newkey",
            "rsa:2048",
            "-noenc",
            "-keyout",
            "server.key",
            "-out",
            "server.csr",
            "-subj",
            &format!("/CN={host}"),
        ]);
        std::fs::write(fixture.directory.join("extensions.txt"),format!("subjectAltName=DNS:{host}\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n")).unwrap();
        fixture.openssl(&[
            "x509",
            "-req",
            "-in",
            "server.csr",
            "-CA",
            "ca.pem",
            "-CAkey",
            "ca.key",
            "-CAcreateserial",
            "-out",
            "server.pem",
            "-days",
            "2",
            "-extfile",
            "extensions.txt",
        ]);
        fixture
    }
    fn openssl(&self, args: &[&str]) {
        let output = Command::new("C:/Program Files/Git/usr/bin/openssl.exe")
            .args(args)
            .current_dir(&self.directory)
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "test certificate generation failed"
        );
    }
    pub(crate) fn root(&self) -> reqwest::Certificate {
        reqwest::Certificate::from_pem(&std::fs::read(self.directory.join("ca.pem")).unwrap())
            .unwrap()
    }
    fn cleanup(&self) {
        for name in [
            "ca.key",
            "ca.pem",
            "ca.srl",
            "server.key",
            "server.pem",
            "server.csr",
            "extensions.txt",
        ] {
            match std::fs::remove_file(self.directory.join(name)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => panic!("test TLS file cleanup failed"),
            }
        }
        std::fs::remove_dir(&self.directory).unwrap();
    }
}
impl Drop for Certificates {
    fn drop(&mut self) {
        for name in [
            "ca.key",
            "ca.pem",
            "ca.srl",
            "server.key",
            "server.pem",
            "server.csr",
            "extensions.txt",
        ] {
            let _ = std::fs::remove_file(self.directory.join(name));
        }
        let _ = std::fs::remove_dir(&self.directory);
    }
}
struct Server {
    child: Child,
    output: BufReader<ChildStdout>,
    address: SocketAddr,
}
impl Server {
    fn start(certificates: &Certificates) -> Self {
        let mut child = Command::new("python")
            .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/support/tls_server.py"))
            .arg(&certificates.directory)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut port = String::new();
        output.read_line(&mut port).unwrap();
        let port = port
            .trim()
            .parse::<u16>()
            .expect("TLS fixture did not start");
        Self {
            child,
            output,
            address: SocketAddr::from(([127, 0, 0, 1], port)),
        }
    }
    fn finish(mut self, expect_http: bool) {
        assert!(self.child.wait().unwrap().success());
        let mut markers = String::new();
        self.output.read_to_string(&mut markers).unwrap();
        assert_eq!(markers.contains("HTTP_RECEIVED"), expect_http);
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn limits() -> TransportLimits {
    TransportLimits {
        connect: Duration::from_secs(2),
        body_idle: Duration::from_secs(1),
        total: Duration::from_secs(5),
        max_body: 2048,
    }
}
fn route(address: SocketAddr, host: &str) -> RouteSnapshot {
    RouteSnapshot::new(
        &format!("https://{host}:{}/v1", address.port()),
        &[address],
        "loopback-tls-fixture",
        None,
    )
    .unwrap()
}
fn client(
    route: &RouteSnapshot,
    root: Option<reqwest::Certificate>,
    limits: TransportLimits,
) -> PinnedTransport {
    let mut transport = PinnedTransport::build(route, 1, limits)
        .unwrap_or_else(|_| panic!("TLS fixture client rejected"));
    if let Some(root) = root {
        // Only compiled in this private test module. Never alter OS trust or
        // provide an additional-root setting/command in the shipped product.
        transport.client = PinnedTransport::client_builder(&transport.endpoint, route, limits)
            .unwrap_or_else(|_| panic!("TLS fixture builder rejected"))
            .tls_certs_merge([root])
            .build()
            .unwrap_or_else(|_| panic!("TLS fixture root rejected"));
    }
    transport
}

#[tokio::test]
#[ignore = "Explicit loopback TLS; observed local OpenSSL/Python required; no OS trust changes"]
async fn windows_loopback_tls_verification_and_handshake_deadline() {
    let certificates = Certificates::create();
    for (host, trust, expect_http) in [
        ("does-not-resolve.invalid", true, true),
        ("does-not-resolve.invalid", false, false),
        ("wrong-host.invalid", true, false),
    ] {
        let server = Server::start(&certificates);
        let route = route(server.address, host);
        let transport = client(&route, trust.then(|| certificates.root()), limits());
        let (_send, mut cancel) = watch::channel(false);
        let result = transport
            .post_chat(b"{}", &mut cancel, &CurrentPermit)
            .await;
        if expect_http {
            assert_eq!(result.unwrap_or_else(|e| panic!("{e:?}")).status, 200);
        } else {
            assert!(matches!(
                result,
                Err(TransportError {
                    kind: TransportFailure::Connect,
                    evidence: RequestEvidence::Unknown
                })
            ));
        }
        server.finish(expect_http);
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let route = route(listener.local_addr().unwrap(), "does-not-resolve.invalid");
    let stall = tokio::spawn(async move {
        let (_stream, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;
    });
    let mut config = limits();
    config.connect = Duration::from_millis(50);
    let transport = client(&route, None, config);
    let (_send, mut cancel) = watch::channel(false);
    let started = std::time::Instant::now();
    assert!(matches!(
        transport
            .post_chat(b"{}", &mut cancel, &CurrentPermit)
            .await,
        Err(TransportError {
            kind: TransportFailure::Connect,
            evidence: RequestEvidence::Unknown
        })
    ));
    assert!(started.elapsed() < Duration::from_secs(2));
    stall.await.unwrap();
    certificates.cleanup();
}
