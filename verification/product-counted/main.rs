//! Finite generation-2 Alpha plan validation only. This executable cannot send.
use serde::Deserialize;
use std::{io::Read, path::PathBuf};
#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AlphaPlan {
    schema_version: u8,
    plan_only: bool,
    operator: String,
    endpoint: String,
    model: String,
    personalities: u8,
    turns: u16,
    max_metadata_requests: u16,
    max_generations: u16,
    max_output_tokens: u32,
    max_world_tokens: String,
    max_money_nano_usd: String,
    starts_at_ms: i64,
    expires_at_ms: i64,
    stop_on_unknown: bool,
    automatic_retry: bool,
}
fn positive(value: &str) -> bool {
    value
        .parse::<i64>()
        .is_ok_and(|n| n > 0 && value == n.to_string())
}
impl AlphaPlan {
    fn validate(&self, now: i64) -> Result<(), &'static str> {
        if self.schema_version != 2
            || !self.plan_only
            || self.operator.trim().is_empty()
            || self.operator.chars().count() > 100
            || self.operator.chars().any(char::is_control)
            || self.endpoint != "https://api.openai.com/v1"
            || self.model.trim().is_empty()
            || self.model.len() > 500
            || self.model.chars().any(char::is_control)
            || !(1..=3).contains(&self.personalities)
            || !(1..=10).contains(&self.turns)
            || !(1..=128).contains(&self.max_metadata_requests)
            || !(1..=64).contains(&self.max_generations)
            || self.max_output_tokens == 0
            || self.max_output_tokens > 1024
            || !positive(&self.max_world_tokens)
            || !positive(&self.max_money_nano_usd)
            || self.starts_at_ms > now
            || self.expires_at_ms <= now
            || self
                .expires_at_ms
                .checked_sub(self.starts_at_ms)
                .is_none_or(|n| !(1..=1_800_000).contains(&n))
            || !self.stop_on_unknown
            || self.automatic_retry
        {
            return Err("Invalid finite plan; execution is never authorized here");
        }
        Ok(())
    }
}
fn read_plan(args: &[String]) -> Result<AlphaPlan, &'static str> {
    if args.len() != 2 || args[0] != "--validate-plan" {
        return Err("Only --validate-plan ABSOLUTE_FILE is supported; legacy trials are retired");
    }
    let path = PathBuf::from(&args[1]);
    if !path.is_absolute() {
        return Err("An absolute plan path is required");
    }
    let file = std::fs::File::open(path).map_err(|_| "Plan unavailable")?;
    let mut bytes = Vec::new();
    file.take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|_| "Plan unreadable")?;
    if bytes.len() > 16_384 {
        return Err("Plan too large");
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| "Invalid plan; keys and unknown fields are forbidden")
}
fn run() -> Result<(), &'static str> {
    let plan = read_plan(&std::env::args().skip(1).collect::<Vec<_>>())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "Clock unavailable")?;
    plan.validate(i64::try_from(now.as_millis()).map_err(|_| "Clock overflow")?)?;
    println!("Finite generation-2 plan validated. No network, key access or inference was performed. Separate explicit approval and model verification are required before a future trial.");
    Ok(())
}
fn main() {
    if run().is_err() {
        eprintln!("Finite plan validation failed; no manifest or raw error is logged.");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> AlphaPlan {
        AlphaPlan {
            schema_version: 2,
            plan_only: true,
            operator: "fixture operator".into(),
            endpoint: "https://api.openai.com/v1".into(),
            model: "fixture-2026-01-01".into(),
            personalities: 1,
            turns: 2,
            max_metadata_requests: 8,
            max_generations: 6,
            max_output_tokens: 128,
            max_world_tokens: "9007199254740993".into(),
            max_money_nano_usd: "2000000".into(),
            starts_at_ms: 1000,
            expires_at_ms: 1_801_000,
            stop_on_unknown: true,
            automatic_retry: false,
        }
    }
    #[test]
    fn finite_plan_requires_both_exact_positive_caps_and_unknown_stop() {
        let mut p = plan();
        p.validate(1000).unwrap();
        p.max_world_tokens = "09007199254740993".into();
        assert!(p.validate(1000).is_err());
        p = plan();
        p.max_money_nano_usd = "0".into();
        assert!(p.validate(1000).is_err());
        p = plan();
        p.stop_on_unknown = false;
        assert!(p.validate(1000).is_err());
        p = plan();
        p.automatic_retry = true;
        assert!(p.validate(1000).is_err());
    }
    #[test]
    fn expired_unbounded_or_executable_plans_never_authorize_a_trial() {
        let mut p = plan();
        assert!(p.validate(1_801_000).is_err());
        assert!(p.validate(999).is_err());
        p.expires_at_ms += 1;
        assert!(p.validate(1000).is_err());
        p = plan();
        p.plan_only = false;
        assert!(p.validate(1000).is_err());
        p = plan();
        p.endpoint = "https://other.invalid/v1".into();
        assert!(p.validate(1000).is_err());
        p = plan();
        p.max_generations = 0;
        assert!(p.validate(1000).is_err());
    }
    #[test]
    fn legacy_trial_args_and_secret_fields_are_rejected_without_execution() {
        assert!(read_plan(&["--authorized-trial".into(), "missing".into()]).is_err());
        let mut value = serde_json::to_value(plan()).unwrap();
        value["apiKey"] = serde_json::json!("DUMMY-NOT-A-KEY");
        assert!(serde_json::from_value::<AlphaPlan>(value).is_err());
    }
}
