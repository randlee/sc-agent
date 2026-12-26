use clap::{CommandFactory, FromArgMatches};
use cli::{Cli, Command};
use sc_agent_root::{PlanInput, RunArgs};
use sc_agent_types::{Cancel, Error, error};
use serde_json::Value;
use std::{
    io::{Read, Write},
    sync::Arc,
};
mod cli;
const TOOL: &str = "decidr";
fn main() {
    let cancelled = Arc::new(Cancel::default());
    let flag = cancelled.clone();
    let signal = ctrlc::set_handler(move || flag.cancel())
        .map_err(|error| sc_agent_types::error("decidr.signal", error));
    let parsed = Cli::command()
        .after_help(format!(
            "Installed user docs: {}",
            user_docs_readme().display()
        ))
        .try_get_matches()
        .and_then(|m| Cli::from_arg_matches(&m));
    if let Err(error) = &parsed
        && matches!(
            error.kind(),
            clap::error::ErrorKind::DisplayVersion | clap::error::ErrorKind::DisplayHelp
        )
    {
        if error.print().is_err() {
            std::process::exit(1);
        }
        return;
    }
    let doctor_run = parsed
        .as_ref()
        .is_ok_and(|cli| matches!(cli.command, Command::Doctor));
    let setup = signal.and_then(|()| {
        let environment = std::env::vars_os().collect::<Vec<_>>();
        let repository = sc_agent_log::repository(None)?;
        let logger = sc_agent_log::open_tool_logger(TOOL, |name| {
            sc_agent_log::log_root(name, &environment)
        })?;
        Ok((repository, Arc::new(logger)))
    });
    let value = match setup {
        Err(error) => sc_agent_types::result(Err(error)),
        Ok((repository, logger)) => {
            let outcome = (|| -> Result<Value, Error> {
                let cli = parsed.map_err(|e| error("decidr.usage", e))?;
                let (model, agent_role, input, batch, workers, timeout_secs) = match &cli.command {
                    Command::Models => {
                        return sc_agent_config::model_catalog(
                            TOOL,
                            cli.config_dir.as_deref(),
                            cli.project.as_deref(),
                            &repository,
                            &std::env::vars_os().collect::<Vec<_>>(),
                        );
                    }
                    Command::Doctor => {
                        return sc_agent_root::doctor(
                            TOOL,
                            cli.config_dir.as_deref(),
                            cli.project.as_deref(),
                            &repository,
                            &cancelled,
                        );
                    }
                    Command::Send {
                        model,
                        agent_role,
                        input,
                        batch,
                        workers,
                        timeout_secs,
                    } => (
                        model.clone(),
                        agent_role.clone(),
                        input.clone(),
                        *batch,
                        *workers,
                        *timeout_secs,
                    ),
                };
                let environment: Vec<_> = std::env::vars_os().collect();
                let run = sc_agent_root::decision_run(
                    PlanInput {
                        args: RunArgs {
                            tool: TOOL.into(),
                            model,
                            agent_role,
                            project: cli.project.clone(),
                            config_dir: cli.config_dir.clone(),
                            timeout_secs,
                            workers,
                            base_url: None,
                        },
                        repository: &repository,
                        tool_version: env!("CARGO_PKG_VERSION").into(),
                        mode: "send".into(),
                        environment: environment.clone(),
                        cache: None,
                    },
                    &cancelled,
                    sc_agent_root::keyring(environment, &cancelled),
                    Some(logger.clone()),
                    |effects| effects,
                )?
                .run;
                let sent = (|| -> Result<Value, Error> {
                    cancelled.check()?;
                    let text = match input {
                        Some(path) => std::fs::read_to_string(path)
                            .map_err(|e| error("decidr.input_read", e))?,
                        None => {
                            let (sender, receiver) = crossbeam_channel::bounded(1);
                            std::thread::spawn(move || {
                                let mut text = String::new();
                                let read = std::io::stdin().read_to_string(&mut text).map(|_| text);
                                let _ = sender.send(read);
                            });
                            cancelled
                                .recv(&receiver, "decidr.input_read")?
                                .map_err(|e| error("decidr.input_read", e))?
                        }
                    };
                    if batch {
                        let requests = text
                            .lines()
                            .enumerate()
                            .map(|(i, line)| {
                                serde_json::from_str(line).map_err(|e| {
                                    error("decision.request_parse", format!("line {}: {e}", i + 1))
                                })
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        run.send_batch(&requests, &|_, _| {})
                    } else {
                        run.send(
                            &serde_json::from_str(&text)
                                .map_err(|e| error("decision.request_parse", e))?,
                        )
                    }
                })();
                run.finish(sent)
            })();
            let value = if doctor_run {
                sc_agent_types::result(outcome)
            } else {
                sc_agent_log::report(&logger, outcome)
            };
            // ARCH-21: this root created the Logger, so this root shuts it down after close().
            sc_agent_types::after_failure(value, logger.shutdown(), "log.shutdown")
        }
    };
    let status = if value.get("ok") == Some(&Value::Bool(true)) && !cancelled.is_cancelled() {
        0
    } else {
        1
    };
    if writeln!(std::io::stdout().lock(), "{value}").is_err() {
        std::process::exit(1);
    }
    std::process::exit(status);
}

fn user_docs_readme() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.parent()?
                .parent()
                .map(|root| root.join("share/doc/sc-agent/README.md"))
        })
        .filter(|path| path.is_file())
        .unwrap_or_else(|| "crates/sc-agent-py/python/sc_agent/docs/README.md".into())
}
