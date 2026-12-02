#![cfg(test)]
use super::*;
use sc_agent_schema::{
    CacheKey, RequestDigest, ResponseRow, RunEndRow, RunEntryRow, RunRow, SuccessfulQuery,
};
use sc_agent_types::{
    BackoffSettings, Cancel, Decoded, Failure, Holdoffs, Method, ReadRows, Reply, Request,
    Resolved, ResolvedMemo, ResponseRules, RetryPolicy, RunIdentity, Selected, SendEffects,
    SessionLog, Target, Wire,
};
use sc_observability::{LoggerConfig, ServiceName};
use std::{
    fmt::Debug,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering as Order},
    },
    time::{Duration, Instant},
};

type Extra = (Option<String>, Option<Value>, String);
type Check = Result<(), String>;

fn s(e: impl Debug) -> String {
    format!("{e:?}")
}

fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    m.lock().map_err(s)
}

struct Shape;
impl Llm for Shape {
    fn prepare(&self, req: &LlmRequest, _: &PrepareContext) -> Result<Request, Error> {
        Ok(Request {
            method: Method::Post,
            path: "/chat".into(),
            headers: vec![],
            body: json!({"messages": req.messages}),
            auth: None,
        })
    }
    fn decode(&self, reply: &Reply) -> Result<Decoded<Value>, Error> {
        Ok(Decoded {
            value: serde_json::from_str(&reply.body)
                .map_err(|e| error("decision.response_parse", e))?,
            model_answered: Some("m-answered".into()),
            usage: Some(json!({"tokens": 3})),
        })
    }
}

#[derive(Default)]
struct Recorder {
    runs: Mutex<Vec<String>>,
    run_failure: Mutex<Option<&'static str>>,
    successes: Mutex<Vec<(Value, String, String, i64)>>,
    extras: Mutex<Vec<Extra>>,
    ends: Mutex<usize>,
    end_attempts: Mutex<usize>,
    end_failure: Mutex<Option<&'static str>>,
    cached_response: Mutex<Option<ResponseRow>>,
    cache_keys: Mutex<Vec<(RequestDigest, String)>>,
    cached_entries: Mutex<Vec<RunEntryRow>>,
    lookup_failure: Mutex<Option<&'static str>>,
    cached_entry_failure: Mutex<Option<&'static str>>,
    cancel_on_lookup: Mutex<Option<Arc<Cancel>>>,
}
impl SessionLog for Recorder {
    fn record_run(&self, run: &RunRow, _: &Cancel) -> Result<(), Error> {
        if let Some(id) = *lock(&self.run_failure).map_err(|e| error("test", e))? {
            return Err(error(id, "run start failed"));
        }
        lock(&self.runs)
            .map_err(|e| error("test", e))?
            .push(run.run_id.0.clone());
        Ok(())
    }
    fn record_success(&self, query: SuccessfulQuery<'_>, _: &Cancel) -> Result<(), Error> {
        lock(&self.extras).map_err(|e| error("test", e))?.push((
            query.response.model_answered.clone(),
            query.response.usage_json.clone(),
            query.request.request_sha256.0.clone(),
        ));
        lock(&self.successes).map_err(|e| error("test", e))?.push((
            query.request.request_json.clone(),
            query.request.request_sha256.0.clone(),
            query.response.session_id.0.clone(),
            query.entry.entry_seq,
        ));
        *lock(&self.cached_response).map_err(|e| error("test", e))? = Some(ResponseRow {
            insert_seq: 1,
            row: query.response.clone(),
        });
        Ok(())
    }
    fn record_cached_entry(&self, entry: &RunEntryRow, _: &Cancel) -> Result<(), Error> {
        if let Some(id) = *lock(&self.cached_entry_failure).map_err(|e| error("test", e))? {
            return Err(error(id, "cached entry failed"));
        }
        lock(&self.cached_entries)
            .map_err(|e| error("test", e))?
            .push(entry.clone());
        Ok(())
    }
    fn lookup_cached(&self, key: CacheKey<'_>, _: &Cancel) -> Result<Option<ResponseRow>, Error> {
        lock(&self.cache_keys)
            .map_err(|e| error("test", e))?
            .push((key.request_sha256.clone(), key.model_requested.into()));
        if let Some(id) = *lock(&self.lookup_failure).map_err(|e| error("test", e))? {
            return Err(error(id, "cache lookup failed"));
        }
        if let Some(cancel) = lock(&self.cancel_on_lookup)
            .map_err(|e| error("test", e))?
            .as_ref()
        {
            cancel.cancel();
        }
        Ok(lock(&self.cached_response)
            .map_err(|e| error("test", e))?
            .clone()
            .filter(|hit| {
                &hit.row.request_sha256 == key.request_sha256
                    && hit.row.model_requested == key.model_requested
            }))
    }
    fn record_run_end(&self, _: &RunEndRow, _: &Cancel) -> Result<(), Error> {
        *lock(&self.end_attempts).map_err(|e| error("test", e))? += 1;
        if let Some(id) = *lock(&self.end_failure).map_err(|e| error("test", e))? {
            return Err(error(id, "run end failed"));
        }
        *lock(&self.ends).map_err(|e| error("test", e))? += 1;
        Ok(())
    }
}

