//! The private `SessionLog` and `SessionLogReader` implementations over the landed executor.
use crate::{Context, Db, OperationError, RegisterSchema, Statement, bind, retry, value};
use rusqlite::{
    Connection, OpenFlags,
    hooks::{AuthAction, AuthContext, Authorization},
};
use sc_agent_schema::{
    CORE_CREATE_SQL, CORE_OWNER, CORE_SCHEMA_VERSION, CacheKey, INSERT_ENTRY_SQL,
    INSERT_MESSAGE_SQL, INSERT_RESPONSE_SQL, INSERT_RUN_END_SQL, INSERT_RUN_SQL, LOOKUP_CACHED_SQL,
    MessageRow, NewResponseRow, READ_VERSION_SQL, RequestDigest, ResponseRow, RunEndRow,
    RunEntryRow, RunRow, SCHEMA_VERSIONS_TABLE_SQL, SessionId, SuccessfulQuery, WRITE_VERSION_SQL,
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
/// Longest single lock wait.
const WAIT_INTERVAL: Duration = Duration::from_millis(50);

fn with_context<T>(
    cancel: &Cancel,
    body: impl FnOnce(&Context<'_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let cancelled = || cancel.is_cancelled();
    let wait = |delay: Duration| cancel.wait(delay);
    let context = Context {
        cancelled: &cancelled,
        deadline: Instant::now() + OPERATION_LIMIT,
        interval: WAIT_INTERVAL,
        now: &Instant::now,
        wait: &wait,
    };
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
fn text(row: &[Value], index: usize, column: &str) -> Result<String, Error> {
    match row.get(index) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(error(
            "log.sqlite_value",
            format!("column {column} is not text"),
        )),
    }
}
fn optional_text(row: &[Value], index: usize, column: &str) -> Result<Option<String>, Error> {
    match row.get(index) {
        Some(Value::Null) => Ok(None),
        _ => text(row, index, column).map(Some),
    }
}
fn parsed(text: &str) -> Result<Value, Error> {
    serde_json::from_str(text).map_err(|e| error("log.sqlite_value", e))
}
fn response(row: &[Value]) -> Result<ResponseRow, Error> {
    let Some(Value::Number(seq)) = row.first() else {
        return Err(error(
            "log.sqlite_value",
            "column insert_seq is not an integer",
        ));
    };
    let insert_seq = seq
        .as_i64()
        .ok_or_else(|| error("log.sqlite_value", "column insert_seq is not an integer"))?;
    let usage_json = optional_text(row, 11, "usage_json")?
        .map(|t| parsed(&t))
        .transpose()?;
    Ok(ResponseRow {
        insert_seq,
        row: NewResponseRow {
            session_id: SessionId(text(row, 1, "session_id")?),
            request_sha256: RequestDigest(text(row, 2, "request_sha256")?),
            model_requested: text(row, 3, "model_requested")?,
            model_answered: optional_text(row, 4, "model_answered")?,
            provider: text(row, 5, "provider")?,
            repo: text(row, 6, "repo")?,
            project: text(row, 7, "project")?,
            agent_role: text(row, 8, "agent_role")?,
            tool: text(row, 9, "tool")?,
            tool_version: text(row, 10, "tool_version")?,
            usage_json,
            result_json: parsed(&text(row, 12, "result_json")?)?,
        },
    })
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
            db.query(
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
        rows.first().map(|row| response(row)).transpose()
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
    let bootstrap = [statement(
        &SCHEMA_VERSIONS_TABLE_SQL.replacen("CREATE TABLE", "CREATE TABLE IF NOT EXISTS", 1),
        vec![],
    )];
    // Table 0 of CORE_CREATE_SQL is the version catalog, already made by the bootstrap above.
    let create = CORE_CREATE_SQL
        .iter()
        .skip(1)
        .map(|sql| statement(sql, vec![]))
        .collect::<Vec<_>>();
    let db = with_context(&cancel, |ctx| {
        let mut db = Db::open(path, ctx)?;
        db.register_schema(
            &RegisterSchema {
                owner: CORE_OWNER,
                version: CORE_SCHEMA_VERSION,
                bootstrap: &bootstrap,
                read_version_sql: READ_VERSION_SQL,
                create: &create,
                write_version_sql: WRITE_VERSION_SQL,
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
) -> Result<(), OperationError> {
    for expected in versions {
        let mut q = conn.prepare(READ_VERSION_SQL)?;
        let stored: Option<String> = q
            .query_map([&expected.owner], |r| r.get(0))?
            .next()
            .transpose()?;
        if stored.as_deref() != Some(expected.schema_version.as_str()) {
            return Err(error(
                "log.sqlite_schema",
                format!(
                    "owner {}: schema version {} does not match {}",
                    expected.owner,
                    stored.as_deref().unwrap_or("(none)"),
                    expected.schema_version
                ),
            )
            .into());
        }
    }
    Ok(())
}
impl SessionLogReader for Reader {
    fn query(&self, query: &ReadQuery, cancel: &Cancel) -> Result<ReadRows, Error> {
        let conn = cancel.lock(&self.conn)?;
        with_context(cancel, |ctx| {
            let end = ctx.deadline;
            retry(ctx, end, "log.sqlite", || {
                self.own.store(true, Ordering::SeqCst);
                let begun = conn.execute_batch("BEGIN");
                self.own.store(false, Ordering::SeqCst);
                begun?;
                let result = read_rows(&conn, query, ctx, end);
                self.own.store(true, Ordering::SeqCst);
                let ended = conn.execute_batch("ROLLBACK");
                self.own.store(false, Ordering::SeqCst);
                let rows = result?;
                ended?;
                Ok(rows)
            })
        })
    }
}
/// Check the expected versions, then run the query; the caller holds one read transaction open
/// around both, so the version checked is the version the query reads.
fn read_rows(
    conn: &Connection,
    query: &ReadQuery,
    ctx: &Context<'_>,
    end: Instant,
) -> Result<ReadRows, OperationError> {
    check_versions(conn, &query.versions)?;
    let mut statement = conn.prepare(&query.sql)?;
    if !statement.readonly() {
        return Err(error("log.sqlite", "query requires a read-only statement").into());
    }
    let values = query
        .params
        .iter()
        .map(bind)
        .collect::<Result<Vec<_>, Error>>()?;
    let columns = statement
        .column_names()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut rows = statement.query(rusqlite::params_from_iter(values))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        crate::check(ctx, end)?;
        let mut cells = Vec::new();
        for index in 0..columns.len() {
            cells.push(value(row.get_ref(index)?)?);
        }
        out.push(cells);
    }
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
    conn.authorizer(Some(move |context: AuthContext<'_>| {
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
