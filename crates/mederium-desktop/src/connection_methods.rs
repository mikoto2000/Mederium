//! Observed activity compatibility is separate from authorization to dispatch.
use crate::storage::SqliteStore;
use mederium_domain::Error;
use serde::Serialize;
use sqlx::Row;
fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionMethodView {
    pub profile_id: String,
    pub requests: bool,
    pub tokens: bool,
    pub reason: String,
}
impl SqliteStore {
    pub async fn connection_methods(&self) -> Result<Vec<ConnectionMethodView>, Error> {
        let rows=sqlx::query("SELECT e.profile_id,e.requests,e.tokens,e.reason FROM connection_method_evidence e JOIN model_profiles p ON p.id=e.profile_id JOIN connections c ON c.id=p.connection_id WHERE p.revision=e.profile_revision AND c.revision=e.connection_revision AND e.contract_revision=(SELECT max(revision) FROM model_contract_versions WHERE profile_id=e.profile_id)").fetch_all(&self.pool).await.map_err(storage)?;
        Ok(rows
            .into_iter()
            .map(|row| ConnectionMethodView {
                profile_id: row.get(0),
                requests: row.get(1),
                tokens: row.get(2),
                reason: row.get(3),
            })
            .collect())
    }
}
