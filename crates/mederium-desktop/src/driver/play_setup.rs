//! Read-only setup guidance. Final dispatch still uses the canonical gates.
use super::*;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySetupIssue {
    pub code: String,
    pub target: &'static str,
    pub agent_name: Option<String>,
}
fn issue(code: &str, target: &'static str, name: Option<&str>) -> PlaySetupIssue {
    PlaySetupIssue {
        code: code.into(),
        target,
        agent_name: name.map(str::to_owned),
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
                issues.push(issue("ModelMissing", "residents", Some(&agent.name)));
                continue;
            };
            let Some(profile) = catalog.profiles.iter().find(|p| p.id == *profile_id) else {
                issues.push(issue("ModelMissing", "residents", Some(&agent.name)));
                continue;
            };
            let Some(connection) = catalog
                .connections
                .iter()
                .find(|c| c.id == profile.connection_id)
            else {
                issues.push(issue("ConnectionMissing", "connections", Some(&agent.name)));
                continue;
            };
            if connection.auth_mode == "bearer"
                && store.credential_state(&connection.id).await?.state != "Stored"
            {
                issues.push(issue("CredentialMissing", "connections", Some(&agent.name)));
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
                issues.push(issue("RouteMissing", "connections", Some(&agent.name)));
                continue;
            }
            match store.load_validated_model_contract(profile_id, now).await {
                Ok(_) => {}
                Err(error)
                    if matches!(
                        error,
                        Error::Storage | Error::InvariantViolation | Error::Overflow
                    ) =>
                {
                    return Err(error)
                }
                Err(_) => {
                    issues.push(issue(
                        "ModelConditionsMissing",
                        "connections",
                        Some(&agent.name),
                    ));
                    continue;
                }
            }
            match store.native_agent_budget(&agent.id, now).await {
                Ok(budget) if budget.ready => {}
                Ok(_) => issues.push(issue("BudgetUnavailable", "budget", Some(&agent.name))),
                Err(error)
                    if matches!(
                        error,
                        Error::Storage | Error::InvariantViolation | Error::Overflow
                    ) =>
                {
                    return Err(error)
                }
                Err(_) => issues.push(issue("BudgetNeedsSetup", "budget", Some(&agent.name))),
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
