#[cfg(windows)]
fn main() -> std::process::ExitCode {
    // DEV runs the product gateway and experiment admission on the same
    // dispatch task. Keep the Windows worker stack independent of caller env.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 * 1024 * 1024)
        .build();
    match runtime {
        Ok(runtime) => runtime.block_on(mederium_desktop::run_experiment_worker()),
        Err(_) => std::process::ExitCode::FAILURE,
    }
}

#[cfg(not(windows))]
fn main() {}
