//! Native storage, credentials, transport and composition.
#[cfg(feature = "app-shell")]
mod application;
pub mod catalog;
pub mod credentials;
#[cfg(feature = "app-shell")]
mod development_storage;
pub mod driver;
pub mod management;
#[cfg(windows)]
pub mod power;
pub mod process_lock;
pub mod runtime;
pub mod storage;
pub mod turns;
#[cfg(all(test, feature = "app-shell"))]
mod worktree_identity;
#[cfg(feature = "app-shell")]
pub use application::run;
