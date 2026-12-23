//! The scoped Native counterpart of scripts/evaluation/fork.py.
use super::{
    storage_binding,
    storage_root::{Scope, ScopedJournal},
    Restore,
};
use mederium_domain::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Connection;
use std::path::Path;
use uuid::Uuid;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Lineage {
    pub(super) source_trial_id: Uuid,
    pub(super) checkpoint: Receipt,
    pub(super) phase: usize,
    pub(super) source_definition_digest: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Receipt {
    kind: String,
    pub(super) artifact_id: Uuid,
    pub(super) digest: String,
    event_watermark: i64,
    journal_watermark: u64,
    completed_turns: i64,
}

pub(super) struct ScopedFork<'a> {
    pub(super) scope: &'a Scope,
    pub(super) lineage: &'a Lineage,
    pub(super) child_plan: &'a Value,
}

impl Lineage {
    pub(super) fn admits(&self, params: &Restore) -> bool {
        self.source_trial_id == params.source_trial_id
            && self.checkpoint.kind == "checkpoint"
            && self.checkpoint.artifact_id == params.checkpoint_id
            && params.manifest_digest.as_deref() == Some(self.checkpoint.digest.as_str())
            && super::storage_root::valid_digest(&self.checkpoint.digest)
            && super::storage_root::valid_digest(&self.source_definition_digest)
            && self.phase > 0
    }
}

impl ScopedFork<'_> {
    pub(super) async fn verify_journal(&self, source: &mut ScopedJournal) -> Result<(), Error> {
        let lineage = self.lineage;
        let receipt = &lineage.checkpoint;
        let index = lineage.phase.checked_sub(1).ok_or(Error::GateClosed)?;
        if source.plan_digest != lineage.source_definition_digest
            || source.plan["phases"].get(index).ok_or(Error::GateClosed)?["target"]
                != receipt.completed_turns
        {
            return Err(Error::GateClosed);
        }
        verify_plans(&source.plan, self.child_plan, index)?;
        let snapshot = &source.snapshot;
        let recorded = serde_json::to_value(receipt).map_err(|_| Error::GateClosed)?;
        let label = format!("{index}:checkpoint");
        if !matches!(
            snapshot["state"].as_str(),
            Some("Paused" | "Stopped" | "Completed")
        ) || source.command.is_some()
            || !snapshot["completedPhases"]
                .as_array()
                .is_some_and(|phases| phases.contains(&json!(index)))
            || snapshot["progress"]
                .as_i64()
                .is_none_or(|progress| progress < receipt.completed_turns)
            || snapshot["artifacts"][index.to_string()]["checkpoint"] != recorded
        {
            return Err(Error::GateClosed);
        }
        let pending: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM operations WHERE status IN ('pending','accepted'))",
        )
        .fetch_one(&mut source.db)
        .await
        .map_err(|_| Error::GateClosed)?;
        let (id, request, digest, status, response): (String, Vec<u8>, String, String, Vec<u8>) =
            sqlx::query_as(
                "SELECT id,request,digest,status,response FROM operations WHERE label=?",
            )
            .bind(label)
            .fetch_one(&mut source.db)
            .await
            .map_err(|_| Error::GateClosed)?;
        let expected = json!({
            "protocolVersion": 1, "trialId": lineage.source_trial_id, "operationId": receipt.artifact_id,
            "method": "checkpoint", "params": {"completedTurns": receipt.completed_turns},
            "expectedRevision": receipt.journal_watermark,
        });
        let response: Value = serde_json::from_slice(&response).map_err(|_| Error::GateClosed)?;
        if pending
            || status != "completed"
            || id != receipt.artifact_id.to_string()
            || request != serde_json::to_vec(&expected).map_err(|_| Error::GateClosed)?
            || format!("{:x}", Sha256::digest(&request)) != digest
            || response["operationId"] != id
            || response["status"] != "completed"
            || response["stateRevision"] != receipt.journal_watermark
            || response["result"] != recorded
        {
            return Err(Error::GateClosed);
        }
        Ok(())
    }

    pub(super) async fn verify_snapshot(&self, pool: &sqlx::SqlitePool) -> Result<(), Error> {
        super::require_offline_trial(pool).await?;
        let initial_trial: String = sqlx::query_scalar(
            "SELECT json_extract(receipt,'$.trialId') FROM experiment_initialization
             WHERE singleton=1 AND complete=1",
        )
        .fetch_one(pool)
        .await
        .map_err(|_| Error::GateClosed)?;
        if initial_trial != self.lineage.source_trial_id.to_string() {
            return Err(Error::GateClosed);
        }
        Ok(())
    }

    pub(super) async fn verify_origin(
        &self,
        origin: &Path,
        published: Value,
        initialization_digest: &str,
    ) -> Result<(), Error> {
        let receipt = &self.lineage.checkpoint;
        let recorded = serde_json::to_value(receipt).map_err(|_| Error::GateClosed)?;
        if published != recorded {
            return Err(Error::GateClosed);
        }
        let mut db = storage_binding::immutable(origin).await?;
        let (revision, turns, saved): (i64, i64, String) = sqlx::query_as(
            "SELECT revision,completed_turns,receipt FROM experiment_checkpoints WHERE operation_id=?",
        )
        .bind(receipt.artifact_id.to_string())
        .fetch_one(&mut db)
        .await
        .map_err(|_| Error::GateClosed)?;
        let (initialization, identity): (String, String) = sqlx::query_as(
            "SELECT digest,receipt FROM experiment_initialization WHERE singleton=1 AND complete=1",
        )
        .fetch_one(&mut db)
        .await
        .map_err(|_| Error::GateClosed)?;
        db.close().await.map_err(|_| Error::Storage)?;
        let saved: Value = serde_json::from_str(&saved).map_err(|_| Error::GateClosed)?;
        let identity: Value = serde_json::from_str(&identity).map_err(|_| Error::GateClosed)?;
        if u64::try_from(revision).ok() != Some(receipt.journal_watermark)
            || turns != receipt.completed_turns
            || saved != recorded
            || initialization != initialization_digest
            || identity["trialId"] != self.lineage.source_trial_id.to_string()
        {
            return Err(Error::GateClosed);
        }
        Ok(())
    }
}

