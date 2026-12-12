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
        Self::start_mode(certificates, "")
    }

    fn start_mode(certificates: &Certificates, mode: &str) -> Self {
        let mut child = Command::new("python")
            .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/support/tls_server.py"))
            .arg(&certificates.directory)
            .arg(mode)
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

#[cfg(feature = "experiment-dev")]
#[tokio::test]
async fn experiment_r10_scoped_https_reserves_before_the_only_loopback_request() {
    for mode in [
        "experiment-guarded",
        "experiment-guarded-count",
        "experiment-guarded-redirect",
        "experiment-guarded-untrusted",
        "experiment-guarded-cut",
        "experiment-guarded-timeout",
        "experiment-guarded-malformed",
    ] {
        experiment_https_round(mode).await;
    }
}

#[cfg(feature = "experiment-dev")]
async fn experiment_https_round(mode: &str) {
    let certificates = Certificates::create();
    let server = Server::start_mode(&certificates, mode);
    experiment_https_request(mode, &certificates.directory, server.address).await;
    server.finish(mode != "experiment-guarded-untrusted");
    certificates.cleanup();
}

#[cfg(feature = "experiment-dev")]
static CRASH_AFTER_RESERVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "experiment-dev")]
pub(super) fn reserved_test_boundary() {
    if CRASH_AFTER_RESERVE.load(std::sync::atomic::Ordering::Acquire) {
        std::process::exit(71);
    }
}

