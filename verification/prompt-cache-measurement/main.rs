use std::{io, process::ExitCode};

fn main() -> ExitCode {
    if std::env::args_os().len() != 1 {
        println!(r#"{{"input":"invalid"}}"#);
        return ExitCode::from(2);
    }
    match mederium_desktop::decision_measurement::inspect(io::stdin().lock()) {
        Some(observation) => match serde_json::to_writer(io::stdout().lock(), &observation) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        None => {
            println!(r#"{{"input":"invalid"}}"#);
            ExitCode::from(2)
        }
    }
}