struct Reader {
    rows: Vec<Vec<Value>>,
    seen: Mutex<Vec<(String, Vec<Value>)>>,
}
impl SessionLogReader for Reader {
    fn query(&self, query: &ReadQuery, _: &Cancel) -> Result<ReadRows, Error> {
        lock(&self.seen)
            .map_err(|e| error("test", e))?
            .push((query.sql.clone(), query.params.clone()));
        Ok(ReadRows {
            columns: [
                "insert_seq",
                "session_id",
                "request_sha256",
                "model_requested",
                "model_answered",
                "provider",
                "repo",
                "project",
                "agent_role",
                "tool",
                "tool_version",
                "usage_json",
                "result_json",
                "request_json",
            ]
            .map(String::from)
            .to_vec(),
            rows: self.rows.clone(),
        })
    }
}

struct Fixture {
    run: LlmRun,
    log: Arc<Recorder>,
    bodies: Arc<Mutex<Vec<Value>>>,
    root: PathBuf,
    // Fields drop in declaration order: the run releases its logger before this guard.
    _temporary: TempRoot,
}

struct TempRoot {
    path: PathBuf,
    logger: Option<Arc<Logger>>,
}

impl TempRoot {
    fn new() -> Result<Self, String> {
        Self::under(&std::env::temp_dir(), &ROOTS)
    }

    fn under(parent: &Path, next: &AtomicUsize) -> Result<Self, String> {
        loop {
            let index = next
                .try_update(Order::SeqCst, Order::SeqCst, |n| n.checked_add(1))
                .map_err(|_| "temporary directory counter exhausted".to_owned())?;
            let path = parent.join(format!("sc-llm-{}-{index}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path, logger: None }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(s(e)),
            }
        }
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let shutdown = match self.logger.take() {
            Some(logger) => logger.shutdown().map_err(s),
            None => Ok(()),
        };
        let removed = std::fs::remove_dir_all(&self.path);
        if std::thread::panicking() {
            if let Err(e) = shutdown {
                eprintln!("test logger shutdown failed: {e}");
            }
            if let Err(e) = removed {
                eprintln!(
                    "test directory cleanup failed for {}: {e}",
                    self.path.display()
                );
            }
        } else {
            assert!(
                shutdown.is_ok(),
                "test logger shutdown failed: {shutdown:?}"
            );
            assert!(
                removed.is_ok(),
                "test directory cleanup failed for {}: {removed:?}",
                self.path.display()
            );
        }
    }
}

static ROOTS: AtomicUsize = AtomicUsize::new(0);

fn fixture(fail: bool, reader: Option<Arc<dyn SessionLogReader>>) -> Result<Fixture, String> {
    fixture_resolving(fail, reader, None)
}

/// `resolver_fails` is the id the resolver fails with; `None` resolves.
fn fixture_resolving(
    fail: bool,
    reader: Option<Arc<dyn SessionLogReader>>,
    resolver_fails: Option<&'static str>,
) -> Result<Fixture, String> {
    fixture_with_log(
        fail,
        reader,
        resolver_fails,
        Arc::new(Recorder::default()),
        TempRoot::new()?,
    )
}

fn fixture_with_log(
    fail: bool,
    reader: Option<Arc<dyn SessionLogReader>>,
    resolver_fails: Option<&'static str>,
    log: Arc<Recorder>,
    mut temporary: TempRoot,
) -> Result<Fixture, String> {
    let bodies = Arc::new(Mutex::new(vec![]));
    let seen = bodies.clone();
    let ids = AtomicUsize::new(0);
    let send = move |request: &Request, _: &Target, _: Duration| {
        seen.lock()
            .map_err(|e| Failure::Other(error("test", e)))?
            .push(request.body.clone());
        match fail {
            true => Err(Failure::Other(error("http.network", "refused"))),
            false => Ok(Reply {
                status: 200,
                headers: vec![],
                body: json!("hello").to_string(),
            }),
        }
    };
    let resolve = Arc::new(move || -> Result<Resolved<dyn Llm>, Error> {
        if let Some(id) = resolver_fails {
            return Err(error(id, "resolver failed"));
        }
        Ok(Resolved {
            selected: Selected {
                provider: "test".into(),
                wire: Wire::Chat,
                system: Some("selected-sys".into()),
                target: Target::from_preflight("http://localhost/v1".into(), || Ok(None))?,
                model: "m".into(),
                timeout: Duration::from_secs(1),
                policy: RetryPolicy {
                    max_sends: 1,
                    rules: ResponseRules {
                        auth: vec![],
                        quota: vec![],
                        quota_markers: vec![],
                        transient: vec![],
                    },
                    backoff: BackoffSettings {
                        initial: Duration::ZERO,
                        factor: 1.0,
                        jitter: false,
                    },
                },
            },
            shape: Box::new(Shape),
            project: sc_agent_types::Slug::new("p")?,
        })
    });
    let parts = RuntimeParts::<dyn Llm> {
        resolve,
        memo: ResolvedMemo::default(),
        effects: SendEffects {
            send: Arc::new(send),
            wait: Arc::new(|_| Ok(())),
            now: Arc::new(Instant::now),
        },
        session: log.clone(),
        cancel: Arc::new(Cancel::default()),
        identity: RunIdentity {
            repo: "r".into(),
            agent_role: sc_agent_types::Slug::new("a").map_err(s)?,
            tool: "t".into(),
            tool_version: "1".into(),
            mode: "llm".into(),
        },
        holdoffs: Arc::new(Holdoffs::default()),
        workers: 1,
        cache: false,
        new_id: Arc::new(move || format!("id-{}", ids.fetch_add(1, Order::SeqCst))),
    };
    let root = temporary.path.clone();
    let mut config =
        LoggerConfig::default_for(ServiceName::new("sc-llm-test").map_err(s)?, root.clone());
    config.enable_console_sink = false;
    let logger = Arc::new(Logger::new(config).map_err(s)?);
    temporary.logger = Some(logger.clone());
    let run = LlmRun::new(parts, logger, reader).map_err(s)?;
    Ok(Fixture {
        run,
        log,
        bodies,
        root,
        _temporary: temporary,
    })
}

fn request() -> LlmRequest {
    LlmRequest {
        system: Some("sys".into()),
        messages: json!([{"role": "user", "content": "hi"}]),
        schema: None,
    }
}

#[test]
fn call_success_records_one_row() -> Check {
    let f = fixture(false, None)?;
    assert_eq!(f.run.call(&request()).map_err(s)?, json!("hello"));
    let rows = lock(&f.log.successes)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].3, 0);
    assert_eq!(rows[0].2, "id-1");
    let extras = lock(&f.log.extras)?;
    assert_eq!(extras[0].0.as_deref(), Some("m-answered"));
    assert_eq!(extras[0].1, Some(json!({"tokens": 3})));
    assert_eq!(rows[0].0, serde_json::to_value(request()).map_err(s)?);
    assert_eq!(request_digest(&rows[0].0).map_err(s)?.0, extras[0].2);
    assert_eq!(rows[0].0["messages"], request().messages);
    assert_eq!(f.run.run_id().0, "id-0");
    assert_eq!(lock(&f.log.runs)?.as_slice(), [f.run.run_id().0.clone()]);
    Ok(())
}

