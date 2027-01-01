//! An accepted care command freezes eligibility, never future credit. Only the
//! exclusive native actor applies it after the current turn has stopped/joined.
use super::*;
use mederium_domain::resources::recovery::Vigor;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CareAcceptance {
    pub command_id: String,
    pub eligible: u32,
    pub excluded: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CareReceipt {
    pub command_id: String,
    pub applied_residents: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldVigorView {
    pub world_id: String,
    pub value: String,
    pub revision: i64,
}
impl ResourceLedger {
    /// One actor-owned idle boundary, atomically binding a free setting to its receipt.
    pub async fn configure_vigor(
        &self,
        command: &str,
        world: &str,
        expected_revision: i64,
        vigor: Vigor,
    ) -> Result<WorldVigorView, Error> {
        self.configure_vigor_guarded(command, world, expected_revision, vigor, false, || Ok(()))
            .await
            .map(|(receipt, _)| receipt)
    }

    pub(crate) async fn configure_vigor_guarded(
        &self,
        command: &str,
        world: &str,
        expected_revision: i64,
        vigor: Vigor,
        explicit_target: bool,
        authorize: impl FnOnce() -> Result<(), Error> + Send,
    ) -> Result<(WorldVigorView, bool), Error> {
        uuid(command)?;
        WorldId::parse(world)?;
        if expected_revision < 0 {
            return Err(Error::InvalidInput);
        }
        let value = match vigor {
            Vigor::Calm => "Calm",
            Vigor::Moderate => "Moderate",
            Vigor::Lively => "Lively",
        };
        let request =
            serde_json::json!({"worldId":world,"revision":expected_revision,"value":value})
                .to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        let prior: Option<(String, String, String)> =
            sqlx::query_as("SELECT operation,request,receipt FROM resource_commands WHERE id=?")
                .bind(command)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        let prior = prior
            .map(|(operation, original, receipt)| {
                if operation != "Vigor" || original != request {
                    return Err(Error::Conflict);
                }
                serde_json::from_str::<WorldVigorView>(&receipt).map_err(|_| Error::Storage)
            })
            .transpose()?;
        if !explicit_target {
            if let Some(receipt) = prior {
                return Ok((receipt, true));
            }
        }
        let current: Option<(String, i64, bool)> = sqlx::query_as(
            "SELECT COALESCE(v.value,'Moderate'),COALESCE(v.revision,0),w.singleton IS 1
             FROM worlds w LEFT JOIN world_vigor v ON v.world_id=w.id
             WHERE w.id=? AND (w.singleton=1 OR ?)
             AND NOT EXISTS(SELECT 1 FROM retired_worlds r WHERE r.id=w.id)",
        )
        .bind(world)
        .bind(explicit_target)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let (old, revision, observing) = current.ok_or(if explicit_target {
            Error::Conflict
        } else {
            Error::InvalidInput
        })?;
        if explicit_target {
            let active: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)",
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if active {
                return Err(Error::GateClosed);
            }
        }
        authorize()?;
        if let Some(receipt) = prior {
            return Ok((receipt, observing));
        }
        if revision != expected_revision {
            return Err(Error::Conflict);
        }
        let revision = if old == value {
            revision
        } else {
            let next = revision.checked_add(1).ok_or(Error::Overflow)?;
            sqlx::query("INSERT INTO world_vigor VALUES(?,?,?) ON CONFLICT(world_id) DO UPDATE SET value=excluded.value,revision=excluded.revision").bind(world).bind(value).bind(next).execute(&mut *tx).await.map_err(storage)?;
            next
        };
        let receipt = WorldVigorView {
            world_id: world.into(),
            value: value.into(),
            revision,
        };
        let encoded = serde_json::to_string(&receipt).map_err(|_| Error::Storage)?;
        sqlx::query("INSERT INTO resource_commands VALUES(?,'Vigor',?,?)")
            .bind(command)
            .bind(request)
            .bind(encoded)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok((receipt, observing))
    }
    pub async fn world_vigor(&self, world: &str) -> Result<Vigor, Error> {
        WorldId::parse(world)?;
        let value: Option<String> =
            sqlx::query_scalar("SELECT value FROM world_vigor WHERE world_id=?")
                .bind(world)
                .fetch_optional(&self.pool)
                .await
                .map_err(storage)?;
        match value.as_deref() {
            None | Some("Moderate") => Ok(Vigor::Moderate),
            Some("Calm") => Ok(Vigor::Calm),
            Some("Lively") => Ok(Vigor::Lively),
            _ => Err(Error::Storage),
        }
    }
    pub async fn set_world_vigor(&self, world: &str, vigor: Vigor) -> Result<(), Error> {
        WorldId::parse(world)?;
        let value = match vigor {
            Vigor::Calm => "Calm",
            Vigor::Moderate => "Moderate",
            Vigor::Lively => "Lively",
        };
        sqlx::query("INSERT INTO world_vigor VALUES(?,?,1) ON CONFLICT(world_id) DO UPDATE SET value=excluded.value,revision=world_vigor.revision+1 WHERE world_vigor.value!=excluded.value").bind(world).bind(value).execute(&self.pool).await.map_err(storage)?;
        Ok(())
    }
    pub async fn accept_care(&self, command: &str, world: &str) -> Result<CareAcceptance, Error> {
        uuid(command)?;
        WorldId::parse(world)?;
        let semantic = serde_json::json!({"worldId":world}).to_string();
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some((operation, request, receipt)) = sqlx::query_as::<_, (String, String, String)>(
            "SELECT operation,request,receipt FROM resource_commands WHERE id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return if operation == "QueueCare" && request == semantic {
                serde_json::from_str(&receipt).map_err(|_| Error::Storage)
            } else {
                Err(Error::Conflict)
            };
        }
        if sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM retired_worlds WHERE id=?)")
            .bind(world)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?
        {
            return Err(Error::Conflict);
        }
        let targets:Vec<(String,bool)>=sqlx::query_as("SELECT r.agent_id,r.state='Assessed' AND e.agent_id IS NOT NULL FROM resource_residents r LEFT JOIN resident_energy e USING(agent_id) WHERE r.world_id=? AND NOT EXISTS(SELECT 1 FROM resident_retirements x WHERE x.agent_id=r.agent_id) ORDER BY r.agent_id").bind(world).fetch_all(&mut *tx).await.map_err(storage)?;
        let eligible = u32::try_from(targets.iter().filter(|(_, eligible)| *eligible).count())
            .map_err(|_| Error::Overflow)?;
        let excluded = u32::try_from(targets.len())
            .map_err(|_| Error::Overflow)?
            .checked_sub(eligible)
            .ok_or(Error::Overflow)?;
        let receipt = CareAcceptance {
            command_id: command.into(),
            eligible,
            excluded,
        };
        sqlx::query("INSERT INTO resource_commands VALUES(?,'QueueCare',?,?)")
            .bind(command)
            .bind(semantic)
            .bind(serde_json::to_string(&receipt).map_err(|_| Error::Storage)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        sqlx::query("INSERT INTO care_queue VALUES(?,?,?,?)")
            .bind(command)
            .bind(world)
            .bind(i64::from(eligible))
            .bind(i64::from(excluded))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        for (agent, eligible) in targets {
            sqlx::query("INSERT INTO care_targets VALUES(?,?,?)")
                .bind(command)
                .bind(agent)
                .bind(eligible)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(receipt)
    }
    /// This is an internal persistence port, not IPC admission. C3's exclusive
    /// turn actor calls it at a stopped/joined safe boundary, even after failure.
    pub async fn apply_care_at_boundary(&self, command: &str) -> Result<CareReceipt, Error> {
        uuid(command)?;
        let mut tx = self
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if let Some(count) = sqlx::query_scalar::<_, i64>(
            "SELECT applied_residents FROM care_completions WHERE command_id=?",
        )
        .bind(command)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        {
            return Ok(CareReceipt {
                command_id: command.into(),
                applied_residents: count.try_into().map_err(|_| Error::Storage)?,
            });
        }
        let expected: i64 =
            sqlx::query_scalar("SELECT eligible FROM care_queue WHERE command_id=?")
                .bind(command)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?
                .ok_or(Error::InvalidInput)?;
        let targets=sqlx::query("SELECT t.agent_id,a.stamina_level,e.capacity,e.raw,e.held,e.revision FROM care_targets t JOIN resident_energy e USING(agent_id) JOIN resident_assessments a USING(agent_id) WHERE t.command_id=? AND t.eligible=1 ORDER BY t.agent_id").bind(command).fetch_all(&mut *tx).await.map_err(storage)?;
        if i64::try_from(targets.len()).map_err(|_| Error::Overflow)? != expected {
            return Err(Error::InvariantViolation);
        }
        for r in targets {
            let before = super::energy::restore(&r)?;
            let recovery = mederium_domain::resources::energy::DEFAULT_BALANCE.care(before)?;
            let agent: String = r.get("agent_id");
            sqlx::query("UPDATE resident_energy SET raw=?,revision=? WHERE agent_id=?")
                .bind(recovery.energy.raw())
                .bind(
                    r.get::<i64, _>("revision")
                        .checked_add(1)
                        .ok_or(Error::Overflow)?,
                )
                .bind(&agent)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
            sqlx::query("INSERT INTO care_energy_receipts VALUES(?,?,?,?,?,?,?)")
                .bind(command)
                .bind(agent)
                .bind(before.raw())
                .bind(recovery.energy.raw())
                .bind(before.held())
                .bind(recovery.requested)
                .bind(recovery.applied)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
        }
        sqlx::query("INSERT INTO care_completions VALUES(?,?)")
            .bind(command)
            .bind(expected)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        #[cfg(feature = "diagnostic-dev")]
        self.trace_care(command).await;
        Ok(CareReceipt {
            command_id: command.into(),
            applied_residents: expected.try_into().map_err(|_| Error::Overflow)?,
        })
    }
    pub async fn pending_care_commands(&self, world: &str) -> Result<Vec<String>, Error> {
        WorldId::parse(world)?;
        sqlx::query_scalar("SELECT q.command_id FROM care_queue q WHERE q.world_id=? AND NOT EXISTS(SELECT 1 FROM care_completions c WHERE c.command_id=q.command_id) ORDER BY q.rowid").bind(world).fetch_all(&self.pool).await.map_err(storage)
    }
}
