#![cfg(test)]
use super::*;
use sc_agent_schema::{NewResponseRow, ResponseRow, RunEndRow, RunRow, SuccessfulQuery};
use sc_agent_types::{
    BackoffSettings, Cancel, Failure, Holdoffs, Method, Reply, Request, Resolved, ResolvedMemo,
    ResponseRules, RetryPolicy, Selected, SendEffects, SessionLog, Target, Wire,
};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

type Test = Result<(), Box<dyn std::error::Error + Send + Sync>>;

#[test]
fn per_call_signatures_accept_cache_but_not_timeout_or_workers() {
    let _: fn(&Run, &Value) -> Result<Value, Error> = Run::send;
    let _: fn(&Run, &Value, Option<bool>) -> Result<Value, Error> = Run::send_with;
    let _: fn(&Run, &[Value], &(dyn Fn(usize, &Value) + Sync)) -> Result<Value, Error> =
        Run::send_batch;
    let _: fn(
        &Run,
        &[Value],
        &(dyn Fn(usize, &Value) + Sync),
        Option<bool>,
    ) -> Result<Value, Error> = Run::send_batch_with;
}

#[derive(Clone, Debug)]
struct Row {
    session: String,
    sha: String,
    seq: i64,
    n: Value,
    model: String,
    provider: String,
    repo: String,
    project: String,
    role: String,
    tool: String,
    version: String,
    answered: Option<String>,
    usage: Option<Value>,
}

#[derive(Clone, Debug)]
enum Event {
    Run { id: String, mode: String },
    Success(Box<Row>),
    Cached { session: String, seq: i64 },
    End(String),
}

#[derive(Default)]
struct MemoryLog {
    events: Mutex<Vec<Event>>,
    run_failure: Mutex<Option<&'static str>>,
    end_attempts: AtomicUsize,
    end_failure: Mutex<Option<&'static str>>,
    /// (request sha, model, session id, stored result)
    seeded: Mutex<Option<(String, String, String, Value)>>,
    /// Every cache lookup key (request sha) seen.
    keys: Mutex<Vec<String>>,
    /// Every cache lookup key (provider) seen.
    key_providers: Mutex<Vec<String>>,
}

impl MemoryLog {
    fn push(&self, event: Event) -> Result<(), Error> {
        self.events
            .lock()
            .map(|mut events| events.push(event))
            .map_err(|e| error("test.lock", e))
    }
    fn events(&self) -> Vec<Event> {
        self.events.lock().map(|e| e.clone()).unwrap_or_default()
    }
    fn successes(&self) -> Vec<Event> {
        let all = self.events();
        all.into_iter()
            .filter(|e| matches!(e, Event::Success(_)))
            .collect()
    }
    fn ends(&self) -> Vec<String> {
        self.events()
            .into_iter()
            .filter_map(|e| match e {
                Event::End(id) => Some(id),
                _ => None,
            })
            .collect()
    }
}

impl SessionLog for MemoryLog {
    fn record_run(&self, run: &RunRow, _: &Cancel) -> Result<(), Error> {
        if let Some(id) = *self.run_failure.lock().map_err(|e| error("test.lock", e))? {
            return Err(error(id, "run start failed"));
        }
        self.push(Event::Run {
            id: run.run_id.0.clone(),
            mode: run.mode.clone(),
        })
    }
    fn record_success(&self, query: SuccessfulQuery<'_>, _: &Cancel) -> Result<(), Error> {
        let (response, entry) = (query.response, query.entry);
        self.push(Event::Success(Box::new(Row {
            session: response.session_id.0.clone(),
            sha: response.request_sha256.0.clone(),
            seq: entry.entry_seq,
            n: query.request.request_json["n"].clone(),
            model: response.model_requested.clone(),
            provider: response.provider.clone(),
            repo: response.repo.clone(),
            project: response.project.clone(),
            role: response.agent_role.clone(),
            tool: response.tool.clone(),
            version: response.tool_version.clone(),
            answered: response.model_answered.clone(),
            usage: response.usage_json.clone(),
        })))
    }
    fn record_cached_entry(&self, entry: &RunEntryRow, _: &Cancel) -> Result<(), Error> {
        self.push(Event::Cached {
            session: entry.session_id.0.clone(),
            seq: entry.entry_seq,
        })
    }
    fn lookup_cached(&self, key: CacheKey<'_>, _: &Cancel) -> Result<Option<ResponseRow>, Error> {
        self.keys
            .lock()
            .map_err(|e| error("test.lock", e))?
            .push(key.request_sha256.0.clone());
        self.key_providers
            .lock()
            .map_err(|e| error("test.lock", e))?
            .push(key.provider.to_owned());
        let seeded = self.seeded.lock().map_err(|e| error("test.lock", e))?;
        Ok(seeded
            .as_ref()
            .filter(|(sha, model, _, _)| {
                sha == &key.request_sha256.0 && model == key.model_requested
            })
            .map(|(sha, model, session, stored)| ResponseRow {
                insert_seq: 1,
                row: NewResponseRow {
                    session_id: SessionId(session.clone()),
                    request_sha256: RequestDigest(sha.clone()),
                    model_requested: model.clone(),
                    model_answered: None,
                    provider: "p".into(),
                    repo: "r".into(),
                    project: "proj".into(),
                    agent_role: "role".into(),
                    tool: "t".into(),
                    tool_version: "1".into(),
                    usage_json: None,
                    result_json: stored.clone(),
                },
            }))
    }
    fn record_run_end(&self, end: &RunEndRow, _: &Cancel) -> Result<(), Error> {
        self.end_attempts.fetch_add(1, Ordering::SeqCst);
        if let Some(id) = *self.end_failure.lock().map_err(|e| error("test.lock", e))? {
            return Err(error(id, "run end failed"));
        }
        self.push(Event::End(end.run_id.0.clone()))
    }
}

