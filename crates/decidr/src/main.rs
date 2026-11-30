use clap::Parser;
use cli::{Cli, Command};
use sc_agent_config::{Options, ProviderEntry, os_keyring};
use sc_agent_types::{
    Cancel, Decision, Error, Failure, Holdoffs, Reply, Repository, Request, RunIdentity,
    RuntimeParts, SendContext, SendEffects, Target, Wire, error,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};
mod cli;
const TOOL: &str = "decidr";
type Sender = Arc<dyn Fn(&Request, &Target, Duration) -> Result<Reply, Failure> + Send + Sync>;
/// The one sender: a closure over the run's cancel token, calling the HTTP crate.
fn sender(cancel: &Arc<Cancel>) -> Sender {
    let cancel = cancel.clone();
    Arc::new(move |request, target, timeout| {
        let cancelled = || cancel.is_cancelled();
        sc_agent_http::send_once(
            request,
            target,
            &SendContext {
                cancelled: &cancelled,
                timeout,
            },
        )
    })
}
fn failure(failure: Failure) -> Error {
    match failure {
        Failure::Timeout(error) | Failure::Other(error) => error,
    }
}
fn models_of(wire: Wire) -> Request {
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
/// REQ-SAG-0503: the configured doctor report plus a warning for every listed model in no model row.
fn doctor(cli: &Cli, repository: &Repository, cancel: &Arc<Cancel>) -> Result<Value, Error> {
    let (dir, project) = (cli.config_dir.as_deref(), cli.project.as_deref());
    let mut report = sc_agent_config::doctor(TOOL, dir, project, repository)?;
    let loaded = sc_agent_config::load(TOOL, dir, project, repository)?;
    let settings = &loaded.configuration.config;
    let providers = settings
        .get::<BTreeMap<String, ProviderEntry>>("providers")?
        .into_iter()
        .map(|(name, entry)| ProviderEntry { name, ..entry })
        .collect::<Vec<_>>();
    let root = &loaded.repository.root;
    let send = sender(cancel);
    let models = settings
        .get::<BTreeMap<String, sc_agent_config::ModelEntry>>("models")?
        .into_values()
        .collect::<Vec<_>>();
    let (warnings, unchecked) =
        sc_agent_config::doctor_warnings(&providers, &models, &|provider| {
            let variable = provider.key.as_deref().unwrap_or_default();
            let target = Target::from_preflight(provider.base_url.clone(), || {
                sc_agent_config::key(variable, &loaded.environment, root, &os_keyring).map(Some)
            })?;
            let timeout = Duration::try_from_secs_f64(provider.timeout_secs)
                .map_err(|e| error("decidr.invalid_provider_timeout", e))?;
            let reply = send(&models_of(provider.wire), &target, timeout).map_err(failure)?;
            sc_agent_types::model_ids(&reply)
        })?;
    let report_object = report
        .as_object_mut()
        .ok_or_else(|| error("decidr.doctor_shape", "doctor report is not an object"))?;
    report_object.insert("warnings".into(), json!(warnings));
    report_object.insert("unchecked".into(), json!(unchecked));
    Ok(report)
}
struct SendArgs {
    model: Option<String>,
    agent_role: String,
    timeout_secs: Option<f64>,
    workers: Option<i64>,
}
/// Resolve configuration once, select the provider, and assemble the run's parts.
fn parts(
    cli: &Cli,
    args: SendArgs,
    repository: &Repository,
    cancel: &Arc<Cancel>,
) -> Result<RuntimeParts<dyn Decision>, Error> {
    let loaded = sc_agent_config::load(
        TOOL,
        cli.config_dir.as_deref(),
        cli.project.as_deref(),
        repository,
    )?;
    let Repository { root, identity } = loaded.repository;
    let mut settings = loaded.configuration.config;
    if let Some(count) = args.workers
        && let Some(value) = settings.values.get_mut("workers")
    {
        *value = json!(sc_agent_config::workers(count)?);
    }
    let model = match args.model {
        Some(model) => model,
        None => settings.get("model")?,
    };
    let timeout = args
        .timeout_secs
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|e| error("decidr.invalid_request_timeout", e))?;
    let workers = sc_agent_config::workers(settings.get::<usize>("workers")?)?;
    let cache = settings.get::<bool>("cache")?;
    let project = settings.project_required()?.to_string();
    let options = Options {
        environment: loaded.environment,
        settings,
        model,
        agent_role: args.agent_role.clone(),
        timeout,
        base_url: None,
        root: root.clone(),
        log_root: sc_agent_config::log_root(TOOL)?,
        repo: identity.clone(),
        cache,
    };
    let selected = sc_agent_config::select(&options, &os_keyring)?;
    let effects = SendEffects::standard(sender(cancel), cancel.clone(), &selected.policy.backoff);
    let session = sc_agent_sqlite::session_log(&root.join(sc_agent_schema::SESSION_DB_PATH))?;
    Ok(RuntimeParts {
        shape: shape(selected.wire),
        selected,
        effects,
        session,
        cancel: cancel.clone(),
        identity: RunIdentity {
            repo: identity,
            project,
            agent_role: args.agent_role,
            tool: TOOL.into(),
            tool_version: env!("CARGO_PKG_VERSION").into(),
            mode: "send".into(),
        },
        holdoffs: Arc::new(Holdoffs::default()),
        workers,
        cache: options.cache,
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
