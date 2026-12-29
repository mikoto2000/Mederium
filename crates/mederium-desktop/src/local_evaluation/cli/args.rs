use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Args {
    pub workspace: PathBuf,
    pub command: Command,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Command {
    Init,
    #[cfg(feature = "local-evaluation-fixture")]
    FixtureSetup,
    Synthetic,
    Preview(PathBuf),
    Start {
        plan: PathBuf,
        confirmation: String,
    },
    Status(String),
    Stop(String),
    History(usize),
    ResumePreview {
        kind: Kind,
        id: String,
    },
    Resume {
        kind: Kind,
        id: String,
        confirmation: String,
    },
    Publish {
        kind: Kind,
        id: String,
        confirmation: String,
    },
    PrepareSingle(PathBuf),
    ConfigApply(PathBuf),
    CredentialSet(String),
    CredentialDelete(String),
    Route {
        connection: String,
        interface: Option<u32>,
    },
    ModelCheck {
        profile: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Single,
    Comparison,
}

pub(super) fn parse(raw: &[String]) -> Result<Args, &'static str> {
    let args: Vec<_> = raw.iter().map(String::as_str).collect();
    let ["--workspace", workspace, rest @ ..] = args.as_slice() else {
        return Err("WorkspaceRequired");
    };
    if workspace.is_empty() {
        return Err("WorkspaceRequired");
    }
    let command = match *rest {
        ["init"] => Command::Init,
        #[cfg(feature = "local-evaluation-fixture")]
        ["fixture", "setup"] => Command::FixtureSetup,
        ["start", "synthetic"] => Command::Synthetic,
        ["preview", "--plan", plan] => Command::Preview(plan.into()),
        ["start", "--plan", plan, "--confirm", confirmation, "--confirm-unmetered"] => {
            Command::Start {
                plan: plan.into(),
                confirmation: confirmation.into(),
            }
        }
        ["status", id] => Command::Status(id.into()),
        ["stop", id] => Command::Stop(id.into()),
        ["history"] => Command::History(0),
        ["history", "--offset", offset] => {
            Command::History(offset.parse().map_err(|_| "InvalidOffset")?)
        }
        ["resume-preview", kind, id] => Command::ResumePreview {
            kind: scope(kind)?,
            id: id.into(),
        },
        ["resume", kind, id, "--confirm", confirmation, "--confirm-unmetered"] => Command::Resume {
            kind: scope(kind)?,
            id: id.into(),
            confirmation: confirmation.into(),
        },
        ["publish", kind, id, "--confirm", confirmation] => Command::Publish {
            kind: scope(kind)?,
            id: id.into(),
            confirmation: confirmation.into(),
        },
        ["prepare-single", "--plan", plan] => Command::PrepareSingle(plan.into()),
        ["config", "apply", "--file", file] => Command::ConfigApply(file.into()),
        ["credential", "set", connection] => Command::CredentialSet(connection.into()),
        ["credential", "delete", connection] => Command::CredentialDelete(connection.into()),
        ["route", "review", connection] => Command::Route {
            connection: connection.into(),
            interface: None,
        },
        ["route", "review", connection, "--interface", interface] => {
            let index = interface
                .parse()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("InvalidInterface")?;
            Command::Route {
                connection: connection.into(),
                interface: Some(index),
            }
        }
        ["model", "check", profile, "--confirm-unmetered"] => Command::ModelCheck {
            profile: profile.into(),
        },
        _ => return Err("InvalidArguments"),
    };
    Ok(Args {
        workspace: (*workspace).into(),
        command,
    })
}

fn scope(value: &str) -> Result<Kind, &'static str> {
    match value {
        "single" => Ok(Kind::Single),
        "comparison" => Ok(Kind::Comparison),
        _ => Err("InvalidEvaluationKind"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_command(raw: &str) -> Result<Command, &'static str> {
        let args = format!(r"--workspace F:\eval {raw}");
        parse(
            &args
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
        .map(|args| args.command)
    }

    #[test]
    fn local_and_remote_operations_have_distinct_arguments() {
        assert_eq!(parse_command("start synthetic"), Ok(Command::Synthetic));
        assert_eq!(
            parse_command("start --plan test.json --confirm digest --confirm-unmetered"),
            Ok(Command::Start {
                plan: "test.json".into(),
                confirmation: "digest".into()
            })
        );
        assert!(parse_command("start --plan test.json --confirm digest").is_err());
        assert!(parse_command("start synthetic --confirm-unmetered").is_err());
        assert!(parse_command("resume comparison id --confirm digest").is_err());
        assert!(parse_command("publish comparison id --confirm digest").is_ok());
    }

    #[test]
    fn secrets_and_ambiguous_commands_are_rejected() {
        assert!(parse_command("credential set connection").is_ok());
        assert!(parse_command("credential set connection secret").is_err());
        assert!(parse_command("status id stop id").is_err());
        assert!(parse_command("history --offset -1").is_err());
        assert!(parse_command("route review connection --interface 0").is_err());
    }

    #[test]
    fn path_arguments_preserve_spaces() {
        let args = [
            "--workspace",
            r"F:\new workspace",
            "preview",
            "--plan",
            "my plans/p.json",
        ]
        .map(str::to_owned);
        assert_eq!(
            parse(&args).unwrap().workspace,
            PathBuf::from(r"F:\new workspace")
        );
        assert_eq!(
            parse(&args).unwrap().command,
            Command::Preview("my plans/p.json".into())
        );
    }
}
