//! The private `SessionLog` and `SessionLogReader` implementations over the landed executor.
use crate::{
    Context, Db, RegisterSchema, Statement, bind, busy_handler, mismatch, rows, sql_error,
    stored_version,
};
use rusqlite::{
    Connection, OpenFlags,
    hooks::{AuthAction, AuthContext, Authorization},
};
use sc_agent_schema::{
    CORE_CREATE_SQL, CORE_OWNER, CORE_SCHEMA_VERSION, CacheKey, INSERT_ENTRY_SQL,
    INSERT_MESSAGE_SQL, INSERT_RESPONSE_SQL, INSERT_RUN_END_SQL, INSERT_RUN_SQL, LOOKUP_CACHED_SQL,
    MessageRow, NewResponseRow, ResponseRow, RunEndRow, RunEntryRow, RunRow, SuccessfulQuery,
};
use sc_agent_types::{Cancel, Error, ReadQuery, ReadRows, SessionLog, SessionLogReader, error};
use serde_json::Value;
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Overall bound on one operation; lock waiting inside it stays capped at five seconds.
const OPERATION_LIMIT: Duration = Duration::from_secs(60);
fn with_context<T>(
    cancel: &Cancel,
    body: impl FnOnce(&Context) -> Result<T, Error>,
) -> Result<T, Error> {
    let context = Context::new(cancel, Instant::now() + OPERATION_LIMIT);
    body(&context)
}
fn statement(sql: &str, params: Vec<Value>) -> Statement {
    Statement {
        sql: sql.to_string(),
        params,
    }
}
fn json(value: &Value) -> Result<Value, Error> {
    serde_json::to_string(value)
        .map(Value::String)
        .map_err(|e| error("log.sqlite_value", e))
}
fn optional_json(value: Option<&Value>) -> Result<Value, Error> {
    value.map_or(Ok(Value::Null), json)
}
fn response_statement(row: &NewResponseRow) -> Result<Statement, Error> {
    Ok(statement(
        INSERT_RESPONSE_SQL,
        vec![
            Value::String(row.session_id.0.clone()),
            Value::String(row.request_sha256.0.clone()),
            Value::String(row.model_requested.clone()),
            row.model_answered
                .clone()
                .map_or(Value::Null, Value::String),
            Value::String(row.provider.clone()),
            Value::String(row.repo.clone()),
            Value::String(row.project.clone()),
            Value::String(row.agent_role.clone()),
            Value::String(row.tool.clone()),
            Value::String(row.tool_version.clone()),
            optional_json(row.usage_json.as_ref())?,
            json(&row.result_json)?,
        ],
    ))
}
fn entry_statement(entry: &RunEntryRow) -> Statement {
    statement(
        INSERT_ENTRY_SQL,
        vec![
            Value::String(entry.run_id.0.clone()),
            Value::from(entry.entry_seq),
            Value::String(entry.request_sha256.0.clone()),
            Value::String(entry.session_id.0.clone()),
            Value::from(i64::from(entry.cached)),
        ],
    )
}

struct Log {
    db: Mutex<Db>,
}
impl Log {
    fn write(&self, cancel: &Cancel, statements: &[Statement]) -> Result<(), Error> {
        let mut db = cancel.lock(&self.db)?;
        with_context(cancel, |ctx| db.execute_batch(statements, ctx))
    }
}
impl SessionLog for Log {
    fn record_run(&self, run: &RunRow, cancel: &Cancel) -> Result<(), Error> {
        self.write(
            cancel,
            &[statement(
                INSERT_RUN_SQL,
                vec![
                    Value::String(run.run_id.0.clone()),
                    Value::String(run.tool.clone()),
                    Value::String(run.mode.clone()),
                ],
            )],
        )
    }
    fn record_success(&self, query: SuccessfulQuery<'_>, cancel: &Cancel) -> Result<(), Error> {
        let message: &MessageRow = query.request;
        self.write(
            cancel,
            &[
                statement(
                    INSERT_MESSAGE_SQL,
                    vec![
                        Value::String(message.request_sha256.0.clone()),
                        json(&message.request_json)?,
                    ],
                ),
                response_statement(query.response)?,
                entry_statement(query.entry),
            ],
        )
    }
    fn record_cached_entry(&self, entry: &RunEntryRow, cancel: &Cancel) -> Result<(), Error> {
        self.write(cancel, &[entry_statement(entry)])
    }
    fn lookup_cached(
        &self,
        key: CacheKey<'_>,
        cancel: &Cancel,
    ) -> Result<Option<ResponseRow>, Error> {
        let mut db = cancel.lock(&self.db)?;
        let rows = with_context(cancel, |ctx| {
            db.query_rows(
                &statement(
                    LOOKUP_CACHED_SQL,
                    vec![
                        Value::String(key.request_sha256.0.clone()),
                        Value::String(key.model_requested.to_string()),
                    ],
                ),
                ctx,
            )
        })?;
        sc_agent_types::response_record(&rows)
    }
    fn record_run_end(&self, end: &RunEndRow, cancel: &Cancel) -> Result<(), Error> {
        self.write(
            cancel,
            &[statement(
                INSERT_RUN_END_SQL,
                vec![Value::String(end.run_id.0.clone())],
            )],
        )
    }
}

