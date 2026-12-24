use super::*;
use crate::{
    catalog::Catalog,
    resident_portability::{Definition, DefinitionOrigin},
    resident_transfer::DestinationGuard,
};

impl<C: Clock + Send + Sync, D: RandomSource + Send> ResourceDriver<C, D> {
    pub(crate) async fn definition_file_catalog(
        &self,
        target: &DestinationGuard,
        context: &OperationContext,
    ) -> Result<Catalog, Error> {
        let lease = self.lease()?;
        let mut state = self.state.lock().await;
        self.observe_epoch(&mut state);
        self.check_context(context, &lease)?;
        if state.run.state() != RunState::Stopped || state.run.run_intent() {
            return Err(Error::GateClosed);
        }
        let catalog = self.store.catalog().await?;
        self.check_context(context, &lease)?;
        if !catalog.world.as_ref().is_some_and(|world| {
            world.id == target.world_id && world.revision == target.world_revision
        }) || !catalog.place.as_ref().is_some_and(|place| {
            place.id == target.place_id
                && place.world_id == target.world_id
                && place.revision == target.place_revision
        }) {
            return Err(Error::Conflict);
        }
        Ok(catalog)
    }

    pub(crate) async fn capture_definition_file(
        &self,
        target: &DestinationGuard,
        context: &OperationContext,
        resident_id: &str,
        resident_revision: i64,
    ) -> Result<(Definition, DefinitionOrigin), Error> {
        let catalog = self.definition_file_catalog(target, context).await?;
        let agent = catalog
            .agents
            .into_iter()
            .find(|agent| {
                agent.id == resident_id
                    && agent.world_id == target.world_id
                    && agent.revision == resident_revision
            })
            .ok_or(Error::Conflict)?;
        let origin = DefinitionOrigin {
            source_store_id: self.store.definition_file_store_id().await?,
            source_world_id: agent.world_id.clone(),
            source_place_id: Some(target.place_id.clone()),
            source_resident_id: agent.id.clone(),
        };
        Ok((Definition::from_agent(&agent)?, origin))
    }
}