#[test]
fn call_failure_records_no_row() -> Check {
    let f = fixture(true, None)?;
    assert!(f.run.call(&request()).is_err());
    assert!(lock(&f.log.successes)?.is_empty());
    Ok(())
}

#[test]
fn close_records_run_end() -> Check {
    let f = fixture(false, None)?;
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 1);
    Ok(())
}

#[test]
fn resume_without_reader_is_typed_error() -> Check {
    let f = fixture(false, None)?;
    let Err(Error::Failure { id, .. }) = f.run.resume(&SessionId("x".into()), "more") else {
        return Err("expected failure".into());
    };
    assert_eq!(id, RESUME_UNAVAILABLE_ID);
    assert!(lock(&f.bodies)?.is_empty());
    Ok(())
}

#[test]
fn resume_unknown_session_errors_before_send() -> Check {
    let reader = Arc::new(Reader {
        rows: vec![],
        seen: Mutex::new(vec![]),
    });
    let f = fixture(false, Some(reader.clone()))?;
    let Err(Error::Failure { id, .. }) = f.run.resume(&SessionId("x".into()), "more") else {
        return Err("expected failure".into());
    };
    assert_eq!(id, SESSION_UNKNOWN_ID);
    assert!(lock(&f.bodies)?.is_empty());
    assert!(lock(&f.log.successes)?.is_empty());
    assert_eq!(
        lock(&reader.seen)?[0],
        (SESSION_BY_ID_SQL.to_string(), vec![json!("x")])
    );
    Ok(())
}

#[test]
fn resume_builds_conversation_from_stored_row() -> Check {
    let stored =
        json!({"system": "sys", "messages": [{"role": "user", "content": "hi"}], "schema": null});
    let reader = Arc::new(Reader {
        rows: vec![vec![
            json!(1),
            json!("x"),
            json!("sha"),
            json!("m"),
            json!(null),
            json!("test"),
            json!("r"),
            json!("p"),
            json!("a"),
            json!("t"),
            json!("1"),
            json!(null),
            json!("\"earlier answer\""),
            json!(stored.to_string()),
        ]],
        seen: Mutex::new(vec![]),
    });
    let f = fixture(false, Some(reader))?;
    f.run.resume(&SessionId("x".into()), "more").map_err(s)?;
    assert_eq!(
        lock(&f.bodies)?[0]["messages"],
        json!([
            {"role": "user", "content": "hi"},
            {"role": "assistant", "content": "earlier answer"},
            {"role": "user", "content": "more"}
        ])
    );
    let rows = lock(&f.log.successes)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0["system"], "sys");
    assert_ne!(rows[0].2, "x");
    Ok(())
}

fn log_events(root: &Path) -> Result<Vec<Value>, String> {
    let mut events = vec![];
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let listing = match std::fs::read_dir(&dir) {
            Ok(listing) => listing,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(s(e)),
        };
        for entry in listing {
            let path = entry.map_err(s)?.path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let text = std::fs::read_to_string(&path).map_err(s)?;
                for line in text.lines().filter(|l| !l.trim().is_empty()) {
                    events.push(serde_json::from_str(line).map_err(s)?);
                }
            }
        }
    }
    Ok(events)
}

