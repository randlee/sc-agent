mod constants;

use constants::{RUN_MODE, SIGNAL_POLL};
#[cfg(test)]
use pyo3::types::PyCFunction;
use pyo3::{
    conversion::IntoPyObjectExt,
    exceptions::{PyKeyboardInterrupt, PyRuntimeError},
    prelude::*,
    types::{PyDict, PyList},
};
use sc_agent_log::python::{PyLogger, logger_for, respond};
use sc_agent_root::KeyringError;
use sc_agent_root::{PlanInput, RunArgs, RunPlan};
use sc_agent_schema as schema;
use sc_agent_sqlite::{
    Context, Db, RegisterSchema, SQLITE_LOCK_WAIT_LIMIT, Statement, UpgradeStep,
};
use sc_agent_types::{
    Cancel, Category, Error, ReadQuery, ReadRows, SendEffects, SessionLogReader, error,
};
use sc_observability::v2::Logger;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, mpsc},
    time::Instant,
};

fn log_root(name: &str) -> Result<std::path::PathBuf, Error> {
    sc_agent_log::log_root(name, &std::env::vars_os().collect::<Vec<_>>())
}
fn invalid(value: impl ToString) -> Error {
    error("sc_agent.invalid_option", value)
}
fn fail(py: Python<'_>, given: Option<&Bound<'_, PyAny>>, tool: &str, error: Error) -> Py<PyAny> {
    if matches!(
        &error,
        Error::Failure {
            id: "config.logger",
            ..
        }
    ) {
        return sc_agent_log::python::raw(py, sc_agent_types::result(Err(error)));
    }
    sc_agent_log::python::respond_error(py, given, tool, "sc_agent", log_root, error)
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
fn callback(value: Option<Py<PyAny>>, py: Python<'_>) -> Result<Option<Py<PyAny>>, Error> {
    if value
        .as_ref()
        .is_some_and(|value| !value.bind(py).is_callable())
    {
        return Err(invalid("callback must be callable"));
    }
    Ok(value)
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
            // Python has no wake for a pending signal during a native wait, so
            // check for KeyboardInterrupt after each timed wait.
            let receive = &mut receiver;
            match py.detach(move || receive.recv_timeout(SIGNAL_POLL)) {
                Ok(value) => return value,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(error) => return Err(invalid(error)),
            }
        }
    })
}

#[pyfunction(signature=(name,*,tool="decidr"))]
fn logger(py: Python<'_>, name: &str, tool: &str) -> Py<PyAny> {
    let created = (|| -> Result<Py<PyAny>, Error> {
        let logger = logger_for(None, name, log_root)?;
        let value = Py::new(py, PyLogger(logger)).map_err(invalid)?;
        envelope(py, value.into_any())
    })();
    created.unwrap_or_else(|e| fail(py, None, tool, e))
}
fn envelope(py: Python<'_>, value: Py<PyAny>) -> Result<Py<PyAny>, Error> {
    let envelope = PyDict::new(py);
    envelope.set_item("ok", true).map_err(invalid)?;
    envelope.set_item("value", value).map_err(invalid)?;
    Ok(envelope.into_any().unbind())
}

#[pyfunction(signature=(logger,event,*,tool="decidr"))]
fn log(
    py: Python<'_>,
    logger: Option<&Bound<'_, PyAny>>,
    event: &Bound<'_, PyDict>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, logger, tool, "sc_agent", log_root, |logger| {
        sc_agent_log::log_event(logger, decode(event.as_any())?)?;
        Ok(Value::Null)
    })
}
#[pyfunction(signature=(logger,*,tool="decidr"))]
fn flush(py: Python<'_>, logger: &Bound<'_, PyLogger>, tool: &str) -> Py<PyAny> {
    match logger_for(Some(logger.as_any()), tool, log_root) {
        Ok(logger) => sc_agent_log::python::raw(
            py,
            sc_agent_types::result(
                logger
                    .flush()
                    .map(|()| Value::Null)
                    .map_err(|e| error("log.flush", e)),
            ),
        ),
        Err(error) => fail(py, None, tool, error),
    }
}
#[pyfunction(signature=(request,question,*,general_log=None,tool="decidr"))]
fn digest(
    py: Python<'_>,
    request: &Bound<'_, PyDict>,
    question: &str,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    respond(py, general_log, tool, "sc_agent", log_root, |_| {
        sc_agent_types::digest(&decode(request.as_any())?, question)
            .map(|digest| Value::String(digest.as_str().to_owned()))
    })
}

fn typed_envelope<'py, T: IntoPyObject<'py>>(
    py: Python<'py>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
    value: Result<T, Error>,
) -> Py<PyAny> {
    value
        .and_then(|typed| typed.into_py_any(py).map_err(invalid))
        .and_then(|value| envelope(py, value))
        .unwrap_or_else(|e| fail(py, general_log, tool, e))
}

