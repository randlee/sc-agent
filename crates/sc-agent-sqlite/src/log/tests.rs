#![cfg(test)]
use super::*;
use sc_agent_schema::{
    RUN_BY_ID_SQL, RequestDigest, RunId, SESSION_BY_ID_SQL, SchemaVersionRow, SessionId,
};
use serde_json::json;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

type Test = Result<(), Box<dyn std::error::Error>>;
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Store(PathBuf);
impl Store {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        Self(std::env::temp_dir().join(format!("sc-agent-sqlite-log-{}-{n}", std::process::id())))
    }
    fn file(&self) -> PathBuf {
        self.0.join(".sc").join("sc-agent").join("sessions.sqlite3")
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn response(session: &str, digest: &str, model: &str, tool: &str, some: bool) -> NewResponseRow {
    NewResponseRow {
        session_id: SessionId(session.into()),
        request_sha256: RequestDigest(digest.into()),
        model_requested: model.into(),
        model_answered: some.then(|| format!("{model}-answered")),
        provider: "p".into(),
        repo: "r".into(),
        project: "j".into(),
        agent_role: "a".into(),
        tool: tool.into(),
        tool_version: "1.2.3".into(),
        usage_json: some.then(|| json!({"in": 1})),
        result_json: json!({"answer": session}),
    }
}
fn message(digest: &str) -> MessageRow {
    MessageRow {
        request_sha256: RequestDigest(digest.into()),
        request_json: json!({"q": digest}),
    }
}
fn run(id: &str, tool: &str) -> RunRow {
    RunRow {
        run_id: RunId(id.into()),
        tool: tool.into(),
        mode: "quality".into(),
    }
}
fn entry(run: &str, seq: i64, digest: &str, session: &str, cached: bool) -> RunEntryRow {
    RunEntryRow {
        run_id: RunId(run.into()),
        entry_seq: seq,
        request_sha256: RequestDigest(digest.into()),
        session_id: SessionId(session.into()),
        cached,
    }
}
fn success(
    log: &dyn SessionLog,
    (digest, session): (&str, &str),
    (model, tool, some): (&str, &str, bool),
    (run, seq): (&str, i64),
) -> Result<(), Error> {
    log.record_success(
        SuccessfulQuery {
            request: &message(digest),
            response: &response(session, digest, model, tool, some),
            entry: &entry(run, seq, digest, session, false),
        },
        &Cancel::default(),
    )
}
fn read(
    file: &Path,
    sql: &str,
    params: Vec<Value>,
    versions: Vec<SchemaVersionRow>,
) -> Result<ReadRows, Error> {
    session_reader(file)?.query(
        &ReadQuery {
            sql: sql.into(),
            params,
            versions,
        },
        &Cancel::default(),
    )
}
fn count(file: &Path, table: &str) -> Result<Value, Error> {
    let rows = read(
        file,
        &format!("SELECT count(*) FROM {table}"),
        vec![],
        vec![],
    )?;
    Ok(rows
        .rows
        .first()
        .and_then(|r| r.first())
        .cloned()
        .unwrap_or(Value::Null))
}
fn core() -> Vec<SchemaVersionRow> {
    vec![SchemaVersionRow {
        owner: CORE_OWNER.into(),
        schema_version: CORE_SCHEMA_VERSION.into(),
    }]
}

#[test]
fn round_trip_with_and_without_optional_columns() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run1", "judge-jev"), &cancel)?;
    success(
        &*log,
        ("d1", "s-none"),
        ("m", "judge-jev", false),
        ("run1", 1),
    )?;
    success(
        &*log,
        ("d1", "s-some"),
        ("m2", "judge-jev", true),
        ("run1", 2),
    )?;
    for (session, some) in [("s-none", false), ("s-some", true)] {
        let rows = read(
            &store.file(),
            SESSION_BY_ID_SQL,
            vec![session.into()],
            core(),
        )?;
        let record = sc_agent_types::session_record(&rows)?.ok_or("no session row")?;
        let row = record.response.row;
        assert_eq!(row.session_id.0, session);
        assert_eq!(row.tool, "judge-jev");
        assert_eq!(row.tool_version, "1.2.3");
        assert_eq!(record.message.request_json, json!({"q": "d1"}));
        assert_eq!(row.model_answered.is_some(), some);
        assert_eq!(row.usage_json.is_some(), some);
    }
    assert_eq!(count(&store.file(), "messages")?, json!(1));
    // The typed reads decode back field for field.
    let none = log
        .lookup_cached(
            CacheKey {
                request_sha256: &RequestDigest("d1".into()),
                model_requested: "m",
                provider: "p",
            },
            &cancel,
        )?
        .ok_or("no cached row")?;
    assert_eq!(none.row, response("s-none", "d1", "m", "judge-jev", false));
    let some = log
        .lookup_cached(
            CacheKey {
                request_sha256: &RequestDigest("d1".into()),
                model_requested: "m2",
                provider: "p",
            },
            &cancel,
        )?
        .ok_or("no cached row")?;
    assert_eq!(some.row, response("s-some", "d1", "m2", "judge-jev", true));
    Ok(())
}

