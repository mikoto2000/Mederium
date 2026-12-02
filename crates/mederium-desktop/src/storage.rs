//! Shared native catalog pool and stopped boundary for generation 2.
mod pool;
pub use pool::SqliteStore;
mod lifecycle;
pub(crate) use lifecycle::ensure_stopped_in;