fn errors(root: &Path) -> Result<Vec<Value>, String> {
    Ok(log_events(root)?
        .into_iter()
        .filter(|e| e["action"] == "error")
        .collect())
}

#[test]
fn failed_run_close_writes_no_run_end() -> Check {
    let f = fixture(true, None)?;
    assert!(f.run.call(&request()).is_err());
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 0);
    Ok(())
}

#[test]
fn successful_run_close_writes_one_run_end() -> Check {
    let f = fixture(false, None)?;
    f.run.call(&request()).map_err(s)?;
    f.run.call(&request()).map_err(s)?;
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 1);
    Ok(())
}

#[test]
fn close_twice_writes_one_run_end() -> Check {
    let f = fixture(false, None)?;
    f.run.close().map_err(s)?;
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 1);
    Ok(())
}

#[test]
fn entries_are_numbered_from_zero_in_order() -> Check {
    let f = fixture(false, None)?;
    f.run.call(&request()).map_err(s)?;
    f.run.call(&request()).map_err(s)?;
    let rows = lock(&f.log.successes)?;
    assert_eq!((rows[0].3, rows[1].3), (0, 1));
    Ok(())
}

#[test]
fn failed_send_is_logged_exactly_once() -> Check {
    let f = fixture(true, None)?;
    assert!(f.run.call(&request()).is_err());
    f.run.close().map_err(s)?;
    let found = errors(&f.root)?;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0]["target"], "sc-agent");
    let fields = &found[0]["fields"];
    assert_eq!(fields["id"], "http.network");
    assert_eq!(fields["message"], "refused");
    assert_eq!(
        fields["action"],
        "Check the provider endpoint and network connection, then retry."
    );
    assert_eq!(fields["category"], "network");
    assert_eq!(fields["attempts"], 1);
    Ok(())
}

#[test]
fn successful_call_logs_no_error() -> Check {
    let f = fixture(false, None)?;
    f.run.call(&request()).map_err(s)?;
    f.run.close().map_err(s)?;
    assert!(errors(&f.root)?.is_empty());
    Ok(())
}

#[test]
fn a_run_whose_resolver_fails_is_constructed_and_writes_its_run_row() -> Check {
    for id in ["secrets.key_missing", "config.missing_project"] {
        let f = fixture_resolving(false, None, Some(id))?;
        assert_eq!(lock(&f.log.runs)?.as_slice(), [f.run.run_id().0.clone()]);
    }
    Ok(())
}

#[test]
fn the_first_call_returns_the_resolver_error_logs_it_once_and_the_run_has_no_end() -> Check {
    for id in ["secrets.key_missing", "config.missing_project"] {
        let f = fixture_resolving(false, None, Some(id))?;
        let Err(Error::Failure {
            id: got, attempts, ..
        }) = f.run.call(&request())
        else {
            return Err("expected failure".into());
        };
        assert_eq!((got, attempts), (id, None));
        assert!(lock(&f.bodies)?.is_empty());
        assert!(lock(&f.log.successes)?.is_empty());
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.ends)?, 0);
        let found = errors(&f.root)?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["fields"]["id"], id);
    }
    Ok(())
}

#[test]
fn resume_with_a_failing_resolver_returns_its_error() -> Check {
    let stored =
        json!({"system": "sys", "messages": [{"role": "user", "content": "hi"}], "schema": null});
    let reader = Arc::new(Reader {
        rows: vec![vec![
            json!(1),
            json!("x"),
            json!("sha"),
            json!("m"),
            json!(null),
            json!("test"),
            json!("r"),
            json!("p"),
            json!("a"),
            json!("t"),
            json!("1"),
            json!(null),
            json!("\"earlier answer\""),
            json!(stored.to_string()),
        ]],
        seen: Mutex::new(vec![]),
    });
    let f = fixture_resolving(false, Some(reader), Some("secrets.key_missing"))?;
    let Err(Error::Failure { id, .. }) = f.run.resume(&SessionId("x".into()), "more") else {
        return Err("expected failure".into());
    };
    assert_eq!(id, "secrets.key_missing");
    assert!(lock(&f.bodies)?.is_empty());
    Ok(())
}

#[test]
fn a_run_that_never_calls_closes_with_one_run_end_even_if_the_resolver_would_fail() -> Check {
    let f = fixture_resolving(false, None, Some("secrets.key_missing"))?;
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 1);
    Ok(())
}

