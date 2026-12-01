use clap::Parser;
use cli::{Cli, Command};
use sc_agent_config::{DoctorInput, PlanInput, Probe, ResolvedRun, RunArgs, os_keyring, plan_run};
use sc_agent_types::{
    Cancel, Decision, Error, Failure, Holdoffs, Repository, ResolveFn, Resolved, ResolvedMemo,
    RunIdentity, RuntimeParts, SendEffects, Wire, error,
};
use serde_json::Value;
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, mpsc},
};
mod cli;
const TOOL: &str = "decidr";
fn failure(failure: Failure) -> Error {
    match failure {
        Failure::Timeout(error) | Failure::Other(error) => error,
    }
}
fn models_of(wire: Wire) -> sc_agent_types::Request {
    match wire {
        Wire::Jev => sc_decision_systemone::models_request(),
        Wire::Chat => sc_openai::models_request(),
        Wire::Messages => sc_anthropic::models_request(),
    }
}
fn shape(wire: Wire) -> Box<dyn Decision> {
    match wire {
        Wire::Jev => sc_decision_systemone::decision(),
        Wire::Chat => sc_openai::decision(),
        Wire::Messages => sc_anthropic::decision(),
    }
}
/// REQ-SAG-0503: the doctor report plus a warning for every listed model in no model row.
fn doctor(cli: &Cli, repository: &Repository, cancel: &Arc<Cancel>) -> Result<Value, Error> {
    let send = sc_agent_http::sender(cancel);
    sc_agent_config::doctor_with_warnings(
        &DoctorInput {
            tool: TOOL,
            config_dir: cli.config_dir.as_deref(),
            project: cli.project.as_deref(),
            repository,
            keyring: &os_keyring,
        },
        &|probe: &Probe| {
            let reply =
                send(&models_of(probe.wire), &probe.target, probe.timeout).map_err(failure)?;
            sc_agent_types::model_ids(&reply)
        },
    )
}
struct SendArgs {
    model: Option<String>,
    agent_role: String,
    timeout_secs: Option<f64>,
    workers: Option<i64>,
}
/// Plan the run now; the provider, key and project are resolved at the first send.
fn parts(
    cli: &Cli,
    args: SendArgs,
    repository: &Repository,
    cancel: &Arc<Cancel>,
) -> Result<RuntimeParts<dyn Decision>, Error> {
    let environment: Vec<_> = std::env::vars_os().collect();
    let plan = plan_run(PlanInput {
        args: RunArgs {
            tool: TOOL.into(),
            agent_role: args.agent_role,
            model: args.model,
            project: cli.project.clone(),
            config_dir: cli.config_dir.clone(),
            timeout_secs: args.timeout_secs,
            workers: args.workers,
            base_url: None,
        },
        repository,
        tool_version: env!("CARGO_PKG_VERSION").into(),
        mode: "send".into(),
        environment: environment.clone(),
        cache: None,
    })?;
    let effects = SendEffects::standard(sc_agent_http::sender(cancel), cancel.clone());
    let session =
        sc_agent_sqlite::session_log(&repository.root.join(sc_agent_schema::SESSION_DB_PATH))?;
    let resolve: Arc<ResolveFn<dyn Decision>> = {
        let plan = plan.clone();
        let cancel = cancel.clone();
        let lookup = move |variable: &str| {
            environment
                .iter()
                .find(|(name, _)| name == variable)
                .ok_or(std::env::VarError::NotPresent)
                .and_then(|(_, value)| {
                    value
                        .clone()
                        .into_string()
                        .map_err(std::env::VarError::NotUnicode)
                })
        };
        let keyring =
            move |variable: &str| sc_agent_config::os_keyring_until(variable, &cancel, &lookup);
        Arc::new(move || {
            let ResolvedRun { selected, project } = plan.resolve(&keyring)?;
            Ok(Resolved {
                shape: shape(selected.wire),
                selected,
                project,
            })
        })
    };
    Ok(RuntimeParts {
        resolve,
        memo: ResolvedMemo::default(),
        effects,
        session,
        cancel: cancel.clone(),
        identity: RunIdentity {
            repo: plan.repo,
            agent_role: plan.agent_role,
            tool: plan.tool,
            tool_version: plan.tool_version,
            mode: plan.mode,
        },
        holdoffs: Arc::new(Holdoffs::default()),
        workers: plan.workers,
        cache: plan.cache,
        new_id: Arc::new(|| ulid::Ulid::new().to_string()),
    })
}
fn main() {
    let cancelled = Arc::new(Cancel::default());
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
    let doctor_run = parsed
        .as_ref()
        .is_ok_and(|cli| matches!(cli.command, Command::Doctor));
    let setup = signal.and_then(|()| {
        let repository = sc_agent_log::repository()?;
        let root: PathBuf = sc_agent_config::log_root(TOOL)?;
        let logger = sc_agent_log::default_logger(TOOL, &root)?;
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
                        );
                    }
                    Command::Doctor => return doctor(&cli, &repository, &cancelled),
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
                let run = sc_decision_runner::Run::new(
                    parts(
                        &cli,
                        SendArgs {
                            model,
                            agent_role,
                            timeout_secs,
                            workers,
                        },
                        &repository,
                        &cancelled,
                    )?,
                    logger.clone(),
                )?;
                let sent = (|| -> Result<Value, Error> {
                    cancelled.check()?;
                    let text = match input {
                        Some(path) => std::fs::read_to_string(path)
                            .map_err(|e| error("decidr.input_read", e))?,
                        None => {
                            let (sender, receiver) = mpsc::sync_channel(1);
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
                match (sent, run.close()) {
                    (Ok(value), Ok(())) => Ok(value),
                    (Ok(_), Err(closing)) | (Err(closing), Ok(())) => Err(closing),
                    (Err(original), Err(later)) => {
                        Err(sc_agent_types::contextual(original, later, None))
                    }
                }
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
