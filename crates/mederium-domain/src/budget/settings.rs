use super::{Balance, BudgetScope, BudgetUnit, RefillKind};
use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetOwnerKind {
    Agent,
    ConnectionTest,
    App,
    World,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetAccountSpec {
    pub scope: BudgetScope,
    pub unit: BudgetUnit,
    pub refill: RefillKind,
    pub capacity: i64,
}

impl BudgetAccountSpec {
    pub fn apply_to_existing(
        &self,
        balance: Balance,
        apply_current_limit_delta: bool,
    ) -> Result<Balance, Error> {
        self.validate()?;
        if self.scope == BudgetScope::Activity && apply_current_limit_delta {
            return Err(Error::InvalidInput);
        }
        balance.reconfigure_capacity(self.capacity, apply_current_limit_delta)
    }
    pub fn validate_owner(&self, owner: BudgetOwnerKind) -> Result<(), Error> {
        self.validate()?;
        let valid = match self.scope {
            BudgetScope::Activity => matches!(
                owner,
                BudgetOwnerKind::Agent | BudgetOwnerKind::ConnectionTest
            ),
            BudgetScope::AppDaily | BudgetScope::AppMonthly => owner == BudgetOwnerKind::App,
            BudgetScope::WorldDaily | BudgetScope::WorldMonthly => owner == BudgetOwnerKind::World,
        };
        if valid {
            Ok(())
        } else {
            Err(Error::InvalidInput)
        }
    }
    pub fn validate(&self) -> Result<(), Error> {
        if self.capacity < 0 {
            return Err(Error::InvalidInput);
        }
        let required = match self.scope {
            BudgetScope::Activity => return Ok(()),
            BudgetScope::AppDaily | BudgetScope::WorldDaily => RefillKind::Daily,
            BudgetScope::AppMonthly | BudgetScope::WorldMonthly => RefillKind::Monthly,
        };
        if self.unit != BudgetUnit::MoneyNanoUsd || self.refill != required {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }

    /// Initial approved grant for a new account only. Editing an existing
    /// capacity uses Balance::with_capacity and never calls this constructor.
    pub fn new_account_balance(&self) -> Result<Balance, Error> {
        self.validate()?;
        if self.scope == BudgetScope::Activity && self.unit == BudgetUnit::MoneyNanoUsd {
            return Err(Error::InvalidInput);
        }
        Balance::new(self.capacity, self.capacity, 0, 0, 0, 0, 0)
    }
}

impl Balance {
    /// Explicit global-limit delta approval is distinct from activity capacity
    /// edits and positive grants. Preserve every prior consumption and hold.
    pub fn reconfigure_capacity(
        self,
        capacity: i64,
        apply_current_limit_delta: bool,
    ) -> Result<Self, Error> {
        let mut next = self.with_capacity(capacity)?;
        if apply_current_limit_delta {
            let grant = i128::from(self.granted) + i128::from(capacity) - i128::from(self.capacity);
            if grant < 0 {
                return Err(Error::InvalidInput);
            }
            next.granted = i64::try_from(grant).map_err(|_| Error::Overflow)?;
        }
        Ok(next)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobalLimits {
    app_daily: i64,
    app_monthly: i64,
    world_daily: i64,
    world_monthly: i64,
    linked: bool,
}

impl GlobalLimits {
    pub fn new(
        app_daily: i64,
        app_monthly: i64,
        world_daily: i64,
        world_monthly: i64,
        linked: bool,
    ) -> Result<Self, Error> {
        if [app_daily, app_monthly, world_daily, world_monthly]
            .iter()
            .any(|v| *v < 0)
            || (linked && (app_daily != world_daily || app_monthly != world_monthly))
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            app_daily,
            app_monthly,
            world_daily,
            world_monthly,
            linked,
        })
    }

    pub fn app_caps(&self) -> (i64, i64) {
        (self.app_daily, self.app_monthly)
    }
    pub fn world_caps(&self) -> (i64, i64) {
        (self.world_daily, self.world_monthly)
    }
    pub fn effective_caps(&self) -> (i64, i64) {
        (
            self.app_daily.min(self.world_daily),
            self.app_monthly.min(self.world_monthly),
        )
    }
    pub fn linked(&self) -> bool {
        self.linked
    }

    pub fn set_app_limits(self, daily: i64, monthly: i64) -> Result<Self, Error> {
        Self::new(
            daily,
            monthly,
            if self.linked { daily } else { self.world_daily },
            if self.linked {
                monthly
            } else {
                self.world_monthly
            },
            self.linked,
        )
    }

    pub fn unlink_world_limits(self, daily: i64, monthly: i64) -> Result<Self, Error> {
        Self::new(self.app_daily, self.app_monthly, daily, monthly, false)
    }

    pub fn relink_to_app(self) -> Self {
        Self {
            world_daily: self.app_daily,
            world_monthly: self.app_monthly,
            linked: true,
            ..self
        }
    }
}