#[test]
fn invalid_identity_is_refused_before_send_or_session_row() -> Check {
    for (field, value, id, message) in [
        (
            "agent_role",
            "",
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ),
        (
            "agent_role",
            "Phase B",
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ),
        (
            "agent_role",
            ".",
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ),
        (
            "agent_role",
            "..",
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ),
        (
            "agent_role",
            "café",
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ),
        (
            "agent_role",
            "a/b",
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ),
        ("repo", "", "config.identity", "repo is required"),
        ("tool", "", "config.identity", "tool is required"),
        (
            "tool_version",
            "",
            "config.identity",
            "tool_version is required",
        ),
    ] {
        if field == "agent_role" {
            let failure = sc_agent_types::Slug::new(value).expect_err("invalid role accepted");
            assert_eq!(
                serde_json::to_value(failure).map_err(s)?,
                serde_json::to_value(error(id, message)).map_err(s)?,
                "{field}={value:?}"
            );
            continue;
        }
        let mut f = fixture(false, None)?;
        let identity = &mut f.run.parts.identity;
        match field {
            "repo" => identity.repo = value.into(),
            "tool" => identity.tool = value.into(),
            "tool_version" => identity.tool_version = value.into(),
            _ => return Err(format!("unknown identity field {field}")),
        }
        let Err(failure) = f.run.call(&request()) else {
            return Err(format!("expected refusal for {field}={value:?}"));
        };
        assert_eq!(
            serde_json::to_value(failure).map_err(s)?,
            serde_json::to_value(error(id, message)).map_err(s)?,
            "{field}={value:?}"
        );
        assert!(lock(&f.bodies)?.is_empty());
        assert!(lock(&f.log.successes)?.is_empty());
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.ends)?, 0);
        let found = errors(&f.root)?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["fields"]["id"], id);
        assert_eq!(found[0]["fields"]["message"], message);
    }
    Ok(())
}

#[test]
fn invalid_project_is_refused_before_send_or_session_row() -> Check {
    for project in ["", "Phase B", ".", "..", "café", "a/b"] {
        let mut f = fixture(false, None)?;
        let resolve = f.run.parts.resolve.clone();
        f.run.parts.resolve = Arc::new(move || {
            let mut resolved = resolve()?;
            resolved.project = sc_agent_types::Slug::new(project)?;
            Ok(resolved)
        });
        let Err(failure) = f.run.call(&request()) else {
            return Err(format!("expected refusal for project={project:?}"));
        };
        assert_eq!(
            serde_json::to_value(failure).map_err(s)?,
            serde_json::to_value(error(
                "log.invalid_slug",
                "project and agent_role must be lowercase slugs"
            ))
            .map_err(s)?
        );
        assert!(lock(&f.bodies)?.is_empty());
        assert!(lock(&f.log.successes)?.is_empty());
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.ends)?, 0);
        let found = errors(&f.root)?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["fields"]["id"], "log.invalid_slug");
    }
    Ok(())
}

#[test]
fn invalid_identity_is_refused_before_resolution() -> Check {
    let mut f = fixture_resolving(false, None, Some("secrets.key_missing"))?;
    f.run.parts.identity.repo.clear();
    let Err(failure) = f.run.call(&request()) else {
        return Err("expected identity refusal".into());
    };
    assert_eq!(
        serde_json::to_value(failure).map_err(s)?,
        serde_json::to_value(error("config.identity", "repo is required")).map_err(s)?
    );
    assert!(lock(&f.bodies)?.is_empty());
    assert!(lock(&f.log.successes)?.is_empty());
    Ok(())
}

#[test]
fn valid_identity_accepts_all_slug_characters() -> Check {
    let mut f = fixture(false, None)?;
    f.run.parts.identity.agent_role = sc_agent_types::Slug::new("agent-role_1.2").map_err(s)?;
    let resolve = f.run.parts.resolve.clone();
    f.run.parts.resolve = Arc::new(move || {
        let mut resolved = resolve()?;
        resolved.project = sc_agent_types::Slug::new("phase-1_2.3")?;
        Ok(resolved)
    });
    assert_eq!(f.run.call(&request()).map_err(s)?, json!("hello"));
    assert_eq!(lock(&f.bodies)?.len(), 1);
    assert_eq!(lock(&f.log.successes)?.len(), 1);
    Ok(())
}

#[test]
fn cache_hit_returns_the_stored_result_and_records_only_its_entry() -> Check {
    let mut f = fixture(false, None)?;
    f.run.parts.cache = true;
    f.run.call(&request()).map_err(s)?;
    let stored = json!({"cached": "answer"});
    {
        let mut hit = lock(&f.log.cached_response)?;
        let row = &mut hit.as_mut().ok_or("missing response")?.row;
        row.result_json = stored.clone();
        row.agent_role = "original-role".into();
        row.repo = "original-repo".into();
        row.tool = "original-tool".into();
        row.project = "original-project".into();
        row.provider = "original-provider".into();
    }
    let original = lock(&f.log.cached_response)?.clone();
    assert_eq!(f.run.call(&request()).map_err(s)?, stored);
    assert_eq!(lock(&f.bodies)?.len(), 1);
    assert_eq!(lock(&f.log.successes)?.len(), 1);
    assert_eq!(*lock(&f.log.cached_response)?, original);
    let sha = request_digest(&serde_json::to_value(request()).map_err(s)?).map_err(s)?;
    assert_eq!(
        *lock(&f.log.cache_keys)?,
        vec![(sha.clone(), "m".into()); 2]
    );
    assert_eq!(
        *lock(&f.log.cached_entries)?,
        vec![RunEntryRow {
            run_id: f.run.run_id.clone(),
            entry_seq: 1,
            request_sha256: sha,
            session_id: SessionId("id-1".into()),
            cached: true,
        }]
    );
    let mut next = request();
    next.messages = json!([{"role": "user", "content": "different"}]);
    f.run.call(&next).map_err(s)?;
    assert_eq!(lock(&f.bodies)?.len(), 2);
    assert_eq!(lock(&f.log.successes)?[1].3, 2);
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 1);
    assert!(errors(&f.root)?.is_empty());
    Ok(())
}

