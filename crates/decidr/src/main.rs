use clap::Parser;
use cli::{Cli, Command};
use serde_json::Value;
use std::{
    io::{Read, Write},
    sync::{Arc, mpsc},
};
mod cli;
const TOOL: &str = "decidr";
fn main() {
    let cancelled = Arc::new(sc_agent::Cancel::default());
    let flag = cancelled.clone();
    let signal = ctrlc::set_handler(move || flag.cancel())
        .map_err(|error| sc_agent_types::error("decidr.signal", error));
    let parsed = Cli::try_parse();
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
    let doctor = parsed
        .as_ref()
        .is_ok_and(|cli| matches!(cli.command, Command::Doctor));
    let value = match signal.and_then(|()| sc_agent::default_logger(TOOL)) {
        Err(error) => sc_agent_types::result(Err(error)),
        Ok(logger) => {
            let logger = Arc::new(logger);
            let outcome = (|| -> Result<Value, sc_agent_types::Error> {
                let cli = parsed.map_err(|e| sc_agent_types::error("decidr.usage", e))?;
                let (model, agent_role, input, batch, workers, timeout_secs) = match cli.command {
                    Command::Models => {
                        return sc_agent::model_catalog(
                            TOOL,
                            cli.config_dir.as_deref(),
                            cli.project.as_deref(),
                        );
                    }
                    Command::Doctor => {
                        return sc_agent::doctor(
                            TOOL,
                            cli.config_dir.as_deref(),
                            cli.project.as_deref(),
                        );
                    }
                    Command::Send {
                        model,
                        agent_role,
                        input,
                        batch,
                        workers,
                        timeout_secs,
                    } => (model, agent_role, input, batch, workers, timeout_secs),
                };
                let run = sc_agent::Run::new(
                    sc_agent_config::RunArgs {
                        tool: TOOL.into(),
                        agent_role,
                        model,
                        project: cli.project,
                        config_dir: cli.config_dir,
                        timeout_secs,
                        workers,
                        base_url: None,
                    },
                    Some(logger.clone()),
                    cancelled.clone(),
                )?;
                cancelled.check()?;
                let text = match input {
                    Some(path) => std::fs::read_to_string(path)
                        .map_err(|e| sc_agent_types::error("decidr.input_read", e))?,
                    None => {
                        let (sender, receiver) = mpsc::sync_channel(1);
                        std::thread::spawn(move || {
                            let mut text = String::new();
                            let read = std::io::stdin().read_to_string(&mut text).map(|_| text);
                            let _ = sender.send(read);
                        });
                        cancelled
                            .recv(&receiver, "decidr.input_read")?
                            .map_err(|e| sc_agent_types::error("decidr.input_read", e))?
                    }
                };
                if batch {
                    let requests = text
                        .lines()
                        .enumerate()
                        .map(|(i, line)| {
                            serde_json::from_str(line).map_err(|e| {
                                sc_agent_types::error(
                                    "decision.request_parse",
                                    format!("line {}: {e}", i + 1),
                                )
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    run.send_batch(&requests, &|_, _| {})
                } else {
                    run.send(
                        &serde_json::from_str(&text)
                            .map_err(|e| sc_agent_types::error("decision.request_parse", e))?,
                    )
                }
            })();
            let value = if doctor {
                sc_agent_types::result(outcome)
            } else {
                sc_agent_log::report(&logger, outcome)
            };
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
