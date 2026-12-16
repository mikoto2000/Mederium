//! Deterministic in-process Responses fixture for the experiment-only gateway.
use crate::{
    network_observation::{AddressResolver, NetworkSource, ObservationFailure, ObservedNetwork},
    resource_gateway::ResourceGateway,
    transport::{ModelEndpoint, RawWire, TransportFailure, TransportLimits},
};
use mederium_domain::{budget::ClockReading, Error};
use serde_json::{json, Value};
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

pub(crate) struct OfflineNetwork;

impl AddressResolver for OfflineNetwork {
    async fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>, ObservationFailure> {
        if !host.ends_with(".invalid") || port != 443 {
            return Ok(Vec::new());
        }
        Ok(vec![SocketAddr::from((Ipv4Addr::LOCALHOST, port))])
    }
}

impl NetworkSource for OfflineNetwork {
    async fn epoch(&self) -> Result<String, ObservationFailure> {
        Ok("experiment-offline-v1".into())
    }

    async fn observe(
        &self,
        _: &[SocketAddr],
        interface: Option<u32>,
    ) -> Result<ObservedNetwork, ObservationFailure> {
        Ok(ObservedNetwork {
            identity: self.epoch().await?,
            epoch: self.epoch().await?,
            interface: Some(interface.unwrap_or(1)),
            prefixes: Vec::new(),
        })
    }
}

struct FixtureWire;

impl RawWire for FixtureWire {
    fn respond(
        &self,
        endpoint: ModelEndpoint,
        body: &[u8],
    ) -> Result<(u16, Vec<u8>), TransportFailure> {
        let request: Value =
            serde_json::from_slice(body).map_err(|_| TransportFailure::InvalidConfiguration)?;
        let own: Value = request["input"][1]["content"]
            .as_str()
            .and_then(|text| serde_json::from_str(text).ok())
            .ok_or(TransportFailure::InvalidConfiguration)?;
        let value = match endpoint {
            ModelEndpoint::ResponseInputTokens => {
                json!({"object":"response.input_tokens","input_tokens":37})
            }
            ModelEndpoint::Responses => {
                let system = request["input"][0]["content"].as_str();
                let ratings;
                let text = if system == Some(crate::memory::h1::SYSTEM) {
                    let candidates = own
                        .as_array()
                        .filter(|rows| !rows.is_empty())
                        .ok_or(TransportFailure::InvalidConfiguration)?;
                    let items = candidates
                        .iter()
                        .map(|row| {
                            let id = row["id"].as_str()?;
                            row["text"].as_str()?;
                            // Equal scores keep the fixture independent of H1 selection.
                            Some(json!({"id":id,"importance":3}))
                        })
                        .collect::<Option<Vec<_>>>()
                        .ok_or(TransportFailure::InvalidConfiguration)?;
                    ratings = json!({"items":items}).to_string();
                    ratings.as_str()
                } else if system == Some(crate::memory_trait_contract::SYSTEM) {
                    r#"{"shortTermMemory":{"level":1,"basis":"supported"},"longTermMemory":{"level":1,"basis":"supported"}}"#
                } else if own["ownDecision"].is_object() {
                    "庭の風が心地いいね。"
                } else if own
                    .as_object()
                    .is_some_and(|fields| fields.len() == 1 && fields.contains_key("soul"))
                {
                    r#"{"staminaLevel":3,"reason":"固定の試験応答"}"#
                } else if own.get("ownMemorySource").is_some() {
                    "庭で静かに過ごした。"
                } else if own.get("name").is_some() {
                    // Keep the synthetic experiences large enough that a normal
                    // H1 batch's full ratings fit the unchanged 512-output cap.
                    r#"{"wantsToSpeak":false,"speakingDesire":0,"reason":"風の中で花の向きが少しずつ変わる。今日は庭の様子をよく見て、あとで仲間とその変化について話してみたい。垣根のそばには昨日まで見えなかった小さなつぼみがあり、石畳のすきまには朝露が残っている。鳥が水場に降りてくるまで、木陰で庭の音を聞きながら静かに待っていよう。風が止むと葉の裏まで見え、奥にある鉢だけがまだ湿っていることに気づいた。夕方に戻ったら、日が当たっていた場所と比べてみたい。","currentActivity":null,"activityKind":null}"#
                } else {
                    return Err(TransportFailure::InvalidConfiguration);
                };
                json!({"status":"completed","service_tier":"default",
                    "output":[{"type":"message","role":"assistant","status":"completed",
                               "content":[{"type":"output_text","text":text}]}],
                    "usage":{"input_tokens":37,"input_tokens_details":{"cached_tokens":0,"cache_write_tokens":0},
                             "output_tokens":3,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":40}})
            }
            _ => return Err(TransportFailure::GateClosed),
        };
        let value = {
            let mut value = value;
            if endpoint == ModelEndpoint::Responses && own.get("name").is_some() {
                match request["model"].as_str() {
                    Some("offline-public-fixture") if own["ownDecision"].is_null() => {
                        value["output"][0]["content"][0]["text"] = json!(
                            r#"{"wantsToSpeak":true,"speakingDesire":80,"reason":"庭の奥で花が開き始めた。昨日と違う葉の色や風の音について、仲間が気づいたことを聞いてみたい。","currentActivity":"庭の風を感じている","activityKind":"NORMAL"}"#
                        );
                    }
                    Some("offline-known-failure") => {
                        value["output"][0]["content"][0]["text"] = json!("{");
                    }
                    Some("offline-unknown-failure") => {
                        value.as_object_mut().unwrap().remove("usage");
                        value.as_object_mut().unwrap().remove("output");
                    }
                    _ => {}
                }
            }
            value
        };
        let response =
            serde_json::to_vec(&value).map_err(|_| TransportFailure::InvalidConfiguration)?;
        Ok((200, response))
    }
}

pub(crate) fn gateway<'a, C: Fn() -> Result<ClockReading, Error>>(
    store: &'a crate::generation2::Generation2Store,
    time: &'a C,
) -> ResourceGateway<'a, OfflineNetwork, OfflineNetwork, C> {
    let mut gateway = ResourceGateway::new(
        store,
        &OfflineNetwork,
        &OfflineNetwork,
        time,
        TransportLimits {
            connect: Duration::from_secs(1),
            body_idle: Duration::from_secs(1),
            total: Duration::from_secs(2),
            max_body: 1024 * 1024,
        },
    );
    gateway.test_wire = Some(Arc::new(FixtureWire));
    gateway
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_rates_the_exact_frozen_h1_candidates() {
        let request = json!({
            "input": [
                {"role":"system","content":crate::memory::h1::SYSTEM},
                {"role":"user","content":json!([
                    {"id":"E101","text":"一つ目"},
                    {"id":"E105","text":"二つ目"},
                ]).to_string()},
            ],
        });
        let input = serde_json::to_vec(&request).unwrap();
        let (_, count) = FixtureWire
            .respond(ModelEndpoint::ResponseInputTokens, &input)
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&count).unwrap()["input_tokens"],
            37
        );
        let (_, response) = FixtureWire
            .respond(ModelEndpoint::Responses, &input)
            .unwrap();
        let response: Value = serde_json::from_slice(&response).unwrap();
        let text = response["output"][0]["content"][0]["text"]
            .as_str()
            .unwrap();
        let body: Value = serde_json::from_str(text).unwrap();
        let items = body["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        for (item, id) in items.iter().zip(["E101", "E105"]) {
            assert_eq!(item["id"], id);
            assert!((1..=5).contains(&item["importance"].as_u64().unwrap()));
        }
    }
}
