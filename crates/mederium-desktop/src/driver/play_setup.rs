//! Read-only setup guidance. Final dispatch still uses the canonical gates.
use super::*;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySetupIssue {
    pub code: String,
    pub target: &'static str,
    pub agent_name: Option<String>,
    pub target_id: Option<String>,
}
impl PlaySetupIssue {
    fn at(mut self, id: &str) -> Self {
        self.target_id = Some(id.into());
        self
    }
}
fn issue(code: &str, target: &'static str, name: Option<&str>) -> PlaySetupIssue {
    PlaySetupIssue {
        code: code.into(),
        target,
        agent_name: name.map(str::to_owned),
        target_id: None,
    }
}
fn model_capacity_issue(
    contract: &crate::model_contract::ValidatedModelContract,
    name: &str,
) -> Result<Option<PlaySetupIssue>, Error> {
    if contract.requires_input_count() {
        return Ok(None);
    }
    match contract.input_with_output(0, contract.profile().max_output) {
        Ok(_) => Ok(None),
        Err(Error::InvalidInput) => Ok(Some(
            issue("ModelInputCapacityUnavailable", "connections", Some(name))
                .at(&contract.profile().id),
        )),
        Err(error) => Err(error),
    }
}
impl Driver {
    pub(super) async fn play_setup(
        &self,
        store: &SqliteStore,
        catalog: &Catalog,
        memberships: &[Membership],
        now: i64,
    ) -> Result<Vec<PlaySetupIssue>, Error> {
        let mut issues = vec![];
        let clock_review = store.budget_calendar_status().await?.review.is_some();
        let guarded = store.has_guard().await?;
        if clock_review {
            issues.push(issue("ClockReview", "budget", None));
        } else if guarded {
            issues.push(issue("AccountingReviewRequired", "budget", None));
        }
        let budgets = store.budget_overview().await?;
        if catalog.world.is_some()
            && budgets
                .money_policy
                .as_ref()
                .is_some_and(|p| p.mode == "Unconfigured")
        {
            issues.push(issue("MoneyPolicyMissing", "budget", None));
        }
        if catalog.world.is_some()
            && budgets.global.is_none()
            && budgets
                .money_policy
                .as_ref()
                .is_some_and(|p| p.mode == "Protected")
        {
            issues.push(issue("GlobalBudgetMissing", "budget", None));
        }
        if catalog.world.is_none() {
            issues.push(issue("WorldMissing", "world", None));
        }
        if catalog.place.is_none() {
            issues.push(issue("PlaceMissing", "world", None));
        }
        let present: Vec<_> = catalog
            .agents
            .iter()
            .filter(|agent| {
                memberships
                    .iter()
                    .any(|member| member.agent_id == agent.id && member.present)
            })
            .collect();
        if present.is_empty() {
            issues.push(issue("ResidentsMissing", "residents", None));
        }
        for agent in present {
            let Some(profile_id) = &agent.model_profile_id else {
                issues.push(issue("ModelMissing", "residents", Some(&agent.name)).at(&agent.id));
                continue;
            };
            let Some(profile) = catalog.profiles.iter().find(|p| p.id == *profile_id) else {
                issues.push(issue("ModelMissing", "residents", Some(&agent.name)).at(&agent.id));
                continue;
            };
            let Some(connection) = catalog
                .connections
                .iter()
                .find(|c| c.id == profile.connection_id)
            else {
                issues.push(
                    issue("ConnectionMissing", "connections", Some(&agent.name)).at(&profile.id),
                );
                continue;
            };
            if connection.auth_mode == "bearer"
                && store.credential_state(&connection.id).await?.state != "Stored"
            {
                issues.push(
                    issue("CredentialMissing", "connections", Some(&agent.name)).at(&connection.id),
                );
                continue;
            }
            let mut tx = store.pool.begin().await.map_err(storage)?;
            let approved =
                SqliteStore::approved_route_in(&mut tx, &connection.id, connection.revision).await;
            tx.commit().await.map_err(storage)?;
            if let Err(error) = approved {
                if matches!(
                    error,
                    Error::Storage | Error::InvariantViolation | Error::Overflow
                ) {
                    return Err(error);
                }
                issues.push(
                    issue("RouteMissing", "connections", Some(&agent.name)).at(&connection.id),
                );
                continue;
            }
            let contract = match store.load_validated_model_contract(profile_id, now).await {
                Ok(contract) => contract,
                Err(error)
                    if matches!(
                        error,
                        Error::Storage | Error::InvariantViolation | Error::Overflow
                    ) =>
                {
                    return Err(error)
                }
                Err(error) => {
                    let code = match error {
                        Error::ModelVerificationRequired => "ModelVerificationRequired",
                        Error::ModelBillingMismatch => "ModelBillingMismatch",
                        Error::ModelCapabilitiesChanged => "ModelCapabilitiesChanged",
                        Error::ModelPricingChanged => "ModelPricingChanged",
                        Error::ModelContractMissing => "ModelContractMissing",
                        Error::ModelSourceRequired => "ModelSourceRequired",
                        Error::ModelApiFormatInvalid => "ModelApiFormatInvalid",
                        Error::ModelFixedSnapshotRequired => "ModelFixedSnapshotRequired",
                        Error::ModelPricingInvalid => "ModelPricingInvalid",
                        Error::ModelContractChanged => "ModelContractChanged",
                        Error::ModelTariffRejected => "ModelTariffRejected",
                        _ => "ModelConditionsMissing",
                    };
                    issues.push(issue(code, "connections", Some(&agent.name)).at(&profile.id));
                    continue;
                }
            };
            if budgets
                .money_policy
                .as_ref()
                .is_some_and(|p| p.mode == "Protected")
            {
                use mederium_domain::budget::Pricing;
                if contract.contract.pricing() == Pricing::Unknown
                    || (!contract.contract.requires_input_count()
                        && matches!(contract.contract.pricing(), Pricing::Tokens(_)))
                {
                    issues.push(
                        issue("MoneyProtectionUnavailable", "budget", Some(&agent.name))
                            .at(&profile.id),
                    );
                    continue;
                }
            }
            if let Some(problem) = model_capacity_issue(&contract.contract, &agent.name)? {
                issues.push(problem);
                continue;
            }
            if store
                .connection_hold(&connection.id)
                .await?
                .is_some_and(|hold| hold.active)
            {
                issues.push(
                    issue(
                        "ConnectionRecoveryRequired",
                        "connections",
                        Some(&agent.name),
                    )
                    .at(&profile.id),
                );
                continue;
            }
            if !budgets
                .activities
                .iter()
                .any(|budget| budget.id == agent.id)
            {
                issues.push(
                    issue("ActivityBudgetMissing", "budget", Some(&agent.name)).at(&agent.id),
                );
                continue;
            }
            if budgets
                .activities
                .iter()
                .any(|b| b.id == agent.id && b.unit == "money")
            {
                issues
                    .push(issue("LegacyActivityBudget", "budget", Some(&agent.name)).at(&agent.id));
                continue;
            }
            if budgets
                .money_policy
                .as_ref()
                .is_some_and(|p| p.mode == "Uncapped" && !p.approved_profiles.contains(profile_id))
            {
                issues.push(
                    issue("MoneyConsentMissing", "budget", Some(&agent.name)).at(&profile.id),
                );
                continue;
            }
            if let Some(method) = budgets.methods.iter().find(|m| m.profile_id == *profile_id) {
                let tokens = budgets
                    .activities
                    .iter()
                    .any(|b| b.id == agent.id && b.unit == "tokens");
                if !method.requests || (tokens && !method.tokens) {
                    issues.push(
                        issue(
                            "ActivityMethodUnavailable",
                            "connections",
                            Some(&agent.name),
                        )
                        .at(&profile.id),
                    );
                    continue;
                }
            }
            if guarded
                || budgets
                    .money_policy
                    .as_ref()
                    .is_none_or(|p| p.mode == "Unconfigured")
            {
                continue;
            }
            match store.native_agent_budget(&agent.id, now).await {
                Ok(budget) if budget.ready => {}
                Ok(_) => issues.extend(
                    store
                        .native_budget_issues(&agent.id, &agent.name, now)
                        .await?,
                ),
                Err(Error::AccountingReviewRequired) => issues.extend(
                    store
                        .native_budget_issues(&agent.id, &agent.name, now)
                        .await?,
                ),
                Err(error)
                    if matches!(
                        error,
                        Error::Storage | Error::InvariantViolation | Error::Overflow
                    ) =>
                {
                    return Err(error)
                }
                Err(_) => issues
                    .push(issue("BudgetNeedsSetup", "budget", Some(&agent.name)).at(&agent.id)),
            }
        }
        Ok(issues)
    }
    pub async fn snapshot_for_play(&self, native_allowed: bool) -> Result<DriverSnapshot, Error> {
        self.snapshot_with_policy(Some(native_allowed)).await
    }
    pub(super) async fn play_eligibility(
        &self,
        store: &SqliteStore,
        native_allowed: bool,
    ) -> Result<Eligibility, Error> {
        let catalog = store.catalog().await?;
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        let mut ready = false;
        for member in store.memberships().await?.into_iter().filter(|m| m.present) {
            match store.native_agent_budget(&member.agent_id, now).await {
                Ok(budget) => ready |= budget.ready,
                Err(error)
                    if matches!(
                        error,
                        Error::Storage | Error::InvariantViolation | Error::Overflow
                    ) =>
                {
                    return Err(error)
                }
                Err(_) => {}
            }
        }
        let power = *self.power.borrow();
        Ok(Eligibility {
            ready: native_allowed && ready && catalog.world.is_some() && catalog.place.is_some(),
            guarded: store.has_guard().await?,
            suspended: power.suspended || power.closing,
        })
    }
    /// The player's explicit start selects real inference. Saving settings never starts.
    pub async fn control_play(
        &self,
        id: &str,
        action: Control,
        native_allowed: bool,
    ) -> Result<(), Error> {
        if action == Control::Step {
            return Err(Error::InvalidInput);
        }
        let result = self.control_inner(id, action, native_allowed, true).await;
        if result == Err(Error::Storage) {
            self.fail_closed().await;
        }
        result
    }
}

