//! Explicit local fixture adapter: never a fallback for a real connection.
use super::Driver;
use mederium_domain::Error;
use mederium_engine::gateway::{LlmGateway, Purpose, Request, Response};
use std::{sync::Arc, time::Duration};

pub struct DemoGateway {
    driver: Arc<Driver>,
    delay: Duration,
    calls: u64,
}
impl DemoGateway {
    pub fn new(driver: Arc<Driver>) -> Self {
        Self {
            driver,
            delay: Duration::from_secs(5),
            calls: 0,
        }
    }
    #[cfg(test)]
    pub(super) fn immediate(driver: Arc<Driver>) -> Self {
        Self {
            driver,
            delay: Duration::ZERO,
            calls: 0,
        }
    }
}
impl LlmGateway for DemoGateway {
    async fn infer(&mut self, request: &Request) -> Result<Response, Error> {
        if !matches!(
            request.purpose,
            Purpose::Decision | Purpose::Utterance | Purpose::Summary
        ) {
            return Err(Error::GateClosed);
        }
        let mut power = self.driver.power.subscribe();
        if !self.driver.authorized() {
            return Err(Error::GateClosed);
        }
        let accounts: Vec<(String, i64)> = {
            let state = self.driver.state.lock().await;
            sqlx::query_as("SELECT r.account_id,r.reserved_amount FROM reservations r JOIN executions e ON e.id=r.execution_id WHERE r.execution_id=? AND e.transport_status='SendIntentRecorded'")
                .bind(&request.execution_id).fetch_all(&state.store.pool).await.map_err(|_|Error::Storage)?
        };
        if accounts.is_empty()
            || accounts
                .iter()
                .any(|(id, amount)| !id.starts_with("mock:") || *amount != 1)
            || !self.driver.authorized()
        {
            return Err(Error::GateClosed);
        }
        tokio::select! {
            biased;
            _=power.changed()=>return Err(Error::GateClosed),
            _=tokio::time::sleep(self.delay)=>{},
        }
        if power.has_changed().unwrap_or(true) {
            return Err(Error::GateClosed);
        }
        self.calls = self.calls.checked_add(1).ok_or(Error::Overflow)?;
        let text = match request.purpose {
            Purpose::Decision => {
                let wants = !self.calls.is_multiple_of(4);
                serde_json::json!({"currentActivity":"周囲を眺めている","wantsToSpeak":wants,"speakingDesire":if wants {60} else {0},"reason":if wants {"少し話してみたい"} else {"静かに聞いていたい"}}).to_string()
            }
            Purpose::Utterance => [
                "この場所、なんだか落ち着くね。",
                "のんびり眺めているだけでも、いいね。",
                "木漏れ日って、見ていて飽きないな。",
            ][self.calls as usize % 3]
                .into(),
            Purpose::Summary => "私はこの庭で穏やかに過ごした。"
                .chars()
                .take(request.max_output as usize)
                .collect(),
            _ => return Err(Error::GateClosed),
        };
        Ok(Response {
            text,
            account_targets: accounts.into_iter().map(|(id, _)| (id, 1)).collect(),
        })
    }
}
