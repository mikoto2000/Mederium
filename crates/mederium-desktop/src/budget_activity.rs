use crate::{
    budget_amounts::{format_budget_amount, parse_budget_amount},
    budget_definitions::{refill_value, unit_value, BudgetDefinition},
    storage::SqliteStore,
};
use mederium_domain::{
    budget::{BudgetAccountSpec, BudgetOwnerKind, BudgetScope},
    configuration::{AgentId, BudgetAccountId},
    Error,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::management::Change;

    #[tokio::test]
    async fn failed_unit_switch_restores_old_active_account_and_removes_new_grant() {
        let s = SqliteStore::memory().await.unwrap();
        s.load_samples().await.unwrap();
        let agent = s.catalog().await.unwrap().agents[0].id.clone();
        let original = ActivityBudgetDto {
            id: agent.clone(),
            account_id: uuid::Uuid::new_v4().to_string(),
            unit: "requests".into(),
            refill: "manual".into(),
            capacity: "10".into(),
            timezone: "UTC".into(),
            new_account: true,
            revision: 0,
        };
        s.accept_management("initial", Change::ActivityBudget(original.clone()), 0, 0)
            .await
            .unwrap();
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        let new_id = uuid::Uuid::new_v4().to_string();
        let mut changed = s.activity_budget_settings(&agent).await.unwrap().unwrap();
        changed.account_id = new_id.clone();
        changed.unit = "tokens".into();
        changed.new_account = true;
        s.accept_management("switch", Change::ActivityBudget(changed), 1, 1)
            .await
            .unwrap();
        sqlx::raw_sql("CREATE TRIGGER fail_activity_update BEFORE UPDATE ON budget_activity_settings BEGIN SELECT RAISE(ABORT,'injected'); END;").execute(&s.pool).await.unwrap();
        assert_eq!(
            s.apply_management_boundary_at(Some(0)).await,
            Err(Error::Storage)
        );
        assert_eq!(s.management_status("switch").await.unwrap(), "Accepted");
        assert_eq!(
            s.activity_budget_settings(&agent)
                .await
                .unwrap()
                .unwrap()
                .account_id,
            original.account_id
        );
        let active: i64 =
            sqlx::query_scalar("SELECT active FROM budget_account_definitions WHERE account_id=?")
                .bind(&original.account_id)
                .fetch_one(&s.pool)
                .await
                .unwrap();
        assert_eq!(active, 1);
        let created: i64 = sqlx::query_scalar("SELECT count(*) FROM budget_accounts WHERE id=?")
            .bind(&new_id)
            .fetch_one(&s.pool)
            .await
            .unwrap();
        assert_eq!(created, 0);
        assert_eq!(s.balance(&original.account_id).await.unwrap(), (10, 0, 0));
        sqlx::raw_sql("DROP TRIGGER fail_activity_update")
            .execute(&s.pool)
            .await
            .unwrap();
        s.apply_management_boundary_at(Some(0)).await.unwrap();
        assert_eq!(s.management_status("switch").await.unwrap(), "Applied");
        assert_eq!(s.balance(&new_id).await.unwrap(), (10, 0, 0));
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivityBudgetDto {
    pub id: String,
    pub account_id: String,
    pub unit: String,
    pub refill: String,
    pub capacity: String,
    pub timezone: String,
    pub new_account: bool,
    pub revision: i64,
}

impl ActivityBudgetDto {
    pub(crate) fn normalize(mut self) -> Result<Self, Error> {
        AgentId::parse(&self.id)?;
        BudgetAccountId::parse(&self.account_id)?;
        let unit = unit_value(&self.unit).map_err(|_| Error::InvalidInput)?;
        refill_value(&self.refill).map_err(|_| Error::InvalidInput)?;
        if self.revision < 0 || self.timezone.len() > 128 {
            return Err(Error::InvalidInput);
        }
        jiff::tz::TimeZone::get(&self.timezone).map_err(|_| Error::InvalidInput)?;
        self.capacity = format_budget_amount(unit, parse_budget_amount(unit, &self.capacity)?);
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BudgetGrantDto {
    pub id: String,
    pub unit: String,
    pub amount: String,
    pub revision: i64,
}

impl BudgetGrantDto {
    pub(crate) fn normalize(mut self) -> Result<Self, Error> {
        BudgetAccountId::parse(&self.id)?;
        let unit = unit_value(&self.unit).map_err(|_| Error::InvalidInput)?;
        let amount = parse_budget_amount(unit, &self.amount)?;
        if amount <= 0 || self.revision < 0 {
            return Err(Error::InvalidInput);
        }
        self.amount = format_budget_amount(unit, amount);
        Ok(self)
    }
}

impl SqliteStore {
    pub(crate) async fn activity_budget_in(
        tx: &mut Transaction<'_, Sqlite>,
        agent: &str,
    ) -> Result<Option<ActivityBudgetDto>, Error> {
        let data: Option<String> =
            sqlx::query_scalar("SELECT data FROM budget_activity_settings WHERE agent_id=?")
                .bind(agent)
                .fetch_optional(&mut **tx)
                .await
                .map_err(storage)?;
        let mut result: Option<ActivityBudgetDto> = data
            .map(|d| serde_json::from_str(&d).map_err(|_| Error::Storage))
            .transpose()?;
        if let (Some(value), Some(zone)) = (&mut result, Self::budget_timezone_in(tx).await?) {
            value.timezone = zone.timezone;
        }
        Ok(result)
    }

    pub async fn activity_budget_settings(
        &self,
        agent: &str,
    ) -> Result<Option<ActivityBudgetDto>, Error> {
        AgentId::parse(agent)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let mut value = Self::activity_budget_in(&mut tx, agent).await?;
        if let Some(value) = &mut value {
            value.new_account = false;
        }
        tx.commit().await.map_err(storage)?;
        Ok(value)
    }

    pub(crate) async fn apply_activity_budget_in(
        tx: &mut Transaction<'_, Sqlite>,
        value: &ActivityBudgetDto,
        next: i64,
        utc_ms: Option<i64>,
    ) -> Result<(), Error> {
        if Self::budget_timezone_in(tx)
            .await?
            .is_some_and(|z| z.timezone != value.timezone)
        {
            return Err(Error::InvalidInput);
        }
        let previous = Self::activity_budget_in(tx, &value.id).await?;
        if previous.as_ref().map(|p| p.revision).unwrap_or(0) != value.revision {
            return Err(Error::Conflict);
        }
        let world: String = sqlx::query_scalar("SELECT world_id FROM agents WHERE id=?")
            .bind(&value.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?
            .ok_or(Error::InvalidInput)?;
        let unit = unit_value(&value.unit).map_err(|_| Error::InvalidInput)?;
        let refill = refill_value(&value.refill).map_err(|_| Error::InvalidInput)?;
        let spec = BudgetAccountSpec {
            scope: BudgetScope::Activity,
            unit,
            refill,
            capacity: parse_budget_amount(unit, &value.capacity)?,
        };
        if let Some(old) = &previous {
            if old.timezone != value.timezone {
                return Err(Error::InvalidInput);
            }
            if value.new_account {
                if value.account_id == old.account_id
                    || (value.unit == old.unit && value.refill == old.refill)
                {
                    return Err(Error::Conflict);
                }
                let changed=sqlx::query("UPDATE budget_account_definitions SET active=0,revision=revision+1 WHERE account_id=? AND active=1 AND owner_kind='agent' AND agent_id=?")
                    .bind(&old.account_id).bind(&value.id).execute(&mut **tx).await.map_err(storage)?;
                if changed.rows_affected() != 1 {
                    return Err(Error::Conflict);
                }
                sqlx::query("UPDATE budget_accounts SET revision=revision+1 WHERE id=?")
                    .bind(&old.account_id)
                    .execute(&mut **tx)
                    .await
                    .map_err(storage)?;
            } else if value.account_id != old.account_id
                || value.unit != old.unit
                || value.refill != old.refill
            {
                return Err(Error::Conflict);
            }
        } else if !value.new_account {
            return Err(Error::InvalidInput);
        }
        if value.new_account {
            Self::create_budget_account_in(
                tx,
                &BudgetDefinition {
                    id: value.account_id.clone(),
                    owner_kind: BudgetOwnerKind::Agent,
                    world_id: Some(world),
                    agent_id: Some(value.id.clone()),
                    spec,
                    timezone: value.timezone.clone(),
                },
                utc_ms.ok_or(Error::GateClosed)?,
            )
            .await?;
        } else {
            let belongs:i64=sqlx::query_scalar("SELECT count(*) FROM budget_account_definitions WHERE account_id=? AND scope='activity' AND owner_kind='agent' AND agent_id=? AND unit=? AND refill=? AND active=1")
                .bind(&value.account_id).bind(&value.id).bind(&value.unit).bind(&value.refill).fetch_one(&mut **tx).await.map_err(storage)?;
            if belongs != 1 {
                return Err(Error::Conflict);
            }
            let current = Self::current_period_in(tx, &value.account_id).await?;
            let changed = spec.apply_to_existing(current.balance, false)?;
            sqlx::query(
                "UPDATE budget_accounts SET base_capacity=?,revision=revision+1 WHERE id=?",
            )
            .bind(changed.capacity())
            .bind(&value.account_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }
        if !value.new_account {
            sqlx::query(
                "UPDATE budget_account_definitions SET revision=revision+1 WHERE account_id=?",
            )
            .bind(&value.account_id)
            .execute(&mut **tx)
            .await
            .map_err(storage)?;
        }
        let mut saved = value.clone();
        saved.revision = next;
        let data = serde_json::to_string(&saved).map_err(|_| Error::InvalidInput)?;
        sqlx::query("INSERT INTO budget_activity_settings VALUES(?,?,?,?) ON CONFLICT(agent_id) DO UPDATE SET account_id=excluded.account_id,revision=excluded.revision,data=excluded.data")
            .bind(&value.id).bind(&value.account_id).bind(next).bind(data).execute(&mut **tx).await.map_err(storage)?;
        Ok(())
    }

    pub(crate) async fn apply_activity_grant_in(
        tx: &mut Transaction<'_, Sqlite>,
        value: &BudgetGrantDto,
    ) -> Result<(), Error> {
        let row = sqlx::query(
            "SELECT scope,owner_kind,unit FROM budget_account_definitions WHERE account_id=?",
        )
        .bind(&value.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)?
        .ok_or(Error::InvalidInput)?;
        let kind: String = row.get(1);
        if row.get::<String, _>(0) != "activity"
            || !matches!(kind.as_str(), "agent" | "connection_test")
            || row.get::<String, _>(2) != value.unit
        {
            return Err(Error::InvalidInput);
        }
        let unit = unit_value(&value.unit)?;
        Self::grant_budget_in(tx, &value.id, parse_budget_amount(unit, &value.amount)?).await
    }
}
