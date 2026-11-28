use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn pinned_loopback_json_and_redirect_denied() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        for redirect in [false, true] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 8192];
            let n = socket.read(&mut request).await.unwrap();
            let request = String::from_utf8_lossy(&request[..n]);
            assert!(request.starts_with("POST /v1/chat/completions"));
            assert!(!request.to_ascii_lowercase().contains("authorization:"));
            let body = r#"{"choices":[{"message":{"content":"推し"}}],"usage":{"prompt_tokens":3,"completion_tokens":2}}"#;
            let response = if redirect {
                "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/forbidden\r\nContent-Length: 0\r\n\r\n".to_owned()
            } else {
                format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",body.len(),body)
            };
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve("probe.local", address)
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let url = format!("http://probe.local:{}/v1/chat/completions", address.port());
    let response = client
        .post(&url)
        .json(&serde_json::json!({"model":"mock","messages":[]}))
        .send()
        .await
        .unwrap();
    let json: serde_json::Value = response.json().await.unwrap();
    assert_eq!(json["choices"][0]["message"]["content"], "推し");
    assert_eq!(json["usage"]["completion_tokens"], 2);
    assert_eq!(
        client
            .post(&url)
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap()
            .status()
            .as_u16(),
        302
    );
    server.await.unwrap();
}

#[tokio::test]
async fn total_timeout_and_cancellation() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (_socket, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(100))
        .build()
        .unwrap();
    assert!(client
        .get(format!("http://{address}"))
        .send()
        .await
        .unwrap_err()
        .is_timeout());
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (accepted, received) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = [0; 8192];
        assert!(socket.read(&mut request).await.unwrap() > 0);
        accepted.send(()).unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    let request = tokio::spawn(async move {
        reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()
            .get(format!("http://{address}"))
            .send()
            .await
    });
    tokio::time::timeout(Duration::from_secs(2), received)
        .await
        .unwrap()
        .unwrap();
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    // Caller cancellation is observable; it does not prove the provider did not bill.
    server.abort();
    let _ = server.await;
}

#[tokio::test]
async fn sqlx_atomic_rollback() {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE account(id INTEGER PRIMARY KEY, balance INTEGER CHECK(balance>=0))")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO account VALUES(1,10),(2,1)")
        .execute(&pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE account SET balance=balance-5 WHERE id=1")
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(
        sqlx::query("UPDATE account SET balance=balance-5 WHERE id=2")
            .execute(&mut *tx)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let sum: i64 = sqlx::query_scalar("SELECT sum(balance) FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sum, 11);
    // In-memory here: durable process-crash recovery is a separate gate.
    pool.close().await;
}

#[test]
#[cfg(windows)]
fn windows_dummy_credential_crud() {
    use std::collections::HashMap;
    keyring_core::set_default_store(windows_native_keyring_store::Store::new().unwrap());
    let target = format!("Mederium.Phase0.{}", std::process::id());
    let modifiers = HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
    let entry =
        keyring_core::Entry::new_with_modifiers("Mederium.Phase0", "dummy", &modifiers).unwrap();
    struct Cleanup<'a>(&'a keyring_core::Entry);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            let _ = self.0.delete_credential();
        }
    }
    let _cleanup = Cleanup(&entry);
    entry.set_password("PHASE0-NOT-AN-API-KEY-A").unwrap();
    let first = entry.get_password().unwrap();
    assert!(first == "PHASE0-NOT-AN-API-KEY-A");
    entry.set_password("PHASE0-NOT-AN-API-KEY-B").unwrap();
    assert!(entry.get_password().unwrap() == "PHASE0-NOT-AN-API-KEY-B");
    assert_eq!(
        entry.get_attributes().unwrap()["persistence"].to_ascii_lowercase(),
        "local"
    );
    entry.delete_credential().unwrap();
    assert!(entry.get_password().is_err());
}
