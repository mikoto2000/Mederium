//! Bounded metadata, never capability/price evidence and never inference.
use mederium_domain::Error;
use serde::Serialize;
#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredModel {
    pub id: String,
    pub context_limit: Option<u32>,
    pub max_output: Option<u32>,
}
pub(crate) fn parse(body: &[u8]) -> Result<Vec<DiscoveredModel>, Error> {
    if body.len() > 2 * 1024 * 1024 {
        return Err(Error::InvalidInput);
    }
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| Error::InvalidInput)?;
    let rows = value
        .get("data")
        .and_then(|v| v.as_array())
        .ok_or(Error::InvalidInput)?;
    if rows.len() > 4096 {
        return Err(Error::InvalidInput);
    }
    let number = |v: Option<&serde_json::Value>| {
        v.and_then(|v| v.as_u64())
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
    };
    let mut models = std::collections::BTreeMap::new();
    for row in rows {
        let id = row
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or(Error::InvalidInput)?;
        if id.is_empty() || id.len() > 200 || id.trim() != id || id.chars().any(char::is_control) {
            return Err(Error::InvalidInput);
        }
        let context = number(row.get("max_model_len"))
            .or_else(|| number(row.get("context_length")))
            .or_else(|| number(row.get("context_window")))
            .or_else(|| number(row.pointer("/meta/n_ctx")));
        let output = number(row.get("max_output_tokens"))
            .or_else(|| number(row.get("max_completion_tokens")))
            .or_else(|| number(row.pointer("/top_provider/max_completion_tokens")));
        let output = output.filter(|n| context.is_none_or(|ctx| *n < ctx));
        let item = DiscoveredModel {
            id: id.into(),
            context_limit: context,
            max_output: output,
        };
        if let Some(previous) = models.insert(id.to_owned(), item) {
            if previous != *models.get(id).ok_or(Error::InvalidInput)? {
                return Err(Error::InvalidInput);
            }
        }
    }
    Ok(models.into_values().collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_models_supply_ids_and_only_explicit_limits() {
        let result=parse(br#"{"data":[{"id":"vllm","max_model_len":8192},{"id":"router","context_length":16384,"top_provider":{"max_completion_tokens":4096}},{"id":"openai-id-only"}]}"#).unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(
            result.iter().find(|m| m.id == "router").unwrap().max_output,
            Some(4096)
        );
        assert_eq!(
            result
                .iter()
                .find(|m| m.id == "vllm")
                .unwrap()
                .context_limit,
            Some(8192)
        );
        assert_eq!(
            result.iter().find(|m| m.id == "vllm").unwrap().max_output,
            None
        );
        assert_eq!(
            result
                .iter()
                .find(|m| m.id == "openai-id-only")
                .unwrap()
                .context_limit,
            None
        );
    }
    #[test]
    fn invalid_duplicate_ids_and_oversized_metadata_are_rejected() {
        assert!(parse(br#"{"data":[{"id":"same"},{"id":"same","context_length":8192}]}"#).is_err());
        assert!(parse(br#"{"data":[{"id":"bad\nname"}]}"#).is_err());
        assert!(parse(&vec![b' '; 2 * 1024 * 1024 + 1]).is_err());
    }
}