#[test]
fn cache_disabled_never_looks_up_an_existing_answer() -> Check {
    let f = fixture(false, None)?;
    f.run.call(&request()).map_err(s)?;
    f.run.call(&request()).map_err(s)?;
    assert!(lock(&f.log.cache_keys)?.is_empty());
    assert!(lock(&f.log.cached_entries)?.is_empty());
    assert_eq!(lock(&f.bodies)?.len(), 2);
    assert_eq!(lock(&f.log.successes)?.len(), 2);
    Ok(())
}

#[test]
fn cache_misses_when_the_cached_model_differs() -> Check {
    let mut f = fixture(false, None)?;
    f.run.parts.cache = true;
    f.run.call(&request()).map_err(s)?;
    lock(&f.log.cached_response)?
        .as_mut()
        .ok_or("missing response")?
        .row
        .model_requested = "other-model".into();
    f.run.call(&request()).map_err(s)?;
    assert_eq!(lock(&f.bodies)?.len(), 2);
    assert_eq!(lock(&f.log.successes)?.len(), 2);
    assert!(lock(&f.log.cached_entries)?.is_empty());
    assert_eq!(lock(&f.log.cache_keys)?[1].1, "m");
    Ok(())
}

#[test]
fn cache_errors_are_returned_without_sending_or_ending_the_run() -> Check {
    for lookup in [true, false] {
        let mut f = fixture(false, None)?;
        f.run.parts.cache = true;
        f.run.call(&request()).map_err(s)?;
        if lookup {
            *lock(&f.log.lookup_failure)? = Some("log.sqlite_read");
        } else {
            *lock(&f.log.cached_entry_failure)? = Some("log.sqlite_write");
        }
        let Err(failure) = f.run.call(&request()) else {
            return Err("expected cache error".into());
        };
        let expected = if lookup {
            error("log.sqlite_read", "cache lookup failed")
        } else {
            error("log.sqlite_write", "cached entry failed")
        };
        assert_eq!(
            serde_json::to_value(failure).map_err(s)?,
            serde_json::to_value(expected).map_err(s)?
        );
        assert_eq!(lock(&f.bodies)?.len(), 1);
        assert_eq!(lock(&f.log.successes)?.len(), 1);
        assert!(lock(&f.log.cached_entries)?.is_empty());
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.ends)?, 0);
        assert_eq!(errors(&f.root)?.len(), 1);
    }
    Ok(())
}

#[test]
fn cancellation_during_cache_lookup_refuses_the_cached_entry() -> Check {
    let mut f = fixture(false, None)?;
    f.run.parts.cache = true;
    f.run.call(&request()).map_err(s)?;
    *lock(&f.log.cancel_on_lookup)? = Some(f.run.parts.cancel.clone());
    let Err(Error::Failure { id, .. }) = f.run.call(&request()) else {
        return Err("expected cancellation".into());
    };
    assert_eq!(id, "decision.cancelled");
    assert_eq!(lock(&f.bodies)?.len(), 1);
    assert_eq!(lock(&f.log.successes)?.len(), 1);
    assert!(lock(&f.log.cached_entries)?.is_empty());
    Ok(())
}

#[test]
fn cache_lookup_follows_cancellation_identity_and_resolution_checks() -> Check {
    for stage in ["cancel", "identity", "resolve", "project"] {
        let mut f = fixture_resolving(
            false,
            None,
            (stage == "resolve").then_some("secrets.key_missing"),
        )?;
        f.run.parts.cache = true;
        let expected = match stage {
            "cancel" => {
                f.run.parts.cancel.cancel();
                "decision.cancelled"
            }
            "identity" => {
                f.run.parts.identity.repo.clear();
                "config.identity"
            }
            "resolve" => "secrets.key_missing",
            "project" => {
                let resolve = f.run.parts.resolve.clone();
                f.run.parts.resolve = Arc::new(move || {
                    let mut resolved = resolve()?;
                    resolved.project = sc_agent_types::Slug::new("Phase B")?;
                    Ok(resolved)
                });
                "log.invalid_slug"
            }
            _ => return Err(format!("unknown stage {stage}")),
        };
        let Err(Error::Failure { id, .. }) = f.run.call(&request()) else {
            return Err(format!("expected refusal at {stage}"));
        };
        assert_eq!(id, expected);
        assert!(lock(&f.log.cache_keys)?.is_empty());
        assert!(lock(&f.bodies)?.is_empty());
        assert!(lock(&f.log.successes)?.is_empty());
        assert!(lock(&f.log.cached_entries)?.is_empty());
    }
    Ok(())
}

fn stored_request_reader(request_cell: Value) -> Reader {
    Reader {
        rows: vec![vec![
            json!(1),
            json!("stored-row-42"),
            json!("sha"),
            json!("m"),
            Value::Null,
            json!("test"),
            json!("r"),
            json!("p"),
            json!("a"),
            json!("t"),
            json!("1"),
            Value::Null,
            json!("\"earlier answer\""),
            request_cell,
        ]],
        seen: Mutex::new(vec![]),
    }
}

