//! Research-only JSON Lines endpoint. No Worker, provider, credentials or ledger.
use super::{
    isolation::Trial,
    rejected, research_format,
    research_seed::{canonical, Envelope, CAPABILITY, SCHEMA},
    research_store::Store,
    Error, NoParams, Request, MAX_LINE, VERSION,
};
use serde_json::{json, Value};
use std::{
    ffi::{OsStr, OsString},
    io::{self, BufRead, Read, Write},
    process::ExitCode,
};
use uuid::Uuid;

pub(super) fn run(
    experiment: Uuid,
    trial_id: Uuid,
    mut args: impl Iterator<Item = OsString>,
) -> ExitCode {
    let reopen = match args.next() {
        None => false,
        Some(flag) if flag == OsStr::new("--reopen") && args.next().is_none() => true,
        _ => return ExitCode::FAILURE,
    };
    let opened = Trial::claim_research(experiment, trial_id, reopen)
        .and_then(|trial| Store::new(trial, trial_id, !reopen));
    let store = match opened {
        Ok(store) => store,
        Err(error) => {
            eprintln!(
                "{}",
                if error == Error::Conflict {
                    "IdConflict"
                } else {
                    "ResearchUnavailable"
                }
            );
            return ExitCode::FAILURE;
        }
    };
    match serve(store, trial_id, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn serve(
    store: Store,
    trial_id: Uuid,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut revision = 0;
    loop {
        let mut line = Vec::new();
        if (&mut input)
            .take((MAX_LINE + 1) as u64)
            .read_until(b'\n', &mut line)?
            == 0
        {
            return Ok(());
        }
        let invalid = line.len() > MAX_LINE || !line.ends_with(b"\n");
        let mut shutdown = false;
        let response = if invalid {
            rejected(None, revision, "InvalidInput")
        } else {
            match serde_json::from_slice::<Request<'_>>(&line) {
                Ok(request)
                    if request.protocol_version == VERSION
                        && request.trial_id == trial_id
                        && !request.operation_id.is_nil() =>
                {
                    #[cfg(test)]
                    super::ir06::hit(&format!("begin {}", request.operation_id));
                    let result = execute(&store, &request);
                    #[cfg(test)]
                    super::ir06::hit(&format!("end {}", request.operation_id));
                    match result {
                        Ok(value) => {
                            if request.method == "researchInitialize"
                                || value.get("state").and_then(Value::as_str)
                                    == Some("ReadyStopped")
                            {
                                revision = 1;
                            }
                            shutdown = request.method == "shutdown";
                            json!({"operationId":request.operation_id,"stateRevision":revision,
                                "status":"completed","result":value})
                        }
                        Err(code) => rejected(Some(request.operation_id), revision, code),
                    }
                }
                _ => rejected(None, revision, "InvalidInput"),
            }
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
        if invalid || shutdown {
            return Ok(());
        }
    }
}

fn execute(store: &Store, request: &Request<'_>) -> Result<Value, &'static str> {
    const SAFE: &[&str] = &[
        "hello",
        "status",
        "researchPrepare",
        "researchInitialize",
        "researchObserve",
        "pause",
        "stop",
        "shutdown",
    ];
    if !SAFE.contains(&request.method) {
        return Err("ResearchExecutionDisabled");
    }
    if request
        .expected_revision
        .is_some_and(|revision| revision > 1)
        || (matches!(request.method, "researchInitialize" | "researchPrepare")
            && request.expected_revision != Some(0))
    {
        return Err("RevisionMismatch");
    }
    if request.method == "researchInitialize" {
        let raw: Value = serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        let envelope: Envelope =
            serde_json::from_str(request.params.get()).map_err(|_| "InvalidInput")?;
        if canonical(&raw).map_err(|_| "InvalidInput")?
            != canonical(&envelope).map_err(|_| "InvalidInput")?
        {
            return Err("InvalidInput");
        }
        return store.install(request.operation_id, envelope).map_err(code);
    }
    serde_json::from_str::<NoParams>(request.params.get()).map_err(|_| "InvalidInput")?;
    match request.method {
        "hello" => Ok(json!({"protocolVersion":VERSION,"schema":SCHEMA,
            "capabilities":SAFE,"researchCapability":CAPABILITY,"format":research_format::VERSION,
            "canAdvance":false,"realApi":false})),
        "researchPrepare" => store.prepare().map_err(code),
        "status" | "researchObserve" | "pause" | "stop" | "shutdown" => {
            store.status().map_err(code)
        }
        _ => Err("ResearchExecutionDisabled"),
    }
}

fn code(error: Error) -> &'static str {
    match error {
        Error::Conflict => "IdConflict",
        Error::InvalidInput => "InvalidResearchSeed",
        Error::GateClosed => "ResearchUnavailable",
        _ => "ResearchStorage",
    }
}
