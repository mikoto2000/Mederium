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
    WorldSettled,
    EnergySettled,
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
    ReadinessChanged,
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
    world_id: Uuid,
    agent_id: Option<Uuid>,
    turn_id: Option<Uuid>,
    period_id: Option<Uuid>,
    stage: ExecutionStage,
    purpose: Purpose,
    scope: Scope,
    bound_evidence: Evidence,
    input_upper: i64,
    output_upper: i64,
    reservation: i64,
    communication: Option<Communication>,
    result: Option<ResultStatus>,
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
}
fn optional_id(s: Option<String>) -> Option<Option<Uuid>> {
    s.map(|s| Uuid::parse_str(&s).ok().filter(|v| !v.is_nil()))
        .transpose_option()
}
trait TransposeOption<T> {
    fn transpose_option(self) -> Option<Option<T>>;
}
impl<T> TransposeOption<T> for Option<Option<T>> {
    fn transpose_option(self) -> Option<Option<T>> {
        match self {
            None => Some(None),
            Some(Some(v)) => Some(Some(v)),
            Some(None) => None,
        }
    }
}
impl ResourceLedger {
    pub(crate) async fn trace_execution(&self, id: &str, stage: ExecutionStage) {
        if !self.diagnostics_enabled() {
            return;
        }
        let event = async {
            let r=sqlx::query("SELECT e.id,e.world_id,e.agent_id,e.turn_id,e.period_id,e.purpose,e.scope,e.bound_evidence,e.input_upper,e.output_upper,e.reservation_total,c.status AS communication,r.status AS result,u.status AS usage,u.revision AS usage_revision,u.total,json_extract(u.evidence,'$.input.tokens') AS input,json_extract(u.evidence,'$.output.tokens') AS output,json_extract(u.evidence,'$.input.source') AS input_source,json_extract(u.evidence,'$.output.source') AS output_source,v.source AS origin,w.held AS world_held,w.accounted AS world_accounted,h.held AS energy_held,h.accounted AS energy_accounted,aw.usage_revision AS world_settled_revision,ae.usage_revision AS energy_settled_revision,aw.overrun AS world_overrun,ae.overrun AS energy_overrun FROM resource_executions e LEFT JOIN resource_communication_facts c ON c.execution_id=e.id LEFT JOIN resource_result_facts r ON r.execution_id=e.id LEFT JOIN resource_effective_usage u ON u.execution_id=e.id LEFT JOIN resource_usage_revisions x ON x.execution_id=e.id AND x.revision=u.revision LEFT JOIN resource_usage_reviews v ON v.id=x.review_id LEFT JOIN resource_world_holds w ON w.execution_id=e.id LEFT JOIN resource_energy_holds h ON h.execution_id=e.id LEFT JOIN resource_account_versions aw ON aw.execution_id=e.id AND aw.account='World' AND aw.usage_revision=u.revision LEFT JOIN resource_account_versions ae ON ae.execution_id=e.id AND ae.account='Energy' AND ae.usage_revision=u.revision WHERE e.id=?").bind(id).fetch_one(&self.pool).await.ok()?;
            macro_rules! tag {($column:literal,$ty:ident)=>{match r.get::<Option<String>,_>($column) {Some(s)=>Some($ty::parse(&s)?),None=>None}};}
            let revision:Option<i64>=r.get("usage_revision");
            Some(Event::Execution {snapshot:Box::new(ExecutionSnapshot {
                execution_id:Uuid::parse_str(r.get("id")).ok()?,world_id:Uuid::parse_str(r.get("world_id")).ok()?,
                agent_id:optional_id(r.get("agent_id"))?,turn_id:optional_id(r.get("turn_id"))?,period_id:optional_id(r.get("period_id"))?,
                stage,purpose:Purpose::parse(r.get("purpose"))?,scope:Scope::parse(r.get("scope"))?,bound_evidence:Evidence::parse(r.get("bound_evidence"))?,
                input_upper:r.get("input_upper"),output_upper:r.get("output_upper"),reservation:r.get("reservation_total"),
                communication:tag!("communication",Communication),result:tag!("result",ResultStatus),usage:tag!("usage",UsageStatus),usage_revision:revision,total:r.get("total"),input:r.get("input"),output:r.get("output"),input_source:tag!("input_source",QuantitySource),output_source:tag!("output_source",QuantitySource),
                origin:if revision==Some(1) {Some(Origin::Native)} else {tag!("origin",Origin)},
                world_held:r.get("world_held"),world_accounted:r.get("world_accounted"),energy_held:r.get("energy_held"),energy_accounted:r.get("energy_accounted"),world_settled_revision:r.get("world_settled_revision"),energy_settled_revision:r.get("energy_settled_revision"),world_overrun:r.get("world_overrun"),energy_overrun:r.get("energy_overrun"),
            })})
        }.await;
        self.trace(|| event);
    }
    pub(crate) async fn trace_turn_end(&self, id: &str, number: i64, outcome: &str) {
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
                            agent_id: Uuid::parse_str(r.get("agent_id")).ok()?,
                            raw_before: r.get("before_raw"),
                            raw_after: r.get("after_raw"),
                            held: r.get("held"),
                            own_requested: r.get("own_requested"),
                            own_applied: r.get("own_applied"),
                            other_requested: r.get("other_requested"),
                            other_applied: r.get("other_applied"),
                        })
                    });
                }
            }
            Err(_) => self.trace(|| None),
        }
        let rows=sqlx::query("SELECT r.agent_id,e.raw,e.held,COALESCE(k.kind,'NORMAL') AS kind FROM experienced_turns r JOIN resident_energy e USING(agent_id) LEFT JOIN current_activity_kinds k USING(agent_id) WHERE r.turn_id=? ORDER BY r.agent_id").bind(id).fetch_all(&self.pool).await;
        match rows {
            Ok(rows) => {
                for r in rows {
                    self.trace(|| {
                        Some(Event::ResidentEnd {
                            turn_id: turn_id?,
                            agent_id: Uuid::parse_str(r.get("agent_id")).ok()?,
                            raw: r.get("raw"),
                            held: r.get("held"),
                            activity_kind: ActivityKind::parse(r.get("kind")).ok()?.into(),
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
                            agent_id: Uuid::parse_str(r.get("agent_id")).ok()?,
                            eligible: r.get("eligible"),
                            raw_before: r.get("before_raw"),
                            raw_after: r.get("after_raw"),
                            held: r.get("held"),
                            requested: r.get("requested"),
                            applied: r.get("applied"),
                        })
                    });
                }
            }
            Err(_) => self.trace(|| None),
        }
    }
}