impl SqliteStore {
    /// Explains the same necessary budget constraints as native admission;
    /// this never creates reservations or changes the canonical readiness result.
    async fn native_budget_issues(
        &self,
        agent: &str,
        name: &str,
        now: i64,
    ) -> Result<Vec<PlaySetupIssue>, Error> {
        use mederium_domain::budget::{
            counted_blocking_scopes, free_request_blocking_scopes, inference_blocking_scopes,
            BudgetScope,
        };
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let (world, profile): (String, String) =
            sqlx::query_as("SELECT world_id,model_profile_id FROM agents WHERE id=?")
                .bind(agent)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        let contract = Self::load_validated_model_contract_in(&mut tx, &profile, now).await?;
        let accounts = Self::owned_scopes_in(&mut tx, &world, Some(agent)).await?;
        let mut scopes = if contract.contract.requires_input_count() {
            counted_blocking_scopes(
                &accounts,
                i64::from(contract.contract.profile().max_output),
                contract.contract.pricing(),
                false,
            )?
        } else {
            inference_blocking_scopes(
                &accounts,
                &contract
                    .contract
                    .estimate(0, contract.contract.profile().max_output)?,
                false,
            )?
        };
        let mut auxiliary = false;
        if scopes.is_empty() && contract.contract.requires_input_count() {
            auxiliary = true;
            let accounts = Self::owned_scopes_in(&mut tx, &world, None).await?;
            scopes = free_request_blocking_scopes(&accounts, false)?;
        }
        let result = scopes
            .into_iter()
            .map(|scope| match scope {
                BudgetScope::Activity if auxiliary => {
                    issue("CountBudgetUnavailable", "budget", Some(name)).at(&world)
                }
                BudgetScope::Activity => issue("BudgetUnavailable", "budget", Some(name)).at(agent),
                BudgetScope::AppDaily => issue("AppDailyBudgetUnavailable", "budget", Some(name)),
                BudgetScope::AppMonthly => {
                    issue("AppMonthlyBudgetUnavailable", "budget", Some(name))
                }
                BudgetScope::WorldDaily => {
                    issue("WorldDailyBudgetUnavailable", "budget", Some(name))
                }
                BudgetScope::WorldMonthly => {
                    issue("WorldMonthlyBudgetUnavailable", "budget", Some(name))
                }
            })
            .collect();
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference_binding::InferenceOwner;
    #[tokio::test]
    async fn native_budget_guidance_names_the_failed_global_scope_without_sending() {
        let (store, owner, _, _) = crate::inference_binding::exact_fixture().await;
        let InferenceOwner::ConnectionTest { profile_id, .. } = owner else {
            unreachable!()
        };
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile_id);
        store.save_agent_dto(agent.clone()).await.unwrap();
        let mut tx = store.pool.begin().await.unwrap();
        let scopes = SqliteStore::owned_scopes_in(&mut tx, &agent.world_id, Some(&agent.id))
            .await
            .unwrap();
        let account = scopes
            .iter()
            .find(|scope| scope.scope == mederium_domain::budget::BudgetScope::AppMonthly)
            .unwrap()
            .id
            .clone();
        tx.commit().await.unwrap();
        sqlx::query("UPDATE budget_accounts SET consumed=grant_total WHERE id=?")
            .bind(account)
            .execute(&store.pool)
            .await
            .unwrap();
        assert!(
            !store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .ready
        );
        let issues = store
            .native_budget_issues(&agent.id, &agent.name, 100)
            .await
            .unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].code, "AppMonthlyBudgetUnavailable");
        assert_eq!(issues[0].target, "budget");
        assert!(issues[0].target_id.is_none());
        assert!(store.accounting_executions().await.unwrap().is_empty());
    }
}