#[cfg(feature = "experiment-dev")]
async fn experiment_https_request(mode: &str, directory: &std::path::Path, address: SocketAddr) {
    use crate::experiment::{
        admission::{
            Allocation, Amount, DispatchBudget, Lease, Ledger, Pricing, ResourceCondition,
            TransportClass,
        },
        admission_contract::fixture,
    };
    use crate::resource_ledger::{NativeRequestFacts, RequestIdentity};
    use crate::resource_payload::FrozenResourcePayload;
    use uuid::Uuid;

    let counting = mode == "experiment-guarded-count";
    let endpoint = if counting {
        ModelEndpoint::ResponseInputTokens
    } else {
        ModelEndpoint::Responses
    };
    let route = route(address, "does-not-resolve.invalid");
    assert!(route
        .addresses()
        .iter()
        .all(|address| address.ip().is_loopback()));
    let (mut grant, _) = fixture();
    let lease = Uuid::new_v4();
    grant.route = route.base_url().to_owned();
    grant.transport = TransportClass::Https;
    grant.resource = ResourceCondition::Unrestricted { lease: Some(lease) };
    grant.credential_revision = Some(1);
    grant.expires_ms = 4_102_444_800_000;
    grant.ceiling.tokens = 130;
    grant.max_wire_bytes = 8192;
    grant.data.push("system".into());
    if counting {
        grant.purposes = vec!["Count:Summary".into()];
    }
    grant.pricing = Some(Pricing {
        id: Uuid::new_v4(),
        version: 1,
        currency: "USD".into(),
        minor_unit_exponent: 6,
        input_per_million: 0,
        output_per_million: 0,
        count_fee: 0,
        generation_fee: 1,
        max_input_tokens: 100,
        max_request_cost: 10,
        includes_reasoning_in_output: true,
        evidence_sha256: "c".repeat(64),
        exact_settlement: true,
    });
    let evidence = crate::experiment::admission::evidence::synthetic(&mut grant);
    let ledger = Ledger::create(&directory.join("budget.sqlite"), &grant)
        .await
        .unwrap();
    ledger.register_pricing_evidence(&evidence).await.unwrap();
    let resource_lease = Lease {
        id: lease,
        experiment: grant.experiment,
        trial: grant.trial,
        keys: vec!["fixture:loopback".into()],
        allocation: Allocation::UnrestrictedAuthorized,
        allocation_proof_sha256: "d".repeat(64),
        valid_until_ms: grant.expires_ms,
        observation: None,
    };
    let payload = FrozenResourcePayload::for_summary("fixture", 30, "synthetic").unwrap();
    let identity = RequestIdentity::from_native_facts(NativeRequestFacts {
        connection_id: grant.connection_id.to_string(),
        connection_name: "fixture".into(),
        profile_id: grant.profile_id.to_string(),
        model_id: "fixture".into(),
        model_name: "fixture".into(),
        connection_revision: 1,
        profile_revision: 1,
        route_revision: 1,
        contract_revision: 1,
        credential_revision: Some(1),
        agent_revision: None,
        memory_revision: None,
        count_towards_world_budget: true,
        prompt_version: payload.version().into(),
        payload_sha256: payload.payload_sha256(),
        safety_sha256: "e".repeat(64),
    })
    .unwrap();
    let context = "c".repeat(64);
    let mut budget = DispatchBudget::new(ledger.clone(), grant.clone());
    budget.approval_context = Some(context.clone());
    let execution = Uuid::new_v4().to_string();
    let make_client = |scope, credential| {
        let mut http = PinnedTransport::build_at_endpoint(&route, 1, limits(), endpoint).unwrap();
        if mode != "experiment-guarded-untrusted" {
            http = http
                .with_test_root(
                    reqwest::Certificate::from_pem(
                        &std::fs::read(directory.join("ca.pem")).unwrap(),
                    )
                    .unwrap(),
                )
                .unwrap();
        }
        if credential {
            http.credential = Some(
                CredentialLease::new(
                    zeroize::Zeroizing::new("fixture-r10-synthetic".into()),
                    route.clone(),
                    1,
                )
                .unwrap(),
            );
        }
        if scope {
            http = http.with_experiment_reservation(
                budget
                    .actual_request(&execution, &identity, &route, &payload, endpoint)
                    .unwrap(),
            );
        }
        http
    };
    let (_send, mut cancel) = watch::channel(false);
    let body = if counting {
        payload.count_body()
    } else {
        payload.generation_body()
    };
    assert!(
        body.len() <= grant.max_wire_bytes,
        "fixture body bytes {}",
        body.len()
    );
    for (http, input) in [
        (make_client(false, true), body),
        (make_client(true, false), body),
        (make_client(true, true), b"{}"),
        (make_client(true, true), body),
    ] {
        let rejected = http.post_chat(input, &mut cancel, &CurrentPermit).await;
        assert!(matches!(
            rejected,
            Err(TransportError {
                kind: TransportFailure::GateClosed,
                evidence: RequestEvidence::NotDispatched
            })
        ));
    }
    assert_eq!(
        ledger.totals(&grant.trial).await.unwrap().held,
        Amount::default()
    );
    ledger
        .fixture_allocation(&grant, &resource_lease)
        .await
        .unwrap();
    // An allocation and a legacy grant are insufficient at the final socket gate.
    assert!(matches!(
        make_client(true, true)
            .post_chat(body, &mut cancel, &CurrentPermit)
            .await,
        Err(TransportError {
            kind: TransportFailure::GateClosed,
            evidence: RequestEvidence::NotDispatched
        })
    ));
    assert_eq!(
        ledger.totals(&grant.trial).await.unwrap().held,
        Amount::default()
    );
    // This transport fixture starts below the Worker. The JSONL acceptance
    // tests verify creation and replay of the actual approval evidence.
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new().filename(directory.join("budget.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO https_approval_terms VALUES(?,?,?,?,?,?,?)")
        .bind(grant.id.to_string())
        .bind(grant.version)
        .bind(grant.trial.to_string())
        .bind(grant.phase)
        .bind(&context)
        .bind("d".repeat(64))
        .bind("{}")
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    if mode.starts_with("crash-") {
        std::fs::write(directory.join("trial"), grant.trial.to_string()).unwrap();
        CRASH_AFTER_RESERVE.store(
            mode == "crash-reserved",
            std::sync::atomic::Ordering::Release,
        );
    }
    let response = make_client(true, true)
        .post_chat(body, &mut cancel, &CurrentPermit)
        .await;
    if mode == "crash-received" {
        assert_eq!(response.unwrap().status, 200);
        std::process::exit(71);
    }
    if matches!(
        mode,
        "experiment-guarded-cut" | "experiment-guarded-timeout" | "experiment-guarded-untrusted"
    ) {
        assert!(response.is_err());
    } else if mode == "experiment-guarded-malformed" {
        assert!(response.unwrap().into_input_count().is_err());
    } else if mode == "experiment-guarded-redirect" {
        assert!(matches!(
            response,
            Err(TransportError {
                kind: TransportFailure::Redirect,
                ..
            })
        ));
    } else {
        let response = response.unwrap();
        assert_eq!(response.status, 200);
        if counting {
            assert_eq!(response.into_input_count().unwrap().input_tokens(), 11);
        }
    }
    let held = ledger.totals(&grant.trial).await.unwrap().held;
    assert_eq!(held, grant.ceiling);
    assert!(matches!(
        make_client(true, true)
            .post_chat(body, &mut cancel, &CurrentPermit)
            .await,
        Err(TransportError {
            kind: TransportFailure::GateClosed,
            evidence: RequestEvidence::NotDispatched
        })
    ));
    ledger.close().await;
    std::fs::remove_file(directory.join("budget.sqlite")).unwrap();
}

#[cfg(feature = "experiment-dev")]
#[tokio::test]
async fn experiment_https_crash_child() {
    let Ok(mode) = std::env::var("MEDERIUM_UNIT_CRASH_STAGE") else {
        return;
    };
    assert!(matches!(
        mode.as_str(),
        "crash-reserved" | "crash-sent" | "crash-received"
    ));
    let port: u16 = std::env::var("MEDERIUM_UNIT_TLS_PORT")
        .unwrap()
        .parse()
        .unwrap();
    let directory = PathBuf::from(std::env::var_os("MEDERIUM_UNIT_TLS_DIR").unwrap());
    experiment_https_request(&mode, &directory, SocketAddr::from(([127, 0, 0, 1], port))).await;
    panic!("crash boundary was not reached");
}

#[cfg(feature = "experiment-dev")]
#[tokio::test]
async fn experiment_https_process_loss_preserves_full_hold_at_three_boundaries() {
    use crate::experiment::admission::Ledger;
    for stage in ["crash-reserved", "crash-sent", "crash-received"] {
        let certificates = Certificates::create();
        let directory = &certificates.directory;
        let server = Server::start_mode(&certificates, stage);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "transport::tls_contract::experiment_https_crash_child",
                "--nocapture",
            ])
            .env("MEDERIUM_UNIT_CRASH_STAGE", stage)
            .env("MEDERIUM_UNIT_TLS_DIR", directory)
            .env("MEDERIUM_UNIT_TLS_PORT", server.address.port().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let status = loop {
            if stage == "crash-sent" && directory.join("http-received").exists() {
                child.kill().unwrap();
                break child.wait().unwrap();
            }
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("missing test boundary: {stage}");
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        };
        assert!(!status.success());
        if stage != "crash-sent" {
            assert_eq!(status.code(), Some(71));
        }
        assert_eq!(
            directory.join("http-received").exists(),
            stage != "crash-reserved"
        );
        drop(server);
        let trial =
            uuid::Uuid::parse_str(&std::fs::read_to_string(directory.join("trial")).unwrap())
                .unwrap();
        let ledger = Ledger::open(&directory.join("budget.sqlite"))
            .await
            .unwrap();
        let totals = ledger.totals(&trial).await.unwrap();
        assert_eq!(
            (
                totals.held.cost,
                totals.held.tokens,
                totals.held.requests,
                totals.spent.requests
            ),
            (10, 130, 1, 0)
        );
        ledger.close().await;
        for name in ["http-received", "trial", "budget.sqlite"] {
            let path = directory.join(name);
            if path.exists() {
                std::fs::remove_file(path).unwrap();
            }
        }
        certificates.cleanup();
    }
}
