//! Shared catalog pool and stopped boundary, with the retiring implementation isolated.
mod pool;
pub use pool::SqliteStore;
mod lifecycle;
pub(crate) use lifecycle::ensure_stopped_in;
mod legacy_financial;
#[cfg(test)]
pub(crate) use legacy_financial::MIGRATIONS;