#[test]
fn cached_response_preserves_json_null_usage_and_rejects_invalid_json() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run1", "t"), &cancel)?;
    success(&*log, ("d1", "s1"), ("m", "t", false), ("run1", 1))?;
    let conn = Connection::open(store.file())?;
    conn.execute("UPDATE responses SET usage_json = 'null'", [])?;
    let digest = RequestDigest("d1".into());
    let key = || CacheKey {
        request_sha256: &digest,
        model_requested: "m",
        provider: "p",
    };
    let row = log
        .lookup_cached(key(), &cancel)?
        .ok_or("missing cache hit")?;
    assert_eq!(row.row.usage_json, Some(Value::Null));
    conn.execute("UPDATE responses SET usage_json = '{'", [])?;
    let failure = log
        .lookup_cached(key(), &cancel)
        .err()
        .ok_or("expected usage schema error")?;
    assert_eq!(serde_json::to_value(failure)?["id"], "log.sqlite_schema");
    conn.execute("UPDATE responses SET usage_json = NULL", [])?;
    conn.execute("UPDATE responses SET result_json = '{'", [])?;
    let failure = log
        .lookup_cached(key(), &cancel)
        .err()
        .ok_or("expected schema error")?;
    assert_eq!(serde_json::to_value(failure)?["id"], "log.sqlite_schema");
    Ok(())
}

#[test]
fn cache_lookup_picks_greatest_insert_seq() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run1", "t"), &cancel)?;
    success(&*log, ("d1", "s-first"), ("m", "t", false), ("run1", 1))?;
    success(&*log, ("d1", "s-second"), ("m", "t", false), ("run1", 2))?;
    let digest = RequestDigest("d1".into());
    let key = |model| CacheKey {
        request_sha256: &digest,
        model_requested: model,
        provider: "p",
    };
    let hit = log.lookup_cached(key("m"), &cancel)?.ok_or("no hit")?;
    assert_eq!(hit.row.session_id, SessionId("s-second".into()));
    assert!(hit.insert_seq > 1);
    assert!(log.lookup_cached(key("other"), &cancel)?.is_none());
    Ok(())
}

#[test]
fn entry_without_matching_response_is_refused() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run1", "t"), &cancel)?;
    success(&*log, ("d1", "s1"), ("m", "t", false), ("run1", 1))?;
    // Right session, another question's digest.
    assert!(
        log.record_cached_entry(&entry("run1", 2, "d2", "s1", true), &cancel)
            .is_err()
    );
    assert!(
        log.record_cached_entry(&entry("run1", 2, "d1", "nope", true), &cancel)
            .is_err()
    );
    assert!(
        log.record_cached_entry(&entry("run1", 1, "d1", "s1", true), &cancel)
            .is_err()
    );
    assert_eq!(count(&store.file(), "run_entries")?, json!(1));
    Ok(())
}

