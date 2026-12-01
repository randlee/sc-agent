mod constants;

use constants::{LOCK_POLL, RUN_MODE, SIGNAL_POLL};
use pyo3::{
    BoundObject,
    exceptions::{PyKeyboardInterrupt, PyRuntimeError},
    prelude::*,
    types::{PyCFunction, PyDict, PyList, PyTuple},
};
use sc_agent_config::{DoctorInput, KeyringError, PlanInput, RunArgs, RunPlan};
use sc_agent_schema as schema;
use sc_agent_sqlite::{
    Context, Db, RegisterSchema, SQLITE_LOCK_WAIT_LIMIT, Statement, UpgradeStep,
};
use sc_agent_types::{
    Cancel, Category, Decision, Error, Failure, ReadQuery, ReadRows, Repository, ResolveFn,
    Resolved, ResolvedMemo, RunIdentity, RuntimeParts, SendEffects, SendFn, SessionLogReader, Wire,
    error,
};
use sc_observability::v2::Logger;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, mpsc},
    time::{Duration, Instant},
};

fn invalid(value: impl ToString) -> Error {
    error("sc_agent_py.invalid_option", value)
}
fn decode(value: &Bound<'_, PyAny>) -> Result<Value, Error> {
    let encoded = value
        .py()
        .import("json")
        .and_then(|m| m.call_method1("dumps", (value,)))
        .and_then(|v| v.extract::<String>())
        .map_err(invalid)?;
    serde_json::from_str(&encoded).map_err(invalid)
}
fn raw(py: Python<'_>, value: Value) -> Py<PyAny> {
    match py
        .import("json")
        .and_then(|m| m.call_method1("loads", (value.to_string(),)))
    {
        Ok(value) => value.unbind(),
        // REQ-SAG-0002: a result Python cannot load comes back as an error value
        // carrying the loader's message and the whole result text, never as None.
        Err(e) => {
            let failure = sc_agent_types::result(Err(sc_agent_types::error(
                "sc_agent_py.result_load",
                format!("{e}: {value}"),
            )));
            let fields = PyDict::new(py);
            if let Some(envelope) = failure.as_object() {
                for (key, value) in envelope {
                    match value {
                        Value::Bool(value) => {
                            let _ = fields.set_item(key, value);
                        }
                        Value::Object(values) => {
                            let detail = PyDict::new(py);
                            for (key, value) in values {
                                if let Some(value) = value.as_str() {
                                    let _ = detail.set_item(key, value);
                                }
                            }
                            let _ = fields.set_item(key, detail);
                        }
                        _ => {}
                    }
                }
            }
            fields.into_any().unbind()
        }
    }
}
fn required<'a, 'py>(value: Option<&'a Bound<'py, PyAny>>) -> Result<&'a Bound<'py, PyAny>, Error> {
    value
        .filter(|v| !v.is_none())
        .ok_or_else(|| invalid("value is required"))
}
fn text(value: Option<&Bound<'_, PyAny>>) -> Result<String, Error> {
    required(value)?.extract().map_err(invalid)
}
#[pyclass(name = "Logger", frozen)]
struct PyLogger(Arc<Logger>);
fn logger_of(value: &Bound<'_, PyAny>) -> Result<Arc<Logger>, Error> {
    value
        .extract::<PyRef<'_, PyLogger>>()
        .map(|v| v.0.clone())
        .map_err(invalid)
}
/// The default general log of a root that was not handed one (REQ-SAG-0005).
fn default_logger(name: &str) -> Result<Logger, Error> {
    sc_agent_log::default_logger(name, &sc_agent_config::log_root(name)?)
}
fn logger_for(given: Option<&Bound<'_, PyAny>>, name: &str) -> Result<Arc<Logger>, Error> {
    match given.filter(|value| !value.is_none()) {
        Some(value) => logger_of(value),
        None => default_logger(name).map(Arc::new),
    }
}
fn respond_error(given: Option<&Bound<'_, PyAny>>, name: &str, original: Error) -> Value {
    match logger_for(given, name) {
        Ok(logger) => {
            let value = sc_agent_log::report(&logger, Err(original));
            finish(&logger, given.is_none_or(|value| value.is_none()), value)
        }
        Err(failure) => sc_agent_types::after_failure(
            sc_agent_types::result(Err(original)),
            Err(failure),
            "log.write",
        ),
    }
}
fn respond(
    py: Python<'_>,
    given: Option<&Bound<'_, PyAny>>,
    name: &str,
    run: impl FnOnce(&Logger) -> Result<Value, Error>,
) -> Py<PyAny> {
    raw(py, respond_value(given, name, run))
}
fn respond_value(
    given: Option<&Bound<'_, PyAny>>,
    name: &str,
    run: impl FnOnce(&Logger) -> Result<Value, Error>,
) -> Value {
    let owned = given.is_none_or(|v| v.is_none());
    let logger = logger_for(given, name);
    match logger {
        Err(error) => sc_agent_types::result(Err(error)),
        Ok(logger) => {
            let value = sc_agent_log::report(&logger, run(&logger));
            finish(&logger, owned, value)
        }
    }
}
fn finish(logger: &Logger, owned: bool, mut value: Value) -> Value {
    value = sc_agent_types::after_failure(value, logger.flush(), "log.flush");
    if owned {
        value = sc_agent_types::after_failure(value, logger.shutdown(), "log.shutdown");
    }
    value
}
/// The envelope of a call on an object that may carry an injected general log.
fn reported(logger: &Option<Arc<Logger>>, outcome: Result<Value, Error>) -> Value {
    match logger {
        Some(logger) => finish(logger, false, sc_agent_log::report(logger, outcome)),
        None => sc_agent_types::result(outcome),
    }
}

fn arg<T: for<'a, 'py> FromPyObject<'a, 'py>>(
    value: Option<&Bound<'_, PyAny>>,
    name: &str,
) -> Result<Option<T>, Error> {
    value
        .filter(|v| !v.is_none())
        .map(|v| {
            v.extract::<T>().map_err(|e| {
                let e: PyErr = e.into();
                invalid(format!("invalid {name}: {e}"))
            })
        })
        .transpose()
}
fn need<T: for<'a, 'py> FromPyObject<'a, 'py>>(
    value: Option<Bound<'_, PyAny>>,
    name: &str,
) -> Result<T, Error> {
    arg(value.as_ref(), name)?.ok_or_else(|| invalid(format!("{name} is required")))
}
fn bind<'py>(
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
    positional: &[&str],
    keyword_only: &[&str],
) -> Result<Vec<Option<Bound<'py, PyAny>>>, Error> {
    if args.len() > positional.len() {
        return Err(invalid("unexpected positional arguments"));
    }
    let mut values = Vec::with_capacity(positional.len() + keyword_only.len());
    for (index, name) in positional.iter().chain(keyword_only).enumerate() {
        let positional_value = (index < positional.len() && index < args.len())
            .then(|| args.get_item(index))
            .transpose()
            .map_err(invalid)?;
        let named_value = kwargs
            .map(|kwargs| kwargs.get_item(name))
            .transpose()
            .map_err(invalid)?
            .flatten();
        if positional_value.is_some() && named_value.is_some() {
            return Err(invalid(format!("multiple values for argument '{name}'")));
        }
        values.push(positional_value.or(named_value));
    }
    if let Some(kwargs) = kwargs {
        for (key, _) in kwargs.iter() {
            let name = key.extract::<String>().map_err(invalid)?;
            if !positional.contains(&name.as_str()) && !keyword_only.contains(&name.as_str()) {
                return Err(invalid(format!("unexpected argument '{name}'")));
            }
        }
    }
    Ok(values)
}
fn request(value: Option<&Bound<'_, PyAny>>) -> Result<Value, Error> {
    let value = required(value)?;
    let parsed = if let Ok(text) = value.extract::<String>() {
        serde_json::from_str(&text).map_err(|e| error("decision.request_parse", e))?
    } else {
        decode(value)?
    };
    if !parsed.is_object() {
        return Err(error(
            "decision.request_parse",
            "request must be a JSON object",
        ));
    }
    Ok(parsed)
}
fn callback(value: Option<&Bound<'_, PyAny>>) -> Result<Option<Py<PyAny>>, Error> {
    let Some(value) = value.filter(|v| !v.is_none()) else {
        return Ok(None);
    };
    if !value.is_callable() {
        return Err(invalid("callback must be callable"));
    }
    Ok(Some(value.clone().unbind()))
}
fn call_back<A, T>(callback: &Py<PyAny>, argument: A, cancel: &Cancel) -> Result<T, PyErr>
where
    A: for<'py> IntoPyObject<'py> + Send,
    T: for<'a, 'py> FromPyObject<'a, 'py>,
{
    Python::attach(|py| {
        callback
            .call1(py, (argument,))
            .and_then(|v| v.extract::<T>(py).map_err(Into::into))
            .inspect_err(|e| {
                if e.is_instance_of::<PyKeyboardInterrupt>(py) {
                    cancel.cancel();
                }
            })
    })
}
fn callback_result(
    callback_error: Mutex<Option<Error>>,
    outcome: Result<Value, Error>,
) -> Result<Value, Error> {
    if let Some(mut failure) = callback_error.into_inner().map_err(invalid)? {
        let Error::Failure { message, .. } = &mut failure;
        message.push_str(&format!(
            "; original outcome: {}",
            sc_agent_types::result(outcome)
        ));
        return Err(failure);
    }
    outcome
}
fn interruptible<T: Send>(
    py: Python<'_>,
    cancel: &Cancel,
    run: impl FnOnce() -> Result<T, Error> + Send,
) -> Result<T, Error> {
    std::thread::scope(|scope| {
        let (sender, mut receiver) = mpsc::sync_channel(1);
        scope.spawn(move || {
            let _ = sender.send(run());
        });
        loop {
            if let Err(error) = py.check_signals()
                && error.is_instance_of::<PyKeyboardInterrupt>(py)
            {
                cancel.cancel();
            }
            let receive = &mut receiver;
            match py.detach(move || receive.recv_timeout(SIGNAL_POLL)) {
                Ok(value) => return value,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(error) => return Err(invalid(error)),
            }
        }
    })
}