#[test]
fn resume_invalid_stored_request_names_the_session_and_validation_failure() -> Check {
    for (stored, detail) in [
        (json!([]), "invalid length"),
        (Value::Null, "invalid type"),
        (json!({"system": 17, "messages": []}), "invalid type"),
        (json!({"messages": {}}), "messages is not an array"),
        (json!({"messages": null}), "messages is not an array"),
    ] {
        let reader = Arc::new(stored_request_reader(json!(stored.to_string())));
        let mut f = fixture(false, Some(reader.clone()))?;
        f.run.parts.cache = true;
        let Err(failure) = f.run.resume(&SessionId("stored-row-42".into()), "more") else {
            return Err(format!("expected stored request refusal for {stored}"));
        };
        let failure = serde_json::to_value(failure).map_err(s)?;
        assert_eq!(failure["id"], "llm.request_invalid");
        assert_eq!(failure["category"], "validation");
        let message = failure["message"].as_str().ok_or("missing message")?;
        assert!(message.contains("stored-row-42"), "{message}");
        assert!(message.contains(detail), "{message}");
        assert_eq!(lock(&reader.seen)?.len(), 1);
        assert!(lock(&f.bodies)?.is_empty());
        assert!(lock(&f.log.cache_keys)?.is_empty());
        assert!(lock(&f.log.successes)?.is_empty());
        assert!(lock(&f.log.cached_entries)?.is_empty());
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.ends)?, 0);
        let found = errors(&f.root)?;
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["fields"]["id"], failure["id"]);
        assert_eq!(found[0]["fields"]["message"], failure["message"]);
        assert_eq!(found[0]["fields"]["category"], "validation");
    }
    Ok(())
}

#[test]
fn resume_malformed_sql_rows_keep_the_shared_schema_error() -> Check {
    for malformed in [
        "request_json_text",
        "request_json_null",
        "short_row",
        "insert_seq",
    ] {
        let mut reader = stored_request_reader(json!(
            serde_json::to_value(request()).map_err(s)?.to_string()
        ));
        let column = match malformed {
            "request_json_text" => {
                reader.rows[0][13] = json!("{");
                "request_json"
            }
            "request_json_null" => {
                reader.rows[0][13] = Value::Null;
                "request_json"
            }
            "short_row" => {
                reader.rows[0].pop();
                "request_json"
            }
            "insert_seq" => {
                reader.rows[0][0] = json!("not an integer");
                "insert_seq"
            }
            _ => return Err(format!("unknown malformed row {malformed}")),
        };
        let f = fixture(false, Some(Arc::new(reader)))?;
        let Err(failure) = f.run.resume(&SessionId("stored-row-42".into()), "more") else {
            return Err(format!("expected SQL schema refusal for {malformed}"));
        };
        let failure = serde_json::to_value(failure).map_err(s)?;
        assert_eq!(failure["id"], "log.sqlite_schema");
        assert_eq!(failure["category"], "log");
        assert!(
            failure["message"]
                .as_str()
                .ok_or("missing message")?
                .contains(&format!("column {column}:"))
        );
        assert!(lock(&f.bodies)?.is_empty());
        assert!(lock(&f.log.successes)?.is_empty());
    }
    Ok(())
}

#[test]
fn close_retries_failed_run_end_until_success_then_remains_idempotent() -> Check {
    for completed_call in [false, true] {
        let f = fixture(false, None)?;
        if completed_call {
            f.run.call(&request()).map_err(s)?;
        }
        *lock(&f.log.end_failure)? = Some("log.sqlite_write");
        for expected_attempts in 1..=2 {
            let Err(failure) = f.run.close() else {
                return Err(format!(
                    "close hid run-end failure on attempt {expected_attempts}"
                ));
            };
            assert_eq!(
                serde_json::to_value(failure).map_err(s)?,
                serde_json::to_value(error("log.sqlite_write", "run end failed")).map_err(s)?
            );
            assert_eq!(*lock(&f.log.end_attempts)?, expected_attempts);
            assert_eq!(*lock(&f.log.ends)?, 0);
        }
        *lock(&f.log.end_failure)? = None;
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.end_attempts)?, 3);
        assert_eq!(*lock(&f.log.ends)?, 1);
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.end_attempts)?, 3);
        assert_eq!(*lock(&f.log.ends)?, 1);
    }
    Ok(())
}

#[test]
fn failed_send_leaves_a_sequence_gap_before_fresh_and_cached_entries() -> Check {
    for cache in [false, true] {
        let mut f = fixture(false, None)?;
        f.run.parts.cache = cache;
        let send = f.run.parts.effects.send.clone();
        f.run.parts.effects.send = Arc::new(move |request, target, timeout| {
            let reply = send(request, target, timeout)?;
            if request.body["messages"][0]["content"] == "reject" {
                Err(Failure::Other(error("http.network", "scripted refusal")))
            } else {
                Ok(reply)
            }
        });
        let mut rejected = request();
        rejected.messages = json!([{"role": "user", "content": "reject"}]);
        let Err(Error::Failure { id, .. }) = f.run.call(&rejected) else {
            return Err("expected scripted send failure".into());
        };
        assert_eq!(id, "http.network");
        assert!(lock(&f.log.successes)?.is_empty());
        f.run.call(&request()).map_err(s)?;
        assert_eq!(lock(&f.log.successes)?[0].3, 1);
        f.run.call(&request()).map_err(s)?;
        if cache {
            let entries = lock(&f.log.cached_entries)?;
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].entry_seq, 2);
            assert_eq!(entries[0].session_id.0, lock(&f.log.successes)?[0].2);
            assert_eq!(lock(&f.log.successes)?.len(), 1);
            assert_eq!(lock(&f.bodies)?.len(), 2);
        } else {
            assert_eq!(lock(&f.log.successes)?[1].3, 2);
            assert!(lock(&f.log.cached_entries)?.is_empty());
            assert_eq!(lock(&f.bodies)?.len(), 3);
        }
        f.run.close().map_err(s)?;
        assert_eq!(*lock(&f.log.ends)?, 0);
    }
    Ok(())
}

