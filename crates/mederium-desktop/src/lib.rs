//! Native storage, credentials, transport and composition.
#[cfg(feature = "desktop-shell")]
mod application;
pub mod catalog;
pub mod credentials;
pub mod driver;
pub mod management;
pub mod process_lock;
pub mod storage;
pub mod turns;
#[cfg(feature = "desktop-shell")]
pub use application::run;