/// Records the system prompt of every prepare call.
struct Fake(Arc<Mutex<Vec<Option<String>>>>);
impl Decision for Fake {
    fn prepare(&self, req: &Value, ctx: &PrepareContext) -> Result<Request, Error> {
        self.0
            .lock()
            .map_err(|e| error("test.lock", e))?
            .push(ctx.system.clone());
        Ok(Request {
            method: Method::Post,
            path: "/decide".into(),
            headers: vec![],
            body: prepared_body(req, ctx.system.as_deref()),
            auth: None,
        })
    }
    fn models(&self) -> Request {
        Request {
            method: Method::Get,
            path: "/models".into(),
            headers: vec![],
            body: Value::Null,
            auth: None,
        }
    }
    fn decode(&self, reply: &Reply) -> Result<Decoded<Value>, Error> {
        Ok(Decoded {
            value: serde_json::from_str(&reply.body)
                .map_err(|e| error("decision.response_parse", e))?,
            model_answered: Some("m-answered".into()),
            usage: Some(json!({"total_tokens":3})),
        })
    }
}

struct Fixture {
    log: Arc<MemoryLog>,
    cancel: Arc<Cancel>,
    calls: Arc<AtomicUsize>,
    systems: Arc<Mutex<Vec<Option<String>>>>,
    root: PathBuf,
    run: Run,
    // Fields drop in declaration order: Run releases its logger before this guard.
    _temporary: TempRoot,
}

struct TempRoot {
    path: PathBuf,
    logger: Option<Arc<Logger>>,
}

impl TempRoot {
    fn new() -> Result<Self, Error> {
        Self::under(&std::env::temp_dir(), &ROOTS)
    }

