use super::*;
use crate::memory::{
    MemoryRecoveryChoice, MemoryRecoveryQuote, MemoryRecoveryReceipt, MemoryRecoveryReview,
};

pub(super) struct PendingMemoryReview {
    quote: MemoryRecoveryQuote,
    stamp: LifecycleStamp,
    issued: u64,
}
impl Driver {
    pub async fn review_memory_recovery(
        &self,
        job_id: &str,
        choice: MemoryRecoveryChoice,
    ) -> Result<MemoryRecoveryReview, Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.boundary(&mut state).await?;
        if self.operations.is_busy() || state.active.is_some() || state.scheduler.run_intent() {
            return Err(Error::Conflict);
        }
        let power = *self.power.borrow();
        if power.suspended || power.closing {
            return Err(Error::GateClosed);
        }
        let stamp = LifecycleStamp {
            source: self.power.subscribe(),
            epoch: power.epoch,
        };
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        let quote = state
            .store
            .review_memory_recovery(job_id, choice, now)
            .await?;
        let view = quote.view().clone();
        if !stamp.is_current() {
            return Err(Error::GateClosed);
        }
        let mut reviews = self.memory_recovery_reviews.lock().await;
        reviews.retain(|_, pending| {
            pending.quote.view().job_id != job_id && pending.stamp.is_current()
        });
        if reviews.len() >= 16 {
            return Err(Error::GateClosed);
        }
        reviews.insert(
            view.review_id.clone(),
            PendingMemoryReview {
                quote,
                stamp,
                issued: self.clock.monotonic_millis(),
            },
        );
        Ok(view)
    }
    pub async fn approve_memory_recovery(
        &self,
        command: &str,
        review_id: &str,
    ) -> Result<MemoryRecoveryReceipt, Error> {
        let mut state = self.state.lock().await;
        self.observe_power(&mut state).await?;
        self.boundary(&mut state).await?;
        if let Some(receipt) = state.store.memory_recovery_receipt(command).await? {
            return if receipt.review_id == review_id {
                Ok(receipt)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.operations.is_busy() || state.active.is_some() || state.scheduler.run_intent() {
            return Err(Error::Conflict);
        }
        let pending = self
            .memory_recovery_reviews
            .lock()
            .await
            .remove(review_id)
            .ok_or(Error::Conflict)?;
        if !pending.stamp.is_current()
            || self
                .clock
                .monotonic_millis()
                .checked_sub(pending.issued)
                .is_none_or(|age| age >= 300_000)
        {
            return Err(Error::GateClosed);
        }
        let now = self
            .clock
            .accounting_utc_seconds()?
            .checked_mul(1000)
            .ok_or(Error::Overflow)?;
        state
            .store
            .approve_memory_recovery_checked(command, pending.quote, now, || {
                pending.stamp.is_current()
            })
            .await
    }
}
