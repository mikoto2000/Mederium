//! Native storage, credentials, transport and composition.
#[cfg(all(feature = "app-shell", feature = "memory-inspector"))]
compile_error!("Build the standard application and memory inspector separately");
#[cfg(feature = "memory-dev")]
mod memory_dev_application;
#[cfg(feature = "memory-dev")]
pub use memory_dev_application::run as run_memory_inspector;
#[cfg(feature = "app-shell")]
mod application;
pub mod budget_calendar;
pub mod catalog;
pub mod credential_commands;
#[cfg(any(feature = "app-shell", test))]
mod credential_input;
mod credential_lease;
pub mod credentials;
#[cfg(feature = "app-shell")]
mod development_storage;
#[cfg(feature = "diagnostic-dev")]
mod diagnostic;
#[cfg(all(
    windows,
    any(feature = "app-shell", feature = "local-evaluation-cli", test)
))]
mod local_evaluation;
#[cfg(all(
    feature = "local-evaluation-cli",
    not(all(windows, target_arch = "x86_64"))
))]
compile_error!("The local evaluation CLI requires Windows x64");
#[cfg(all(
    feature = "local-evaluation-cli",
    any(
        feature = "app-shell",
        feature = "experiment-dev",
        feature = "memory-inspector",
        feature = "decision-measurement"
    )
))]
compile_error!("Build the local evaluation CLI separately from the desktop and DEV binaries");
#[cfg(all(windows, feature = "local-evaluation-cli"))]
pub use local_evaluation::cli::run as run_local_evaluation_cli;
#[cfg(all(feature = "decision-measurement", feature = "app-shell"))]
compile_error!("Build the offline decision measurement tool separately from the product");
#[cfg(feature = "decision-measurement")]
pub mod decision_measurement;
pub mod dispatch_permit;
#[cfg(all(
    feature = "experiment-dev",
    any(
        feature = "app-shell",
        feature = "memory-inspector",
        feature = "secret-boundary-proof",
        feature = "playable-proof"
    )
))]
compile_error!("Build the experiment worker separately from the product and other DEV binaries");
#[cfg(all(feature = "experiment-dev", not(windows)))]
compile_error!("The experiment worker requires Windows trial isolation");
#[cfg(all(feature = "experiment-dev", windows))]
mod experiment;
#[cfg(all(feature = "experiment-dev", windows))]
pub use experiment::run as run_experiment_worker;
pub mod generation2;
pub mod inference_mode;
pub mod input_token_count;
mod local_jsonl;
pub mod memory;
pub mod memory_trait_contract;
pub mod model_catalog;
pub mod network_observation;
#[cfg(windows)]
pub mod network_watch;
pub mod observation_companion;
#[cfg(windows)]
pub mod power;
pub mod process_lock;
pub mod profile;
#[cfg(test)]
#[path = "../tests/support/profile_environment.rs"]
mod profile_environment;
#[cfg(test)]
mod purpose_contract;
pub mod resident_transfer;
pub mod resource_binding;
pub mod resource_decision_contract;
#[cfg(all(test, feature = "diagnostic-dev"))]
#[path = "../tests/support/resource_diagnostic.rs"]
mod resource_diagnostic_tests;
pub mod resource_driver;
#[cfg(test)]
#[path = "../tests/support/resource_fake_wire.rs"]
pub(crate) mod resource_fake_wire_tests;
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
pub mod scene_storage;
pub mod stamina_contract;
pub mod storage;
#[cfg(test)]
mod test_support;
pub mod transport;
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

pub mod resident_portability;
#[cfg(any(test, all(windows, feature = "app-shell")))]
mod world_set;
