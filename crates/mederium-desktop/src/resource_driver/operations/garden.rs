use super::*;
use crate::{
    generation2::garden_management::{
        garden_definitions_in, garden_versions_in, GardenEdit, GardenTarget, GardenVersions,
    },
    resource_management::ResourceChange,
};

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) async fn correct_garden_world(
        &self,
        world: &str,
        versions: GardenVersions,
        markdown: &str,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.check_context(context, &lease)?;
        self.observe_stopped(&mut state).await?;
        if state.run.state() != RunState::Stopped || versions.applied_revision <= 0 {
            return Err(Error::GateClosed);
        }
        self.store
            .correct_definition_guarded(
                crate::generation2::DefinitionTarget::World,
                world,
                versions.applied_revision,
                markdown,
                Some(versions.accepted_revision),
                || {
                    if self.context_is_current(context) && lease.is_current() {
                        Ok(())
                    } else {
                        Err(Error::GateClosed)
                    }
                },
            )
            .await
    }

    pub(crate) async fn edit_garden_definition(
        &self,
        command: &str,
        target: &GardenTarget,
        versions: GardenVersions,
        edit: GardenEdit,
        context: &OperationContext,
    ) -> Result<(), Error> {
        let lease = match self.lease() {
            Ok(lease) => Some(lease),
            Err(Error::Conflict) => None,
            Err(error) => return Err(error),
        };
        let mut tx = self
            .store
            .resources()
            .pool
            .begin_with("BEGIN IMMEDIATE")
            .await
            .map_err(storage)?;
        if !self.context_is_current(context) {
            return Err(Error::GateClosed);
        }
        if versions.applied_revision <= 0 {
            return Err(Error::InvalidInput);
        }
        let (mut world, place) = garden_definitions_in(&mut tx, target)
            .await?
            .ok_or(Error::Conflict)?;
        let (change, key, revision, observing) = match (edit, place) {
            (
                GardenEdit::World {
                    name,
                    interval_seconds,
                },
                None,
            ) => {
                let observing: bool =
                    sqlx::query_scalar("SELECT singleton IS 1 FROM worlds WHERE id=?")
                        .bind(&world.id)
                        .fetch_one(&mut *tx)
                        .await
                        .map_err(storage)?;
                let key = format!("world:{}", world.id);
                let revision = world.revision;
                world.revision = versions.applied_revision;
                world.name = name;
                world.interval_seconds = interval_seconds;
                (ResourceChange::World(world), key, revision, observing)
            }
            (GardenEdit::Place { name, markdown }, Some(mut place)) => {
                let observing: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM selected_observation_place WHERE id=? AND world_id=?)",
                )
                .bind(&place.id)
                .bind(&place.world_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
                let key = format!("place:{}", place.id);
                let revision = place.revision;
                place.revision = versions.applied_revision;
                place.name = name;
                place.markdown = markdown;
                (ResourceChange::Place(place), key, revision, observing)
            }
            _ => return Err(Error::InvalidInput),
        };
        let replay: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pending_commands WHERE id=?)")
                .bind(command)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if !replay {
            let (current, pending) = garden_versions_in(&mut tx, &key, revision).await?;
            if pending
                || current.accepted_revision != versions.accepted_revision
                || current.applied_revision != versions.applied_revision
            {
                return Err(Error::Conflict);
            }
        }
        let turn_active: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM simulation_turns WHERE outcome IS NULL)",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        // A live turn already owns the next management boundary. Other leased
        // work can reject here without introducing a new driver wake or care.
        if !replay && lease.is_some() == turn_active {
            return Err(Error::GateClosed);
        }
        if !self.context_is_current(context) {
            return Err(Error::GateClosed);
        }
        Generation2Store::accept_resource_change_in(
            &mut tx,
            command,
            change,
            versions.accepted_revision,
            versions.applied_revision,
        )
        .await?;
        if !replay && !observing && lease.is_some() {
            Generation2Store::apply_management_targets_in(&mut tx, Some(&key)).await?;
            let applied: bool =
                sqlx::query_scalar("SELECT status='Applied' FROM pending_commands WHERE id=?")
                    .bind(command)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(storage)?;
            if !applied {
                return Err(Error::Conflict);
            }
        }
        tx.commit().await.map_err(storage)?;
        if !replay && observing && lease.is_some() && self.context_is_current(context) {
            // Keep the lease through the selected boundary so a concurrent
            // scope switch cannot redirect its care or other pending work.
            let applied = self.care_boundary().await;
            drop(lease);
            self.wake.notify_one();
            return applied;
        }
        Ok(())
    }
}
