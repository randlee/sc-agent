use super::*;
use sc_agent_schema::{RunEndRow, RunEntryRow, RunRow, SuccessfulQuery};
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
    successes: Mutex<Vec<(Value, String, String, i64)>>,
    extras: Mutex<Vec<Extra>>,
    ends: Mutex<usize>,
}
impl SessionLog for Recorder {
    fn record_run(&self, run: &RunRow, _: &Cancel) -> Result<(), Error> {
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
        Ok(())
    }
    fn record_cached_entry(&self, _: &RunEntryRow, _: &Cancel) -> Result<(), Error> {
        Ok(())
    }
    fn lookup_cached(
        &self,
        _: sc_agent_schema::CacheKey<'_>,
        _: &Cancel,
    ) -> Result<Option<sc_agent_schema::ResponseRow>, Error> {
        Ok(None)
    }
    fn record_run_end(&self, _: &RunEndRow, _: &Cancel) -> Result<(), Error> {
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
    let log = Arc::new(Recorder::default());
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
            project: "p".into(),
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
            agent_role: "a".into(),
            tool: "t".into(),
            tool_version: "1".into(),
            mode: "llm".into(),
        },
        holdoffs: Arc::new(Holdoffs::default()),
        workers: 1,
        cache: false,
        new_id: Arc::new(move || format!("id-{}", ids.fetch_add(1, Order::SeqCst))),
    };
    let root = std::env::temp_dir().join(format!(
        "sc-llm-{}-{}",
        std::process::id(),
        ROOTS.fetch_add(1, Order::SeqCst)
    ));
    let mut config =
        LoggerConfig::default_for(ServiceName::new("sc-llm-test").map_err(s)?, root.clone());
    config.enable_console_sink = false;
    let logger = Arc::new(Logger::new(config).map_err(s)?);
    let run = LlmRun::new(parts, logger, reader).map_err(s)?;
    Ok(Fixture {
        run,
        log,
        bodies,
        root,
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
    assert_eq!(fields["action"], "Retry later.");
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
        let mut f = fixture(false, None)?;
        let identity = &mut f.run.parts.identity;
        match field {
            "agent_role" => identity.agent_role = value.into(),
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
            resolved.project = project.into();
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
    f.run.parts.identity.agent_role = "agent-role_1.2".into();
    let resolve = f.run.parts.resolve.clone();
    f.run.parts.resolve = Arc::new(move || {
        let mut resolved = resolve()?;
        resolved.project = "phase-1_2.3".into();
        Ok(resolved)
    });
    assert_eq!(f.run.call(&request()).map_err(s)?, json!("hello"));
    assert_eq!(lock(&f.bodies)?.len(), 1);
    assert_eq!(lock(&f.log.successes)?.len(), 1);
    Ok(())
}
