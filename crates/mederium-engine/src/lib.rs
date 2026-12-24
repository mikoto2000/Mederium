//! Application use cases and runtime independent ports.
pub mod garden_evaluation;
pub mod inference;
pub mod management;
pub mod random;
pub mod resource_turn;
pub mod turn;
use mederium_domain::{
    configuration::{Agent, Place, World},
    Error,
};

pub trait Clock {
    fn monotonic_millis(&self) -> u64;
    fn accounting_utc_seconds(&self) -> Result<i64, Error>;
}
pub trait RandomSource {
    fn next_u64(&mut self) -> Result<u64, Error>;
}

#[allow(async_fn_in_trait)]
pub trait ConfigurationStore {
    async fn save_world(&self, world: &World) -> Result<(), Error>;
    async fn save_place(&self, place: &Place) -> Result<(), Error>;
    async fn save_agent(&self, agent: &Agent) -> Result<(), Error>;
}

/// Domain validation remains shared by native and fake stores.
pub async fn save_world<S: ConfigurationStore>(store: &S, world: &World) -> Result<(), Error> {
    world.validate()?;
    store.save_world(world).await
}