fn phases(plan: &Value) -> Result<&Vec<Value>, Error> {
    let phases = plan["phases"].as_array().ok_or(Error::GateClosed)?;
    if plan["mode"] != "fake"
        || plan["setup"].get("baselineEvidence").is_some()
        || phases
            .iter()
            .any(|phase| phase["options"].get("capture").is_some())
    {
        return Err(Error::GateClosed);
    }
    Ok(phases)
}

fn comparable(plan: &Value) -> Result<Value, Error> {
    let mut plan = plan.clone();
    for phase in plan["phases"].as_array_mut().ok_or(Error::GateClosed)? {
        let mut resource = false;
        if let Some(options) = phase.get_mut("options") {
            let options = options.as_object_mut().ok_or(Error::GateClosed)?;
            resource = options
                .remove("fakeGrant")
                .is_some_and(|grant| grant.get("resource").is_some());
        }
        if resource {
            if let Some(change) = phase.get_mut("change") {
                change
                    .as_object_mut()
                    .ok_or(Error::GateClosed)?
                    .remove("approvalRef");
            }
        }
    }
    Ok(plan)
}

fn verify_plans(parent: &Value, child: &Value, index: usize) -> Result<(), Error> {
    let parent_phases = phases(parent)?;
    let child_phases = phases(child)?;
    if parent_phases.len() != child_phases.len()
        || index >= parent_phases.len()
        || comparable(parent)? != comparable(child)?
    {
        return Err(Error::GateClosed);
    }
    let get_grants = |phases: &[Value]| -> Vec<Option<Value>> {
        phases
            .iter()
            .map(|phase| phase["options"].get("fakeGrant").cloned())
            .collect()
    };
    let old = get_grants(parent_phases);
    let new = get_grants(child_phases);
    if old[..=index] != new[..=index] {
        return Err(Error::GateClosed);
    }
    for (prior, replacement) in old[index + 1..].iter().zip(&new[index + 1..]) {
        let (prior, replacement) = match (prior, replacement) {
            (None, None) => continue,
            (Some(prior), Some(replacement)) => (prior, replacement),
            _ => return Err(Error::GateClosed),
        };
        if old
            .iter()
            .flatten()
            .any(|grant| grant["id"] == replacement["id"])
        {
            return Err(Error::GateClosed);
        }
        let normalize_resource = |grant: &Value| {
            grant
                .get("resource")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        let mut original = normalize_resource(prior);
        let mut renewed = normalize_resource(replacement);
        let original_lease = original.remove("lease");
        let renewed_lease = renewed.remove("lease");
        if original != renewed
            || original_lease.is_some() != renewed_lease.is_some()
            || renewed_lease.is_some_and(|lease| {
                old.iter()
                    .flatten()
                    .any(|grant| grant["resource"]["lease"] == lease)
            })
        {
            return Err(Error::GateClosed);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_compatible_plans_and_renewed_later_grants() {
        let first = json!({"id":"first", "resource":{"mode":"monitored-shared", "lease":"a"}});
        let later = json!({"id":"old-next", "resource":{"mode":"monitored-shared", "lease":"b"}});
        let parent = json!({"mode":"fake","setup":{}, "phases":[
            {"target":1, "options":{"fakeGrant":first}},
            {"target":2, "options":{"fakeGrant":later}, "change":{"approvalRef":"old-next","profileId":"p"}}
        ]});
        let mut child = parent.clone();
        child["phases"][1]["options"]["fakeGrant"]["id"] = json!("new-next");
        child["phases"][1]["options"]["fakeGrant"]["resource"]["lease"] = json!("c");
        child["phases"][1]["change"]["approvalRef"] = json!("new-next");
        assert_eq!(verify_plans(&parent, &child, 0), Ok(()));

        for (pointer, value) in [
            ("/phases/0/options/fakeGrant/id", json!("other-first")),
            ("/phases/1/options/fakeGrant/id", json!("first")),
            ("/phases/1/options/fakeGrant/resource/lease", json!("a")),
            (
                "/phases/1/options/fakeGrant/resource/mode",
                json!("exclusive"),
            ),
            ("/phases/1/change/profileId", json!("q")),
            ("/phases/1/target", json!(3)),
        ] {
            let mut changed = child.clone();
            *changed.pointer_mut(pointer).unwrap() = value;
            assert_eq!(
                verify_plans(&parent, &changed, 0),
                Err(Error::GateClosed),
                "{pointer}"
            );
        }
        assert_eq!(verify_plans(&parent, &child, 1), Err(Error::GateClosed));
    }
}