    fn under(parent: &Path, next: &AtomicUsize) -> Result<Self, Error> {
        loop {
            let index = next
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_add(1))
                .map_err(|_| error("test.temp_root", "temporary directory counter exhausted"))?;
            let path = parent.join(format!("sc-decision-runner-{}-{index}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path, logger: None }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(error("test.temp_root", e)),
            }
        }
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let shutdown = match self.logger.take() {
            Some(logger) => logger.shutdown().map_err(|e| e.to_string()),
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

fn answer() -> Value {
    json!({"answers":{"q":{"type":"noul","noul":0.5}}})
}

fn prepared_body(request: &Value, system: Option<&str>) -> Value {
    let mut body = request.clone();
    body["system"] = json!(system);
    body
}

fn expected_digest(request: &Value) -> Result<RequestDigest, Error> {
    request_digest(&prepared_body(request, Some("selected-system")))
}

fn request(n: usize) -> Value {
    json!({"state":"evidence","n":n,"questions":{"q":{"type":"noul"}}})
}

fn failing(n: usize) -> Value {
    json!({"state":"evidence","n":n,"fail":true,"questions":{"q":{"type":"noul"}}})
}

static ROOTS: AtomicUsize = AtomicUsize::new(0);

/// `cancel_on` cancels the run during that (1-based) send call.
fn fixture(workers: usize, cache: bool, cancel_on: Option<usize>) -> Result<Fixture, Error> {
    fixture_with(workers, cache, cancel_on, Ok("phase-n"))
}

/// `project` is what the resolver returns: a project name, or the id of the error it fails with.
fn fixture_with(
    workers: usize,
    cache: bool,
    cancel_on: Option<usize>,
    project: Result<&'static str, &'static str>,
) -> Result<Fixture, Error> {
    fixture_with_log(
        workers,
        cache,
        cancel_on,
        project,
        Arc::new(MemoryLog::default()),
        TempRoot::new()?,
    )
}

fn fixture_with_log(
    workers: usize,
    cache: bool,
    cancel_on: Option<usize>,
    project: Result<&'static str, &'static str>,
    log: Arc<MemoryLog>,
    mut temporary: TempRoot,
) -> Result<Fixture, Error> {
    let cancel = Arc::new(Cancel::default());
    let calls = Arc::new(AtomicUsize::new(0));
    let (token, counter) = (cancel.clone(), calls.clone());
    let base = Instant::now();
    let effects = SendEffects {
        send: Arc::new(move |req: &Request, _: &Target, _: Duration| {
            let call = counter.fetch_add(1, Ordering::SeqCst) + 1;
            if cancel_on == Some(call) {
                token.cancel();
            }
            if req.body.get("fail") == Some(&json!(true)) {
                return Err(Failure::Other(error("http.auth", "denied")));
            }
            Ok(Reply {
                status: 200,
                headers: vec![],
                body: answer().to_string(),
            })
        }),
        wait: Arc::new(|_| Ok(())),
        now: Arc::new(move || base),
    };
    let systems = Arc::new(Mutex::new(Vec::new()));
    let resolve_systems = systems.clone();
    let resolve = Arc::new(move || -> Result<Resolved<dyn Decision>, Error> {
        let project = project.map_err(|id| error(id, "resolver failed"))?;
        Ok(Resolved {
            selected: Selected {
                provider: "p".into(),
                wire: Wire::Jev,
                target: Target::new("http://localhost".into(), None)?,
                model: "m".into(),
                system: Some("selected-system".into()),
                timeout: Duration::from_secs(5),
                policy: RetryPolicy {
                    max_sends: 1,
                    rules: ResponseRules {
                        auth: vec![401],
                        quota: vec![],
                        quota_markers: vec![],
                        transient: vec![],
                    },
                    backoff: BackoffSettings {
                        initial: Duration::from_millis(1),
                        factor: 2.0,
                        jitter: false,
                    },
                },
            },
            shape: Box::new(Fake(resolve_systems.clone())),
            project: sc_agent_types::Slug::new(project)?,
        })
    });
    let parts = RuntimeParts {
        resolve,
        memo: ResolvedMemo::default(),
        effects,
        session: log.clone(),
        cancel: cancel.clone(),
        identity: RunIdentity {
            repo: "github.com/o/r".into(),
            agent_role: sc_agent_types::Slug::new("tester")?,
            tool: "decidr".into(),
            tool_version: "1.0.0".into(),
            mode: "decide".into(),
        },
        holdoffs: Arc::new(Holdoffs::default()),
        workers,
        cache,
        new_id: Arc::new({
            let next = AtomicUsize::new(1);
            move || format!("id-{:04}", next.fetch_add(1, Ordering::SeqCst))
        }),
    };
    let root = temporary.path.clone();
    let logger = Arc::new(sc_agent_log::default_logger(
        &sc_agent_types::Slug::new("runner-test")?,
        &root,
    )?);
    temporary.logger = Some(logger.clone());
    let run = Run::new(parts, logger)?;
    Ok(Fixture {
        log,
        cancel,
        calls,
        systems,
        root,
        run,
        _temporary: temporary,
    })
}

fn error_id(value: &Value) -> Option<&str> {
    value.pointer("/error/id").and_then(Value::as_str)
}

#[test]
fn new_mints_a_ulid_and_records_the_run() -> Test {
    let f = fixture(1, false, None)?;
    assert_eq!(f.run.run_id().0, "id-0001");
    assert!(
        matches!(f.log.events().first(), Some(Event::Run { id, .. }) if id == &f.run.run_id().0)
    );
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_after_scope() -> Test {
    for fail in [false, true] {
        let (root, logger) = {
            let f = fixture(1, false, None)?;
            if fail {
                assert!(f.run.send(&failing(0)).is_err());
            } else {
                f.run.send(&request(0))?;
            }
            f.run.close()?;
            assert!(f.root.is_dir());
            (f.root.clone(), Arc::downgrade(&f.run.logger))
        };
        assert!(logger.upgrade().is_none());
        assert!(!root.exists(), "fixture left {}", root.display());
    }
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_on_early_error() -> Test {
    let mut root = None;
    let outcome = (|| -> Test {
        let f = fixture(1, false, None)?;
        root = Some(f.root.clone());
        assert!(f.run.send(&failing(0)).is_err());
        Err("controlled early return".into())
    })();
    let Err(failure) = outcome else {
        return Err("expected controlled early return".into());
    };
    assert_eq!(failure.to_string(), "controlled early return");
    let root = root.ok_or("fixture was not constructed")?;
    assert!(!root.exists(), "fixture left {}", root.display());
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_on_panic() -> Test {
    let f = fixture(1, false, None)?;
    let root = f.root.clone();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let owned = f;
        assert!(owned.run.send(&failing(0)).is_err());
        std::panic::resume_unwind(Box::new("controlled panic"));
    }));
    assert!(outcome.is_err());
    assert!(!root.exists(), "fixture left {}", root.display());
    Ok(())
}

#[test]
fn fixture_temp_root_is_removed_when_run_construction_fails() -> Test {
    let temporary = TempRoot::new()?;
    let root = temporary.path.clone();
    let log = Arc::new(MemoryLog::default());
    *log.run_failure.lock().map_err(|e| error("test.lock", e))? = Some("log.sqlite_write");
    let Err(failure) = fixture_with_log(1, false, None, Ok("phase-n"), log.clone(), temporary)
    else {
        return Err("expected run construction failure".into());
    };
    assert_eq!(
        serde_json::to_value(failure)?,
        serde_json::to_value(error("log.sqlite_write", "run start failed"))?
    );
    assert!(log.events().is_empty());
    assert!(!root.exists(), "fixture left {}", root.display());
    Ok(())
}

#[test]
fn temporary_roots_skip_existing_candidates_without_changing_them() -> Test {
    let parent = TempRoot::new()?;
    let original_counter = AtomicUsize::new(0);
    let stale = TempRoot::under(&parent.path, &original_counter)?;
    let marker = stale.path.join("preserve");
    std::fs::write(&marker, "untouched")?;
    let restarted_counter = AtomicUsize::new(0);
    let first = TempRoot::under(&parent.path, &restarted_counter)?;
    let second = TempRoot::under(&parent.path, &restarted_counter)?;
    assert_ne!(first.path, stale.path);
    assert_ne!(second.path, stale.path);
    assert_ne!(first.path, second.path);
    assert_eq!(std::fs::read_to_string(&marker)?, "untouched");
    let first_path = first.path.clone();
    drop(first);
    assert!(!first_path.exists());
    assert!(second.path.is_dir());
    assert_eq!(std::fs::read_to_string(marker)?, "untouched");
    Ok(())
}

#[test]
fn zero_workers_is_an_error_value() -> Test {
    assert!(fixture(0, false, None).is_err());
    Ok(())
}

#[test]
fn failed_question_digest_is_returned_before_sending() -> Test {
    let f = fixture(1, false, None)?;
    let outcome = f.run.send_at_with_digest(&request(7), 0, false, |_, _| {
        Err(error("decision.encode", "controlled digest failure"))
    });
    let failure = outcome.err().ok_or("digest failure was dropped")?;
    let value = serde_json::to_value(failure)?;
    assert_eq!(value["id"], "decision.encode");
    assert!(value.get("attempts").is_none());
    let message = value["message"].as_str().ok_or("missing error message")?;
    assert!(message.contains("controlled digest failure"), "{message}");
    assert!(message.contains("question \"q\""), "{message}");
    assert_eq!(f.calls.load(Ordering::SeqCst), 0);
    assert!(f.log.successes().is_empty());
    Ok(())
}

#[test]
fn single_send_writes_one_row_with_the_identity() -> Test {
    let f = fixture(1, false, None)?;
    let value = f.run.send(&request(7))?;
    assert_eq!(value["answers"], answer()["answers"]);
    assert_eq!(value["attempts"], 1);
    let rows = f.log.successes();
    let Some(Event::Success(row)) = rows.first() else {
        return Err("no session row".into());
    };
    let Row {
        session,
        sha,
        seq,
        n,
        model,
        provider,
        repo,
        project,
        role,
        tool,
        version,
        ..
    } = &**row;
    assert_eq!(rows.len(), 1);
    assert_eq!(value["session_id"], json!(session));
    assert_eq!(sha, &expected_digest(&request(7))?.0);
    assert_eq!((*seq, n), (0, &json!(7)));
    let identity = [model, provider, repo, project, role, tool, version];
    let expected = [
        "m",
        "p",
        "github.com/o/r",
        "phase-n",
        "tester",
        "decidr",
        "1.0.0",
    ];
    assert!(
        identity
            .iter()
            .zip(expected)
            .all(|(got, want)| *got == want)
    );
    Ok(())
}

#[test]
fn cache_hit_serves_the_stored_result_and_sends_nothing() -> Test {
    let f = fixture(1, true, None)?;
    let stored = json!({"answers":{"q":{"type":"noul","noul":0.9}}});
    *f.log.seeded.lock().map_err(|e| error("test.lock", e))? = Some((
        expected_digest(&request(1))?.0,
        "m".into(),
        "01SEEDEDSESSION".into(),
        stored.clone(),
    ));
    let value = f.run.send(&request(1))?;
    assert_eq!(value["answers"], stored["answers"]);
    assert_eq!(value["session_id"], "01SEEDEDSESSION");
    assert_eq!(f.calls.load(Ordering::SeqCst), 0);
    assert!(f.log.successes().is_empty());
    assert!(
        matches!(f.log.events().last(), Some(Event::Cached { session, seq: 0 }) if session == "01SEEDEDSESSION")
    );
    // A different request misses and is sent.
    f.run.send(&request(2))?;
    assert_eq!(f.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn cache_only_hits_for_the_same_prepared_system_prompt() -> Test {
    let original = fixture(1, true, None)?;
    let input = request(1);
    let sent = original.run.send(&input)?;
    let successes = original.log.successes();
    let Some(Event::Success(row)) = successes.first() else {
        return Err("no stored session".into());
    };
    let stored = (
        row.sha.clone(),
        row.model.clone(),
        row.session.clone(),
        answer(),
    );
    *original
        .log
        .seeded
        .lock()
        .map_err(|e| error("test.lock", e))? = Some(stored.clone());
    let cached = original.run.send(&input)?;
    assert_eq!(cached["session_id"], sent["session_id"]);
    assert_eq!(cached["attempts"], 0);
    assert_eq!(original.calls.load(Ordering::SeqCst), 1);

    let mut changed = fixture(1, true, None)?;
    *changed
        .log
        .seeded
        .lock()
        .map_err(|e| error("test.lock", e))? = Some(stored);
    let resolve = changed.run.parts.resolve.clone();
    changed.run.parts.resolve = Arc::new(move || {
        let mut resolved = resolve()?;
        resolved.selected.system = Some("different-system".into());
        Ok(resolved)
    });
    changed.run.send(&input)?;
    assert_eq!(changed.calls.load(Ordering::SeqCst), 1);
    let successes = changed.log.successes();
    let Some(Event::Success(changed_row)) = successes.first() else {
        return Err("changed request sent without a stored row".into());
    };
    assert_ne!(row.sha, changed_row.sha);
    assert_eq!(
        changed_row.sha,
        request_digest(&prepared_body(&input, Some("different-system")))?.0
    );
    Ok(())
}

#[test]
fn cache_key_and_message_key_are_the_request_digest() -> Test {
    let f = fixture(1, true, None)?;
    f.run.send(&request(5))?;
    let expected = expected_digest(&request(5))?.0;
    assert_eq!(
        *f.log.keys.lock().map_err(|e| error("test.lock", e))?,
        vec![expected.clone()]
    );
    assert_eq!(
        *f.log
            .key_providers
            .lock()
            .map_err(|e| error("test.lock", e))?,
        vec!["p".to_owned()]
    );
    let rows = f.log.successes();
    let Some(Event::Success(row)) = rows.first() else {
        return Err("no session row".into());
    };
    assert_eq!(row.sha, expected);
    Ok(())
}

#[test]
fn entries_follow_submissions_across_refusals_failures_cache_and_batches() -> Test {
    let mut f = fixture(2, true, None)?;
    assert!(
        sc_agent_types::Slug::new("invalid role").is_err_and(|e| matches!(
            e,
            Error::Failure {
                id: "log.invalid_slug",
                ..
            }
        ))
    );
    f.run.parts.identity.repo.clear();
    assert!(f.run.send(&request(0)).is_err());
    assert_eq!(f.calls.load(Ordering::SeqCst), 0);
    f.run.parts.identity.repo = "github.com/o/r".into();
    assert!(f.run.send(&failing(1)).is_err());
    *f.log.seeded.lock().map_err(|e| error("test.lock", e))? = Some((
        expected_digest(&request(2))?.0,
        "m".into(),
        "01SEEDEDSESSION".into(),
        answer(),
    ));
    f.run.send(&request(2))?;
    f.run.send(&request(3))?;
    let report = f
        .run
        .send_batch(&[request(4), failing(5), request(6)], &|_, _| {})?;
    let flags = report
        .as_array()
        .ok_or("batch is not an array")?
        .iter()
        .map(|line| line["result"]["ok"].clone())
        .collect::<Vec<_>>();
    assert_eq!(flags, vec![json!(true), json!(false), json!(true)]);
    f.run.send(&request(7))?;

    let events = f.log.events();
    let cached = events
        .iter()
        .filter_map(|event| match event {
            Event::Cached { session, seq } => Some((session.as_str(), *seq)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(cached, vec![("01SEEDEDSESSION", 2)]);
    let mut fresh = events
        .iter()
        .filter_map(|event| match event {
            Event::Success(row) => Some((row.seq, row.n.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    fresh.sort_by_key(|(seq, _)| *seq);
    assert_eq!(
        fresh,
        vec![(3, json!(3)), (4, json!(4)), (6, json!(6)), (7, json!(7))]
    );
    Ok(())
}

#[test]
fn mode_and_system_flow_through() -> Test {
    let f = fixture(1, false, None)?;
    f.run.send(&request(0))?;
    assert!(matches!(f.log.events().first(), Some(Event::Run { mode, .. }) if mode == "decide"));
    let systems = f.systems.lock().map_err(|e| error("test.lock", e))?;
    assert_eq!(*systems, [Some("selected-system".to_owned())]);
    Ok(())
}

#[test]
fn model_answered_and_usage_are_recorded() -> Test {
    let f = fixture(1, false, None)?;
    f.run.send(&request(0))?;
    let rows = f.log.successes();
    let Some(Event::Success(row)) = rows.first() else {
        return Err("no session row".into());
    };
    assert_eq!(row.answered.as_deref(), Some("m-answered"));
    assert_eq!(row.usage, Some(json!({"total_tokens":3})));
    Ok(())
}

#[test]
fn cache_is_not_consulted_when_off() -> Test {
    let f = fixture(1, false, None)?;
    *f.log.seeded.lock().map_err(|e| error("test.lock", e))? = Some((
        expected_digest(&request(1))?.0,
        "m".into(),
        "01SEEDEDSESSION".into(),
        answer(),
    ));
    f.run.send(&request(1))?;
    assert_eq!(f.calls.load(Ordering::SeqCst), 1);
    assert_eq!(f.log.successes().len(), 1);
    Ok(())
}

#[test]
fn a_call_can_override_the_run_cache_setting() -> Test {
    for run_cache in [true, false] {
        let f = fixture(1, run_cache, None)?;
        *f.log.seeded.lock().map_err(|e| error("test.lock", e))? = Some((
            expected_digest(&request(1))?.0,
            "m".into(),
            "01SEEDEDSESSION".into(),
            answer(),
        ));
        let uncached = f.run.send_with(&request(1), Some(false))?;
        assert_ne!(uncached["session_id"], "01SEEDEDSESSION");
        assert_eq!(f.calls.load(Ordering::SeqCst), 1);
        let cached = f.run.send_with(&request(1), Some(true))?;
        assert_eq!(cached["session_id"], "01SEEDEDSESSION");
        assert_eq!(f.calls.load(Ordering::SeqCst), 1);
        let batch = f
            .run
            .send_batch_with(&[request(1)], &|_, _| {}, Some(false))?;
        assert_ne!(batch[0]["result"]["value"]["session_id"], "01SEEDEDSESSION");
        assert_eq!(f.calls.load(Ordering::SeqCst), 2);
        // None keeps the Run's own setting.
        f.run.send_with(&request(1), None)?;
        assert_eq!(f.calls.load(Ordering::SeqCst), 2 + usize::from(!run_cache));
    }
    Ok(())
}

#[test]
fn failed_send_writes_no_row_and_names_its_session() -> Test {
    let f = fixture(1, false, None)?;
    let Err(Error::Failure { id, session_id, .. }) = f.run.send(&failing(0)) else {
        return Err("send should have failed".into());
    };
    assert_eq!(id, "http.auth");
    assert_eq!(session_id.as_deref(), Some("id-0002"));
    assert!(f.log.successes().is_empty());
    Ok(())
}

#[test]
fn invalid_identity_is_refused_before_any_send() -> Test {
    let f = fixture_with(1, false, None, Ok("Phase B"))?;
    assert!(f.run.send(&request(0)).is_err());
    assert_eq!(f.calls.load(Ordering::SeqCst), 0);
    assert!(f.log.successes().is_empty());
    Ok(())
}

#[test]
fn batch_results_carry_positions_and_entries_follow_submission_order() -> Test {
    let f = fixture(3, false, None)?;
    let requests = (0..8).map(request).collect::<Vec<_>>();
    let seen = Mutex::new(Vec::new());
    let report = f.run.send_batch(&requests, &|index, value| {
        if let Ok(mut seen) = seen.lock() {
            seen.push((index, value["ok"].clone()));
        }
    })?;
    let lines = report.as_array().ok_or("batch is not an array")?;
    assert_eq!(lines.len(), 8);
    for (position, line) in lines.iter().enumerate() {
        assert_eq!(line["index"], position);
        assert_eq!(line["result"]["ok"], true);
    }
    assert_eq!(seen.lock().map_err(|e| error("test.lock", e))?.len(), 8);
    let rows = f.log.successes();
    assert_eq!(rows.len(), 8);
    for row in rows {
        let Event::Success(row) = row else {
            continue;
        };
        let Row {
            seq, n, session, ..
        } = *row;
        assert_eq!(json!(seq), n);
        let line = lines.get(usize::try_from(seq)?).ok_or("missing line")?;
        assert_eq!(line["result"]["value"]["session_id"], json!(session));
    }
    Ok(())
}

#[test]
fn one_failed_request_does_not_stop_the_others() -> Test {
    let f = fixture(2, false, None)?;
    let requests = vec![request(0), failing(1), request(2)];
    let report = f.run.send_batch(&requests, &|_, _| {})?;
    let lines = report.as_array().ok_or("batch is not an array")?;
    let flags = lines
        .iter()
        .map(|line| line["result"]["ok"].clone())
        .collect::<Vec<_>>();
    assert_eq!(flags, vec![json!(true), json!(false), json!(true)]);
    assert_eq!(f.log.successes().len(), 2);
    Ok(())
}

#[test]
fn cancellation_stops_every_unfinished_request() -> Test {
    let f = fixture(1, false, Some(2))?;
    let requests = (0..4).map(request).collect::<Vec<_>>();
    let report = f.run.send_batch(&requests, &|_, _| {})?;
    let lines = report.as_array().ok_or("batch is not an array")?;
    let ids = lines
        .iter()
        .map(|line| error_id(&line["result"]))
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        vec![
            None,
            Some("decision.cancelled"),
            Some("decision.cancelled"),
            Some("decision.cancelled")
        ]
    );
    assert_eq!(f.calls.load(Ordering::SeqCst), 2);
    assert_eq!(f.log.successes().len(), 1);
    assert!(f.cancel.is_cancelled());
    Ok(())
}

#[test]
fn run_end_is_written_only_when_all_work_succeeded() -> Test {
    let ok = fixture(2, false, None)?;
    ok.run.send(&request(0))?;
    ok.run.send_batch(&[request(1), request(2)], &|_, _| {})?;
    ok.run.close()?;
    assert_eq!(ok.log.ends(), vec![ok.run.run_id().0.clone()]);
    ok.run.close()?;
    assert_eq!(ok.log.ends().len(), 1);

    let bad = fixture(2, false, None)?;
    bad.run.send(&request(0))?;
    assert!(bad.run.send(&failing(1)).is_err());
    bad.run.close()?;
    assert!(bad.log.ends().is_empty());

    let empty = fixture(1, false, None)?;
    empty.run.close()?;
    assert_eq!(empty.log.ends().len(), 1);
    Ok(())
}

#[test]
fn finish_preserves_operation_and_close_failures() -> Test {
    for operation_fails in [false, true] {
        for close_fails in [false, true] {
            let f = fixture(1, false, None)?;
            if close_fails {
                *f.log
                    .end_failure
                    .lock()
                    .map_err(|e| error("test.lock", e))? = Some("log.sqlite_write");
            }
            let operation = if operation_fails {
                Err(error("decision.request_parse", "operation failed"))
            } else {
                Ok(json!("success"))
            };
            let result = f.run.finish(operation);
            if !operation_fails && !close_fails {
                assert_eq!(result?, json!("success"));
            } else {
                let failure = result.err().ok_or("expected failure")?;
                let value = serde_json::to_value(failure)?;
                assert_eq!(
                    value["id"],
                    if operation_fails {
                        "decision.request_parse"
                    } else {
                        "log.sqlite_write"
                    }
                );
                if operation_fails && close_fails {
                    assert!(
                        value["message"]
                            .as_str()
                            .ok_or("missing message")?
                            .contains("run end failed")
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn close_retries_failed_run_end_until_success_then_remains_idempotent() -> Test {
    for completed_call in [false, true] {
        let f = fixture(1, false, None)?;
        if completed_call {
            f.run.send(&request(0))?;
        }
        *f.log
            .end_failure
            .lock()
            .map_err(|e| error("test.lock", e))? = Some("log.sqlite_write");
        for expected_attempts in 1..=2 {
            let Err(failure) = f.run.close() else {
                return Err(
                    format!("close hid run-end failure on attempt {expected_attempts}").into(),
                );
            };
            assert_eq!(
                serde_json::to_value(failure)?,
                serde_json::to_value(error("log.sqlite_write", "run end failed"))?
            );
            assert_eq!(f.log.end_attempts.load(Ordering::SeqCst), expected_attempts);
            assert!(f.log.ends().is_empty());
        }
        *f.log
            .end_failure
            .lock()
            .map_err(|e| error("test.lock", e))? = None;
        f.run.close()?;
        assert_eq!(f.log.end_attempts.load(Ordering::SeqCst), 3);
        assert_eq!(f.log.ends(), vec![f.run.run_id().0.clone()]);
        f.run.close()?;
        assert_eq!(f.log.end_attempts.load(Ordering::SeqCst), 3);
        assert_eq!(f.log.ends(), vec![f.run.run_id().0.clone()]);
    }
    Ok(())
}

/// Every event the run's logger wrote, read back from its JSON-lines file.
fn logged_events(f: &Fixture) -> Result<Vec<Value>, Box<dyn std::error::Error + Send + Sync>> {
    let text = std::fs::read_to_string(f.root.join("logs").join("runner-test.log.jsonl"))?;
    text.lines()
        .map(|line| serde_json::from_str(line).map_err(Into::into))
        .collect()
}

fn with_action<'a>(events: &'a [Value], action: &str) -> Vec<&'a Value> {
    events
        .iter()
        .filter(|event| event["action"] == action)
        .collect()
}

#[test]
fn schema_failure_retains_the_send_attempt_count() -> Test {
    let f = fixture(1, false, None)?;
    let request = json!({"questions":{"q":{"type":"choice","criteria":{"a":"x","b":"y"}}}});
    let Err(Error::Failure { id, attempts, .. }) = f.run.send(&request) else {
        return Err("expected a schema mismatch".into());
    };
    assert_eq!(id, "decision.schema_mismatch");
    assert_eq!(attempts, Some(1));
    assert_eq!(f.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn a_failed_send_is_logged_exactly_once() -> Test {
    let f = fixture(1, false, None)?;
    assert!(f.run.send(&failing(0)).is_err());
    f.run.close()?;
    let events = logged_events(&f)?;
    let errors = with_action(&events, "error");
    assert_eq!(errors.len(), 1);
    let [event] = errors.as_slice() else {
        return Err("expected one error event".into());
    };
    assert_eq!(event["target"], "sc-agent");
    let fields = &event["fields"];
    assert_eq!(fields["id"], "http.auth");
    assert_eq!(fields["message"], "denied");
    assert_eq!(
        fields["action"],
        "Check the provider API key and account access."
    );
    assert_eq!(fields["category"], "auth");
    assert_eq!(fields["attempts"], 1);
    assert!(with_action(&events, "decision.result").is_empty());
    Ok(())
}

#[test]
fn a_successful_send_logs_one_result_and_no_error() -> Test {
    let f = fixture(1, false, None)?;
    f.run.send(&request(0))?;
    f.run.close()?;
    let events = logged_events(&f)?;
    assert!(with_action(&events, "error").is_empty());
    assert_eq!(with_action(&events, "decision.result").len(), 1);
    Ok(())
}

#[test]
fn a_run_whose_resolver_fails_is_constructed_and_writes_its_run_row() -> Test {
    for id in ["secrets.key_missing", "config.missing_project"] {
        let f = fixture_with(1, false, None, Err(id))?;
        assert!(matches!(f.log.events().as_slice(), [Event::Run { .. }]));
    }
    Ok(())
}

#[test]
fn the_first_send_returns_the_resolver_error_logs_it_once_and_the_run_has_no_end() -> Test {
    for id in ["secrets.key_missing", "config.missing_project"] {
        let f = fixture_with(1, true, None, Err(id))?;
        let Err(Error::Failure {
            id: got, attempts, ..
        }) = f.run.send(&request(0))
        else {
            return Err("send should have failed".into());
        };
        assert_eq!((got, attempts), (id, None));
        assert_eq!(f.calls.load(Ordering::SeqCst), 0);
        assert!(f.log.successes().is_empty());
        assert!(
            f.log
                .keys
                .lock()
                .map_err(|e| error("test.lock", e))?
                .is_empty()
        );
        f.run.close()?;
        assert!(!f.log.events().iter().any(|e| matches!(e, Event::End(_))));
        let events = logged_events(&f)?;
        let errors = with_action(&events, "error");
        assert_eq!(errors.len(), 1, "{id} must be logged exactly once");
        assert_eq!(errors[0]["fields"]["id"], id);
    }
    Ok(())
}

#[test]
fn a_run_that_never_sends_closes_with_one_run_end() -> Test {
    let f = fixture_with(1, false, None, Err("secrets.key_missing"))?;
    f.run.close()?;
    f.run.close()?;
    let ends = f
        .log
        .events()
        .iter()
        .filter(|e| matches!(e, Event::End(_)))
        .count();
    assert_eq!(ends, 1);
    Ok(())
}

#[test]
fn the_cache_cannot_answer_before_the_project_check() -> Test {
    let f = fixture_with(1, true, None, Ok("Phase B"))?;
    *f.log.seeded.lock().map_err(|e| error("test.lock", e))? = Some((
        expected_digest(&request(1))?.0,
        "m".into(),
        "01SEEDEDSESSION".into(),
        answer(),
    ));
    assert!(f.run.send(&request(1)).is_err());
    assert!(
        f.log
            .keys
            .lock()
            .map_err(|e| error("test.lock", e))?
            .is_empty()
    );
    Ok(())
}
