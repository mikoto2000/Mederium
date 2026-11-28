use mederium_desktop::{budget_definitions::BudgetDefinition, storage::SqliteStore};
use mederium_domain::{
    budget::{
        plan_inference, BillingClass, BudgetAccountSpec, BudgetOwnerKind, BudgetScope, BudgetUnit,
        InferenceEstimate, RefillKind,
    },
    Error,
};

fn definition(scope: BudgetScope, world: &str, agent: &str) -> BudgetDefinition {
    let activity = scope == BudgetScope::Activity;
    let app = matches!(scope, BudgetScope::AppDaily | BudgetScope::AppMonthly);
    BudgetDefinition {
        owner_kind: if activity {
            BudgetOwnerKind::Agent
        } else if app {
            BudgetOwnerKind::App
        } else {
            BudgetOwnerKind::World
        },
        id: uuid::Uuid::new_v4().to_string(),
        world_id: if app { None } else { Some(world.into()) },
        agent_id: if activity { Some(agent.into()) } else { None },
        spec: BudgetAccountSpec {
            scope,
            unit: if activity {
                BudgetUnit::Requests
            } else {
                BudgetUnit::MoneyNanoUsd
            },
            capacity: if activity { 10 } else { 0 },
            refill: match scope {
                BudgetScope::Activity => RefillKind::Manual,
                BudgetScope::AppDaily | BudgetScope::WorldDaily => RefillKind::Daily,
                _ => RefillKind::Monthly,
            },
        },
        timezone: "UTC".into(),
    }
}

#[tokio::test]
async fn new_accounts_require_an_explicitly_stopped_world_even_during_budget_waiting() {
    use mederium_domain::turn::Lifecycle;
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let d = definition(BudgetScope::Activity, &c.world.unwrap().id, &c.agents[0].id);
    s.save_lifecycle(Lifecycle::BudgetWaiting, true)
        .await
        .unwrap();
    assert_eq!(s.create_budget_account(&d, 0).await, Err(Error::Conflict));
    s.save_lifecycle(Lifecycle::Paused, false).await.unwrap();
    let account = s.create_budget_account(&d, 0).await.unwrap();
    assert_eq!(account.balance.granted(), 10);
}

#[tokio::test]
async fn owned_budget_definitions_supply_all_scopes_and_keep_real_accounts_out_of_legacy_reservations(
) {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let world = c.world.unwrap().id;
    let agent = c.agents[0].id.clone();
    for scope in [
        BudgetScope::Activity,
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ] {
        s.create_budget_account(&definition(scope, &world, &agent), 0)
            .await
            .unwrap();
    }
    let accounts = s.budget_accounts_for_agent(&agent).await.unwrap();
    assert_eq!(accounts.len(), 5);
    assert_eq!(accounts[0].unit, BudgetUnit::Requests);
    assert_eq!(accounts[0].balance.available(), Ok(10));
    assert!(accounts[1..]
        .iter()
        .all(|a| a.unit == BudgetUnit::MoneyNanoUsd && a.balance.available() == Ok(0)));
    assert_eq!(
        s.reserve("legacy-bypass", &[(&accounts[0].id, 1)]).await,
        Err(Error::GateClosed)
    );
    let plan = plan_inference(
        &accounts,
        &InferenceEstimate {
            input_tokens: 1,
            max_output_tokens: 1,
            context_limit: 10,
            token_bound_guaranteed: false,
            billing: BillingClass::VerifiedNoCharge,
            max_money_nano_usd: None,
        },
        false,
    )
    .unwrap();
    s.reserve_budget_plan("all-scopes", &plan).await.unwrap();
    assert_eq!(
        s.current_budget_period(&accounts[0].id)
            .await
            .unwrap()
            .balance
            .available(),
        Ok(9)
    );
}

