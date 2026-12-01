use mederium_desktop::{budget_definitions::BudgetDefinition, storage::SqliteStore};
use mederium_domain::{
    budget::{
        plan_inference, BillingClass, BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit,
        InferenceEstimate, MoneyBound, PlannedReservation, RefillKind,
    },
    Error,
};

const IDS: [&str; 5] = [
    "00000000-0000-4000-8000-000000000001",
    "00000000-0000-4000-8000-000000000002",
    "00000000-0000-4000-8000-000000000003",
    "00000000-0000-4000-8000-000000000004",
    "00000000-0000-4000-8000-000000000005",
];

async fn fixture() -> SqliteStore {
    populate(SqliteStore::memory().await.unwrap()).await
}
async fn populate(s: SqliteStore) -> SqliteStore {
    populate_with_activity(s, BudgetUnit::Requests).await
}
async fn populate_with_activity(s: SqliteStore, activity_unit: BudgetUnit) -> SqliteStore {
    populate_with_definitions(s, activity_unit, mederium_desktop::catalog::sample_draft()).await
}
async fn populate_with_definitions(s: SqliteStore, activity_unit: BudgetUnit, draft: mederium_desktop::catalog::SampleDraft) -> SqliteStore {
    s.register_samples(draft).await.unwrap();
    let catalog = s.catalog().await.unwrap();
    let world = catalog.world.unwrap().id;
    let agent = catalog.agents[0].id.clone();
    for (index, scope) in [
        BudgetScope::Activity,
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ]
    .into_iter()
    .enumerate()
    {
        let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
        s.create_budget_account(
            &BudgetDefinition {
                id: IDS[index].into(),
                owner_kind: if index == 0 {
                    BudgetOwnerKind::Agent
                } else if app {
                    BudgetOwnerKind::App
                } else {
                    BudgetOwnerKind::World
                },
                world_id: if app { None } else { Some(world.clone()) },
                agent_id: if index == 0 {
                    Some(agent.clone())
                } else {
                    None
                },
                timezone: "UTC".into(),
                spec: BudgetAccountSpec {
                    scope,
                    unit: if index == 0 {
                        activity_unit
                    } else {
                        BudgetUnit::MoneyNanoUsd
                    },
                    capacity: 10,
                    refill: match scope {
                        BudgetScope::Activity => RefillKind::Manual,
                        BudgetScope::AppDaily | BudgetScope::WorldDaily => RefillKind::Daily,
                        _ => RefillKind::Monthly,
                    },
                },
            },
            0,
        )
        .await
        .unwrap();
    }
    s
}

async fn freeze(s: &SqliteStore) -> Vec<PlannedReservation> {
    let agent = s.catalog().await.unwrap().agents[0].id.clone();
    let accounts = s.budget_accounts_for_agent(&agent).await.unwrap();
    plan_inference(
        &accounts,
        &InferenceEstimate {
            input_tokens: 1,
            max_output_tokens: 1,
            context_limit: 10,
            token_bound_guaranteed: true,
            billing: BillingClass::Paid,
            max_money_nano_usd: Some(MoneyBound::Tokens(2)),
        },
        false,
    )
    .unwrap()
}