#[cfg(test)]
mod capacity_tests {
    use super::*;
    struct FixedClock;
    impl Clock for FixedClock {
        fn monotonic_millis(&self) -> u64 {
            1000
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(1)
        }
    }
    struct UnusedRandom;
    impl RandomSource for UnusedRandom {
        fn next_u64(&mut self) -> Result<u64, Error> {
            panic!("readiness must not draw randomness")
        }
    }
    use crate::model_contract::ValidatedModelContract;
    #[tokio::test]
    async fn output_leaving_no_input_room_targets_the_model_not_the_budget() {
        let (store, _, _, _) = crate::inference_binding::exact_fixture().await;
        let mut profile = store.catalog().await.unwrap().profiles.remove(0);
        let mut spec = store
            .model_contract_setting(&profile.id)
            .await
            .unwrap()
            .unwrap()
            .spec;
        spec.adapter = "CompatibleChatCompletions".into();
        spec.output_parameter = "max_tokens".into();
        spec.estimation.policy = "UnverifiedUtf8Bytes".into();
        spec.estimation.bytes_per_token = 4;
        spec.estimation.fixed_overhead_tokens = 128;
        spec.estimation.safety_margin_tokens = 256;
        profile.context_limit = u32::MAX;
        profile.max_output = u32::MAX - 1;
        let contract = ValidatedModelContract::new(&profile, &spec, 100).unwrap();
        let problem = model_capacity_issue(&contract, "Alice").unwrap().unwrap();
        assert_eq!(problem.code, "ModelInputCapacityUnavailable");
        assert_eq!(problem.target, "connections");
        assert_eq!(problem.target_id.as_deref(), Some(profile.id.as_str()));
        assert!(matches!(
            contract.estimate(0, profile.max_output),
            Err(Error::InvalidInput)
        ));
        profile.max_output = 1024;
        let contract = ValidatedModelContract::new(&profile, &spec, 100).unwrap();
        assert!(model_capacity_issue(&contract, "Alice").unwrap().is_none());
        assert!(contract.estimate(0, profile.max_output).is_ok());
        // Reproduce the whole stopped snapshot, including actual request budgets.
        profile.max_output = u32::MAX - 1;
        store.save_profile(profile.clone()).await.unwrap();
        let mut setting = store
            .model_contract_setting(&profile.id)
            .await
            .unwrap()
            .unwrap();
        setting.profile_revision = profile.revision + 1;
        setting.spec = spec;
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile.id.clone());
        store.save_agent_dto(agent.clone()).await.unwrap();
        store
            .set_member("capacity-join", &agent.id, true, 0)
            .await
            .unwrap();
        // Replace the low-level binding fixture's accounts with normal management settings.
        sqlx::query("UPDATE budget_account_definitions SET active=0")
            .execute(&store.pool)
            .await
            .unwrap();
        let global = GlobalBudgetDto {
            id: agent.world_id.clone(),
            app_daily_id: uuid::Uuid::new_v4().to_string(),
            app_monthly_id: uuid::Uuid::new_v4().to_string(),
            world_daily_id: uuid::Uuid::new_v4().to_string(),
            world_monthly_id: uuid::Uuid::new_v4().to_string(),
            app_daily: "1".into(),
            app_monthly: "1".into(),
            world_daily: "1".into(),
            world_monthly: "1".into(),
            linked: true,
            apply_current: false,
            timezone: "UTC".into(),
            revision: 0,
        };
        store
            .accept_management("capacity-global", Change::GlobalBudget(global), 0, 0)
            .await
            .unwrap();
        store
            .apply_management_boundary_at(Some(1000))
            .await
            .unwrap();
        store
            .accept_management(
                "capacity-activity",
                Change::ActivityBudget(ActivityBudgetDto {
                    id: agent.id.clone(),
                    account_id: uuid::Uuid::new_v4().to_string(),
                    unit: "requests".into(),
                    refill: "manual".into(),
                    capacity: "100".into(),
                    timezone: "UTC".into(),
                    new_account: true,
                    revision: 0,
                }),
                0,
                0,
            )
            .await
            .unwrap();
        store
            .apply_management_boundary_at(Some(1000))
            .await
            .unwrap();
        let driver = Driver::new(store, Box::new(FixedClock), Box::new(UnusedRandom))
            .await
            .unwrap();
        driver.state.lock().await.continuous_verified = true;
        let blocked = driver.snapshot_for_play(true).await.unwrap();
        assert_eq!(blocked.play_blocker, Some("PreparationRequired"));
        assert_eq!(
            blocked.play_setup.len(),
            1,
            "{}",
            serde_json::to_string(&blocked.play_setup).unwrap()
        );
        assert_eq!(blocked.play_setup[0].code, "ModelInputCapacityUnavailable");
        {
            let state = driver.state.lock().await;
            let store = &state.store;
            profile = store.catalog().await.unwrap().profiles.remove(0);
            profile.max_output = 1024;
            store.save_profile(profile.clone()).await.unwrap();
            setting = store
                .model_contract_setting(&profile.id)
                .await
                .unwrap()
                .unwrap();
            setting.profile_revision = profile.revision + 1;
            store
                .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 1000)
                .await
                .unwrap();
        }
        let ready = driver.snapshot_for_play(true).await.unwrap();
        assert!(ready.play_setup.is_empty());
        assert_eq!(ready.play_blocker, None);
        assert!(!ready.run_intent);
        assert!(ready.accounting_executions.is_empty());
    }
}