/// The answer a request question got, typed (`sc_decision_runner::decode_answer`).
#[pyfunction(signature=(answer,*,general_log=None,tool="decidr"))]
fn typed_answer(
    py: Python<'_>,
    answer: &Bound<'_, PyDict>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let typed = decode(answer.as_any()).and_then(|value| sc_decision_runner::decode_answer(&value));
    typed_envelope(py, general_log, tool, typed)
}
/// Hand-written answers checked against their questions and typed
/// (`sc_decision_runner::check_answers`).
#[pyfunction(signature=(questions,answers,*,general_log=None,tool="decidr"))]
fn check_answers(
    py: Python<'_>,
    questions: &Bound<'_, PyAny>,
    answers: &Bound<'_, PyAny>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let typed = decode(questions).and_then(|questions| {
        // A value JSON cannot carry, such as NaN, is a bad answer, not a bad option.
        let answers = decode(answers)
            .map_err(|Error::Failure { message, .. }| error("decision.schema_mismatch", message))?;
        sc_decision_runner::check_answers(&questions, &answers)
    });
    typed_envelope(py, general_log, tool, typed)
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
    listed.unwrap_or_else(|e| fail(py, general_log, tool, e))
}

/// What the wheel root keeps of its composition (contract section 8): the run, its own Logger and
/// Cancel, and the provider the run was resolved to.
struct Live {
    run: sc_decision_runner::Run,
    logger: Arc<Logger>,
    owned: bool,
    cancel: Arc<Cancel>,
    plan: RunPlan,
    keyring: Arc<sc_agent_root::KeyringFn>,
    ended: OnceLock<Value>,
}
impl Live {
    fn unended(&self) -> Result<(), Error> {
        match self.ended.get() {
            Some(_) => Err(error("sc_agent.run_ended", "the Run has ended")),
            None => Ok(()),
        }
    }
    /// Closes the run, then shuts down an owned logger, once; later calls return the first result.
    fn end(&self) -> &Value {
        self.ended.get_or_init(|| {
            let closed = sc_agent_types::result(
                self.run
                    .close()
                    .map(|()| Value::Null)
                    .map_err(|e| error("run.close", e)),
            );
            let stopped = if self.owned {
                self.logger.shutdown()
            } else {
                Ok(())
            };
            sc_agent_types::after_failure(closed, stopped, "log.shutdown")
        })
    }
}
fn succeeded(envelope: &Value) -> bool {
    envelope.get("ok").and_then(Value::as_bool) == Some(true)
}
/// `outcome`, or the failure of ending its run; a failed outcome keeps that failure as a cause.
fn completed(outcome: Value, ended: &Value) -> Value {
    if succeeded(ended) {
        outcome
    } else if succeeded(&outcome) {
        ended.clone()
    } else {
        let failure = ended.get("error").unwrap_or(ended);
        sc_agent_types::after_failure(outcome, Err::<(), _>(failure), "run.close")
    }
}
fn with_sleep(effects: SendEffects, callback: Py<PyAny>, waiting: Arc<Cancel>) -> SendEffects {
    effects.with_wait(move |delay| {
        waiting.check()?;
        Python::attach(|py| {
            match call_back::<_, Py<PyAny>>(&callback, delay.as_secs_f64(), &waiting) {
                Ok(_) => {}
                Err(e) if e.is_instance_of::<PyKeyboardInterrupt>(py) => {}
                Err(e) => return Err(error("sc_agent.callback", e)),
            }
            waiting.check()
        })
    })
}
/// A caller-owned stop flag; every `Run` given it stops together.
#[pyclass(name = "Cancel", frozen)]
struct PyCancel(Arc<Cancel>);
#[pymethods]
impl PyCancel {
    #[new]
    fn new() -> Self {
        Self(Arc::new(Cancel::default()))
    }
    fn cancel(&self, py: Python<'_>) -> Py<PyAny> {
        self.0.cancel();
        sc_agent_log::python::raw(py, sc_agent_types::result(Ok(Value::Null)))
    }
}
#[pyclass(name = "Run", frozen)]
struct PyRun(Result<Live, Value>);
#[derive(FromPyObject)]
enum Request<'py> {
    Object(Bound<'py, PyDict>),
    Text(String),
}

impl PyRun {
    fn request(value: Request<'_>) -> Result<Value, Error> {
        let parsed: Value = match value {
            Request::Text(text) => {
                serde_json::from_str(&text).map_err(|e| error("decision.request_parse", e))?
            }
            Request::Object(object) => decode(object.as_any())?,
        };
        if !parsed.is_object() {
            return Err(error(
                "decision.request_parse",
                "request must be a JSON object",
            ));
        }
        Ok(parsed)
    }

