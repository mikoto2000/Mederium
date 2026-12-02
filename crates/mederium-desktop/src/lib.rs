//! Native storage, credentials, transport and composition.
#[cfg(all(feature = "app-shell", feature = "memory-inspector"))]
compile_error!("Build the standard application and memory inspector separately");
#[cfg(feature = "memory-dev")]
mod memory_dev_application;
#[cfg(feature = "memory-dev")]
pub use memory_dev_application::run as run_memory_inspector;
#[cfg(feature = "app-shell")]
mod application;
mod budget_activity;
pub mod budget_amounts;
pub mod budget_calendar;
pub mod budget_calendar_storage;
mod budget_debt;
pub mod budget_definitions;
pub mod budget_management;
pub mod budget_overview;
pub mod budget_periods;
pub mod budget_timezone;
pub mod catalog;
pub mod connection_holds;
pub mod connection_methods;
#[cfg(all(test, windows))]
mod counted_tls_tests;
pub mod credential_commands;
#[cfg(any(feature = "app-shell", test))]
mod credential_input;
mod credential_lease;
pub mod credentials;
#[cfg(feature = "app-shell")]
mod development_storage;
pub mod dispatch_permit;
pub mod driver;
pub mod fee_facts;
pub mod generation2;
pub mod inference_binding;
pub mod inference_evidence;
pub mod inference_mode;
pub mod input_token_count;
pub mod management;
pub mod memory;
pub mod model_catalog;
pub mod model_contract;
pub mod model_contract_storage;
pub mod money_policy;
pub mod native_gateway;
pub mod network_observation;
#[cfg(windows)]
pub mod network_watch;
#[cfg(windows)]
pub mod power;
pub mod process_lock;
pub mod profile;
#[cfg(test)]
#[path = "../tests/support/profile_environment.rs"]
mod profile_environment;
mod purpose_contract;
pub mod reconciliation;
pub mod resource_binding;
pub mod resource_decision_contract;
pub mod resource_driver;
pub mod resource_gateway;
pub mod resource_ledger;
pub mod resource_management;
pub mod resource_model;
pub mod resource_payload;
pub mod resource_player;
pub mod resource_probe;
pub mod resource_response;
pub mod resource_stamina_retry;
pub mod resource_turn_runner;
pub mod response_contract;
pub mod responses_payload;
pub mod route_consents;
pub mod route_policy;
pub mod runtime;
pub mod stamina_contract;
pub mod storage;
pub mod transport;
pub mod transport_evidence;
pub mod turns;
#[cfg(any(feature = "app-shell", test))]
mod usage_export;
#[cfg(any(feature = "app-shell", feature = "memory-dev", test))]
mod webview_security;
#[cfg(all(windows, feature = "app-shell", feature = "secret-boundary-proof"))]
pub use application::configure_secret_verification_webview;
#[cfg(all(windows, feature = "app-shell", feature = "playable-proof"))]
pub use application::configure_secret_verification_webview as configure_recording_verification_webview;
#[cfg(all(test, feature = "app-shell"))]
mod worktree_identity;
#[cfg(feature = "app-shell")]
pub use application::run;
#[cfg(all(feature = "app-shell", feature = "playable-proof"))]
pub use application::{recording_verification_builder, recording_verification_context};
#[cfg(all(feature = "app-shell", feature = "secret-boundary-proof"))]
pub use application::{secret_verification_builder, secret_verification_context};
mod avatar;