/// Open (creating the directory and the store when absent) the session log at `path` and register
/// the core schema. A store at another core version is refused; the core never upgrades.
///
/// # Errors
///
/// Returns a typed error when the store cannot be created, opened or registered.
pub fn session_log(path: &Path) -> Result<Arc<dyn SessionLog>, Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| error("log.sqlite_open", e))?;
    }
    let cancel = Cancel::default();
    let create = CORE_CREATE_SQL
        .iter()
        .map(|sql| statement(sql, vec![]))
        .collect::<Vec<_>>();
    let db = with_context(&cancel, |ctx| {
        let mut db = Db::open(path, ctx)?;
        db.register_schema(
            &RegisterSchema {
                owner: CORE_OWNER,
                version: CORE_SCHEMA_VERSION,
                create: &create,
                upgrades: &[],
            },
            ctx,
        )?;
        Ok(db)
    })?;
    Ok(Arc::new(Log { db: Mutex::new(db) }))
}

struct Reader {
    conn: Mutex<Connection>,
    /// True only while the reader itself begins or ends its read transaction.
    own: Arc<AtomicBool>,
}
fn read_only(action: &AuthAction<'_>, own: &AtomicBool) -> Authorization {
    match action {
        AuthAction::Transaction { .. } if own.load(Ordering::SeqCst) => Authorization::Allow,
        AuthAction::Select
        | AuthAction::Read { .. }
        | AuthAction::Function { .. }
        | AuthAction::Recursive => Authorization::Allow,
        _ => Authorization::Deny,
    }
}
fn check_versions(
    conn: &Connection,
    versions: &[sc_agent_schema::SchemaVersionRow],
    ctx: &Context,
    end: Instant,
) -> Result<(), Error> {
    for expected in versions {
        let stored = stored_version(conn, &expected.owner, ctx, end)?;
        if stored.as_deref() != Some(expected.schema_version.as_str()) {
            return Err(mismatch(
                &expected.owner,
                &expected.schema_version,
                stored.as_deref(),
            ));
        }
    }
    Ok(())
}
impl SessionLogReader for Reader {
    fn query(&self, query: &ReadQuery, cancel: &Cancel) -> Result<ReadRows, Error> {
        let mut conn = cancel.lock(&self.conn)?;
        with_context(cancel, |ctx| {
            let end = ctx.deadline;
            busy_handler(&mut conn, ctx, end)?;
            self.own.store(true, Ordering::SeqCst);
            let begun = conn.execute_batch("BEGIN");
            self.own.store(false, Ordering::SeqCst);
            begun.map_err(|e| sql_error(e, "log.sqlite", ctx, end))?;
            let result = read_rows(&conn, query, ctx, end);
            self.own.store(true, Ordering::SeqCst);
            let ended = conn.execute_batch("ROLLBACK");
            self.own.store(false, Ordering::SeqCst);
            let rows = result?;
            ended.map_err(|e| sql_error(e, "log.sqlite", ctx, end))?;
            Ok(rows)
        })
    }
}
/// Check the expected versions, then run the query; the caller holds one read transaction open
/// around both, so the version checked is the version the query reads.
fn read_rows(
    conn: &Connection,
    query: &ReadQuery,
    ctx: &Context,
    end: Instant,
) -> Result<ReadRows, Error> {
    check_versions(conn, &query.versions, ctx, end)?;
    let values = query
        .params
        .iter()
        .map(bind)
        .collect::<Result<Vec<_>, Error>>()?;
    let (columns, out) = rows(conn, &query.sql, &values, ctx, end, false)?;
    Ok(ReadRows { columns, rows: out })
}

/// Open a separate read-only handle on an existing store. Its authorizer denies writes, attach
/// and every other write-capable command; each query checks the expected versions and runs inside one read
/// transaction, and the reader never upgrades a store.
///
/// # Errors
///
/// Returns a typed error when the store cannot be opened read-only.
pub fn session_reader(path: &Path) -> Result<Arc<dyn SessionLogReader>, Error> {
    Ok(Arc::new(open_reader(path)?))
}
fn open_reader(path: &Path) -> Result<Reader, Error> {
    let mut conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| error("log.sqlite_open", e))?;
    conn.busy_timeout(Duration::ZERO)
        .map_err(|e| error("log.sqlite_open", e))?;
    let own = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&own);
    conn.authorizer(Some(move |context: AuthContext| {
        read_only(&context.action, &flag)
    }))
    .map_err(|e| error("log.sqlite_open", e))?;
    Ok(Reader {
        conn: Mutex::new(conn),
        own,
    })
}

#[cfg(test)]
mod tests;
