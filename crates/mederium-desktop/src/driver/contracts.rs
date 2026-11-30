//! Stopped metadata edits only; never infer or read an OS credential here.
use super::*;
use crate::model_contract_storage::{ModelContractReceipt, ModelContractSettingDto};
impl Driver {
    pub async fn save_model_contract(
        &self,
        command_id: &str,
        value: &ModelContractSettingDto,
    ) -> Result<ModelContractReceipt, Error> {
        mederium_domain::configuration::ModelProfileId::parse(&value.id)?;
        mederium_domain::configuration::ConnectionId::parse(command_id)?;
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        if self.operations.is_busy()
            || state.active.is_some()
            || state.scheduler.run_intent()
            || !matches!(
                state.scheduler.lifecycle(),
                Lifecycle::Stopped | Lifecycle::Paused
            )
        {
            return Err(Error::Conflict);
        }
        let now_ms = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        state
            .store
            .save_model_contract(command_id, value, now_ms)
            .await
    }
}

impl Driver {
    pub async fn save_money_policy(
        &self,
        command: &str,
        value: &crate::money_policy::MoneyPolicyChoice,
    ) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        if self.operations.is_busy() || state.active.is_some() || state.scheduler.run_intent() {
            return Err(Error::Conflict);
        }
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        state.store.save_money_policy(command, value, now).await?;
        self.revoke_dispatch();
        Ok(())
    }
}