#[tokio::test]
async fn wrong_owners_units_ids_or_timezones_are_rejected_before_initial_grants() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let world = c.world.unwrap().id;
    let agent = c.agents[0].id.clone();
    let valid = definition(BudgetScope::Activity, &world, &agent);
    for invalid in 0..5 {
        let mut d = valid.clone();
        match invalid {
            0 => d.id = "invalid".into(),
            1 => d.agent_id = None,
            2 => d.world_id = None,
            3 => d.timezone = "Invalid/Zone".into(),
            _ => d.world_id = Some(uuid::Uuid::new_v4().to_string()),
        }
        assert_eq!(
            s.create_budget_account(&d, 0).await,
            Err(Error::InvalidInput)
        );
    }
    s.create_budget_account(&valid, 0).await.unwrap();
    assert_eq!(
        s.create_budget_account(&valid, 0).await,
        Err(Error::Conflict)
    );
    let duplicate_owner = definition(BudgetScope::Activity, &world, &agent);
    assert_eq!(
        s.create_budget_account(&duplicate_owner, 0).await,
        Err(Error::Conflict)
    );
    let mut wrong_unit = definition(BudgetScope::AppDaily, &world, &agent);
    wrong_unit.spec.unit = BudgetUnit::Requests;
    assert_eq!(
        s.create_budget_account(&wrong_unit, 0).await,
        Err(Error::InvalidInput)
    );
}

#[tokio::test]
async fn missing_agent_or_global_configuration_stays_closed_instead_of_using_mock_funds() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let world = c.world.unwrap().id;
    let agent = c.agents[0].id.clone();
    s.set_member("mock-join", &agent, true, 0).await.unwrap();
    assert_eq!(
        s.budget_accounts_for_agent(&agent).await,
        Err(Error::GateClosed)
    );
    s.create_budget_account(&definition(BudgetScope::Activity, &world, &agent), 0)
        .await
        .unwrap();
    assert_eq!(
        s.budget_accounts_for_agent(&agent).await,
        Err(Error::GateClosed)
    );
    assert_eq!(
        s.balance(&format!("mock:{agent}")).await.unwrap(),
        (100, 0, 0)
    );
}

#[tokio::test]
async fn an_unregistered_agent_connection_test_has_its_own_activity_account_and_all_global_caps() {
    let s = SqliteStore::memory().await.unwrap();
    s.load_samples().await.unwrap();
    let c = s.catalog().await.unwrap();
    let world = c.world.unwrap().id;
    let agent = c.agents[0].id.clone();
    for scope in [
        BudgetScope::AppDaily,
        BudgetScope::AppMonthly,
        BudgetScope::WorldDaily,
        BudgetScope::WorldMonthly,
    ] {
        s.create_budget_account(&definition(scope, &world, &agent), 0)
            .await
            .unwrap();
    }
    let mut test = definition(BudgetScope::Activity, &world, &agent);
    test.owner_kind = BudgetOwnerKind::ConnectionTest;
    test.agent_id = None;
    test.spec.capacity = 2;
    s.create_budget_account(&test, 0).await.unwrap();
    assert_eq!(
        s.budget_accounts_for_agent(&agent).await,
        Err(Error::GateClosed)
    );
    let accounts = s.budget_accounts_for_connection_test(&world).await.unwrap();
    assert_eq!(accounts[0].id, test.id);
    let plan = plan_inference(
        &accounts,
        &InferenceEstimate {
            input_tokens: 1,
            max_output_tokens: 1,
            context_limit: 10,
            token_bound_guaranteed: false,
            billing: BillingClass::VerifiedNoCharge,
            max_money_nano_usd: None,
        },
        false,
    )
    .unwrap();
    s.reserve_budget_plan("test-only", &plan).await.unwrap();
    assert_eq!(
        s.current_budget_period(&test.id)
            .await
            .unwrap()
            .balance
            .available(),
        Ok(1)
    );
    assert!(accounts[1..].iter().all(|a| a.balance.available() == Ok(0)));
}
