//! Owner-bound initial memory stored with the world or resident acceptance.
use super::*;
#[cfg(test)]
use crate::generation2::initial_memory_storage::{read_in, InitialMemory};
use crate::world_set::initial_memory_archive::Decoded;
use std::collections::BTreeMap;

pub(crate) struct ExportedMemory {
    pub bodies: BTreeMap<String, String>,
    pub revisions: BTreeMap<String, i64>,
}

pub(super) async fn capture_selected_in(
    tx: &mut Transaction<'_, Sqlite>,
    scope: &Scope,
    selected: &HashMap<String, String>,
) -> Result<ExportedMemory, Error> {
    let mut bodies = BTreeMap::new();
    let mut revisions = BTreeMap::new();
    let mut total = 0;
    for (owner, key) in selected {
        crate::generation2::resident_capture::check_resident_quiescent(tx, &scope.world_id, owner)
            .await?;
        let (revision, body) =
            crate::memory::transfer_snapshot::committed_body_in(tx, owner).await?;
        if body.len() > world_set::BODY_LIMIT {
            return Err(Error::InvalidInput);
        }
        total += body.len();
        if total > world_set::FILE_LIMIT {
            return Err(Error::InvalidInput);
        }
        revisions.insert(key.clone(), revision);
        if !body.is_empty() {
            bodies.insert(key.clone(), body);
        }
    }
    Ok(ExportedMemory { bodies, revisions })
}

impl Generation2Store {
    pub(crate) async fn inspect_initial_world_set(
        &self,
        package: &Decoded,
        scope: Option<&Scope>,
    ) -> Result<(bool, Option<Receipt>), Error> {
        self.inspect_world_set(package.package(), package.fingerprint(), scope)
            .await
    }

    pub(crate) async fn accept_initial_world_set(
        &self,
        package: &Decoded,
        acceptance: Acceptance<'_>,
        new_id: impl FnMut() -> Uuid + Send,
        authorize: impl Fn() -> Result<(), Error> + Send,
    ) -> Result<Receipt, Error> {
        self.accept_world_set_intake(
            Intake {
                definitions: package.package(),
                fingerprint: package.fingerprint(),
                initial_memory: Some(package),
            },
            acceptance,
            new_id,
            authorize,
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn read_initial_world_memory(
        &self,
        world_id: &str,
        resident_id: &str,
    ) -> Result<Option<InitialMemory>, Error> {
        let mut tx = self.resources().pool.begin().await.map_err(storage)?;
        read_in(&mut tx, world_id, resident_id).await
    }
}