#[test]
fn duplicate_session_is_refused_and_leaves_nothing() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run1", "t"), &cancel)?;
    success(&*log, ("d1", "s1"), ("m", "t", false), ("run1", 1))?;
    assert!(success(&*log, ("d2", "s1"), ("m", "t", false), ("run1", 2)).is_err());
    assert_eq!(count(&store.file(), "messages")?, json!(1));
    assert_eq!(count(&store.file(), "responses")?, json!(1));
    assert_eq!(count(&store.file(), "run_entries")?, json!(1));
    Ok(())
}

#[test]
fn run_end_accepts_empty_run_and_refuses_unknown_run() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("empty", "t"), &cancel)?;
    log.record_run_end(
        &RunEndRow {
            run_id: RunId("empty".into()),
        },
        &cancel,
    )?;
    assert!(
        log.record_run_end(
            &RunEndRow {
                run_id: RunId("ghost".into())
            },
            &cancel
        )
        .is_err()
    );
    let rows = read(&store.file(), RUN_BY_ID_SQL, vec!["empty".into()], core())?;
    let record = sc_agent_types::run_record(&rows)?.ok_or("no run row")?;
    assert!(record.ended);
    assert!(record.entries.is_empty());
    Ok(())
}

#[test]
fn cached_entry_keeps_the_original_answer_identity() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run-a", "producer"), &cancel)?;
    success(&*log, ("d1", "s1"), ("m", "producer", true), ("run-a", 1))?;
    log.record_run(&run("run-b", "consumer"), &cancel)?;
    log.record_cached_entry(&entry("run-b", 1, "d1", "s1", true), &cancel)?;
    let rows = read(&store.file(), RUN_BY_ID_SQL, vec!["run-b".into()], core())?;
    let record = sc_agent_types::run_record(&rows)?.ok_or("no run row")?;
    let entry = record.entries.first().ok_or("no run entry")?;
    let answer = &entry.session.response.row;
    assert_eq!(record.run.tool, "consumer");
    assert_eq!(answer.tool, "producer");
    assert_eq!(answer.tool_version, "1.2.3");
    assert_eq!(answer.session_id.0, "s1");
    assert!(entry.entry.cached);
    assert_eq!(count(&store.file(), "responses")?, json!(1));
    Ok(())
}

#[test]
fn reader_cannot_write_attach_or_change_the_store() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    log.record_run(&run("run1", "t"), &Cancel::default())?;
    let attach = format!(
        "ATTACH DATABASE '{}' AS other",
        store.0.join("other.db").display()
    );
    for sql in [
        "INSERT INTO runs(run_id, tool, mode) VALUES('x','y','z')",
        "DELETE FROM runs",
        "UPDATE runs SET tool = 'x'",
        "DROP TABLE runs",
        "CREATE TABLE evil(a)",
        "PRAGMA journal_mode = DELETE",
        "VACUUM",
        attach.as_str(),
    ] {
        assert!(
            read(&store.file(), sql, vec![], vec![]).is_err(),
            "{sql} was allowed"
        );
    }
    assert!(!store.0.join("other.db").exists());
    assert_eq!(count(&store.file(), "runs")?, json!(1));
    Ok(())
}

#[test]
fn version_mismatch_refuses_a_read() -> Test {
    let store = Store::new();
    let _log = session_log(&store.file())?;
    let expect = |owner: &str, version: &str| {
        vec![SchemaVersionRow {
            owner: owner.into(),
            schema_version: version.into(),
        }]
    };
    assert!(read(&store.file(), "SELECT 1", vec![], core()).is_ok());
    assert!(
        read(
            &store.file(),
            "SELECT 1",
            vec![],
            expect(CORE_OWNER, "9.9.9")
        )
        .is_err()
    );
    assert!(
        read(
            &store.file(),
            "SELECT 1",
            vec![],
            expect("unregistered-tool", "1.0.0")
        )
        .is_err()
    );
    // The reader never upgrades: the stored version is unchanged afterwards.
    let rows = read(
        &store.file(),
        "SELECT schema_version FROM schema_versions",
        vec![],
        vec![],
    )?;
    assert_eq!(rows.rows, vec![vec![json!(CORE_SCHEMA_VERSION)]]);
    Ok(())
}