#[test]
fn failed_resume_reserves_a_position_before_a_later_call() -> Check {
    let f = fixture(false, None)?;
    let Err(Error::Failure { id, .. }) = f.run.resume(&SessionId("missing".into()), "more") else {
        return Err("expected missing reader".into());
    };
    assert_eq!(id, RESUME_UNAVAILABLE_ID);
    assert!(lock(&f.bodies)?.is_empty());
    f.run.call(&request()).map_err(s)?;
    assert_eq!(lock(&f.log.successes)?[0].3, 1);
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 0);
    Ok(())
}

#[test]
fn refused_identity_reserves_a_position_before_a_later_resume() -> Check {
    let reader = stored_request_reader(json!(
        serde_json::to_value(request()).map_err(s)?.to_string()
    ));
    let mut f = fixture(false, Some(Arc::new(reader)))?;
    let Error::Failure { id, .. } =
        sc_agent_types::Slug::new("Invalid Role").expect_err("invalid role accepted");
    assert_eq!(id, "log.invalid_slug");
    f.run.parts.identity.repo.clear();
    let Err(Error::Failure { id, .. }) = f.run.call(&request()) else {
        return Err("expected invalid identity".into());
    };
    assert_eq!(id, "config.identity");
    assert!(lock(&f.bodies)?.is_empty());
    f.run.parts.identity.repo = "r".into();
    f.run
        .resume(&SessionId("stored-row-42".into()), "more")
        .map_err(s)?;
    assert_eq!(lock(&f.log.successes)?[0].3, 1);
    f.run.close().map_err(s)?;
    assert_eq!(*lock(&f.log.ends)?, 0);
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_after_scope() -> Check {
    for fail in [false, true] {
        let (root, logger) = {
            let f = fixture(fail, None)?;
            if fail {
                assert!(f.run.call(&request()).is_err());
            } else {
                assert_eq!(f.run.call(&request()).map_err(s)?, json!("hello"));
            }
            f.run.close().map_err(s)?;
            assert!(f.root.is_dir());
            (f.root.clone(), Arc::downgrade(&f.run.logger))
        };
        assert!(logger.upgrade().is_none());
        assert!(!root.exists(), "fixture left {}", root.display());
    }
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_on_early_error() -> Check {
    let mut root = None;
    let outcome = (|| -> Check {
        let f = fixture(true, None)?;
        root = Some(f.root.clone());
        assert!(f.run.call(&request()).is_err());
        Err("controlled early return".into())
    })();
    assert_eq!(outcome, Err("controlled early return".into()));
    let root = root.ok_or("fixture was not constructed")?;
    assert!(!root.exists(), "fixture left {}", root.display());
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_on_panic() -> Check {
    let f = fixture(true, None)?;
    let root = f.root.clone();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let owned = f;
        assert!(owned.run.call(&request()).is_err());
        std::panic::resume_unwind(Box::new("controlled panic"));
    }));
    assert!(outcome.is_err());
    assert!(!root.exists(), "fixture left {}", root.display());
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_when_run_construction_fails() -> Check {
    let temporary = TempRoot::new()?;
    let root = temporary.path.clone();
    let log = Arc::new(Recorder::default());
    *lock(&log.run_failure)? = Some("log.sqlite_write");
    let Err(failure) = fixture_with_log(false, None, None, log.clone(), temporary) else {
        return Err("expected run construction failure".into());
    };
    assert!(failure.contains("log.sqlite_write"), "{failure}");
    assert!(lock(&log.runs)?.is_empty());
    assert!(!root.exists(), "fixture left {}", root.display());
    Ok(())
}

#[test]
fn temporary_roots_skip_existing_candidates_without_changing_them() -> Check {
    let parent = TempRoot::new()?;
    let original_counter = AtomicUsize::new(0);
    let stale = TempRoot::under(&parent.path, &original_counter)?;
    let marker = stale.path.join("preserve");
    std::fs::write(&marker, "untouched").map_err(s)?;
    let restarted_counter = AtomicUsize::new(0);
    let first = TempRoot::under(&parent.path, &restarted_counter)?;
    let second = TempRoot::under(&parent.path, &restarted_counter)?;
    assert_ne!(first.path, stale.path);
    assert_ne!(second.path, stale.path);
    assert_ne!(first.path, second.path);
    assert_eq!(std::fs::read_to_string(&marker).map_err(s)?, "untouched");
    let first_path = first.path.clone();
    drop(first);
    assert!(!first_path.exists());
    assert!(second.path.is_dir());
    assert_eq!(std::fs::read_to_string(marker).map_err(s)?, "untouched");
    Ok(())
}
