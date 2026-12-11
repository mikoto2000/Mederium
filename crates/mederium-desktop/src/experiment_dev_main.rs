#[cfg(windows)]
#[tokio::main]
async fn main() -> std::process::ExitCode {
    mederium_desktop::run_experiment_worker().await
}

#[cfg(not(windows))]
fn main() {}
