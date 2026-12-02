//! Shared native catalog pool ownership; lifecycle authority is separate.
/// The application owns the OS datastore lock and composes one shared pool.
pub struct SqliteStore {
    pub(crate) pool: sqlx::SqlitePool,
}
