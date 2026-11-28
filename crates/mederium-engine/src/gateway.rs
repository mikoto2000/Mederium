use mederium_domain::Error;
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    Decision,
    Utterance,
    Summary,
    ConnectionTest,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub execution_id: String,
    pub purpose: Purpose,
    pub input: String,
    pub max_output: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub text: String,
    pub account_targets: Vec<(String, i64)>,
}
#[allow(async_fn_in_trait)]
pub trait LlmGateway {
    async fn infer(&mut self, request: &Request) -> Result<Response, Error>;
}
#[allow(async_fn_in_trait)]
pub trait ExecutionStore {
    async fn reserve(&self, id: &str, amounts: &[(String, i64)]) -> Result<(), Error>;
    async fn record_send_intent(&self, id: &str) -> Result<(), Error>;
    async fn authorize_dispatch(&self, id: &str) -> Result<(), Error>;
    async fn record_response(&self, id: &str, response: &Response) -> Result<(), Error>;
}

/// The native single actor owns execution and all guard changes across this call.
/// No retry, implicit adapter selection, or same-ID recovery is provided.
pub async fn execute<S: ExecutionStore, G: LlmGateway>(
    store: &S,
    gateway: &mut G,
    request: &Request,
    amounts: &[(String, i64)],
) -> Result<Response, Error> {
    if request.max_output == 0 || request.input.len() > 1024 * 1024 {
        return Err(Error::InvalidInput);
    }
    store.reserve(&request.execution_id, amounts).await?;
    store.record_send_intent(&request.execution_id).await?;
    store.authorize_dispatch(&request.execution_id).await?;
    let response = gateway.infer(request).await?;
    store
        .record_response(&request.execution_id, &response)
        .await?;
    Ok(response)
}

/// Explicit test adapter, never selected as a fallback for a real connection.
#[derive(Default)]
pub struct FakeLlm {
    pub script: VecDeque<Result<Response, Error>>,
    pub requests: Vec<Request>,
}
impl LlmGateway for FakeLlm {
    async fn infer(&mut self, request: &Request) -> Result<Response, Error> {
        self.requests.push(request.clone());
        self.script.pop_front().unwrap_or(Err(Error::InvalidInput))
    }
}