#[pyfunction(signature=(name=None,*,tool="decidr"))]
fn logger(py: Python<'_>, name: Option<&Bound<'_, PyAny>>, tool: &str) -> Py<PyAny> {
    let created = (|| -> Result<Py<PyAny>, Error> {
        let logger = default_logger(&text(name)?)?;
        let value = Py::new(py, PyLogger(Arc::new(logger))).map_err(invalid)?;
        envelope(py, value.into_any())
    })();
    created.unwrap_or_else(|e| raw(py, respond_error(None, tool, e)))
}
fn envelope(py: Python<'_>, value: Py<PyAny>) -> Result<Py<PyAny>, Error> {
    let envelope = PyDict::new(py);
    envelope.set_item("ok", true).map_err(invalid)?;
    envelope.set_item("value", value).map_err(invalid)?;
    Ok(envelope.into_any().unbind())
}

#[pyfunction(signature=(logger=None,event=None,*,tool="decidr"))]
fn log(
    py: Python<'_>,
    logger: Option<&Bound<'_, PyAny>>,
    event: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, logger, tool, |logger| {
        let supplied = decode(required(event)?)?;
        let mut event = json!({"version":"v1", "timestamp":sc_observability::Timestamp::now_utc(),
                              "service":logger.service_name(), "identity":sc_observability::ProcessIdentity::default(),
                              "target":"sc-agent", "level":sc_observability::Level::Info, "fields":{}});
        if let (Some(event), Some(supplied)) = (event.as_object_mut(), supplied.as_object()) {
            for field in ["service", "identity", "version", "timestamp"] {
                if supplied.contains_key(field) {
                    return Err(error(
                        "log.write",
                        format!("event field {field} is set by the wheel"),
                    ));
                }
            }
            event.extend(supplied.clone());
        } else {
            return Err(invalid("event must be an object"));
        }
        let event = serde_json::from_value(event).map_err(invalid)?;
        logger.log(event).map_err(|e| error("log.write", e))?;
        Ok(Value::Null)
    })
}
#[pyfunction(signature=(logger=None,*,tool="decidr"))]
fn flush(py: Python<'_>, logger: Option<&Bound<'_, PyAny>>, tool: &str) -> Py<PyAny> {
    match required(logger).and_then(|v| logger_of(v)) {
        Ok(logger) => raw(
            py,
            sc_agent_types::result(
                logger
                    .flush()
                    .map(|()| Value::Null)
                    .map_err(|e| error("log.flush", e)),
            ),
        ),
        Err(error) => raw(py, respond_error(None, tool, error)),
    }
}
#[pyfunction(signature=(request=None,question=None,*,general_log=None,tool="decidr"))]
fn digest(
    py: Python<'_>,
    request: Option<&Bound<'_, PyAny>>,
    question: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, |_| {
        sc_agent_types::digest(&decode(required(request)?)?, &text(question)?).map(Value::String)
    })
}

/// The answer a request question got, typed (`sc_agent_types::decode_answer`).
#[pyfunction(signature=(answer=None,*,general_log=None,tool="decidr"))]
fn typed_answer(
    py: Python<'_>,
    answer: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let typed = required(answer)
        .and_then(decode)
        .and_then(|value| sc_agent_types::decode_answer(&value))
        .and_then(|answer| answer_object(py, answer).map_err(invalid))
        .and_then(|value| envelope(py, value));
    typed.unwrap_or_else(|e| raw(py, respond_error(general_log, tool, e)))
}
/// The check a live reply passes (`sc_agent_types::schema`); the value is the response's answers.
#[pyfunction(signature=(request=None,response=None,*,general_log=None,tool="decidr"))]
fn validate_answers(
    py: Python<'_>,
    request: Option<&Bound<'_, PyAny>>,
    response: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, |_| {
        let response = decode(required(response)?)?;
        sc_agent_types::schema(&decode(required(request)?)?, &response)?;
        Ok(response.get("answers").cloned().unwrap_or(Value::Null))
    })
}
#[pyfunction(signature=(value=None,*,general_log=None,tool="decidr"))]
fn request_digest(
    py: Python<'_>,
    value: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, |_| {
        sc_agent_types::request_digest(&decode(required(value)?)?)
            .map(|digest| Value::String(digest.0))
    })
}
/// The error categories in `Category::ALL` order, read from the Rust enum.
#[pyfunction(signature=(*,general_log=None,tool="decidr"))]
fn categories(py: Python<'_>, general_log: Option<&Bound<'_, PyAny>>, tool: &str) -> Py<PyAny> {
    let listed = (|| -> Result<Py<PyAny>, Error> {
        let infos = Category::ALL.map(|category| CategoryInfo {
            name: category.as_str(),
            code: category.code(),
            retryable: category.retryable(),
        });
        let list = PyList::new(py, infos).map_err(invalid)?;
        envelope(py, list.into_any().unbind())
    })();
    listed.unwrap_or_else(|e| raw(py, respond_error(general_log, tool, e)))
}

