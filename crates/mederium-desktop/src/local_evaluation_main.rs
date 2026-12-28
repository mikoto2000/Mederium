fn main() -> std::process::ExitCode {
    // Set both entry and executor stacks explicitly, including debug builds.
    let run = std::thread::Builder::new()
        .name("local-evaluation".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(mederium_desktop::run_local_evaluation_cli);
    match run {
        Ok(worker) => worker.join().unwrap_or(std::process::ExitCode::FAILURE),
        Err(_) => {
            eprintln!("{}", r#"{"error":"EvaluationWorkerUnavailable"}"#);
            std::process::ExitCode::FAILURE
        }
    }
}