#[test]
fn core_registration_rejects_a_store_at_another_version() -> Test {
    let store = Store::new();
    drop(session_log(&store.file())?);
    let conn = Connection::open(store.file())?;
    conn.execute("UPDATE schema_versions SET schema_version = '0.0.9'", [])?;
    drop(conn);
    assert!(session_log(&store.file()).is_err());
    Ok(())
}

#[test]
fn cancelled_operation_does_not_write() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    cancel.cancel();
    assert!(log.record_run(&run("run1", "t"), &cancel).is_err());
    assert_eq!(count(&store.file(), "runs")?, json!(0));
    Ok(())
}

#[test]
fn version_changed_between_check_and_query_is_not_observed() -> Test {
    let store = Store::new();
    let _log = session_log(&store.file())?;
    let reader = open_reader(&store.file())?;
    // The reader's authorizer is replaced by one that behaves the same and, when the query
    // statement is prepared, commits a new version through a separate connection. The query is
    // the only statement that reads `messages`, and it is prepared after `check_versions` has
    // finished, so the commit lands exactly between the check and the query. One read
    // transaction keeps the query on the snapshot the check saw; without it the query reads
    // the new version.
    let path = store.file();
    let own = Arc::clone(&reader.own);
    let fired = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&fired);
    reader
        .conn
        .lock()
        .map_err(|e| e.to_string())?
        .authorizer(Some(move |context: AuthContext<'_>| {
            if matches!(
                context.action,
                AuthAction::Read {
                    table_name: "messages",
                    ..
                }
            ) && !seen.swap(true, Ordering::SeqCst)
            {
                let bumped = Connection::open(&path).and_then(|writer| {
                    writer.execute("UPDATE schema_versions SET schema_version = '9.9.9'", [])
                });
                if bumped.is_err() {
                    return Authorization::Deny;
                }
            }
            read_only(&context.action, &own)
        }))?;
    let rows = reader.query(
        &ReadQuery {
            sql: "SELECT schema_version, (SELECT count(*) FROM messages) FROM schema_versions"
                .into(),
            params: vec![],
            versions: core(),
        },
        &Cancel::default(),
    )?;
    assert!(
        fired.load(Ordering::SeqCst),
        "the version change was committed between the check and the query"
    );
    assert_eq!(rows.rows, vec![vec![json!(CORE_SCHEMA_VERSION), json!(0)]]);
    // The transaction is over: the next read sees the committed change and the check refuses it.
    assert!(
        reader
            .query(
                &ReadQuery {
                    sql: "SELECT 1".into(),
                    params: vec![],
                    versions: core()
                },
                &Cancel::default(),
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn cache_lookup_returns_only_the_requested_providers_row() -> Test {
    let store = Store::new();
    let log = session_log(&store.file())?;
    let cancel = Cancel::default();
    log.record_run(&run("run1", "t"), &cancel)?;
    for (provider, session, seq) in [("first", "s-first", 1), ("second", "s-second", 2)] {
        let mut row = response(session, "d1", "m", "t", false);
        row.provider = provider.into();
        log.record_success(
            SuccessfulQuery {
                request: &message("d1"),
                response: &row,
                entry: &entry("run1", seq, "d1", session, false),
            },
            &cancel,
        )?;
    }
    let digest = RequestDigest("d1".into());
    let key = |provider| CacheKey {
        request_sha256: &digest,
        model_requested: "m",
        provider,
    };
    for (provider, session) in [("first", "s-first"), ("second", "s-second")] {
        let hit = log.lookup_cached(key(provider), &cancel)?.ok_or("no hit")?;
        assert_eq!(hit.row.session_id, SessionId(session.into()));
        assert_eq!(hit.row.provider, provider);
    }
    assert!(log.lookup_cached(key("third"), &cancel)?.is_none());
    Ok(())
}