#[cfg(test)]
mod connection_guidance_tests {
    use super::*;
    use crate::inference_binding::InferenceOwner;
    struct Clock;
    impl mederium_engine::Clock for Clock {
        fn monotonic_millis(&self) -> u64 {
            1000
        }
        fn accounting_utc_seconds(&self) -> Result<i64, Error> {
            Ok(1)
        }
    }
    struct Random;
    impl RandomSource for Random {
        fn next_u64(&mut self) -> Result<u64, Error> {
            panic!("guidance cannot draw randomness")
        }
    }
    #[tokio::test]
    async fn connection_failure_survives_restart_and_targets_recovery_without_releasing_unknown() {
        let (store, owner, route, _) = crate::inference_binding::exact_fixture().await;
        let InferenceOwner::ConnectionTest { ref profile_id, .. } = owner else {
            unreachable!()
        };
        let profile = store.catalog().await.unwrap().profiles.remove(0);
        let mut setting = store
            .model_contract_setting(profile_id)
            .await
            .unwrap()
            .unwrap();
        setting.spec.adapter = "CompatibleChatCompletions".into();
        setting.spec.output_parameter = "max_tokens".into();
        setting.spec.estimation.policy = "UnverifiedUtf8Bytes".into();
        setting.spec.estimation.bytes_per_token = 4;
        setting.spec.estimation.fixed_overhead_tokens = 128;
        setting.spec.estimation.safety_margin_tokens = 256;
        store
            .save_model_contract(&uuid::Uuid::new_v4().to_string(), &setting, 100)
            .await
            .unwrap();
        let request = Request {
            execution_id: uuid::Uuid::new_v4().to_string(),
            purpose: Purpose::ConnectionTest,
            input: "fictional connection sample".into(),
            max_output: 16,
        };
        let prepared = store
            .prepare_inference(&request, &owner, &route, 100)
            .await
            .unwrap();
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        store
            .record_native_failure(
                &claim,
                &crate::transport::TransportError {
                    kind: crate::transport::TransportFailure::Connect,
                    evidence: crate::transport::RequestEvidence::Unknown,
                },
            )
            .await
            .unwrap();
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile.id.clone());
        store.save_agent_dto(agent.clone()).await.unwrap();
        store
            .set_member("connection-join", &agent.id, true, 0)
            .await
            .unwrap();
        let driver = Driver::new(store, Box::new(Clock), Box::new(Random))
            .await
            .unwrap();
        driver.state.lock().await.continuous_verified = true;
        let snapshot = driver.snapshot_for_play(true).await.unwrap();
        let issue = snapshot
            .play_setup
            .iter()
            .find(|i| i.code == "ConnectionRecoveryRequired")
            .expect("connection hold needs connection recovery guidance");
        assert_eq!(issue.target, "connections");
        assert_eq!(issue.target_id.as_deref(), Some(profile.id.as_str()));
        assert!(!snapshot
            .play_setup
            .iter()
            .any(|i| i.code == "BudgetNeedsSetup"));
        assert!(!snapshot.run_intent);
        let state = driver.state.lock().await;
        assert!(
            state
                .store
                .connection_hold(&profile.connection_id)
                .await
                .unwrap()
                .unwrap()
                .active
        );
        let unknown: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM reservations WHERE state='Unknown' AND held_remaining>0",
        )
        .fetch_one(&state.store.pool)
        .await
        .unwrap();
        assert!(unknown > 0);
        assert_eq!(state.store.accounting_executions().await.unwrap().len(), 1);
    }
}
