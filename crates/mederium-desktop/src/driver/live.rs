//! Native turn admission. Mock credit is never consulted in Native mode.
use super::*;
use crate::inference_mode::InferenceMode;
use mederium_domain::budget::{plan_inference, BudgetScope};

impl Driver {
    pub async fn set_inference_mode(
        &self,
        command: &str,
        revision: i64,
        mode: InferenceMode,
    ) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        if self.operations.is_busy() || state.active.is_some() {
            return Err(Error::Conflict);
        }
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        let before = state.store.inference_mode().await?;
        state
            .store
            .set_inference_mode(command, revision, mode)
            .await?;
        // Changing a setting cannot restore any old dispatch generation.
        if state.store.inference_mode().await? != before {
            self.revoke_dispatch();
        }
        Ok(())
    }
    pub(super) async fn budget_for_agent(
        &self,
        store: &SqliteStore,
        agent: &str,
    ) -> Result<Budget, Error> {
        if store.inference_mode().await?.mode == InferenceMode::Mock {
            return store.mock_budget(agent).await;
        }
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        match store.native_agent_budget(agent, now).await {
            Ok(budget) => Ok(budget),
            Err(
                Error::GateClosed
                | Error::BudgetInsufficient
                | Error::StaleBudgetSnapshot
                | Error::AccountingReviewRequired
                | Error::InvalidInput,
            ) => Ok(Budget::default()),
            Err(error) => Err(error),
        }
    }
}
impl SqliteStore {
    async fn native_agent_budget(&self, agent: &str, now: i64) -> Result<Budget, Error> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        Self::check_guard(&mut tx).await?;
        let (world, profile): (String, Option<String>) =
            sqlx::query_as("SELECT world_id,model_profile_id FROM agents WHERE id=?")
                .bind(agent)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .ok_or(Error::InvalidInput)?;
        let profile = profile.ok_or(Error::GateClosed)?;
        let contract = Self::load_validated_model_contract_in(&mut tx, &profile, now).await?;
        Self::connection_hold_revision_in(&mut tx, &contract.contract.profile().connection_id)
            .await?;
        Self::approved_route_in(
            &mut tx,
            &contract.contract.profile().connection_id,
            contract.connection_revision,
        )
        .await?;
        let accounts = Self::owned_scopes_in(&mut tx, &world, Some(agent)).await?;
        let activity = accounts
            .iter()
            .find(|a| a.scope == BudgetScope::Activity)
            .ok_or(Error::GateClosed)?;
        // This is eligibility only. The complete serialized prompt is checked
        // again by prepare_approved_inference before selection and reservation.
        let estimate = contract
            .contract
            .estimate(0, contract.contract.profile().max_output)?;
        let ready = match plan_inference(&accounts, &estimate, false) {
            Ok(_) => true,
            Err(Error::GateClosed | Error::BudgetInsufficient) => false,
            Err(error) => return Err(error),
        };
        let result = Budget {
            energy: activity.balance.energy(),
            ready,
            remaining: activity.balance.available()?,
            granted: activity.balance.granted(),
            consumed: activity.balance.consumed(),
            held: activity
                .balance
                .held()
                .checked_add(activity.balance.carried_holds())
                .ok_or(Error::Overflow)?,
            unknown: 0,
        };
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use crate as mederium_desktop;
    include!("../../tests/support/inference_fixture.rs");

    #[tokio::test]
    async fn native_energy_and_admission_follow_real_activity_and_global_holds() {
        let (store, _, profile, _, _, route, _) = binding_fixture().await;
        let mut agent = store.catalog().await.unwrap().agents.remove(0);
        agent.model_profile_id = Some(profile);
        store.save_agent_dto(agent.clone()).await.unwrap();
        let mut request = test_request();
        request.purpose = Purpose::Summary;
        let owner = InferenceOwner::Agent {
            agent_id: agent.id.clone(),
            turn_id: None,
        };
        let prepared = store
            .prepare_approved_inference(&request, &owner, 100)
            .await
            .unwrap();
        assert!(matches!(
            store
                .prepare_approved_inference(
                    &request,
                    &InferenceOwner::Agent {
                        agent_id: agent.id.clone(),
                        turn_id: Some(uuid::Uuid::new_v4().to_string())
                    },
                    100
                )
                .await,
            Err(Error::GateClosed)
        ));
        assert_eq!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .energy,
            100
        );
        assert!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .ready
        );
        // A native reservation lowers activity energy and also holds all globals.
        store
            .reserve_prepared_inference(&prepared, 100)
            .await
            .unwrap();
        assert_eq!(
            store
                .native_agent_budget(&agent.id, 100)
                .await
                .unwrap()
                .energy,
            90
        );
        assert_eq!(freeze(&store).await.len(), 5);
        let response=crate::response_contract::parse_chat_response(br#"{"choices":[{"index":0,"message":{"role":"assistant","content":"fixture"},"finish_reason":"stop"}],"usage":{"prompt_tokens":1,"completion_tokens":1}}"#);
        store
            .record_bound_send_intent(&prepared, 100)
            .await
            .unwrap();
        let claim = store
            .claim_bound_dispatch(&request.execution_id, &route, 100)
            .await
            .unwrap();
        store
            .record_native_response(&claim, 200, &response)
            .await
            .unwrap();
        for _ in 0..2 {
            request.execution_id = uuid::Uuid::new_v4().to_string();
            let prepared = store
                .prepare_approved_inference(&request, &owner, 100)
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
                .record_native_response(&claim, 200, &response)
                .await
                .unwrap();
        }
        let budget = store.native_agent_budget(&agent.id, 100).await.unwrap();
        assert_eq!(budget.energy, 70);
        assert!(!budget.ready);
        assert_eq!(store.balance(IDS[0]).await.unwrap(), (10, 3, 0));
        for id in &IDS[1..] {
            assert_eq!(store.balance(id).await.unwrap(), (10, 9, 0));
        }
    }
}
