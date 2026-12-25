//! Read-only DEV observations after committed business operations. Failures
//! become trace loss, never an authorization/accounting result. No text queries.
use super::Event;
use crate::resource_ledger::ResourceLedger;
use mederium_domain::resources::{activity::ActivityKind, energy::Fatigue, recovery::Vigor};
use serde::Serialize;
use sqlx::Row;
use uuid::Uuid;
macro_rules! tags {
    ($name:ident {$($variant:ident),+}) => {
        #[derive(Clone, Copy, Serialize)] pub(crate) enum $name { $($variant),+ }
        impl $name { pub(crate) fn parse(s: &str) -> Option<Self> { match s { $(stringify!($variant) => Some(Self::$variant),)+ _ => None } } }
    };
}
tags!(Purpose {
    Decision,
    Utterance,
    Summary,
    Stamina,
    ConnectionTest
});
tags!(Scope {
    World,
    ConnectionTest
});
tags!(Evidence {
    VerifiedEnvelope,
    ExactTokenizer,
    VerifiedRemoteCount
});
tags!(Communication {
    Response,
    Interrupted
});
tags!(ResultStatus {
    Valid,
    Invalid,
    Missing
});
tags!(UsageStatus {
    Known,
    Unknown,
    Invalid
});
tags!(QuantitySource {
    Reported,
    Tokenizer,
    ConservativeEstimate
});
tags!(Origin {
    Native,
    ProviderStatement,
    VerifiedAdapterRecount
});
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ExecutionStage {
    Reserved,
    Received,
    DecisionRejected,
    WorldSettled,
    EnergySettled,
    ProbeSettled,
    Recovered,
    Corrected,
}
#[derive(Clone, Copy, Serialize)]
pub(crate) enum ActivityTag {
    Normal,
    Rest,
    Maintenance,
}
impl From<ActivityKind> for ActivityTag {
    fn from(v: ActivityKind) -> Self {
        match v {
            ActivityKind::Normal => Self::Normal,
            ActivityKind::Rest => Self::Rest,
            ActivityKind::Maintenance => Self::Maintenance,
        }
    }
}
#[derive(Clone, Copy, Serialize)]
pub(crate) enum FatigueTag {
    Full,
    Ordinary,
    SomewhatTired,
    VeryTired,
}
impl From<Fatigue> for FatigueTag {
    fn from(v: Fatigue) -> Self {
        match v {
            Fatigue::Full => Self::Full,
            Fatigue::Ordinary => Self::Ordinary,
            Fatigue::SomewhatTired => Self::SomewhatTired,
            Fatigue::VeryTired => Self::VeryTired,
        }
    }
}
#[derive(Clone, Copy, Serialize)]
pub(crate) enum VigorTag {
    Calm,
    Moderate,
    Lively,
}
impl From<Vigor> for VigorTag {
    fn from(v: Vigor) -> Self {
        match v {
            Vigor::Calm => Self::Calm,
            Vigor::Moderate => Self::Moderate,
            Vigor::Lively => Self::Lively,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TurnOutcome {
    Spoken,
    Silent,
    Failed,
    Interrupted,
}
impl TurnOutcome {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "spoken" => Some(Self::Spoken),
            "silent" => Some(Self::Silent),
            "failed" => Some(Self::Failed),
            "interrupted" => Some(Self::Interrupted),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum RunReason {
    NormalCycleCompleted,
    ReadinessReconsidered,
    AccountingOrSourceGuard,
    NetworkInvalidated,
    WorldAdmissionInsufficient,
    MemoryOrCapacityBlocked,
    FailedOrInterrupted,
    ExplicitStart,
    ExplicitStop,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExecutionSnapshot {
    execution_id: Uuid,
    #[serde(skip_serializing_if = "Option::is_none")]
    original_decision_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    decision_correction_version: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output_token_limit_reached: Option<crate::resource_response::OutputLimitEvidence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reported_reasoning_output: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elapsed_ms: Option<i64>,
    world_id: Uuid,
    agent_id: Option<Uuid>,
    turn_id: Option<Uuid>,
    period_id: Option<Uuid>,
    stage: ExecutionStage,
    purpose: Purpose,
    scope: Scope,
    bound_evidence: Option<Evidence>,
    input_upper: Option<i64>,
    output_upper: Option<i64>,
    reservation: Option<i64>,
    count_towards_world_budget: Option<bool>,
    world_usage_before: Option<i64>,
    world_cap_before: Option<i64>,
    communication: Option<Communication>,
    result: Option<ResultStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    decision_failure: Option<crate::resource_decision_contract::DecisionFailure>,
    usage: Option<UsageStatus>,
    usage_revision: Option<i64>,
    total: Option<i64>,
    input: Option<i64>,
    output: Option<i64>,
    input_source: Option<QuantitySource>,
    output_source: Option<QuantitySource>,
    origin: Option<Origin>,
    world_held: Option<i64>,
    world_accounted: Option<i64>,
    energy_held: Option<i64>,
    energy_accounted: Option<i64>,
    world_settled_revision: Option<i64>,
    energy_settled_revision: Option<i64>,
    world_overrun: Option<bool>,
    energy_overrun: Option<bool>,
    world_delta: Option<i64>,
    world_released: Option<i64>,
    energy_delta: Option<i64>,
    energy_released: Option<i64>,
    discarded_energy_credit: Option<i64>,
    probe_held: Option<i64>,
    probe_accounted: Option<i64>,
    probe_settled_revision: Option<i64>,
    probe_delta: Option<i64>,
    probe_released: Option<i64>,
    probe_overrun: Option<bool>,
}
fn optional_id(value: Option<String>) -> Option<Option<Uuid>> {
    match value {
        None => Some(None),
        Some(value) => Some(Some(
            Uuid::parse_str(&value).ok().filter(|id| !id.is_nil())?,
        )),
    }
}
impl ResourceLedger {
    pub(crate) async fn trace_execution(&self, id: &str, stage: ExecutionStage) {
        if !self.diagnostics_enabled() {
            return;
        }
        let event = async {
            let r=sqlx::query("SELECT e.id,COALESCE(dc.original_execution_id,retry.original_execution_id,observation.previous_execution_id) AS original_execution_id,
             CASE WHEN dc.original_execution_id IS NOT NULL OR retry.original_execution_id IS NOT NULL
                    OR observation.previous_execution_id IS NOT NULL
               THEN json_extract(e.identity,'$.promptVersion') END AS correction_version,
             dl.basis AS output_limit_basis,dl.sent_limit,
             json_extract(u.evidence,'$.reported.reasoningOutput') AS reported_reasoning_output,
             timing.elapsed_ms,e.world_id,e.agent_id,e.turn_id,e.period_id,e.purpose,e.scope,CASE e.scope WHEN 'World' THEN COALESCE(json_extract(e.identity,'$.countTowardsWorldBudget'),1) END count_towards_world_budget,d.world_usage_before,d.world_cap_before,e.bound_evidence,e.input_upper,e.output_upper,e.reservation_total,c.status AS communication,r.status AS result,df.code AS decision_code,df.field AS decision_field,u.status AS usage,u.revision AS usage_revision,u.total,json_extract(u.evidence,'$.input.tokens') AS input,json_extract(u.evidence,'$.output.tokens') AS output,json_extract(u.evidence,'$.input.source') AS input_source,json_extract(u.evidence,'$.output.source') AS output_source,v.source AS origin,w.held AS world_held,w.accounted AS world_accounted,h.held AS energy_held,h.accounted AS energy_accounted,aw.usage_revision AS world_settled_revision,ae.usage_revision AS energy_settled_revision,aw.overrun AS world_overrun,ae.overrun AS energy_overrun,aw.delta AS world_delta,aw.released AS world_released,ae.delta AS energy_delta,ae.released AS energy_released,ec.discarded_credit AS discarded_energy_credit,p.held AS probe_held,p.accounted AS probe_accounted,ap.usage_revision AS probe_settled_revision,ap.delta AS probe_delta,ap.released AS probe_released,ap.overrun AS probe_overrun FROM resource_executions e LEFT JOIN resource_dispatch_claims d ON d.execution_id=e.id LEFT JOIN resource_communication_facts c ON c.execution_id=e.id LEFT JOIN resource_result_facts r ON r.execution_id=e.id LEFT JOIN resource_decision_failures df ON df.execution_id=e.id LEFT JOIN resource_decision_corrections dc ON dc.execution_id=e.id LEFT JOIN resource_turn_retries retry ON retry.execution_id=e.id AND e.purpose='Decision'
              AND json_extract(e.identity,'$.promptVersion')<>json_extract(
                (SELECT original.identity FROM resource_executions original WHERE original.id=retry.original_execution_id),'$.promptVersion')
              LEFT JOIN observation_generation_retries observation ON observation.execution_id=e.id AND e.purpose='Decision'
              AND json_extract(e.identity,'$.promptVersion')<>json_extract(
                (SELECT prior.identity FROM resource_executions prior WHERE prior.id=observation.previous_execution_id),'$.promptVersion')
              LEFT JOIN resource_decision_output_limits dl ON dl.execution_id=e.id LEFT JOIN resource_generation_timings timing ON timing.execution_id=e.id LEFT JOIN resource_effective_usage u ON u.execution_id=e.id LEFT JOIN resource_usage_revisions x ON x.execution_id=e.id AND x.revision=u.revision LEFT JOIN resource_usage_reviews v ON v.id=x.review_id LEFT JOIN resource_world_account_state w ON w.execution_id=e.id LEFT JOIN resource_energy_account_state h ON h.execution_id=e.id LEFT JOIN resource_account_versions aw ON aw.execution_id=e.id AND aw.account='World' AND aw.usage_revision=u.revision LEFT JOIN resource_account_versions ae ON ae.execution_id=e.id AND ae.account='Energy' AND ae.usage_revision=u.revision LEFT JOIN resource_energy_credits ec ON ec.execution_id=e.id AND ec.usage_revision=u.revision LEFT JOIN resource_probe_holds p ON p.execution_id=e.id LEFT JOIN resource_account_versions ap ON ap.execution_id=e.id AND ap.account='ConnectionTest' AND ap.usage_revision=u.revision WHERE e.id=?").bind(id).fetch_one(&self.pool).await.ok()?;
            macro_rules! tag {($column:literal,$ty:ident)=>{match r.try_get::<Option<String>,_>($column).ok()? {Some(s)=>Some($ty::parse(&s)?),None=>None}};}
            let revision:Option<i64>=r.try_get("usage_revision").ok()?;
            let original_decision_id = optional_id(r.try_get("original_execution_id").ok()?)?;
            Some(Event::Execution {snapshot:Box::new(ExecutionSnapshot {
                original_decision_id,
                decision_correction_version: r.try_get::<Option<String>,_>("correction_version").ok()?
                    .as_deref().and_then(crate::resource_payload::DecisionCorrection::known_version),
                output_token_limit_reached: match r.try_get::<Option<String>,_>("output_limit_basis").ok()? {
                    Some(value) => Some(crate::resource_response::OutputLimitEvidence {
                        basis: crate::resource_response::OutputLimitBasis::parse(&value)?,
                        sent_limit: u32::try_from(r.try_get::<i64,_>("sent_limit").ok()?).ok()?,
                    }),
                    None => None,
                },
                reported_reasoning_output: r.try_get("reported_reasoning_output").ok()?,
                elapsed_ms: r.try_get("elapsed_ms").ok()?,
                execution_id:Uuid::parse_str(r.try_get("id").ok()?).ok()?,world_id:Uuid::parse_str(r.try_get("world_id").ok()?).ok()?,
                agent_id:optional_id(r.try_get("agent_id").ok()?)?,turn_id:optional_id(r.try_get("turn_id").ok()?)?,period_id:optional_id(r.try_get("period_id").ok()?)?,
                stage,purpose:Purpose::parse(r.try_get("purpose").ok()?)?,scope:Scope::parse(r.try_get("scope").ok()?)?,bound_evidence:tag!("bound_evidence",Evidence),
                input_upper:r.try_get("input_upper").ok()?,output_upper:r.try_get("output_upper").ok()?,reservation:r.try_get("reservation_total").ok()?,count_towards_world_budget:r.try_get("count_towards_world_budget").ok()?,world_usage_before:r.try_get("world_usage_before").ok()?,world_cap_before:r.try_get("world_cap_before").ok()?,
                communication:tag!("communication",Communication),result:tag!("result",ResultStatus),usage:tag!("usage",UsageStatus),usage_revision:revision,total:r.try_get("total").ok()?,input:r.try_get("input").ok()?,output:r.try_get("output").ok()?,input_source:tag!("input_source",QuantitySource),output_source:tag!("output_source",QuantitySource),
                decision_failure:crate::resource_decision_contract::DecisionFailure::stored(r.try_get("decision_code").ok()?,r.try_get("decision_field").ok()?),
                origin:if revision==Some(1) {Some(Origin::Native)} else {tag!("origin",Origin)},
                world_held:r.try_get("world_held").ok()?,world_accounted:r.try_get("world_accounted").ok()?,energy_held:r.try_get("energy_held").ok()?,energy_accounted:r.try_get("energy_accounted").ok()?,world_settled_revision:r.try_get("world_settled_revision").ok()?,energy_settled_revision:r.try_get("energy_settled_revision").ok()?,world_overrun:r.try_get("world_overrun").ok()?,energy_overrun:r.try_get("energy_overrun").ok()?,
                world_delta:r.try_get("world_delta").ok()?,world_released:r.try_get("world_released").ok()?,energy_delta:r.try_get("energy_delta").ok()?,energy_released:r.try_get("energy_released").ok()?,discarded_energy_credit:r.try_get("discarded_energy_credit").ok()?,probe_held:r.try_get("probe_held").ok()?,probe_accounted:r.try_get("probe_accounted").ok()?,probe_settled_revision:r.try_get("probe_settled_revision").ok()?,probe_delta:r.try_get("probe_delta").ok()?,probe_released:r.try_get("probe_released").ok()?,probe_overrun:r.try_get("probe_overrun").ok()?,
            })})
        }.await;
        self.trace(|| event);
    }
    pub(crate) async fn trace_turn_end(
        &self,
        id: &str,
        number: i64,
        outcome: &str,
        residents: &[&str],
    ) {
        if !self.diagnostics_enabled() {
            return;
        }
        let turn_id = Uuid::parse_str(id).ok();
        self.trace(|| {
            Some(Event::TurnEnd {
                turn_id: turn_id?,
                number,
                outcome: TurnOutcome::parse(outcome)?,
            })
        });
        let rows=sqlx::query("SELECT agent_id,before_raw,after_raw,held,own_requested,own_applied,other_requested,other_applied FROM turn_recovery_receipts WHERE turn_id=? ORDER BY agent_id").bind(id).fetch_all(&self.pool).await;
        match rows {
            Ok(rows) => {
                for r in rows {
                    self.trace(|| {
                        Some(Event::Recovery {
                            turn_id: turn_id?,
                            agent_id: Uuid::parse_str(r.try_get("agent_id").ok()?).ok()?,
                            raw_before: r.try_get("before_raw").ok()?,
                            raw_after: r.try_get("after_raw").ok()?,
                            held: r.try_get("held").ok()?,
                            own_requested: r.try_get("own_requested").ok()?,
                            own_applied: r.try_get("own_applied").ok()?,
                            other_requested: r.try_get("other_requested").ok()?,
                            other_applied: r.try_get("other_applied").ok()?,
                        })
                    });
                }
            }
            Err(_) => self.trace(|| None),
        }
        let Ok(ids) = serde_json::to_string(residents) else {
            self.trace(|| None);
            return;
        };
        let rows=sqlx::query("SELECT e.agent_id,e.raw,e.held,COALESCE(k.kind,'NORMAL') AS kind FROM resident_energy e LEFT JOIN current_activity_kinds k USING(agent_id) WHERE e.agent_id IN (SELECT value FROM json_each(?)) ORDER BY e.agent_id").bind(ids).fetch_all(&self.pool).await;
        match rows {
            Ok(rows) => {
                for r in rows {
                    self.trace(|| {
                        Some(Event::ResidentEnd {
                            turn_id: turn_id?,
                            agent_id: Uuid::parse_str(r.try_get("agent_id").ok()?).ok()?,
                            raw: r.try_get("raw").ok()?,
                            held: r.try_get("held").ok()?,
                            activity_kind: ActivityKind::parse(r.try_get("kind").ok()?)
                                .ok()?
                                .into(),
                        })
                    });
                }
            }
            Err(_) => self.trace(|| None),
        }
    }
    pub(crate) async fn trace_care(&self, command: &str) {
        if !self.diagnostics_enabled() {
            return;
        }
        let rows=sqlx::query("SELECT t.agent_id,t.eligible,r.before_raw,r.after_raw,r.held,r.requested,r.applied FROM care_targets t LEFT JOIN care_energy_receipts r USING(command_id,agent_id) WHERE t.command_id=? ORDER BY t.agent_id").bind(command).fetch_all(&self.pool).await;
        match rows {
            Ok(rows) => {
                for r in rows {
                    self.trace(|| {
                        Some(Event::UserCare {
                            command_id: Uuid::parse_str(command).ok()?,
                            agent_id: Uuid::parse_str(r.try_get("agent_id").ok()?).ok()?,
                            eligible: r.try_get("eligible").ok()?,
                            raw_before: r.try_get("before_raw").ok()?,
                            raw_after: r.try_get("after_raw").ok()?,
                            held: r.try_get("held").ok()?,
                            requested: r.try_get("requested").ok()?,
                            applied: r.try_get("applied").ok()?,
                        })
                    });
                }
            }
            Err(_) => self.trace(|| None),
        }
    }
}