    fn with(&self, py: Python<'_>, f: impl FnOnce(&Live) -> Result<Value, Error>) -> Py<PyAny> {
        self.with_run(py, |live| f(live).map(Ok))
    }
    /// Like `with`, for a value of the Run itself: no logger is used, so it also answers after close.
    fn read(&self, py: Python<'_>, f: impl FnOnce(&Live) -> Result<Value, Error>) -> Py<PyAny> {
        sc_agent_log::python::raw(
            py,
            match &self.0 {
                Ok(live) => sc_agent_types::result(f(live)),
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
        sc_agent_log::python::raw(
            py,
            match &self.0 {
                Ok(live) => sc_agent_log::finish(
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
    #[pyo3(signature=(*, tool, agent_role, model=None, project=None, config_dir=None, general_log=None, timeout_secs=None, workers=None, base_url=None, sleep=None, keyring_lookup=None, tool_version=None, mode=None, cache=None, cancel=None, repository_root=None))]
    fn new(
        py: Python<'_>,
        tool: String,
        agent_role: String,
        model: Option<String>,
        project: Option<String>,
        config_dir: Option<String>,
        general_log: Option<&Bound<'_, PyAny>>,
        timeout_secs: Option<f64>,
        workers: Option<i64>,
        base_url: Option<String>,
        sleep: Option<Py<PyAny>>,
        keyring_lookup: Option<Py<PyAny>>,
        tool_version: Option<String>,
        mode: Option<String>,
        cache: Option<bool>,
        cancel: Option<PyRef<'_, PyCancel>>,
        repository_root: Option<PathBuf>,
    ) -> Self {
        let created = (|| {
            let (sleep, lookup) = (callback(sleep, py)?, callback(keyring_lookup, py)?);
            let args = RunArgs {
                tool: tool.clone(),
                model,
                project,
                agent_role,
                config_dir: config_dir.map(PathBuf::from),
                timeout_secs,
                workers,
                base_url,
            };
            let logger = injected(general_log, &tool)?;
            let tool_version = tool_version.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
            let mode = mode.unwrap_or_else(|| RUN_MODE.to_owned());
            let cancel = cancel.map_or_else(Arc::default, |given| given.0.clone());
            let environment = std::env::vars_os().collect::<Vec<_>>();
            let keyring: Arc<sc_agent_root::KeyringFn> = match lookup {
                Some(callback) => {
                    let waiting = cancel.clone();
                    Arc::new(move |name: &str| {
                        call_back(&callback, name.to_owned(), &waiting)
                            .map_err(|e| KeyringError::Read(e.to_string()))
                    })
                }
                None => sc_agent_root::keyring(environment.clone(), &cancel),
            };
            // Repository subprocesses, the keychain read and the sqlite open touch no Python object;
            // the callbacks re-attach themselves.
            py.detach(move || {
                let repository = sc_agent_log::repository(repository_root.as_deref())?;
                let input = PlanInput {
                    args,
                    repository: &repository,
                    tool_version,
                    mode,
                    environment,
                    cache,
                };
                let configured_cancel = cancel.clone();
                let assembled = sc_agent_root::decision_run(
                    input,
                    &cancel,
                    keyring.clone(),
                    logger,
                    move |effects| match sleep {
                        Some(callback) => with_sleep(effects, callback, configured_cancel),
                        None => effects,
                    },
                )?;
                Ok(Live {
                    run: assembled.run,
                    logger: assembled.logger,
                    owned: assembled.owned,
                    plan: assembled.plan,
                    cancel,
                    keyring,
                    ended: OnceLock::new(),
                })
            })
        })();
        Self(created.map_err(|e| {
            decode(fail(py, general_log, &tool, e).bind(py))
                .unwrap_or_else(|failure| sc_agent_types::result(Err(failure)))
        }))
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
            let result = py.detach(|| live.end().clone());
            if !succeeded(&result) {
                let message = result.to_string();
                let envelope = sc_agent_log::python::raw(py, result);
                PyErr::new::<PyRuntimeError, _>(format!("sc-agent Run.close failed: {message}"))
                    .write_unraisable(py, Some(envelope.bind(py)));
            }
        }
        false
    }
    /// Closes the run; a close or logger-shutdown failure is the returned value. Idempotent.
    fn close(&self, py: Python<'_>) -> Py<PyAny> {
        let ended = match &self.0 {
            Ok(live) => py.detach(|| live.end().clone()),
            Err(e) => e.clone(),
        };
        sc_agent_log::python::raw(py, ended)
    }
    #[getter]
    fn run_id(&self, py: Python<'_>) -> Py<PyAny> {
        self.read(py, |live| Ok(json!(live.run.run_id().0)))
    }
    /// The repository and project this Run records with each response.
    #[getter]
    fn identity(&self, py: Python<'_>) -> Py<PyAny> {
        self.read(py, |live| {
            Ok(json!({"repo": live.plan.repo, "project": live.plan.project()?}))
        })
    }
    fn sends_to(&self, py: Python<'_>, provider: &str) -> Py<PyAny> {
        self.with(py, |live| {
            py.detach(|| live.plan.sends_to(provider, &*live.keyring))
                .map(Value::Bool)
        })
    }
    #[pyo3(signature=(request, *, cache=None))]
    fn send(&self, py: Python<'_>, request: &Bound<'_, PyAny>, cache: Option<bool>) -> Py<PyAny> {
        let request = request.extract::<Request<'_>>();
        self.with_run(py, |live| {
            let value = Self::request(request.map_err(invalid)?)?;
            live.unended()?;
            Ok(interruptible(py, &live.cancel, || {
                live.run.send_with(&value, cache)
            }))
        })
    }
    #[pyo3(signature=(requests, *, on_result=None, cache=None))]
    fn send_batch(
        &self,
        py: Python<'_>,
        requests: &Bound<'_, PyAny>,
        on_result: Option<Py<PyAny>>,
        cache: Option<bool>,
    ) -> Py<PyAny> {
        let completed = callback(on_result, py);
        let requests = requests.try_iter().and_then(|values| {
            values
                .map(|value| value.and_then(|value| value.extract::<Request<'_>>()))
                .collect::<PyResult<Vec<_>>>()
        });
        self.with(py, |live| {
            let completed = completed?;
            let requests = requests
                .map_err(invalid)?
                .into_iter()
                .map(Self::request)
                .collect::<Result<Vec<_>, _>>()?;
            live.unended()?;
            let callback_error = Mutex::new(None);
            let on_result = |index, value: &Value| {
                if let Some(callback) = &completed {
                    Python::attach(|py| {
                        if let Err(e) = callback
                            .call1(py, (index, sc_agent_log::python::raw(py, value.clone())))
                        {
                            live.cancel.cancel();
                            if !e.is_instance_of::<PyKeyboardInterrupt>(py)
                                && let Ok(mut first) = callback_error.lock()
                                && first.is_none()
                            {
                                *first = Some(error("sc_agent.callback", e));
                            }
                        }
                    });
                }
            };
            let result = interruptible(py, &live.cancel, || {
                live.run.send_batch_with(&requests, &on_result, cache)
            });
            callback_result(callback_error, result)
        })
    }
    fn cancel(&self, py: Python<'_>) -> Py<PyAny> {
        self.with(py, |live| {
            live.cancel.cancel();
            Ok(Value::Null)
        })
    }
}
/// A `Run` for one call, from the caller's options; `tool` defaults to decidr and `cache` to off.
fn open<'py>(py: Python<'py>, options: Option<&Bound<'py, PyDict>>) -> PyResult<Bound<'py, PyRun>> {
    let given = options.map_or_else(|| PyDict::new(py), Clone::clone);
    given.call_method1("setdefault", ("tool", "decidr"))?;
    given.call_method1("setdefault", ("cache", false))?;
    let run = py.get_type::<PyRun>().call((), Some(&given))?;
    Ok(run.cast_into::<PyRun>()?)
}
/// Opens a `Run`, makes one call and ends it. Nothing is raised: an exception and a failure to
/// end the run are returned as error values.
fn once<'py>(
    py: Python<'py>,
    method: &str,
    argument: Option<Bound<'py, PyAny>>,
    call: Option<&Bound<'py, PyDict>>,
    options: Option<&Bound<'py, PyDict>>,
) -> Py<PyAny> {
    let run = match open(py, options) {
        Ok(run) => run,
        Err(failure) => {
            let given = |name| options.and_then(|options| options.get_item(name).ok().flatten());
            let tool = given("tool").and_then(|tool| tool.extract::<String>().ok());
            let tool = tool.as_deref().unwrap_or("decidr");
            let error = invalid(failure.value(py));
            return fail(py, given("general_log").as_ref(), tool, error);
        }
    };
    let sent = run.call_method(method, (argument,), call);
    let ended = match &run.get().0 {
        Ok(live) => Some(py.detach(|| live.end())),
        Err(_) => None,
    };
    let ended = ended.filter(|ended| !succeeded(ended));
    let outcome = match sent {
        Ok(sent) if ended.is_none() => return sent.unbind(),
        Ok(sent) => decode(&sent).unwrap_or_else(|e| sc_agent_types::result(Err(e))),
        Err(failure) => sc_agent_types::result(Err(invalid(failure.value(py)))),
    };
    let outcome = match ended {
        Some(ended) => completed(outcome, ended),
        None => outcome,
    };
    sc_agent_log::python::raw(py, outcome)
}
#[pyfunction(signature=(request=None, **options))]
fn send<'py>(
    py: Python<'py>,
    request: Option<Bound<'py, PyAny>>,
    options: Option<&Bound<'py, PyDict>>,
) -> Py<PyAny> {
    once(py, "send", request, None, options)
}
#[pyfunction(signature=(requests=None, *, on_result=None, **options))]
fn send_batch<'py>(
    py: Python<'py>,
    requests: Option<Bound<'py, PyAny>>,
    on_result: Option<Bound<'py, PyAny>>,
    options: Option<&Bound<'py, PyDict>>,
) -> Py<PyAny> {
    let call = PyDict::new(py);
    match call.set_item("on_result", on_result) {
        Ok(()) => once(py, "send_batch", requests, Some(&call), options),
        Err(failure) => {
            sc_agent_log::python::raw(py, sc_agent_types::result(Err(invalid(failure.value(py)))))
        }
    }
}
fn catalog() -> Result<Value, Error> {
    sc_agent_config::model_catalog(
        "decidr",
        None,
        None,
        &sc_agent_log::repository(None)?,
        &std::env::vars_os().collect::<Vec<_>>(),
    )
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
    sc_agent_log::python::raw(py, sc_agent_types::result(keys))
}
fn values(params: Vec<Bound<'_, PyAny>>) -> Result<Vec<Value>, Error> {
    params.iter().map(decode).collect()
}
fn statements(sql: &[String]) -> Vec<Statement> {
    sql.iter()
        .map(|sql| Statement {
            sql: sql.clone(),
            params: Vec::new(),
        })
        .collect()
}
fn injected(given: Option<&Bound<'_, PyAny>>, tool: &str) -> Result<Option<Arc<Logger>>, Error> {
    given
        .filter(|value| !value.is_none())
        .map(|value| logger_for(Some(value), tool, log_root))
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
        f: impl FnOnce(&mut Db, &Context) -> Result<Value, Error> + Send,
    ) -> Py<PyAny> {
        let outcome = interruptible(py, &self.cancel, || {
            let mut db = self.cancel.lock(&self.db)?;
            f(
                &mut db,
                &Context::new(&self.cancel, Instant::now() + SQLITE_LOCK_WAIT_LIMIT),
            )
        });
        sc_agent_log::python::raw(
            py,
            sc_agent_log::report_optional(self.logger.as_deref(), outcome),
        )
    }
}
#[pymethods]
impl Database {
    #[pyo3(signature=(owner, version, create, *, upgrades=None))]
    fn register_schema(
        &self,
        py: Python<'_>,
        owner: String,
        version: String,
        create: Vec<String>,
        upgrades: Option<Vec<(String, String, Vec<String>)>>,
    ) -> Py<PyAny> {
        self.with(py, move |db, ctx| {
            let upgrades = upgrades.unwrap_or_default();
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
                    create: &create,
                    upgrades: &steps,
                },
                ctx,
            )
            .map(|()| Value::Null)
        })
    }
    #[pyo3(signature=(sql, params=None))]
    fn execute(
        &self,
        py: Python<'_>,
        sql: String,
        params: Option<Vec<Bound<'_, PyAny>>>,
    ) -> Py<PyAny> {
        let params = values(params.unwrap_or_default());
        self.with(py, move |db, ctx| {
            db.execute(
                &Statement {
                    sql,
                    params: params?,
                },
                ctx,
            )
            .map(|n| json!(n))
        })
    }
    fn execute_batch(
        &self,
        py: Python<'_>,
        statements: Vec<(String, Vec<Bound<'_, PyAny>>)>,
    ) -> Py<PyAny> {
        let batch = statements
            .into_iter()
            .map(|(sql, params)| {
                Ok(Statement {
                    sql,
                    params: values(params)?,
                })
            })
            .collect::<Result<Vec<_>, Error>>();
        self.with(py, move |db, ctx| {
            db.execute_batch(&batch?, ctx).map(|()| Value::Null)
        })
    }
    #[pyo3(signature=(sql, params=None))]
    fn query(
        &self,
        py: Python<'_>,
        sql: String,
        params: Option<Vec<Bound<'_, PyAny>>>,
    ) -> Py<PyAny> {
        let params = values(params.unwrap_or_default());
        self.with(py, move |db, ctx| {
            db.query(
                &Statement {
                    sql,
                    params: params?,
                },
                ctx,
            )
            .map(|rows| json!(rows))
        })
    }
}
/// `sc_agent.database(root)`: opens the store in folder `root` (default: the global folder), registering the core schema first as the core does.
#[pyfunction(signature=(root=None,*,general_log=None,tool="decidr"))]
fn database(
    py: Python<'_>,
    root: Option<String>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let made = (|| {
        let logger = injected(general_log, tool)?;
        let (cancel, db) = py.detach(|| {
            let environment = std::env::vars_os().collect::<Vec<_>>();
            let path = sc_agent_root::session_database(root.map(PathBuf::from), &environment)?;
            sc_agent_sqlite::session_log(&path)?;
            let cancel = Arc::new(Cancel::default());
            let db = Db::open(
                &path,
                &Context::new(&cancel, Instant::now() + SQLITE_LOCK_WAIT_LIMIT),
            )?;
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
    made.unwrap_or_else(|e| fail(py, general_log, tool, e))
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
    fn typed<T: pyo3::PyClass + Into<PyClassInitializer<T>>>(
        &self,
        py: Python<'_>,
        outcome: Result<T, Error>,
    ) -> Py<PyAny> {
        match outcome
            .and_then(|v| Py::new(py, v).map_err(invalid))
            .and_then(|v| envelope(py, v.into_any()))
        {
            Ok(value) => value,
            Err(e) => sc_agent_log::python::raw(
                py,
                sc_agent_log::report_optional(self.logger.as_deref(), Err(e)),
            ),
        }
    }
}
#[pymethods]
impl Reader {
    #[pyo3(signature=(sql, params=None, versions=None))]
    fn query(
        &self,
        py: Python<'_>,
        sql: String,
        params: Option<Vec<Bound<'_, PyAny>>>,
        versions: Option<BTreeMap<String, String>>,
    ) -> Py<PyAny> {
        let outcome = (|| {
            let params = values(params.unwrap_or_default())?;
            let versions = versions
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
        sc_agent_log::python::raw(
            py,
            sc_agent_log::report_optional(
                self.logger.as_deref(),
                outcome.map(|rows| json!(rows.rows)),
            ),
        )
    }
    fn session(&self, py: Python<'_>, session_id: &str) -> Py<PyAny> {
        let outcome = self
            .fetch(py, ReadQuery::session(session_id))
            .and_then(|rows| session_record(&rows, session_id));
        self.typed(py, outcome)
    }
    fn run(&self, py: Python<'_>, run_id: &str) -> Py<PyAny> {
        let outcome = self
            .fetch(py, ReadQuery::run(run_id))
            .and_then(|rows| run_record(&rows, run_id));
        self.typed(py, outcome)
    }
}
/// `sc_agent.reader(root)`, `root` as for `database`: a separate read-only handle; it never upgrades the store.
#[pyfunction(signature=(root=None,*,general_log=None,tool="decidr"))]
fn reader(
    py: Python<'_>,
    root: Option<String>,
    general_log: Option<&Bound<'_, PyAny>>,
    tool: &str,
) -> Py<PyAny> {
    let made = (|| {
        let logger = injected(general_log, tool)?;
        let reader = py.detach(|| {
            let environment = std::env::vars_os().collect::<Vec<_>>();
            sc_agent_root::session_reader(root.map(PathBuf::from), &environment)
        })?;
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
    made.unwrap_or_else(|e| fail(py, general_log, tool, e))
}

fn session_record(rows: &ReadRows, id: &str) -> Result<schema::SessionRecord, Error> {
    sc_agent_types::session_record(rows)?
        .ok_or_else(|| error("sc_agent.not_found", format!("no session {id}")))
}
fn run_record(rows: &ReadRows, id: &str) -> Result<schema::RunRecord, Error> {
    sc_agent_types::run_record(rows)?
        .ok_or_else(|| error("sc_agent.not_found", format!("no run {id}")))
}

#[pyclass(frozen, eq, get_all, skip_from_py_object)]
#[derive(Clone, Debug, PartialEq)]
struct CategoryInfo {
    name: &'static str,
    code: &'static str,
    retryable: bool,
}
#[pymethods]
impl CategoryInfo {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let Self {
            name,
            code,
            retryable,
        } = self.clone();
        schema::py_show!(py, "CategoryInfo"; name, code, retryable)
    }
}

pub fn register(parent: &Bound<'_, PyModule>, module_name: &str) -> PyResult<()> {
    let module = PyModule::new(parent.py(), "decidr")?;
    module.add_function(wrap_pyfunction!(logger, &module)?)?;
    module.add_function(wrap_pyfunction!(log, &module)?)?;
    module.add_function(wrap_pyfunction!(flush, &module)?)?;
    module.add_function(wrap_pyfunction!(digest, &module)?)?;
    module.add_function(wrap_pyfunction!(typed_answer, &module)?)?;
    module.add_function(wrap_pyfunction!(check_answers, &module)?)?;
    module.add_function(wrap_pyfunction!(categories, &module)?)?;
    module.add_function(wrap_pyfunction!(provider_keys, &module)?)?;
    module.add_function(wrap_pyfunction!(database, &module)?)?;
    module.add_function(wrap_pyfunction!(reader, &module)?)?;
    sc_agent_log::python::register_logger(&module, module_name)?;
    module.add_class::<PyCancel>()?;
    module.add_function(wrap_pyfunction!(send, &module)?)?;
    module.add_function(wrap_pyfunction!(send_batch, &module)?)?;
    module.add_class::<PyRun>()?;
    module.add_class::<Database>()?;
    module.add_class::<Reader>()?;
    module.add_class::<schema::MessageRow>()?;
    module.add_class::<schema::ResponseRow>()?;
    module.add_class::<schema::RunRow>()?;
    module.add_class::<schema::RunEntryRow>()?;
    module.add_class::<schema::SessionRecord>()?;
    module.add_class::<schema::RunEntryRecord>()?;
    module.add_class::<schema::RunRecord>()?;
    module.add_class::<schema::Bounds>()?;
    let answer = module.py().get_type::<schema::Answer>();
    for variant in ["Noul", "Choice", "Score", "Box"] {
        let answer_type = answer.getattr(variant)?;
        let name = format!("{variant}Answer");
        answer_type.setattr("__name__", name.as_str())?;
        answer_type.setattr("__qualname__", name.as_str())?;
        module.add(name, answer_type)?;
    }
    module.add_class::<CategoryInfo>()?;
    module.add("TYPESAFE", sc_agent_config::TYPESAFE)?;
    module.add("RESULTS_OWNER", schema::RESULTS_OWNER)?;
    module.add("RESULTS_SCHEMA_VERSION", schema::RESULTS_SCHEMA_VERSION)?;
    module.add("RESULT_COLUMNS", schema::RESULT_COLUMNS)?;
    module.add("RESULTS_CREATE_SQL", schema::RESULTS_CREATE_SQL)?;
    module.add("INSERT_RESULT_RUN_SQL", schema::INSERT_RESULT_RUN_SQL)?;
    module.add("INSERT_RESULT_SQL", schema::INSERT_RESULT_SQL)?;
    module.add(
        "INSERT_RESULT_SESSION_SQL",
        schema::INSERT_RESULT_SESSION_SQL,
    )?;
    parent.add_submodule(&module)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_agent_types::{Failure, Repository, SendFn};
    use std::ffi::OsString;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    struct Stamp {
        tool_version: Option<String>,
        mode: Option<String>,
        cache: Option<bool>,
    }
    struct Deps {
        repository: Repository,
        environment: Vec<(OsString, OsString)>,
        send: Option<Arc<SendFn>>,
        keyring: Arc<sc_agent_root::KeyringFn>,
    }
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
        let input = PlanInput {
            args,
            repository: &repository,
            environment,
            tool_version: stamp
                .tool_version
                .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned()),
            mode: stamp.mode.unwrap_or_else(|| RUN_MODE.to_owned()),
            cache: stamp.cache,
        };
        let waiting = cancel.clone();
        let assembled = sc_agent_root::decision_run(
            input,
            &cancel,
            keyring.clone(),
            injected,
            move |mut effects| {
                if let Some(send) = send {
                    effects.send = send;
                }
                match sleep {
                    Some(callback) => with_sleep(effects, callback, waiting),
                    None => effects,
                }
            },
        )?;
        Ok(Live {
            run: assembled.run,
            logger: assembled.logger,
            owned: assembled.owned,
            plan: assembled.plan,
            cancel,
            keyring,
            ended: OnceLock::new(),
        })
    }

    #[test]
    fn ending_a_run_returns_the_first_log_failure_every_time()
    -> Result<(), Box<dyn std::error::Error>> {
        let f = fixture("end", Some("phase-n"))?;
        let send: Arc<SendFn> =
            Arc::new(|_, _, _| Err(Failure::Other(error("test.never", "sender called"))));
        let composed = live(&f, send, Arc::new(|_| Ok(String::new())))?;
        f.logger.shutdown()?;
        let ended = composed.end();
        assert_eq!(
            ended.pointer("/error/id"),
            Some(&Value::from("run.close")),
            "{ended}"
        );
        assert!(ended.to_string().contains("log.flush"), "{ended}");
        assert_eq!(composed.end(), ended);
        let sent = sc_agent_types::result(Ok(Value::Null));
        assert_eq!(&completed(sent, ended), ended);
        let refused = sc_agent_types::result(Err(error("http.network", "boom")));
        let both = completed(refused, ended);
        assert_eq!(
            both.pointer("/error/id"),
            Some(&Value::from("http.network")),
            "{both}"
        );
        assert!(both.to_string().contains("log.flush"), "{both}");
        Ok(())
    }

    #[test]
    fn registers_decidr_submodule_with_decision_api() -> PyResult<()> {
        Python::initialize();
        Python::attach(|py| {
            let parent = PyModule::new(py, "parent")?;
            super::register(&parent, "sc_agent._native")?;
            let decidr = parent.getattr("decidr")?;
            for name in [
                "Logger",
                "Run",
                "Database",
                "Reader",
                "provider_keys",
                "TYPESAFE",
            ] {
                assert!(decidr.hasattr(name)?, "missing decidr.{name}");
            }
            Ok(())
        })
    }

    fn cancelling_sleep(cancel: Arc<Cancel>, calls: Arc<AtomicUsize>) -> PyResult<Py<PyAny>> {
        Python::initialize();
        Python::attach(|py| {
            PyCFunction::new_closure(
                py,
                None,
                None,
                move |_: &Bound<'_, pyo3::types::PyTuple>, _: Option<&Bound<'_, PyDict>>| {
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
                environment: f.environment(),
                send: Some(send),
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
        fn environment(&self) -> Vec<(OsString, OsString)> {
            vec![
                (
                    "DECIDR_LOG_ROOT".into(),
                    self.repository.root.join("logs").into_os_string(),
                ),
                (
                    "SC_AGENT_HOME".into(),
                    self.repository.root.join("home").into_os_string(),
                ),
            ]
        }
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
        keyring: Arc<sc_agent_root::KeyringFn>,
    ) -> Result<Live, Error> {
        let stamp = Stamp {
            tool_version: None,
            mode: None,
            cache: Some(false),
        };
        let deps = Deps {
            repository: f.repository.clone(),
            environment: f.environment(),
            send: Some(send),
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
    #[test]
    fn run_id_getter_returns_the_run_identity() -> Result<(), Box<dyn std::error::Error>> {
        let f = fixture("run-id", Some("phase-n"))?;
        let send: Arc<SendFn> =
            Arc::new(|_, _, _| Err(Failure::Other(error("test.never", "unused sender"))));
        let live = live(&f, send, Arc::new(|_| Ok("fixture-key".into())))?;
        let expected = live.run.run_id().0.clone();
        let run = PyRun(Ok(live));
        Python::initialize();
        Python::attach(|py| -> Result<(), Error> {
            for _ in 0..2 {
                let value = run.run_id(py);
                let result = decode(value.bind(py))?;
                assert_eq!(result["value"], expected);
            }
            Ok(())
        })?;
        Ok(())
    }
    fn counted() -> (Arc<AtomicUsize>, Arc<sc_agent_root::KeyringFn>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let keyring: Arc<sc_agent_root::KeyringFn> = Arc::new(move |_: &str| {
            seen.fetch_add(1, Ordering::SeqCst);
            Err(KeyringError::Read("must not be called".into()))
        });
        (calls, keyring)
    }
    fn wheel_log(logger: Arc<Logger>, event: Value) -> Result<Value, Error> {
        Python::initialize();
        Python::attach(|py| {
            let logger = Py::new(py, PyLogger(logger)).map_err(invalid)?;
            let event = sc_agent_log::python::raw(py, event);
            let result = log(
                py,
                Some(logger.bind(py).as_any()),
                event.bind(py).cast::<PyDict>().map_err(invalid)?,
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
        assert!(!composed.run.run_id().0.is_empty());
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
            let keyring: Arc<sc_agent_root::KeyringFn> = if empty_key {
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
    fn a_base_url_override_for_a_keyed_provider_fails_before_lookup_or_send()
    -> Result<(), Box<dyn std::error::Error>> {
        let f = fixture("key-endpoint", Some("phase-n"))?;
        let mut args = f.args();
        args.base_url = Some("https://alternate.example/v1".into());
        let (lookups, keyring) = counted();
        let sent = Arc::new(AtomicUsize::new(0));
        let counter = sent.clone();
        let send: Arc<SendFn> = Arc::new(move |_, _, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Err(Failure::Other(error("test.never", "sender called")))
        });
        let composed = compose(
            Deps {
                repository: f.repository.clone(),
                environment: f.environment(),
                send: Some(send),
                keyring,
            },
            args,
            Some(f.logger.clone()),
            None,
            Arc::new(Cancel::default()),
            Stamp {
                tool_version: None,
                mode: None,
                cache: Some(false),
            },
        )?;
        let request = json!({"state":"evidence","questions":{"q":{"type":"noul"}}});
        assert_eq!(
            failure_id(composed.run.send(&request))?,
            "config.key_endpoint"
        );
        assert_eq!(lookups.load(Ordering::SeqCst), 0);
        assert_eq!(sent.load(Ordering::SeqCst), 0);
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
                    "sc_agent.callback",
                    "controlled callback refusal",
                ))),
                outcome,
            )
            .err()
            .ok_or("combined failure lost")?;
            let value = serde_json::to_value(failure)?;
            assert_eq!(value["id"], "sc_agent.callback");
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
        let kept = sc_agent_log::finish(&logger, false, original);
        assert_eq!(kept["error"]["id"], "http.auth");
        let message = kept["error"]["message"].as_str().ok_or("message absent")?;
        assert!(message.contains("original error"));
        assert!(message.contains("log.flush"));
        let logger_failure = logger_for(None, "invalid logger name", log_root)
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
        let failure =
            sc_agent_log::finish(&logger, false, sc_agent_types::result(Ok(json!("success"))));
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
    fn session_value() -> Value {
        json!({
            "message": {"request_sha256": "sha", "request_json": {"q": 1}},
            "response": {"insert_seq": 7, "row": {
                "session_id": "S1", "request_sha256": "sha", "model_requested": "haiku",
                "model_answered": null, "provider": "anthropic", "repo": "repo",
                "project": "proj", "agent_role": "role", "tool": "decidr",
                "tool_version": "0.6.2", "usage_json": null, "result_json": {"ok": true}
            }}
        })
    }

    fn record_rows(record: Value) -> ReadRows {
        ReadRows {
            columns: vec!["record".into()],
            rows: vec![vec![json!(record.to_string())]],
        }
    }

    #[test]
    fn a_session_row_decodes_its_record() -> Result<(), Box<dyn std::error::Error>> {
        let rows = record_rows(session_value());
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
        let run = json!({"run_id": "R1", "tool": "decidr", "mode": "send"});
        let entry = json!({"run_id": "R1", "entry_seq": 0, "request_sha256": "sha",
                           "session_id": "S1", "cached": true});
        let record = run_record(
            &record_rows(json!({
                "run": run, "ended": true, "entries": [{"entry": entry, "session": session_value()}]
            })),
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
            &record_rows(json!({
                "run": run, "ended": false, "entries": []
            })),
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