/// What the wheel root keeps of its composition (contract section 8): the run, its own Logger and
/// Cancel, and the provider the run was resolved to.
struct Live {
    run: sc_decision_runner::Run,
    logger: Arc<Logger>,
    owned: bool,
    cancel: Arc<Cancel>,
    plan: RunPlan,
    keyring: Arc<sc_agent_config::KeyringFn>,
    run_id: String,
}
/// What the tool says about itself, beyond the configuration (ADR-SAG-0019 decision 14, ADR-SAG-0023).
struct Stamp {
    tool_version: Option<String>,
    mode: Option<String>,
    cache: Option<bool>,
}
/// The clock of a run whose waits are the caller's `sleep` callback: a fixed `base` plus the sum of
/// the delays handed to `advance`, shared by every worker. Nothing else moves it, so the holdoff
/// loop in `resend` sees each wait end exactly at its deadline.
type NowFn = Arc<dyn Fn() -> Instant + Send + Sync>;
type Advance = Arc<dyn Fn(Duration) -> Result<(), Error> + Send + Sync>;
fn virtual_clock(base: Instant) -> (NowFn, Advance) {
    let current = Arc::new(Mutex::new(base));
    let read = current.clone();
    let now: NowFn = Arc::new(move || *read.lock().unwrap_or_else(PoisonError::into_inner));
    let advance: Advance = Arc::new(move |delay| {
        let mut current = current.lock().unwrap_or_else(PoisonError::into_inner);
        *current = current.checked_add(delay).ok_or_else(|| {
            error(
                "sc_agent_py.callback",
                "sleep duration exceeds the supported clock range",
            )
        })?;
        Ok(())
    });
    (now, advance)
}
fn with_sleep(mut effects: SendEffects, callback: Py<PyAny>, waiting: Arc<Cancel>) -> SendEffects {
    let (now, advance) = virtual_clock(Instant::now());
    effects.now = now;
    effects.wait = Arc::new(move |delay| {
        waiting.check()?;
        Python::attach(|py| {
            match call_back::<_, Py<PyAny>>(&callback, delay.as_secs_f64(), &waiting) {
                Ok(_) => {}
                Err(e) if e.is_instance_of::<PyKeyboardInterrupt>(py) => {}
                Err(e) => return Err(error("sc_agent_py.callback", e)),
            }
            waiting.check()?;
            advance(delay)
        })
    });
    effects
}
/// What the composition root is handed: the repository, the sender and the key lookup.
struct Deps {
    repository: Repository,
    environment: Vec<(OsString, OsString)>,
    send: Arc<SendFn>,
    keyring: Arc<sc_agent_config::KeyringFn>,
}
/// The composition root of one run: the same wiring as the CLI root, with the Python callbacks.
fn compose(
    deps: Deps,
    args: RunArgs,
    injected: Option<Arc<Logger>>,
    sleep: Option<Py<PyAny>>,
    cancel: Arc<Cancel>,
    stamp: Stamp,
) -> Result<Live, Error> {
    let Deps {
        repository,
        environment,
        send,
        keyring,
    } = deps;
    let tool = args.tool.clone();
    let plan = sc_agent_config::plan_run(PlanInput {
        args,
        repository: &repository,
        environment,
        tool_version: stamp
            .tool_version
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned()),
        mode: stamp.mode.unwrap_or_else(|| RUN_MODE.to_owned()),
        cache: stamp.cache,
    })?;
    let resolve: Arc<ResolveFn<dyn Decision>> = {
        let (plan, keyring) = (plan.clone(), keyring.clone());
        Arc::new(move || {
            let resolved = plan.resolve(&*keyring)?;
            let shape = match &resolved.selected.wire {
                Wire::Jev => sc_decision_systemone::decision(),
                Wire::Chat => sc_openai::decision(),
                Wire::Messages => sc_anthropic::decision(),
            };
            Ok(Resolved {
                shape,
                selected: resolved.selected,
                project: resolved.project,
            })
        })
    };
    let mut effects = SendEffects::standard(send, cancel.clone());
    if let Some(callback) = sleep {
        effects = with_sleep(effects, callback, cancel.clone());
    }
    let session = sc_agent_sqlite::session_log(&repository.root.join(schema::SESSION_DB_PATH))?;
    let parts = RuntimeParts {
        resolve,
        memo: ResolvedMemo::default(),
        effects,
        session,
        cancel: cancel.clone(),
        identity: RunIdentity {
            repo: plan.repo.clone(),
            agent_role: plan.agent_role.clone(),
            tool: plan.tool.clone(),
            tool_version: plan.tool_version.clone(),
            mode: plan.mode.clone(),
        },
        holdoffs: Arc::default(),
        workers: plan.workers,
        cache: plan.cache,
        new_id: Arc::new(|| ulid::Ulid::new().to_string()),
    };
    let owned = injected.is_none();
    let logger = match injected {
        Some(logger) => logger,
        None => Arc::new(default_logger(&tool)?),
    };
    match sc_decision_runner::Run::new(parts, logger.clone()) {
        Ok(run) => Ok(Live {
            run_id: run.run_id().0.clone(),
            run,
            logger,
            owned,
            cancel,
            plan,
            keyring,
        }),
        Err(failure) => match owned.then(|| logger.shutdown()) {
            Some(Err(later)) => Err(sc_agent_types::contextual(failure, later, None)),
            _ => Err(failure),
        },
    }
}
#[pyclass(name = "Run", frozen)]
struct PyRun(Result<Live, Value>);
impl PyRun {
    fn with(&self, py: Python<'_>, f: impl FnOnce(&Live) -> Result<Value, Error>) -> Py<PyAny> {
        raw(
            py,
            match &self.0 {
                Ok(live) => finish(
                    &live.logger,
                    false,
                    sc_agent_log::report(&live.logger, f(live)),
                ),
                Err(e) => e.clone(),
            },
        )
    }
    /// Like `with`, for a call whose run failures the runner has already logged: only the argument
    /// failures (the outer `Err`) are logged here, so a failed request is logged once.
    fn with_run(
        &self,
        py: Python<'_>,
        f: impl FnOnce(&Live) -> Result<Result<Value, Error>, Error>,
    ) -> Py<PyAny> {
        raw(
            py,
            match &self.0 {
                Ok(live) => finish(
                    &live.logger,
                    false,
                    match f(live) {
                        Ok(sent) => sc_agent_types::result(sent),
                        Err(refused) => sc_agent_log::report(&live.logger, Err(refused)),
                    },
                ),
                Err(e) => e.clone(),
            },
        )
    }
}
#[pymethods]
impl PyRun {
    #[new]
    #[expect(
        clippy::too_many_arguments,
        reason = "PyO3 needs a parameter per public keyword"
    )]
    #[pyo3(signature=(*extra, tool=None, model=None, project=None, agent_role=None, config_dir=None, general_log=None, timeout_secs=None, workers=None, base_url=None, sleep=None, keyring_lookup=None, tool_version=None, mode=None, cache=None, **rest))]
    fn new(
        extra: &Bound<'_, PyTuple>,
        tool: Option<&Bound<'_, PyAny>>,
        model: Option<&Bound<'_, PyAny>>,
        project: Option<&Bound<'_, PyAny>>,
        agent_role: Option<&Bound<'_, PyAny>>,
        config_dir: Option<&Bound<'_, PyAny>>,
        general_log: Option<&Bound<'_, PyAny>>,
        timeout_secs: Option<&Bound<'_, PyAny>>,
        workers: Option<&Bound<'_, PyAny>>,
        base_url: Option<&Bound<'_, PyAny>>,
        sleep: Option<&Bound<'_, PyAny>>,
        keyring_lookup: Option<&Bound<'_, PyAny>>,
        tool_version: Option<&Bound<'_, PyAny>>,
        mode: Option<&Bound<'_, PyAny>>,
        cache: Option<&Bound<'_, PyAny>>,
        rest: Option<&Bound<'_, PyDict>>,
    ) -> Self {
        let rejected = |name: Option<&str>, e: Error| {
            if name.is_none() && general_log.is_none_or(|value| value.is_none()) {
                return sc_agent_types::result(Err(e));
            }
            respond_error(general_log, name.unwrap_or("decidr"), e)
        };
        let tool = match arg::<String>(tool, "tool").and_then(|v| {
            v.filter(|v| !v.is_empty())
                .ok_or_else(|| invalid("tool is required"))
        }) {
            Ok(tool) => tool,
            Err(e) => return Self(Err(rejected(None, e))),
        };
        let py = extra.py();
        let created = (|| {
            bind(extra, rest, &[], &[])?;
            let args = RunArgs {
                tool: tool.clone(),
                model: arg(model, "model")?,
                project: arg(project, "project")?,
                agent_role: arg(agent_role, "agent_role")?
                    .ok_or_else(|| invalid("agent_role is required"))?,
                config_dir: arg::<String>(config_dir, "config_dir")?.map(PathBuf::from),
                timeout_secs: arg(timeout_secs, "timeout_secs")?,
                workers: arg(workers, "workers")?,
                base_url: arg(base_url, "base_url")?,
            };
            let logger = general_log
                .filter(|v| !v.is_none())
                .map(logger_of)
                .transpose()?;
            let (sleep, lookup) = (callback(sleep)?, callback(keyring_lookup)?);
            let stamp = Stamp {
                tool_version: arg(tool_version, "tool_version")?,
                mode: arg(mode, "mode")?,
                cache: arg(cache, "cache")?,
            };
            let cancel = Arc::new(Cancel::default());
            let waiting = cancel.clone();
            let environment = std::env::vars_os().collect::<Vec<_>>();
            let keyring_environment = environment.clone();
            let keyring: Arc<sc_agent_config::KeyringFn> =
                Arc::new(move |name: &str| match &lookup {
                    Some(callback) => call_back(callback, name.to_owned(), &waiting)
                        .map_err(|e| KeyringError::Read(e.to_string())),
                    None => sc_agent_config::os_keyring_until(name, &waiting, &|variable| {
                        keyring_environment
                            .iter()
                            .find(|(key, _)| key == variable)
                            .ok_or(std::env::VarError::NotPresent)
                            .and_then(|(_, value)| {
                                value
                                    .clone()
                                    .into_string()
                                    .map_err(std::env::VarError::NotUnicode)
                            })
                    }),
                });
            // Repository subprocesses, the keychain read and the sqlite open touch no Python object;
            // the callbacks re-attach themselves.
            py.detach(move || {
                let send = sc_agent_http::sender(&cancel);
                let deps = Deps {
                    environment,
                    repository: sc_agent_log::repository()?,
                    send,
                    keyring,
                };
                compose(deps, args, logger, sleep, cancel, stamp)
            })
        })();
        Self(created.map_err(|e| rejected(Some(&tool), e)))
    }
    fn __enter__(slf: Py<Self>) -> Py<Self> {
        slf
    }
    fn __exit__(
        &self,
        py: Python<'_>,
        _kind: &Bound<'_, PyAny>,
        _value: &Bound<'_, PyAny>,
        _traceback: &Bound<'_, PyAny>,
    ) -> bool {
        if let Ok(live) = &self.0 {
            let result = py.detach(|| {
                let closed = sc_agent_types::result(live.run.close().map(|()| Value::Null));
                let stopped = if live.owned {
                    live.logger.shutdown()
                } else {
                    Ok(())
                };
                sc_agent_types::after_failure(closed, stopped, "log.shutdown")
            });
            if result.get("ok").and_then(Value::as_bool) == Some(false) {
                let message = result.to_string();
                let envelope = raw(py, result);
                PyErr::new::<PyRuntimeError, _>(format!("sc-agent Run.close failed: {message}"))
                    .write_unraisable(py, Some(envelope.bind(py)));
            }
        }
        false
    }
    #[getter]
    fn run_id(&self, py: Python<'_>) -> Py<PyAny> {
        raw(
            py,
            match &self.0 {
                Ok(live) => sc_agent_types::result(Ok(json!(live.run_id))),
                Err(e) => e.clone(),
            },
        )
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn sends_to(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        self.with(py, |live| {
            let mut values = bind(args, kwargs, &["provider"], &[])?.into_iter();
            let provider = arg::<String>(values.next().flatten().as_ref(), "provider")?
                .ok_or_else(|| invalid("provider is required"))?;
            // The key lookup may call back into Python: release the GIL around it.
            py.detach(|| live.plan.sends_to(&provider, &*live.keyring))
                .map(Value::Bool)
        })
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn send(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        self.with_run(py, |live| {
            let mut values = bind(args, kwargs, &["request"], &[])?.into_iter();
            let value = self::request(values.next().flatten().as_ref())?;
            Ok(interruptible(py, &live.cancel, || live.run.send(&value)))
        })
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn send_batch(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        self.with(py, |live| {
            let mut values = bind(args, kwargs, &["requests"], &["on_result"])?.into_iter();
            let requests = values.next().flatten();
            let on_result = values.next().flatten();
            let requests = required(requests.as_ref())?
                .try_iter()
                .map_err(invalid)?
                .map(|v| v.map_err(invalid).and_then(|v| request(Some(&v))))
                .collect::<Result<Vec<_>, _>>()?;
            let completed = callback(on_result.as_ref())?;
            let callback_error = Mutex::new(None);
            let on_result = |index, value: &Value| {
                if let Some(callback) = &completed {
                    Python::attach(|py| {
                        if let Err(e) = callback.call1(py, (index, raw(py, value.clone()))) {
                            live.cancel.cancel();
                            if !e.is_instance_of::<PyKeyboardInterrupt>(py)
                                && let Ok(mut first) = callback_error.lock()
                                && first.is_none()
                            {
                                *first = Some(error("sc_agent_py.callback", e));
                            }
                        }
                    });
                }
            };
            let result = interruptible(py, &live.cancel, || {
                live.run.send_batch(&requests, &on_result)
            });
            callback_result(callback_error, result)
        })
    }
    #[pyo3(signature=(*extra,**rest))]
    fn cancel(
        &self,
        py: Python<'_>,
        extra: &Bound<'_, PyTuple>,
        rest: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        self.with(py, |live| {
            bind(extra, rest, &[], &[]).map(|_| {
                live.cancel.cancel();
                Value::Null
            })
        })
    }
}
fn catalog() -> Result<Value, Error> {
    sc_agent_config::model_catalog("decidr", None, None, &sc_agent_log::repository()?)
}
#[pyfunction]
fn provider_keys(py: Python<'_>) -> Py<PyAny> {
    let keys = py.detach(catalog).map(|rows| {
        let keys = rows.as_array().into_iter().flatten();
        json!(
            keys.filter_map(|row| row.get("key").and_then(Value::as_str))
                .filter(|key| !key.is_empty())
                .collect::<Vec<_>>()
        )
    });
    raw(py, sc_agent_types::result(keys))
}
#[pyfunction]
fn models(py: Python<'_>) -> Py<PyAny> {
    raw(py, sc_agent_types::result(py.detach(catalog)))
}
/// `decidr doctor`: the configuration report plus REQ-SAG-0503's missing-model warnings. The
/// root supplies only the probe: one models request through the one sender.
fn doctor_value(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    cancel: &Arc<Cancel>,
) -> Result<Value, Error> {
    let repository = sc_agent_log::repository()?;
    let send = sc_agent_http::sender(cancel);
    sc_agent_config::doctor_with_warnings(
        &DoctorInput {
            tool,
            config_dir,
            project,
            repository: &repository,
            keyring: &sc_agent_config::os_keyring,
        },
        &|probe| {
            let request = match &probe.wire {
                Wire::Jev => sc_decision_systemone::models_request(),
                Wire::Chat => sc_openai::models_request(),
                Wire::Messages => sc_anthropic::models_request(),
            };
            let reply = send(&request, &probe.target, probe.timeout).map_err(|f| match f {
                Failure::Timeout(e) | Failure::Other(e) => e,
            })?;
            sc_agent_types::model_ids(&reply)
        },
    )
}
#[pyfunction(signature=(*,tool="decidr",config_dir=None,project=None))]
fn doctor(
    py: Python<'_>,
    tool: &str,
    config_dir: Option<&Bound<'_, PyAny>>,
    project: Option<&Bound<'_, PyAny>>,
) -> Py<PyAny> {
    let cancel = Arc::new(Cancel::default());
    let outcome = arg::<String>(config_dir, "config_dir")
        .and_then(|dir| arg::<String>(project, "project").map(|project| (dir, project)))
        .and_then(|(dir, project)| {
            interruptible(py, &cancel, || {
                doctor_value(
                    tool,
                    dir.as_deref().map(Path::new),
                    project.as_deref(),
                    &cancel,
                )
            })
        });
    raw(py, sc_agent_types::result(outcome))
}

/// Run `f` against the shared store with the lock wait and the object's cancellation.
fn store<T>(cancel: &Cancel, f: impl FnOnce(&Context<'_>) -> Result<T, Error>) -> Result<T, Error> {
    let cancelled = || cancel.is_cancelled();
    let wait = |delay: Duration| cancel.wait(delay);
    f(&Context {
        cancelled: &cancelled,
        deadline: Instant::now() + SQLITE_LOCK_WAIT_LIMIT,
        interval: LOCK_POLL,
        now: &Instant::now,
        wait: &wait,
    })
}
fn store_path(root: Option<String>) -> Result<PathBuf, Error> {
    let root = match root {
        Some(root) => PathBuf::from(root),
        None => sc_agent_log::repository()?.root,
    };
    Ok(root.join(schema::SESSION_DB_PATH))
}
fn values(value: Option<&Bound<'_, PyAny>>) -> Result<Vec<Value>, Error> {
    let Some(list) = value.filter(|v| !v.is_none()) else {
        return Ok(Vec::new());
    };
    list.try_iter()
        .map_err(invalid)?
        .map(|v| v.map_err(invalid).and_then(|v| decode(&v)))
        .collect()
}
fn statements(sql: &[String]) -> Vec<Statement> {
    sql.iter()
        .map(|sql| Statement {
            sql: sql.clone(),
            params: Vec::new(),
        })
        .collect()
}
fn injected(general_log: Option<&Bound<'_, PyAny>>) -> Result<Option<Arc<Logger>>, Error> {
    general_log
        .filter(|v| !v.is_none())
        .map(logger_of)
        .transpose()
}

/// The writer handle on the shared store: tools own their tables and versions, the wheel owns none.
#[pyclass(name = "Database", frozen)]
struct Database {
    db: Mutex<Db>,
    cancel: Arc<Cancel>,
    logger: Option<Arc<Logger>>,
}
impl Database {
    fn with(
        &self,
        py: Python<'_>,
        f: impl FnOnce(&mut Db, &Context<'_>) -> Result<Value, Error> + Send,
    ) -> Py<PyAny> {
        let outcome = interruptible(py, &self.cancel, || {
            let mut db = self.cancel.lock(&self.db)?;
            store(&self.cancel, |ctx| f(&mut db, ctx))
        });
        raw(py, reported(&self.logger, outcome))
    }
}
#[pymethods]
impl Database {
    #[pyo3(signature=(*args, **kwargs))]
    fn register_schema(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        let parsed = (|| {
            let mut v =
                bind(args, kwargs, &["owner", "version", "create"], &["upgrades"])?.into_iter();
            let owner: String = need(v.next().flatten(), "owner")?;
            let version: String = need(v.next().flatten(), "version")?;
            let create: Vec<String> = need(v.next().flatten(), "create")?;
            let upgrades =
                arg::<Vec<(String, String, Vec<String>)>>(v.next().flatten().as_ref(), "upgrades")?;
            Ok::<_, Error>((owner, version, create, upgrades.unwrap_or_default()))
        })();
        match parsed {
            Err(e) => raw(py, reported(&self.logger, Err(e))),
            Ok((owner, version, create, upgrades)) => self.with(py, move |db, ctx| {
                let create = statements(&create);
                let owned = upgrades
                    .iter()
                    .map(|(from, to, sql)| (from, to, statements(sql)))
                    .collect::<Vec<_>>();
                let steps = owned
                    .iter()
                    .map(|(from, to, statements)| UpgradeStep {
                        from_version: from,
                        to_version: to,
                        statements,
                    })
                    .collect::<Vec<_>>();
                db.register_schema(
                    &RegisterSchema {
                        owner: &owner,
                        version: &version,
                        bootstrap: &[],
                        read_version_sql: schema::READ_VERSION_SQL,
                        create: &create,
                        write_version_sql: schema::WRITE_VERSION_SQL,
                        upgrades: &steps,
                    },
                    ctx,
                )
                .map(|()| Value::Null)
            }),
        }
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn execute(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        match statement(args, kwargs) {
            Err(e) => raw(py, reported(&self.logger, Err(e))),
            Ok(stmt) => self.with(py, move |db, ctx| db.execute(&stmt, ctx).map(|n| json!(n))),
        }
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn execute_batch(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        let parsed = (|| {
            let mut v = bind(args, kwargs, &["statements"], &[])?.into_iter();
            let list = v.next().flatten();
            required(list.as_ref())?
                .try_iter()
                .map_err(invalid)?
                .map(|item| {
                    let (sql, params) = item
                        .map_err(invalid)?
                        .extract::<(String, Bound<'_, PyAny>)>()
                        .map_err(invalid)?;
                    Ok(Statement {
                        sql,
                        params: values(Some(&params))?,
                    })
                })
                .collect::<Result<Vec<_>, Error>>()
        })();
        match parsed {
            Err(e) => raw(py, reported(&self.logger, Err(e))),
            Ok(batch) => self.with(py, move |db, ctx| {
                db.execute_batch(&batch, ctx).map(|()| Value::Null)
            }),
        }
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn query(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        match statement(args, kwargs) {
            Err(e) => raw(py, reported(&self.logger, Err(e))),
            Ok(stmt) => self.with(py, move |db, ctx| {
                db.query(&stmt, ctx).map(|rows| json!(rows))
            }),
        }
    }
}
fn statement(
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> Result<Statement, Error> {
    let mut v = bind(args, kwargs, &["sql", "params"], &[])?.into_iter();
    let sql: String = need(v.next().flatten(), "sql")?;
    Ok(Statement {
        sql,
        params: values(v.next().flatten().as_ref())?,
    })
}
/// `sc_agent.database(root)`: opens the store, registering the core schema first as the core does.
#[pyfunction(signature=(root=None,*,general_log=None,tool="decidr"))]
fn database(
    py: Python<'_>,
    root: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let made = (|| {
        let logger = injected(general_log)?;
        let root = arg::<String>(root, "root")?;
        let (cancel, db) = py.detach(|| {
            let path = store_path(root)?;
            sc_agent_sqlite::session_log(&path)?;
            let cancel = Arc::new(Cancel::default());
            let db = store(&cancel, |ctx| Db::open(&path, ctx))?;
            Ok::<_, Error>((cancel, db))
        })?;
        let value = Py::new(
            py,
            Database {
                db: Mutex::new(db),
                cancel,
                logger,
            },
        )
        .map_err(invalid)?;
        envelope(py, value.into_any())
    })();
    made.unwrap_or_else(|e| raw(py, respond_error(general_log, tool, e)))
}

/// The read-only handle on the shared store; it has no method that writes.
#[pyclass(name = "Reader", frozen)]
struct Reader {
    reader: Arc<dyn SessionLogReader>,
    cancel: Arc<Cancel>,
    logger: Option<Arc<Logger>>,
}
impl Reader {
    fn fetch(&self, py: Python<'_>, query: ReadQuery) -> Result<ReadRows, Error> {
        interruptible(py, &self.cancel, || self.reader.query(&query, &self.cancel))
    }
    fn core(sql: &str, id: String) -> ReadQuery {
        ReadQuery {
            sql: sql.to_owned(),
            params: vec![json!(id)],
            versions: vec![schema::SchemaVersionRow {
                owner: schema::CORE_OWNER.to_owned(),
                schema_version: schema::CORE_SCHEMA_VERSION.to_owned(),
            }],
        }
    }
    fn typed<T>(
        &self,
        py: Python<'_>,
        outcome: Result<T, Error>,
        wrap: impl FnOnce(Python<'_>, T) -> PyResult<Py<PyAny>>,
    ) -> Py<PyAny> {
        match outcome
            .and_then(|v| wrap(py, v).map_err(invalid))
            .and_then(|v| envelope(py, v))
        {
            Ok(value) => value,
            Err(e) => raw(py, reported(&self.logger, Err(e))),
        }
    }
}
#[pymethods]
impl Reader {
    #[pyo3(signature=(*args, **kwargs))]
    fn query(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        let outcome = (|| {
            let mut v = bind(args, kwargs, &["sql", "params", "versions"], &[])?.into_iter();
            let sql: String = need(v.next().flatten(), "sql")?;
            let params = values(v.next().flatten().as_ref())?;
            let versions =
                arg::<BTreeMap<String, String>>(v.next().flatten().as_ref(), "versions")?
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(owner, schema_version)| schema::SchemaVersionRow {
                        owner,
                        schema_version,
                    })
                    .collect();
            self.fetch(
                py,
                ReadQuery {
                    sql,
                    params,
                    versions,
                },
            )
        })();
        raw(
            py,
            reported(&self.logger, outcome.map(|rows| json!(rows.rows))),
        )
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn session(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        let outcome = (|| {
            let id: String = need(
                bind(args, kwargs, &["session_id"], &[])?
                    .into_iter()
                    .next()
                    .flatten(),
                "session_id",
            )?;
            let rows = self.fetch(py, Self::core(schema::SESSION_BY_ID_SQL, id.clone()))?;
            session_record(&rows, &id)
        })();
        self.typed(py, outcome, |py, record| {
            Ok(Py::new(py, SessionRecord::of(py, record)?)?.into_any())
        })
    }
    #[pyo3(signature=(*args, **kwargs))]
    fn run(
        &self,
        py: Python<'_>,
        args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> Py<PyAny> {
        let outcome = (|| {
            let id: String = need(
                bind(args, kwargs, &["run_id"], &[])?
                    .into_iter()
                    .next()
                    .flatten(),
                "run_id",
            )?;
            let rows = self.fetch(py, Self::core(schema::RUN_BY_ID_SQL, id.clone()))?;
            run_record(&rows, &id)
        })();
        self.typed(py, outcome, |py, record| {
            Ok(Py::new(py, RunRecord::of(py, record)?)?.into_any())
        })
    }
}
/// `sc_agent.reader(root)`: a separate read-only handle; it never upgrades the store.
#[pyfunction(signature=(root=None,*,general_log=None,tool="decidr"))]
fn reader(
    py: Python<'_>,
    root: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let made = (|| {
        let logger = injected(general_log)?;
        let root = arg::<String>(root, "root")?;
        let reader = py.detach(|| sc_agent_sqlite::session_reader(&store_path(root)?))?;
        let value = Py::new(
            py,
            Reader {
                reader,
                cancel: Arc::new(Cancel::default()),
                logger,
            },
        )
        .map_err(invalid)?;
        envelope(py, value.into_any())
    })();
    made.unwrap_or_else(|e| raw(py, respond_error(general_log, tool, e)))
}

fn session_record(rows: &ReadRows, id: &str) -> Result<schema::SessionRecord, Error> {
    sc_agent_types::session_record(rows)?
        .ok_or_else(|| error("sc_agent_py.not_found", format!("no session {id}")))
}
fn run_record(rows: &ReadRows, id: &str) -> Result<schema::RunRecord, Error> {
    sc_agent_types::run_record(rows)?
        .ok_or_else(|| error("sc_agent_py.not_found", format!("no run {id}")))
}

/// Read-only Python classes over the sc-agent-schema structs; JSON columns are Python values.
macro_rules! record {
    ($class:ident($inner:ty) { $($field:ident: $kind:ty = |$s:ident, $py:ident| $value:expr),* $(,)? }) => {
        #[pyclass(frozen)]
        struct $class($inner);
        #[pymethods]
        impl $class {
            $(#[getter] fn $field(&self, $py: Python<'_>) -> $kind { let $s = &self.0; let _ = &$py; $value })*
        }
    };
}
record!(MessageRow(schema::MessageRow) {
    request_sha256: String = |s, py| s.request_sha256.0.clone(),
    request_json: Py<PyAny> = |s, py| raw(py, s.request_json.clone()),
});
record!(ResponseRow(schema::ResponseRow) {
    insert_seq: i64 = |s, py| s.insert_seq,
    session_id: String = |s, py| s.row.session_id.0.clone(),
    request_sha256: String = |s, py| s.row.request_sha256.0.clone(),
    model_requested: String = |s, py| s.row.model_requested.clone(),
    model_answered: Option<String> = |s, py| s.row.model_answered.clone(),
    provider: String = |s, py| s.row.provider.clone(),
    repo: String = |s, py| s.row.repo.clone(),
    project: String = |s, py| s.row.project.clone(),
    agent_role: String = |s, py| s.row.agent_role.clone(),
    tool: String = |s, py| s.row.tool.clone(),
    tool_version: String = |s, py| s.row.tool_version.clone(),
    usage_json: Option<Py<PyAny>> = |s, py| s.row.usage_json.clone().map(|v| raw(py, v)),
    result_json: Py<PyAny> = |s, py| raw(py, s.row.result_json.clone()),
});
record!(RunRow(schema::RunRow) {
    run_id: String = |s, py| s.run_id.0.clone(),
    tool: String = |s, py| s.tool.clone(),
    mode: String = |s, py| s.mode.clone(),
});
record!(RunEntryRow(schema::RunEntryRow) {
    run_id: String = |s, py| s.run_id.0.clone(),
    entry_seq: i64 = |s, py| s.entry_seq,
    request_sha256: String = |s, py| s.request_sha256.0.clone(),
    session_id: String = |s, py| s.session_id.0.clone(),
    cached: bool = |s, py| s.cached,
});
#[pyclass(frozen)]
struct SessionRecord {
    message: Py<MessageRow>,
    response: Py<ResponseRow>,
}
impl SessionRecord {
    fn of(py: Python<'_>, record: schema::SessionRecord) -> PyResult<Self> {
        Ok(Self {
            message: Py::new(py, MessageRow(record.message))?,
            response: Py::new(py, ResponseRow(record.response))?,
        })
    }
}
#[pymethods]
impl SessionRecord {
    #[getter]
    fn message(&self, py: Python<'_>) -> Py<MessageRow> {
        self.message.clone_ref(py)
    }
    #[getter]
    fn response(&self, py: Python<'_>) -> Py<ResponseRow> {
        self.response.clone_ref(py)
    }
}
#[pyclass(frozen)]
struct RunEntryRecord {
    entry: Py<RunEntryRow>,
    session: Py<SessionRecord>,
}
#[pymethods]
impl RunEntryRecord {
    #[getter]
    fn entry(&self, py: Python<'_>) -> Py<RunEntryRow> {
        self.entry.clone_ref(py)
    }
    #[getter]
    fn session(&self, py: Python<'_>) -> Py<SessionRecord> {
        self.session.clone_ref(py)
    }
}
#[pyclass(frozen)]
struct RunRecord {
    run: Py<RunRow>,
    ended: bool,
    entries: Vec<Py<RunEntryRecord>>,
}
impl RunRecord {
    fn of(py: Python<'_>, record: schema::RunRecord) -> PyResult<Self> {
        let entries = record
            .entries
            .into_iter()
            .map(|e| {
                Py::new(
                    py,
                    RunEntryRecord {
                        entry: Py::new(py, RunEntryRow(e.entry))?,
                        session: Py::new(py, SessionRecord::of(py, e.session)?)?,
                    },
                )
            })
            .collect::<PyResult<_>>()?;
        Ok(Self {
            run: Py::new(py, RunRow(record.run))?,
            ended: record.ended,
            entries,
        })
    }
}
#[pymethods]
impl RunRecord {
    #[getter]
    fn run(&self, py: Python<'_>) -> Py<RunRow> {
        self.run.clone_ref(py)
    }
    #[getter]
    fn ended(&self) -> bool {
        self.ended
    }
    #[getter]
    fn entries(&self, py: Python<'_>) -> Vec<Py<RunEntryRecord>> {
        self.entries.iter().map(|e| e.clone_ref(py)).collect()
    }
}

fn show<'py, T: IntoPyObject<'py>>(py: Python<'py>, value: T) -> PyResult<String> {
    let value = value.into_pyobject(py).map_err(Into::into)?.into_bound();
    value.as_any().repr()?.extract()
}
/// Frozen Python classes over the sc-agent-schema answer variants; fields and order are Rust's.
macro_rules! answer {
    ($class:ident($name:literal) { $($field:ident: $kind:ty),* $(,)? }) => {
        #[pyclass(name = $name, frozen, eq, get_all, skip_from_py_object)]
        #[derive(Clone, Debug, PartialEq)]
        struct $class { $($field: $kind),* }
        #[pymethods]
        impl $class {
            #[classattr]
            fn __match_args__(py: Python<'_>) -> PyResult<Bound<'_, PyTuple>> {
                PyTuple::new(py, [$(stringify!($field).trim_start_matches("r#")),*])
            }
            fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
                let fields = [$(format!("{}={}", stringify!($field).trim_start_matches("r#"), show(py, self.$field.clone())?)),*];
                Ok(format!("{}({})", $name, fields.join(", ")))
            }
        }
    };
}
answer!(Bounds("Bounds") { top: f64, bottom: f64, left: f64, right: f64 });
answer!(NoulAnswer("NoulAnswer") { noul: f64 });
answer!(ChoiceAnswer("ChoiceAnswer") { choice: String, confidence: f64, probabilities: BTreeMap<String, f64> });
answer!(ScoreAnswer("ScoreAnswer") {
    score: f64, confidence: f64, legend: BTreeMap<String, String>, probabilities: BTreeMap<String, f64>,
});
answer!(BoxAnswer("BoxAnswer") { r#box: Option<Bounds>, confidence: Option<f64> });
answer!(CategoryInfo("CategoryInfo") { name: &'static str, code: &'static str, retryable: bool });
fn answer_object(py: Python<'_>, answer: schema::Answer) -> PyResult<Py<PyAny>> {
    Ok(match answer {
        schema::Answer::Noul { noul } => Py::new(py, NoulAnswer { noul })?.into_any(),
        schema::Answer::Choice {
            choice,
            confidence,
            probabilities,
        } => Py::new(
            py,
            ChoiceAnswer {
                choice,
                confidence,
                probabilities,
            },
        )?
        .into_any(),
        schema::Answer::Score {
            score,
            confidence,
            legend,
            probabilities,
        } => Py::new(
            py,
            ScoreAnswer {
                score,
                confidence,
                legend,
                probabilities,
            },
        )?
        .into_any(),
        schema::Answer::Box { r#box, confidence } => {
            let r#box = r#box.map(|b| Bounds {
                top: b.top,
                bottom: b.bottom,
                left: b.left,
                right: b.right,
            });
            Py::new(py, BoxAnswer { r#box, confidence })?.into_any()
        }
    })
}

fn parser_error(e: sc_treesitter::Error) -> Error {
    error(e.id, e.message)
}
#[pyfunction(signature=(*,general_log=None,tool="sitr"))]
fn languages(py: Python<'_>, general_log: Option<&Bound<'_, PyAny>>, tool: &str) -> Py<PyAny> {
    respond(py, general_log, tool, |logger| {
        sc_agent_log::log(logger, "sitr.languages", json!({}))?;
        Ok(sc_treesitter::languages())
    })
}
#[pyfunction(signature=(language=None,*,general_log=None,tool="sitr"))]
fn queries(
    py: Python<'_>,
    language: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, |logger| {
        let language = text(language)?;
        let value = py
            .detach(|| sc_treesitter::queries(&language))
            .map_err(parser_error)?;
        sc_agent_log::log(logger, "sitr.queries", json!({}))?;
        Ok(value)
    })
}
#[pyfunction(signature=(language=None,source=None,query=None,*,general_log=None,tool="sitr"))]
fn query(
    py: Python<'_>,
    language: Option<&Bound<'_, PyAny>>,
    source: Option<&Bound<'_, PyAny>>,
    query: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, |logger| {
        let (language, source, query) = (text(language)?, text(source)?, text(query)?);
        let value = py
            .detach(|| sc_treesitter::query(&sc_treesitter::language(&language)?, &source, &query))
            .map_err(parser_error)?;
        sc_agent_log::log(logger, "sitr.query", json!({}))?;
        Ok(value)
    })
}
#[pyfunction(signature=(language=None,name=None,source=None,*,general_log=None,tool="sitr"))]
fn run(
    py: Python<'_>,
    language: Option<&Bound<'_, PyAny>>,
    name: Option<&Bound<'_, PyAny>>,
    source: Option<&Bound<'_, PyAny>>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, |logger| {
        let (language, name, source) = (text(language)?, text(name)?, text(source)?);
        let value = py
            .detach(|| sc_treesitter::predefined(&language, &name, &source))
            .map_err(parser_error)?;
        sc_agent_log::log(logger, "sitr.run", json!({}))?;
        Ok(value)
    })
}
#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    macro_rules! register {
        ($($function:ident => $name:expr),* $(,)?) => {$({
            let function = wrap_pyfunction!($function, module)?.unbind();
            module.add_function(PyCFunction::new_closure(
                module.py(), Some($name), None,
                move |args: &Bound<'_, PyTuple>, kwargs: Option<&Bound<'_, PyDict>>| {
                    let py = args.py();
                    match function.bind(py).call(args, kwargs) {
                        Ok(value) => value.unbind(),
                        Err(failure) => {
                            let given = kwargs.and_then(|v| v.get_item("general_log").ok().flatten());
                            let name = if matches!(stringify!($function), "languages" | "queries" | "query" | "run") { "sitr" } else { "decidr" };
                            let tool = kwargs.and_then(|v| v.get_item("tool").ok().flatten())
                                .and_then(|v| v.extract::<String>().ok());
                            raw(py, respond_error(given.as_ref(), tool.as_deref().unwrap_or(name), error("sc_agent_py.invalid_option", failure)))
                        },
                    }
                },
            )?)?;
        })*};
    }
    register!(
        logger => c"logger", log => c"log", flush => c"flush", digest => c"digest",
        typed_answer => c"typed_answer", validate_answers => c"validate_answers", request_digest => c"request_digest",
        categories => c"categories",
        provider_keys => c"provider_keys", models => c"models", languages => c"languages", queries => c"queries",
        query => c"query", run => c"run", doctor => c"doctor", database => c"database", reader => c"reader",
    );
    module.add_class::<PyLogger>()?;
    module.add_class::<PyRun>()?;
    module.add_class::<Database>()?;
    module.add_class::<Reader>()?;
    module.add_class::<MessageRow>()?;
    module.add_class::<ResponseRow>()?;
    module.add_class::<RunRow>()?;
    module.add_class::<RunEntryRow>()?;
    module.add_class::<SessionRecord>()?;
    module.add_class::<RunEntryRecord>()?;
    module.add_class::<RunRecord>()?;
    module.add_class::<Bounds>()?;
    module.add_class::<NoulAnswer>()?;
    module.add_class::<ChoiceAnswer>()?;
    module.add_class::<ScoreAnswer>()?;
    module.add_class::<BoxAnswer>()?;
    module.add_class::<CategoryInfo>()?;
    module.add("TYPESAFE", sc_agent_config::TYPESAFE)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    fn cancelling_sleep(cancel: Arc<Cancel>, calls: Arc<AtomicUsize>) -> PyResult<Py<PyAny>> {
        Python::initialize();
        Python::attach(|py| {
            PyCFunction::new_closure(
                py,
                None,
                None,
                move |_: &Bound<'_, PyTuple>, _: Option<&Bound<'_, PyDict>>| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    cancel.cancel();
                    Ok::<_, PyErr>(())
                },
            )
            .map(|callback| callback.into_any().unbind())
        })
    }
    #[test]
    fn injected_sleep_cancellation_keeps_the_virtual_clock_unchanged()
    -> Result<(), Box<dyn std::error::Error>> {
        for already_cancelled in [false, true] {
            let cancel = Arc::new(Cancel::default());
            let calls = Arc::new(AtomicUsize::new(0));
            let callback = cancelling_sleep(cancel.clone(), calls.clone())?;
            let send: Arc<SendFn> =
                Arc::new(|_, _, _| Err(Failure::Other(error("test.never", "sender called"))));
            let effects = with_sleep(
                SendEffects::standard(send, cancel.clone()),
                callback,
                cancel.clone(),
            );
            let before = (effects.now)();
            if already_cancelled {
                cancel.cancel();
            }
            assert_eq!(
                failure_id((effects.wait)(Duration::from_secs(3)).map(|()| Value::Null))?,
                "decision.cancelled"
            );
            assert_eq!(
                calls.load(Ordering::SeqCst),
                usize::from(!already_cancelled)
            );
            assert_eq!((effects.now)(), before);
        }
        Ok(())
    }
    #[test]
    fn injected_sleep_cancellation_returns_a_cancelled_run()
    -> Result<(), Box<dyn std::error::Error>> {
        let f = fixture("sleep-cancel", Some("phase-n"))?;
        let cancel = Arc::new(Cancel::default());
        let calls = Arc::new(AtomicUsize::new(0));
        let callback = cancelling_sleep(cancel.clone(), calls.clone())?;
        let sent = Arc::new(AtomicUsize::new(0));
        let observed = sent.clone();
        let send: Arc<SendFn> = Arc::new(move |_, _, _| {
            observed.fetch_add(1, Ordering::SeqCst);
            Ok(sc_agent_types::Reply {
                status: 429,
                headers: vec![("Retry-After".into(), "1".into())],
                body: "{\"error\":\"busy\"}".into(),
            })
        });
        let live = compose(
            Deps {
                repository: f.repository.clone(),
                environment: Vec::new(),
                send,
                keyring: Arc::new(|_| Ok("fixture-key".into())),
            },
            f.args(),
            Some(f.logger.clone()),
            Some(callback),
            cancel,
            Stamp {
                tool_version: None,
                mode: None,
                cache: Some(false),
            },
        )?;
        let request = json!({"state":"evidence","questions":{"q":{"type":"noul"}}});
        assert_eq!(failure_id(live.run.send(&request))?, "decision.cancelled");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(sent.load(Ordering::SeqCst), 1);
        assert_eq!(failure_id(live.run.send(&request))?, "decision.cancelled");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(sent.load(Ordering::SeqCst), 1);
        Ok(())
    }
    #[test]
    fn virtual_clock_moves_only_by_the_delays_it_is_given() {
        let base = Instant::now();
        let (now, advance) = virtual_clock(base);
        assert_eq!(now(), base);
        assert_eq!(now(), base);
        assert!(advance(Duration::from_millis(125)).is_ok());
        assert!(advance(Duration::from_millis(125)).is_ok());
        assert_eq!(now(), base + Duration::from_millis(250));
        let shared = now.clone();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| assert!(advance(Duration::from_millis(10)).is_ok()));
            }
        });
        assert_eq!(shared(), base + Duration::from_millis(290));
    }
    #[test]
    fn virtual_clock_rejects_an_unrepresentable_advance_without_moving() {
        let base = Instant::now();
        let (now, advance) = virtual_clock(base);
        let failure = advance(Duration::MAX);
        assert!(matches!(
            failure,
            Err(Error::Failure {
                id: "sc_agent_py.callback",
                ..
            })
        ));
        assert_eq!(now(), base);
        assert!(advance(Duration::from_millis(1)).is_ok());
        assert_eq!(now(), base + Duration::from_millis(1));
    }
    #[test]
    fn parser_errors_keep_the_original_tagged_output() -> Result<(), Box<dyn std::error::Error>> {
        let language = sc_treesitter::language("python")?;
        let cases = [
            (
                sc_treesitter::queries("absent"),
                "treesitter.unknown_language",
                "unknown language \"absent\"; use sitr languages",
            ),
            (
                sc_treesitter::predefined("rust", "absent", "fn f(){}"),
                "treesitter.unknown_query",
                "unknown query \"absent\"; use sitr queries",
            ),
            (
                sc_treesitter::query(&language, "x", "("),
                "treesitter.query_compile",
                "Query error at 1:2. Invalid syntax:\n(\n ^",
            ),
        ];
        for (result, id, message) in cases {
            let failure = result.err().ok_or("invalid query accepted")?;
            assert_eq!(
                sc_agent_types::result(Err(parser_error(failure))),
                json!({"ok": false, "error": {"id": id, "message": message,
                    "category": "validation", "action": "Fix the named input or provider response."}})
            );
        }
        Ok(())
    }
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    struct Fixture {
        _cleanup: Cleanup,
        repository: Repository,
        logger: Arc<Logger>,
        project: Option<String>,
    }
    impl Fixture {
        fn args(&self) -> RunArgs {
            RunArgs {
                tool: "decidr".into(),
                model: Some("jev".into()),
                project: self.project.clone(),
                agent_role: "test".into(),
                config_dir: Some(self.repository.root.join("config")),
                timeout_secs: None,
                workers: None,
                base_url: None,
            }
        }
    }
    fn fixture(tag: &str, project: Option<&str>) -> Result<Fixture, Box<dyn std::error::Error>> {
        let root = (0..1000)
            .map(|counter| {
                std::env::temp_dir().join(format!("wheel-{tag}-{}-{counter}", std::process::id()))
            })
            .find(|path| std::fs::create_dir(path).is_ok())
            .ok_or("cannot create test directory")?;
        let cleanup = Cleanup(root.clone());
        let mut config = sc_observability::LoggerConfig::default_for(
            sc_observability::ServiceName::new("wheel-test")?,
            root.join("logs"),
        );
        config.enable_console_sink = false;
        Ok(Fixture {
            _cleanup: cleanup,
            repository: Repository {
                root: root.clone(),
                identity: "example.invalid/o/r".into(),
            },
            logger: Arc::new(Logger::new(config)?),
            project: project.map(str::to_owned),
        })
    }
    fn live(
        f: &Fixture,
        send: Arc<SendFn>,
        keyring: Arc<sc_agent_config::KeyringFn>,
    ) -> Result<Live, Error> {
        let stamp = Stamp {
            tool_version: None,
            mode: None,
            cache: Some(false),
        };
        let deps = Deps {
            repository: f.repository.clone(),
            environment: Vec::new(),
            send,
            keyring,
        };
        compose(
            deps,
            f.args(),
            Some(f.logger.clone()),
            None,
            Arc::new(Cancel::default()),
            stamp,
        )
    }
    fn failure_id(result: Result<Value, Error>) -> Result<String, Box<dyn std::error::Error>> {
        let failure = result.err().ok_or("the send must fail")?;
        Ok(serde_json::to_value(failure)?["id"]
            .as_str()
            .ok_or("no id")?
            .to_owned())
    }
    fn counted() -> (Arc<AtomicUsize>, Arc<sc_agent_config::KeyringFn>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let keyring: Arc<sc_agent_config::KeyringFn> = Arc::new(move |_: &str| {
            seen.fetch_add(1, Ordering::SeqCst);
            Err(KeyringError::Read("must not be called".into()))
        });
        (calls, keyring)
    }
    fn wheel_log(logger: Arc<Logger>, event: Value) -> Result<Value, Error> {
        Python::initialize();
        Python::attach(|py| {
            let logger = Py::new(py, PyLogger(logger)).map_err(invalid)?;
            let event = raw(py, event);
            let result = log(
                py,
                Some(logger.bind(py).as_any()),
                Some(event.bind(py)),
                "decidr",
            );
            decode(result.bind(py))
        })
    }
    #[test]
    fn log_refuses_wheel_owned_fields_by_presence() -> Result<(), Box<dyn std::error::Error>> {
        let f = fixture("reserved-log-fields", None)?;
        for (field, valid) in [
            ("service", json!("wheel-test")),
            (
                "identity",
                json!(sc_observability::ProcessIdentity::default()),
            ),
            ("version", json!("v1")),
            ("timestamp", json!(sc_observability::Timestamp::now_utc())),
        ] {
            for value in [valid, Value::Null, json!(["invalid"])] {
                let mut event = json!({"action":"caller.event", "fields":{"marker":"refused"}});
                event[field] = value;
                let result = wheel_log(f.logger.clone(), event)?;
                assert_eq!(result["ok"], false, "{field}: {result}");
                assert_eq!(result["error"]["id"], "log.write", "{field}: {result}");
                assert!(
                    result["error"]["message"]
                        .as_str()
                        .ok_or("missing message")?
                        .contains(field),
                    "{result}"
                );
            }
        }
        let logged =
            std::fs::read_to_string(f.repository.root.join("logs/logs/wheel-test.log.jsonl"))?;
        let events = logged
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(events.len(), 12);
        assert!(
            events.iter().all(|event| event["action"] == "error"),
            "{logged}"
        );
        Ok(())
    }
    #[test]
    fn log_preserves_allowed_caller_fields() -> Result<(), Box<dyn std::error::Error>> {
        let f = fixture("allowed-log-fields", None)?;
        let supplied = json!({"action":"caller.event", "level":sc_observability::Level::Warn,
                              "target":"caller", "fields":{"marker":"allowed"}});
        assert_eq!(
            wheel_log(f.logger.clone(), supplied.clone())?,
            json!({"ok":true,"value":null})
        );
        let logged =
            std::fs::read_to_string(f.repository.root.join("logs/logs/wheel-test.log.jsonl"))?;
        let events = logged
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(events.len(), 1, "{logged}");
        for field in ["action", "level", "target", "fields"] {
            assert_eq!(events[0][field], supplied[field]);
        }
        assert_eq!(events[0]["service"], "wheel-test");
        assert_eq!(events[0]["version"], "v1");
        assert!(events[0]["identity"].is_object());
        assert!(events[0]["timestamp"].is_string());
        Ok(())
    }
    #[test]
    fn construction_reads_no_key_and_no_project() -> Result<(), Box<dyn std::error::Error>> {
        let (calls, keyring) = counted();
        let sent = Arc::new(AtomicUsize::new(0));
        let counter = sent.clone();
        let send: Arc<SendFn> = Arc::new(move |_, _, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Err(Failure::Other(error("test.never", "sender called")))
        });
        let composed = live(&fixture("construct", None)?, send, keyring)?;
        assert!(!composed.run_id.is_empty());
        assert_eq!(
            (calls.load(Ordering::SeqCst), sent.load(Ordering::SeqCst)),
            (0, 0)
        );
        Ok(())
    }
    #[test]
    fn the_first_send_without_a_project_or_a_key_fails_before_the_sender()
    -> Result<(), Box<dyn std::error::Error>> {
        let request = json!({"state":"evidence","n":0,"questions":{"q":{"type":"noul"}}});
        for (project, empty_key, expected) in [
            (None, false, "config.missing_project"),
            (Some("phase-n"), true, "secrets.key_missing"),
        ] {
            let sent = Arc::new(AtomicUsize::new(0));
            let counter = sent.clone();
            let send: Arc<SendFn> = Arc::new(move |_, _, _| {
                counter.fetch_add(1, Ordering::SeqCst);
                Err(Failure::Other(error("test.never", "sender called")))
            });
            let keyring: Arc<sc_agent_config::KeyringFn> = if empty_key {
                Arc::new(|_: &str| Ok(String::new()))
            } else {
                counted().1
            };
            let composed = live(&fixture("first-send", project)?, send, keyring)?;
            assert_eq!(failure_id(composed.run.send(&request))?, expected);
            assert_eq!(sent.load(Ordering::SeqCst), 0);
        }
        Ok(())
    }
    #[test]
    fn callback_failure_keeps_a_later_logging_failure() -> Result<(), Box<dyn std::error::Error>> {
        for outcome in [
            Err(sc_agent_types::error(
                "log.flush",
                "controlled sink refusal",
            )),
            Ok(
                json!([{"index":0,"result":sc_agent_types::result(Err(sc_agent_types::error("log.flush", "controlled sink refusal")))}]),
            ),
        ] {
            let failure = callback_result(
                Mutex::new(Some(sc_agent_types::error(
                    "sc_agent_py.callback",
                    "controlled callback refusal",
                ))),
                outcome,
            )
            .err()
            .ok_or("combined failure lost")?;
            let value = serde_json::to_value(failure)?;
            assert_eq!(value["id"], "sc_agent_py.callback");
            let message = value["message"].as_str().ok_or("message absent")?;
            for detail in [
                "controlled callback refusal",
                "log.flush",
                "controlled sink refusal",
            ] {
                assert!(message.contains(detail), "{message}");
            }
        }
        Ok(())
    }
    #[test]
    fn respond_mapping_returns_closed_logger_failure() -> Result<(), Box<dyn std::error::Error>> {
        let root = (0..1000)
            .map(|counter| {
                std::env::temp_dir().join(format!("wheel-finish-{}-{counter}", std::process::id()))
            })
            .find(|path| std::fs::create_dir(path).is_ok())
            .ok_or("cannot create logger-test directory")?;
        let _cleanup = Cleanup(root.clone());
        let mut config = sc_observability::LoggerConfig::default_for(
            sc_observability::ServiceName::new("wheel-test")?,
            root.clone(),
        );
        config.enable_console_sink = false;
        let logger = Logger::new(config)?;
        logger.shutdown()?;
        let original = sc_agent_types::result(Err(error("http.auth", "original error")));
        let kept = finish(&logger, false, original);
        assert_eq!(kept["error"]["id"], "http.auth");
        let message = kept["error"]["message"].as_str().ok_or("message absent")?;
        assert!(message.contains("original error"));
        assert!(message.contains("log.flush"));
        let logger_failure = default_logger("invalid logger name")
            .err()
            .ok_or("invalid logger name accepted")?;
        let logger_detail = logger_failure.to_string();
        let creation = sc_agent_types::after_failure(
            sc_agent_types::result(Err(error("types.unknown_short_name", "bad model"))),
            Err(logger_failure),
            "log.write",
        );
        assert_eq!(creation["error"]["id"], "types.unknown_short_name");
        let message = creation["error"]["message"]
            .as_str()
            .ok_or("message absent")?;
        assert!(message.contains("bad model"));
        assert!(message.contains(&logger_detail));
        let failure = finish(&logger, false, sc_agent_types::result(Ok(json!("success"))));
        assert_eq!(failure["error"]["id"], "log.flush");
        assert_eq!(
            failure["error"]["message"],
            logger
                .flush()
                .err()
                .ok_or("closed logger flushed")?
                .to_string()
        );
        Ok(())
    }
    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }
    fn response_columns(tool: &str) -> Vec<&str> {
        vec![
            "insert_seq",
            "session_id",
            "request_sha256",
            "model_requested",
            "model_answered",
            "provider",
            "repo",
            "project",
            "agent_role",
            tool,
            "tool_version",
            "usage_json",
            "result_json",
            "request_json",
        ]
    }
    fn response_values() -> Vec<Value> {
        vec![
            json!(7),
            json!("S1"),
            json!("sha"),
            json!("haiku"),
            Value::Null,
            json!("anthropic"),
            json!("repo"),
            json!("proj"),
            json!("role"),
            json!("decidr"),
            json!("0.4.1"),
            Value::Null,
            json!("{\"ok\":true}"),
            json!("{\"q\":1}"),
        ]
    }
    #[test]
    fn a_session_row_decodes_by_column_name() -> Result<(), Box<dyn std::error::Error>> {
        let rows = ReadRows {
            columns: names(&response_columns("tool")),
            rows: vec![response_values()],
        };
        let record = session_record(&rows, "S1")?;
        assert_eq!(record.message.request_json, json!({"q": 1}));
        assert_eq!(record.response.insert_seq, 7);
        assert_eq!(record.response.row.model_answered, None);
        assert_eq!(record.response.row.usage_json, None);
        assert_eq!(record.response.row.result_json, json!({"ok": true}));
        let none = session_record(
            &ReadRows {
                columns: rows.columns,
                rows: vec![],
            },
            "S2",
        );
        assert_eq!(
            none.err().map(|e| e.to_string().contains("no session S2")),
            Some(true)
        );
        Ok(())
    }
    #[test]
    fn a_run_row_set_decodes_entries_and_keeps_an_empty_run()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut columns = names(&["run_id", "run_tool", "mode", "ended", "entry_seq", "cached"]);
        columns.extend(names(&response_columns("response_tool")));
        let mut full = vec![
            json!("R1"),
            json!("decidr"),
            json!("send"),
            json!(1),
            json!(0),
            json!(1),
        ];
        full.extend(response_values());
        let mut empty = vec![
            json!("R1"),
            json!("decidr"),
            json!("send"),
            json!(0),
            Value::Null,
            Value::Null,
        ];
        empty.extend(response_values().iter().map(|_| Value::Null));
        let record = run_record(
            &ReadRows {
                columns: columns.clone(),
                rows: vec![full],
            },
            "R1",
        )?;
        assert!(record.ended);
        assert_eq!(record.entries.len(), 1);
        assert!(
            record
                .entries
                .iter()
                .all(|e| e.entry.cached && e.entry.session_id.0 == "S1")
        );
        let record = run_record(
            &ReadRows {
                columns,
                rows: vec![empty],
            },
            "R1",
        )?;
        assert!(!record.ended && record.entries.is_empty());
        let none = run_record(
            &ReadRows {
                columns: vec![],
                rows: vec![],
            },
            "R2",
        );
        assert_eq!(
            none.err().map(|e| e.to_string().contains("no run R2")),
            Some(true)
        );
        Ok(())
    }
    #[test]
    fn shared_row_decode_errors_reach_the_wheel_boundary_unchanged() {
        let rows = ReadRows {
            columns: vec![],
            rows: vec![vec![]],
        };
        for failure in [
            session_record(&rows, "S1").map(|_| ()),
            run_record(&rows, "R1").map(|_| ()),
        ] {
            assert!(matches!(
                failure,
                Err(Error::Failure {
                    id: "log.sqlite_schema",
                    ..
                })
            ));
        }
    }
    #[test]
    fn category_infos_read_the_rust_table_in_order() {
        let infos = Category::ALL.map(|c| CategoryInfo {
            name: c.as_str(),
            code: c.code(),
            retryable: c.retryable(),
        });
        let names: Vec<_> = infos.iter().map(|i| i.name).collect();
        assert_eq!(
            names,
            [
                "busy",
                "quota",
                "auth",
                "network",
                "response_invalid",
                "validation",
                "cancelled",
                "config",
                "log",
                "other"
            ]
        );
        let retryable: Vec<_> = infos
            .iter()
            .filter(|i| i.retryable)
            .map(|i| i.name)
            .collect();
        assert_eq!(retryable, ["busy", "network"]);
        assert_eq!(
            infos[2],
            CategoryInfo {
                name: "auth",
                code: "AUTH.CREDENTIALS",
                retryable: false
            }
        );
    }
}
