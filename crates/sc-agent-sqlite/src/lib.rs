//! Bounded, cancellable SQLite operations and atomic schema registration.
//!
//! SQLite's busy handler waits for cancellation, capped at five seconds.
//! Public operations return typed errors with SQLite diagnostic details.
mod log;
#[cfg(test)]
mod upgrade_tests;
pub use log::{session_log, session_reader};

use rusqlite::{
    Connection, ErrorCode, OptionalExtension,
    types::{ToSqlOutput, Value as SqlValue, ValueRef},
};
use sc_agent_types::{Cancel, CancelWait, Error, ReadRows, error};
use serde_json::{Number, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// Five-second cap on accumulated lock waiting (ADR-SAG-0023).
pub const SQLITE_LOCK_WAIT_LIMIT: Duration = Duration::from_secs(5);
const LOCK_WAIT_INTERVAL: Duration = Duration::from_millis(50);

/// SQL and scalar JSON parameters to bind in order.
#[derive(Debug)]
pub struct Statement {
    /// SQL statement to execute.
    pub sql: String,
    /// Positional parameters.
    pub params: Vec<Value>,
}
/// Caller-controlled cancellation and deadline.
pub struct Context {
    pub(crate) cancel: CancelWait,
    pub deadline: Option<Instant>,
}
impl Context {
    /// Create a database context using the caller's cancellation signal and deadline.
    pub fn new(cancel: &Cancel, deadline: Instant) -> Self {
        Self {
            cancel: cancel.wait_handle(),
            deadline: Some(deadline),
        }
    }
    pub(crate) fn without_deadline(cancel: &Cancel) -> Self {
        Self {
            cancel: cancel.wait_handle(),
            deadline: None,
        }
    }
}
/// Caller-owned schema creation and version SQL.
#[derive(Debug)]
pub struct RegisterSchema<'a> {
    /// Stable owner name.
    pub owner: &'a str,
    /// Required schema version.
    pub version: &'a str,
    /// Owner table creation statements.
    pub create: &'a [Statement],
    /// Ordered forward upgrades for a tool owner; core registration passes none.
    pub upgrades: &'a [UpgradeStep<'a>],
}
/// One forward upgrade from a stored version to the next version.
#[derive(Debug)]
pub struct UpgradeStep<'a> {
    /// Stored version this step upgrades from.
    pub from_version: &'a str,
    /// Version stored after this step.
    pub to_version: &'a str,
    /// Statements run in the step's transaction.
    pub statements: &'a [Statement],
}
/// A database connection with serialized access.
#[derive(Debug)]
pub struct Db {
    conn: Connection,
}

fn detail(mut failure: Error, text: impl std::fmt::Display) -> Error {
    let Error::Failure { message, .. } = &mut failure;
    message.push_str(&format!("; {text}"));
    failure
}
fn check(ctx: &Context) -> Result<(), Error> {
    if ctx.cancel.is_cancelled() {
        return Err(error("decision.cancelled", "database operation cancelled"));
    }
    if ctx
        .deadline
        .is_some_and(|deadline| Instant::now() >= deadline)
    {
        return Err(error(
            "log.sqlite_lock",
            "SQLite operation deadline reached",
        ));
    }
    Ok(())
}
pub(crate) fn sql_error(e: rusqlite::Error, id: &'static str, ctx: &Context) -> Error {
    if e.sqlite_error_code()
        .is_some_and(|code| matches!(code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked))
    {
        if let Err(failure) = check(ctx) {
            return failure;
        }
        return error("log.sqlite_lock", format!("{e}; lock wait expired"));
    }
    error(id, e)
}
pub(crate) fn busy_handler(conn: &mut Connection, ctx: &Context) -> Result<(), Error> {
    busy_handler_with(conn, ctx, SQLITE_LOCK_WAIT_LIMIT, LOCK_WAIT_INTERVAL)
}
fn busy_handler_with(
    conn: &mut Connection,
    ctx: &Context,
    limit: Duration,
    interval: Duration,
) -> Result<(), Error> {
    let cancel = ctx.cancel.clone();
    let end = ctx.deadline;
    // A different connection holds a file lock; SQLite unlock notification is
    // limited to shared-cache locks. Retry until the cap, waking on cancellation.
    let mut started = None;
    conn.busy_handler(Some(move |_| {
        #[cfg(test)]
        tests::signal_busy();
        let start = *started.get_or_insert_with(Instant::now);
        let remaining = end
            .map_or(Duration::MAX, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            })
            .min(limit.saturating_sub(start.elapsed()));
        if remaining.is_zero() || cancel.is_cancelled() {
            return false;
        }
        cancel
            .wait(remaining.min(interval))
            .is_ok_and(|was_cancelled| !was_cancelled)
    }))
    .map_err(|e| sql_error(e, "log.sqlite", ctx))
}
fn bind(v: &Value) -> Result<ToSqlOutput<'_>, Error> {
    match v {
        Value::Null => Ok(ToSqlOutput::Owned(SqlValue::Null)),
        Value::Bool(b) => Ok(ToSqlOutput::Owned(SqlValue::Integer(i64::from(*b)))),
        Value::Number(n) => {
            let value = n.as_i64().map(SqlValue::Integer).or_else(|| {
                (!n.is_u64())
                    .then(|| n.as_f64())
                    .flatten()
                    .map(SqlValue::Real)
            });
            value.map(ToSqlOutput::Owned).ok_or_else(|| {
                error(
                    "log.sqlite_value",
                    format!("integer is outside SQLite's signed range: {n}"),
                )
            })
        }
        Value::String(s) => Ok(ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes()))),
        _ => Err(error(
            "log.sqlite_value",
            "SQLite parameters must be scalar values",
        )),
    }
}
fn params(s: &Statement) -> Result<Vec<ToSqlOutput<'_>>, Error> {
    s.params
        .iter()
        .enumerate()
        .map(|(i, v)| bind(v).map_err(|e| detail(e, format!("parameter {}", i + 1))))
        .collect()
}
fn value(v: ValueRef<'_>) -> Result<Value, Error> {
    match v {
        ValueRef::Null => Ok(Value::Null),
        ValueRef::Integer(i) => Ok(Value::Number(i.into())),
        ValueRef::Real(f) => Number::from_f64(f)
            .map(Value::Number)
            .ok_or_else(|| error("log.sqlite_value", "non-finite SQLite result")),
        ValueRef::Text(t) => String::from_utf8(t.to_vec())
            .map(Value::String)
            .map_err(|e| error("log.sqlite_value", e)),
        ValueRef::Blob(_) => Err(error(
            "log.sqlite_value",
            "SQLite blob results are unsupported",
        )),
    }
}
pub(crate) fn mismatch(owner: &str, version: &str, stored: Option<&str>) -> Error {
    error(
        "log.sqlite_schema",
        format!(
            "owner {}: schema version {} does not match {}",
            owner,
            stored.unwrap_or("(none)"),
            version
        ),
    )
}
/// The ordered steps from `stored` to the requested version, or the version-mismatch error.
fn upgrade_path<'s, 'a>(
    spec: &'s RegisterSchema<'a>,
    stored: &str,
) -> Result<Vec<&'s UpgradeStep<'a>>, Error> {
    let mut at = stored;
    let mut path = Vec::new();
    while at != spec.version && path.len() < spec.upgrades.len() {
        let Some(step) = spec.upgrades.iter().find(|s| s.from_version == at) else {
            break;
        };
        at = step.to_version;
        path.push(step);
    }
    if at == spec.version {
        Ok(path)
    } else {
        Err(mismatch(spec.owner, spec.version, Some(stored)))
    }
}
pub(crate) fn stored_version(
    c: &Connection,
    owner: &str,
    ctx: &Context,
) -> Result<Option<String>, Error> {
    check(ctx)?;
    c.query_row(sc_agent_schema::READ_VERSION_SQL, [owner], |row| {
        Ok(row.get::<_, String>(0))
    })
    .optional()
    .map_err(|e| sql_error(e, "log.sqlite", ctx))?
    .map(|value| value.map_err(|e| error("log.sqlite_schema", format!("owner {owner}: {e}"))))
    .transpose()
}
fn run(conn: &Connection, s: &Statement, ctx: &Context) -> Result<usize, Error> {
    check(ctx)?;
    let mut statement = conn
        .prepare(&s.sql)
        .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
    let values = params(s)?;
    statement
        .execute(rusqlite::params_from_iter(values))
        .map_err(|e| sql_error(e, "log.sqlite", ctx))
}
pub(crate) fn rows(
    conn: &Connection,
    sql: &str,
    values: &[ToSqlOutput<'_>],
    ctx: &Context,
    require_readonly: bool,
) -> Result<(Vec<String>, Vec<Vec<Value>>), Error> {
    let mut statement = conn
        .prepare(sql)
        .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
    if require_readonly && !statement.readonly() {
        return Err(error("log.sqlite", "query requires a read-only statement"));
    }
    let columns = statement
        .column_names()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut statement_rows = statement
        .query(rusqlite::params_from_iter(values.iter()))
        .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
    let mut output = Vec::new();
    while let Some(row) = statement_rows
        .next()
        .map_err(|e| sql_error(e, "log.sqlite", ctx))?
    {
        check(ctx)?;
        let mut cells = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            let cell = row
                .get_ref(index)
                .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
            cells.push(value(cell)?);
        }
        output.push(cells);
    }
    Ok((columns, output))
}
impl Db {
    /// Open a file database with WAL and foreign keys enabled.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, or SQLite open/pragma failure.
    pub fn open(path: &Path, ctx: &Context) -> Result<Self, Error> {
        check(ctx)?;
        let conn = Connection::open(path).map_err(|e| error("log.sqlite_open", e))?;
        conn.busy_timeout(Duration::ZERO)
            .map_err(|e| error("log.sqlite_open", e))?;
        let mut db = Self { conn };
        busy_handler(&mut db.conn, ctx)?;
        db.conn
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| sql_error(e, "log.sqlite_open", ctx))?;
        let mode: String = db
            .conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .map_err(|e| sql_error(e, "log.sqlite_open", ctx))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(error(
                "log.sqlite_open",
                format!("PRAGMA journal_mode expected WAL, got {mode}"),
            ));
        }
        Ok(db)
    }
    /// Execute one statement in an immediate transaction and return the affected row count,
    /// which is meaningful only for `INSERT`, `UPDATE`, and `DELETE` statements.
    ///
    /// Statements that return rows are unsupported. Statements that SQLite disallows or ignores
    /// within a transaction, or that end the transaction, are unsupported too.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, invalid parameter values (`log.sqlite_value`), SQLite failure,
    /// a row-returning statement, a statement that ends the transaction, or one SQLite disallows
    /// within a transaction.
    pub fn execute(&mut self, stmt: &Statement, ctx: &Context) -> Result<usize, Error> {
        self.atomic(ctx, |conn, ctx| run(conn, stmt, ctx))
    }
    /// Query rows with a read-only statement.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, invalid parameter or result values (`log.sqlite_value`), a
    /// non-read-only statement, or SQLite failure.
    pub fn query(&mut self, stmt: &Statement, ctx: &Context) -> Result<Vec<Vec<Value>>, Error> {
        Ok(self.query_rows(stmt, ctx)?.rows)
    }
    pub(crate) fn query_rows(
        &mut self,
        stmt: &Statement,
        ctx: &Context,
    ) -> Result<ReadRows, Error> {
        busy_handler(&mut self.conn, ctx)?;
        let values = params(stmt)?;
        let (columns, rows) = rows(&self.conn, &stmt.sql, &values, ctx, true)?;
        Ok(ReadRows { columns, rows })
    }
    /// Execute all statements atomically.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, invalid parameter values (`log.sqlite_value`), SQLite failure,
    /// or a statement that ends the transaction.
    pub fn execute_batch(&mut self, stmts: &[Statement], ctx: &Context) -> Result<(), Error> {
        self.atomic(ctx, |c, ctx| {
            for s in stmts {
                run(c, s, ctx)?;
            }
            Ok(())
        })
    }
    /// Register a caller-owned schema and version atomically.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, invalid parameter values (`log.sqlite_value`), schema refusal
    /// (`log.sqlite_schema`), SQLite failure, or a statement that ends the
    /// transaction.
    pub fn register_schema(
        &mut self,
        spec: &RegisterSchema<'_>,
        ctx: &Context,
    ) -> Result<(), Error> {
        let stored = self.atomic(ctx, |c, ctx| {
            run(
                c,
                &Statement {
                    sql: sc_agent_schema::SCHEMA_VERSIONS_TABLE_SQL.to_string(),
                    params: Vec::new(),
                },
                ctx,
            )?;
            let Some(v) = stored_version(c, spec.owner, ctx)? else {
                for s in spec.create {
                    run(c, s, ctx)?;
                }
                check(ctx)?;
                c.execute(
                    sc_agent_schema::WRITE_VERSION_SQL,
                    rusqlite::params![spec.owner, spec.version],
                )
                .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
                return Ok(None);
            };
            if v == spec.version {
                return Ok(None);
            }
            // Verify a complete path before anything changes (ADR-SAG-0023).
            upgrade_path(spec, &v)?;
            Ok(Some(v))
        })?;
        if let Some(from) = stored {
            let steps = upgrade_path(spec, &from)?;
            for step in steps {
                self.atomic(ctx, |c, ctx| {
                    let now = stored_version(c, spec.owner, ctx)?;
                    if now.as_deref() == Some(step.to_version) {
                        return Ok(());
                    }
                    if now.as_deref() != Some(step.from_version) {
                        return Err(mismatch(spec.owner, spec.version, now.as_deref()));
                    }
                    for s in step.statements {
                        run(c, s, ctx)?;
                    }
                    check(ctx)?;
                    let changed = c
                        .execute(
                            sc_agent_schema::UPDATE_VERSION_SQL,
                            rusqlite::params![spec.owner, step.to_version, step.from_version],
                        )
                        .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
                    if changed != 1 {
                        return Err(error(
                            "log.sqlite_schema",
                            format!(
                                "owner {}: schema version update did not change one row",
                                spec.owner
                            ),
                        ));
                    }
                    Ok(())
                })?;
            }
        }
        Ok(())
    }
    fn atomic<T>(
        &mut self,
        ctx: &Context,
        body: impl FnOnce(&Connection, &Context) -> Result<T, Error>,
    ) -> Result<T, Error> {
        busy_handler(&mut self.conn, ctx)?;
        self.conn
            .execute_batch("BEGIN IMMEDIATE")
            .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
        let result = body(&self.conn, ctx).and_then(|value| {
            if self.conn.is_autocommit() {
                return Err(error(
                    "log.sqlite",
                    "caller statement ended the transaction",
                ));
            }
            check(ctx)?;
            self.conn
                .execute_batch("COMMIT")
                .map_err(|e| sql_error(e, "log.sqlite", ctx))?;
            Ok(value)
        });
        match result {
            Ok(value) => Ok(value),
            Err(e) => {
                if !self.conn.is_autocommit()
                    && let Err(r) = self.conn.execute_batch("ROLLBACK")
                {
                    return Err(detail(e, format!("rollback failed: {r}")));
                }
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::Arc,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);
    fn far_deadline(now: Instant) -> Instant {
        now.checked_add(Duration::from_secs(365 * 24 * 60 * 60))
            .expect("year-long deadline")
    }
    thread_local! {
        static BUSY_SIGNAL: std::cell::RefCell<Option<std::sync::mpsc::SyncSender<()>>> =
            const { std::cell::RefCell::new(None) };
    }
    pub(super) fn signal_busy() {
        BUSY_SIGNAL.with(|slot| {
            if let Some(sender) = slot.borrow_mut().take() {
                let _ = sender.send(());
            }
        });
    }
    #[test]
    fn held_write_lock_cancellation_returns_cancel_error() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let holder = Connection::open(&*file)?;
        holder.execute_batch("BEGIN IMMEDIATE")?;
        let cancel = Arc::new(Cancel::default());
        let worker_cancel = Arc::clone(&cancel);
        let worker_path = file.file.clone();
        let (entered, observe) = std::sync::mpsc::sync_channel(0);
        let (finished, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let run = || -> Result<(), Error> {
                let deadline = Instant::now()
                    .checked_add(Duration::from_secs(365 * 24 * 60 * 60))
                    .expect("year-long deadline");
                let context = Context::new(&worker_cancel, deadline);
                let mut connection =
                    Connection::open(worker_path).map_err(|e| error("log.sqlite_open", e))?;
                BUSY_SIGNAL.with(|slot| *slot.borrow_mut() = Some(entered));
                busy_handler_with(&mut connection, &context, Duration::MAX, Duration::MAX)?;
                connection
                    .execute_batch("BEGIN IMMEDIATE")
                    .map_err(|e| sql_error(e, "log.sqlite", &context))
            };
            let _ = finished.send(run());
        });
        observe
            .recv_timeout(Duration::from_secs(30))
            .expect("SQLite busy handler was not entered");
        cancel.cancel();
        let result = result
            .recv_timeout(Duration::from_secs(30))
            .expect("SQLite worker did not return after cancellation");
        assert_eq!(result.err().as_ref().map(id), Some("decision.cancelled"));
        holder.execute_batch("ROLLBACK")?;
        Ok(())
    }
    #[test]
    fn stored_version_distinguishes_absent_and_invalid_value()
    -> Result<(), Box<dyn std::error::Error>> {
        let connection = Connection::open_in_memory()?;
        connection.execute_batch("CREATE TABLE schema_versions(owner TEXT PRIMARY KEY, schema_version TEXT); INSERT INTO schema_versions VALUES('bad', x'01')")?;
        let cancel = Cancel::default();
        let context = Context::new(&cancel, far_deadline(Instant::now()));
        assert_eq!(stored_version(&connection, "missing", &context)?, None);
        let failure =
            stored_version(&connection, "bad", &context).expect_err("blob version accepted");
        assert_eq!(id(&failure), "log.sqlite_schema");
        assert!(message(&failure).contains("owner bad"));
        Ok(())
    }
    #[test]
    fn operation_without_deadline_still_respects_cancellation() {
        let cancel = Cancel::default();
        let context = Context::without_deadline(&cancel);
        cancel.cancel();
        assert_eq!(
            Db::open(Path::new(":memory:"), &context)
                .err()
                .as_ref()
                .map(id),
            Some("decision.cancelled")
        );
    }
    #[test]
    fn uncontended_work_runs_without_a_lock_wait() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let cancel = Cancel::default();
        let setup = Context::new(&cancel, far_deadline(Instant::now()));
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        db.execute_batch(
            &[
                stmt("INSERT INTO t VALUES(1)", vec![]),
                stmt("INSERT INTO t VALUES(2)", vec![]),
            ],
            &setup,
        )?;
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &setup)?),
            Ok(2.into())
        );
        Ok(())
    }
    struct TempDb {
        dir: std::path::PathBuf,
        file: std::path::PathBuf,
    }
    impl AsRef<Path> for TempDb {
        fn as_ref(&self) -> &Path {
            &self.file
        }
    }
    impl std::ops::Deref for TempDb {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.file
        }
    }
    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
    fn path() -> TempDb {
        loop {
            let dir = std::env::temp_dir().join(format!(
                "sc-agent-sqlite-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => {
                    return TempDb {
                        file: dir.join("test.db"),
                        dir,
                    };
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("failed to create temporary database directory: {e}"),
            }
        }
    }
    fn ctx(cancelled: &dyn Fn() -> bool, deadline: Instant) -> Context {
        let cancel = Cancel::default();
        if cancelled() {
            cancel.cancel();
        }
        Context::new(&cancel, deadline)
    }
    fn stmt(sql: &str, params: Vec<Value>) -> Statement {
        Statement {
            sql: sql.into(),
            params,
        }
    }
    fn registration<'a>(
        owner: &'a str,
        version: &'a str,
        create: &'a [Statement],
    ) -> RegisterSchema<'a> {
        RegisterSchema {
            owner,
            version,
            create,
            upgrades: &[],
        }
    }
    fn id(e: &Error) -> &'static str {
        match e {
            Error::Failure { id, .. } => id,
        }
    }
    fn message(e: &Error) -> &str {
        match e {
            Error::Failure { message, .. } => message,
        }
    }
    fn contract(e: &Error) -> (&str, &str) {
        match e {
            Error::Failure {
                category, action, ..
            } => (category.as_str(), action),
        }
    }
    fn assert_lock_error(e: &Error, message_part: &str) {
        assert_eq!(id(e), "log.sqlite_lock");
        assert_eq!(
            contract(e),
            (
                "log",
                "Wait for the session database lock to clear and retry."
            )
        );
        assert!(
            message(e).contains(message_part),
            "expected {:?} in {:?}",
            message_part,
            message(e)
        );
    }
    fn scalar(rows: Vec<Vec<Value>>) -> Result<Value, &'static str> {
        rows.into_iter()
            .next()
            .and_then(|row| row.into_iter().next())
            .ok_or("query returned no scalar")
    }

    #[test]
    fn opens_wal_and_foreign_keys_and_round_trips_scalars() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let cancelled = || false;
        let base = Instant::now();
        let context = ctx(&cancelled, far_deadline(base));
        let mut db = Db::open(&file, &context)?;
        assert_eq!(
            db.conn
                .query_row("PRAGMA busy_timeout", [], |r| r.get::<_, i64>(0))?,
            0
        );
        assert_eq!(
            db.conn
                .query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))?,
            1
        );
        assert_eq!(
            db.conn
                .query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))?,
            "wal"
        );
        db.execute(&stmt("CREATE TABLE vals(a,b,c,d,e)", vec![]), &context)?;
        db.execute(
            &stmt(
                "INSERT INTO vals VALUES(?1,?2,?3,?4,?5)",
                vec![
                    Value::Null,
                    Value::Bool(true),
                    7.into(),
                    1.25.into(),
                    "text".into(),
                ],
            ),
            &context,
        )?;
        let rows = db.query(&stmt("SELECT * FROM vals", vec![]), &context)?;
        assert_eq!(
            rows,
            vec![vec![
                Value::Null,
                1.into(),
                7.into(),
                1.25.into(),
                "text".into()
            ]]
        );
        assert_eq!(
            db.query(
                &stmt("SELECT e FROM vals WHERE e=?1", vec!["text".into()]),
                &context
            )?,
            vec![vec![Value::String("text".into())]]
        );
        assert_eq!(
            db.execute(
                &stmt(
                    "INSERT INTO vals VALUES(?1,0,0,0,0)",
                    vec![Value::Array(vec![])]
                ),
                &context
            )
            .map_err(|e| id(&e)),
            Err("log.sqlite_value")
        );
        let blob = db
            .query(&stmt("SELECT x'01'", vec![]), &context)
            .err()
            .ok_or("blob result accepted")?;
        assert_eq!(id(&blob), "log.sqlite_value");
        let range = db
            .execute(
                &stmt("INSERT INTO vals VALUES(1,0,0,0,0)", vec![u64::MAX.into()]),
                &context,
            )
            .err()
            .ok_or("expected range refusal")?;
        assert_eq!(id(&range), "log.sqlite_value");
        assert_eq!(
            contract(&range),
            (
                "log",
                "Check the stored SQLite value and its expected type."
            )
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn failed_foreign_key_batch_rolls_back_earlier_rows() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let cancelled = || false;
        let base = Instant::now();
        let context = ctx(&cancelled, far_deadline(base));
        let mut db = Db::open(&file, &context)?;
        db.execute_batch(
            &[
                stmt("CREATE TABLE parent(id INTEGER PRIMARY KEY)", vec![]),
                stmt(
                    "CREATE TABLE child(parent_id REFERENCES parent(id))",
                    vec![],
                ),
            ],
            &context,
        )?;
        let failure = db
            .execute_batch(
                &[
                    stmt("INSERT INTO parent VALUES(1)", vec![]),
                    stmt("INSERT INTO child VALUES(9)", vec![]),
                ],
                &context,
            )
            .err()
            .ok_or("expected FK failure")?;
        assert_eq!(id(&failure), "log.sqlite");
        assert!(message(&failure).contains("FOREIGN KEY"));
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM parent", vec![]), &context)?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn batch_cancellation_rolls_back_without_sleeping() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let cancel = Arc::new(Cancel::default());
        let setup = Context::new(&cancel, far_deadline(Instant::now()));
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        let trigger_cancel = Arc::clone(&cancel);
        db.conn.create_scalar_function(
            "cancel_now",
            0,
            rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            move |_| {
                trigger_cancel.cancel();
                Ok(1_i64)
            },
        )?;
        db.conn.execute_batch(
            "CREATE TRIGGER cancel_after_insert AFTER INSERT ON t BEGIN SELECT cancel_now(); END",
        )?;
        let context = Context::new(&cancel, far_deadline(Instant::now()));
        let result = db.execute_batch(
            &[
                stmt("INSERT INTO t VALUES(1)", vec![]),
                stmt("INSERT INTO t VALUES(2)", vec![]),
            ],
            &context,
        );
        assert_eq!(result.err().as_ref().map(id), Some("decision.cancelled"));
        let clean_cancel = Cancel::default();
        let clean = Context::new(&clean_cancel, far_deadline(Instant::now()));
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &clean)?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn expired_batch_does_not_write() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let cancel = Cancel::default();
        let setup = Context::new(&cancel, far_deadline(Instant::now()));
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        let expiring = Context::new(
            &cancel,
            Instant::now()
                .checked_sub(Duration::from_secs(1))
                .expect("one second before now is representable"),
        );
        let result = db.execute_batch(&[stmt("INSERT INTO t VALUES(1)", vec![])], &expiring);
        let error = result.err().ok_or("expected lock expiry")?;
        assert_lock_error(&error, "SQLite operation deadline reached");
        let clean = Context::new(&cancel, far_deadline(Instant::now()));
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &clean)?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn busy_lock_errors_keep_the_typed_contract() -> Result<(), Box<dyn std::error::Error>> {
        let cancel = Cancel::default();
        let context = Context::new(
            &cancel,
            Instant::now()
                .checked_add(Duration::from_secs(365 * 24 * 60 * 60))
                .expect("year-long deadline"),
        );
        let busy = || {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                None,
            )
        };
        let lock = sql_error(busy(), "log.sqlite", &context);
        assert_lock_error(&lock, "lock wait expired");

        let wait = cancel.wait_handle();
        cancel.cancel();
        assert!(wait.wait(Duration::from_secs(60))?);
        let cancelled = sql_error(busy(), "log.sqlite", &context);
        assert_eq!(id(&cancelled), "decision.cancelled");
        Ok(())
    }
    #[test]
    fn expired_lock_deadline_keeps_the_lock_error_id() -> Result<(), Box<dyn std::error::Error>> {
        let cancel = Cancel::default();
        let deadline = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .expect("one second before now is representable");
        let context = Context::new(&cancel, deadline);
        let busy = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            None,
        );
        let failure = sql_error(busy, "log.sqlite", &context);
        assert_lock_error(&failure, "SQLite operation deadline reached");
        Ok(())
    }
    #[test]
    fn schema_registration_is_atomic_and_version_checked() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let cancelled = || false;
        let base = Instant::now();
        let context = ctx(&cancelled, far_deadline(base));
        let mut db = Db::open(&file, &context)?;
        let noop = [stmt("CREATE TABLE must_not_exist(v)", vec![])];
        db.register_schema(&registration("tool", "1", &[]), &context)?;
        db.register_schema(&registration("tool", "1", &noop), &context)?;
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name='must_not_exist'",
                    vec![]
                ),
                &context
            )?),
            Ok(0.into())
        );
        let mismatch = db
            .register_schema(&registration("tool", "2", &noop), &context)
            .err()
            .ok_or("expected mismatch")?;
        assert_eq!(id(&mismatch), "log.sqlite_schema");
        assert!(message(&mismatch).contains("tool"));
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name='must_not_exist'",
                    vec![]
                ),
                &context
            )?),
            Ok(0.into())
        );
        let bad = [
            stmt("CREATE TABLE owner_data(v)", vec![]),
            stmt("NOT SQL", vec![]),
        ];
        let failed = db
            .register_schema(&registration("new_tool", "1", &bad), &context)
            .err()
            .ok_or("expected DDL failure")?;
        assert_eq!(id(&failed), "log.sqlite");
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM schema_versions WHERE owner='new_tool'",
                    vec![]
                ),
                &context
            )?),
            Ok(0.into())
        );
        let success = [stmt("CREATE TABLE successful_owner(v)", vec![])];
        db.register_schema(&registration("ok_tool", "3", &success), &context)?;
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT schema_version FROM schema_versions WHERE owner=?1",
                    vec!["ok_tool".into()]
                ),
                &context
            )?),
            Ok("3".into())
        );
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name='successful_owner'",
                    vec![]
                ),
                &context
            )?),
            Ok(1.into())
        );
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name='owner_data'",
                    vec![]
                ),
                &context
            )?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn schema_registration_cancellation_rolls_back_owner_ddl()
    -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let cancel = Arc::new(Cancel::default());
        let setup = Context::new(&cancel, far_deadline(Instant::now()));
        let mut db = Db::open(&file, &setup)?;
        let trigger_cancel = Arc::clone(&cancel);
        db.conn.create_scalar_function(
            "cancel_now",
            0,
            rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            move |_| {
                trigger_cancel.cancel();
                Ok(1_i64)
            },
        )?;
        let create = [
            stmt("CREATE TABLE owner_data(v)", vec![]),
            stmt("CREATE TABLE cancellation_trigger(v)", vec![]),
            stmt(
                "CREATE TRIGGER cancel_after_insert AFTER INSERT ON cancellation_trigger BEGIN SELECT cancel_now(); END",
                vec![],
            ),
            stmt("INSERT INTO cancellation_trigger VALUES(1)", vec![]),
        ];
        let spec = RegisterSchema {
            owner: "tool",
            version: "1",
            create: &create,
            upgrades: &[],
        };
        let failure = db
            .register_schema(&spec, &setup)
            .err()
            .ok_or("expected cancellation")?;
        assert_eq!(id(&failure), "decision.cancelled", "{}", message(&failure));
        let clean_cancel = Cancel::default();
        let clean = Context::new(&clean_cancel, far_deadline(Instant::now()));
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name IN ('schema_versions','owner_data')",
                    vec![],
                ),
                &clean,
            )?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }
    #[test]
    fn open_rejection_and_non_lock_sql_errors_are_specific()
    -> Result<(), Box<dyn std::error::Error>> {
        let start = Instant::now();
        let never = || false;
        let ctx = ctx(&never, far_deadline(start));
        let err = Db::open(Path::new(":memory:"), &ctx)
            .err()
            .ok_or("memory unexpectedly accepted")?;
        assert_eq!(id(&err), "log.sqlite_open");
        assert!(message(&err).contains("journal_mode"));
        assert!(message(&err).contains("memory"));
        let file = path();
        let mut db = Db::open(&file, &ctx)?;
        db.execute(&stmt("CREATE TABLE fake_lock(v)", vec![]), &ctx)?;
        db.execute(&stmt("CREATE TRIGGER fake_lock_trigger BEFORE INSERT ON fake_lock BEGIN SELECT RAISE(FAIL, 'database is locked'); END", vec![]), &ctx)?;
        let err = db
            .execute(&stmt("INSERT INTO fake_lock VALUES(1)", vec![]), &ctx)
            .err()
            .ok_or("trigger accepted")?;
        assert_eq!(id(&err), "log.sqlite");
        assert!(message(&err).contains("database is locked"));
        let err = db
            .execute(&stmt("SELECT ?1", vec![serde_json::json!({"a":1})]), &ctx)
            .err()
            .ok_or("object accepted")?;
        assert_eq!(id(&err), "log.sqlite_value");
        assert!(message(&err).contains("parameter 1"));
        let nonfinite = value(ValueRef::Real(f64::INFINITY))
            .err()
            .ok_or("infinity accepted")?;
        assert_eq!(id(&nonfinite), "log.sqlite_value");
        assert_eq!(
            contract(&nonfinite),
            (
                "log",
                "Check the stored SQLite value and its expected type."
            )
        );
        assert_eq!(message(&nonfinite), "non-finite SQLite result");
        Ok(())
    }

    #[test]
    fn sqlite_automatic_rollback_preserves_original_error() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let ctx = ctx(&never, far_deadline(start));
        let mut db = Db::open(&file, &ctx)?;
        db.execute(&stmt("CREATE TABLE t(v INTEGER UNIQUE)", vec![]), &ctx)?;
        let e = db
            .execute_batch(
                &[
                    stmt("INSERT INTO t VALUES(1)", vec![]),
                    stmt("INSERT OR ROLLBACK INTO t VALUES(1)", vec![]),
                ],
                &ctx,
            )
            .err()
            .ok_or("constraint accepted")?;
        assert_eq!(id(&e), "log.sqlite");
        assert!(message(&e).contains("UNIQUE"));
        assert!(!message(&e).contains("rollback failed"));
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &ctx)?),
            Ok(0.into())
        );
        Ok(())
    }

    #[test]
    fn expired_schema_registration_changes_nothing() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let cancel = Cancel::default();
        let setup = Context::new(&cancel, far_deadline(Instant::now()));
        let mut db = Db::open(&file, &setup)?;
        let create = [stmt("CREATE TABLE owner_data(v)", vec![])];
        let spec = RegisterSchema {
            owner: "tool",
            version: "1",
            create: &create,
            upgrades: &[],
        };
        let deadline = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .expect("one second before now is representable");
        let expired = Context::new(&cancel, deadline);
        let failure = db
            .register_schema(&spec, &expired)
            .err()
            .ok_or("expired operation accepted")?;
        assert_lock_error(&failure, "SQLite operation deadline reached");
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name IN ('schema_versions','owner_data')",
                    vec![],
                ),
                &setup,
            )?),
            Ok(0.into())
        );
        Ok(())
    }
    #[test]
    fn public_errors_preserve_id_category_action_and_sqlite_details()
    -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let context = ctx(&never, far_deadline(start));
        let missing = file.dir.join("missing").join("db.sqlite");
        let e = Db::open(&missing, &context)
            .err()
            .ok_or("invalid open accepted")?;
        assert_eq!(id(&e), "log.sqlite_open");
        assert_eq!(
            contract(&e),
            (
                "log",
                "Check the session database path and directory permissions."
            )
        );
        assert!(message(&e).contains("unable to open database file"));
        let mut db = Db::open(&file, &context)?;
        let e = db
            .execute(
                &stmt("INSERT INTO missing_table VALUES(1)", vec![]),
                &context,
            )
            .err()
            .ok_or("invalid SQL accepted")?;
        assert_eq!(id(&e), "log.sqlite");
        assert_eq!(
            contract(&e),
            (
                "log",
                "Correct the SQLite operation using the reported detail."
            )
        );
        assert!(message(&e).contains("no such table: missing_table"));
        let e = db
            .execute(&stmt("SELECT ?1", vec![serde_json::json!({})]), &context)
            .err()
            .ok_or("object accepted")?;
        assert_eq!(id(&e), "log.sqlite_value");
        assert_eq!(
            contract(&e),
            (
                "log",
                "Check the stored SQLite value and its expected type."
            )
        );
        assert!(message(&e).contains("parameter 1"));
        db.register_schema(&registration("tool", "1", &[]), &context)?;
        let e = db
            .register_schema(&registration("tool", "2", &[]), &context)
            .err()
            .ok_or("mismatched version accepted")?;
        assert_eq!(id(&e), "log.sqlite_schema");
        assert_eq!(
            contract(&e),
            ("log", "Upgrade or repair the session database schema.")
        );
        assert!(message(&e).contains("tool"));
        assert!(message(&e).contains("version 1"));
        let cancelled = || true;
        let cancelled_ctx = ctx(&cancelled, far_deadline(start));
        let e = db
            .execute(&stmt("SELECT 1", vec![]), &cancelled_ctx)
            .err()
            .ok_or("cancellation ignored")?;
        assert_eq!(id(&e), "decision.cancelled");
        assert_eq!(
            contract(&e),
            (
                "cancelled",
                "Start a new run if the request is still needed."
            )
        );
        assert!(message(&e).contains("cancelled"));
        Ok(())
    }
    #[test]
    fn execute_returning_failure_rolls_back_inserted_rows() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let context = ctx(&never, far_deadline(start));
        let mut db = Db::open(&file, &context)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &context)?;
        let failure = db
            .execute(
                &stmt("INSERT INTO t VALUES(1),(2) RETURNING v", vec![]),
                &context,
            )
            .err()
            .ok_or("RETURNING accepted")?;
        assert_eq!(id(&failure), "log.sqlite");
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &context)?),
            Ok(0.into())
        );
        Ok(())
    }
    #[test]
    fn execute_failure_rolls_back_partial_insert() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let ctx = ctx(&never, far_deadline(start));
        let mut db = Db::open(&file, &ctx)?;
        db.execute(&stmt("CREATE TABLE u(v UNIQUE)", vec![]), &ctx)?;
        let failure = db
            .execute(&stmt("INSERT OR FAIL INTO u VALUES(1),(1)", vec![]), &ctx)
            .err()
            .ok_or("duplicate accepted")?;
        assert_eq!(id(&failure), "log.sqlite");
        assert!(message(&failure).contains("UNIQUE"));
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM u", vec![]), &ctx)?),
            Ok(0.into())
        );
        Ok(())
    }
    #[test]
    fn query_refuses_returning_write_before_stepping() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let ctx = ctx(&never, far_deadline(start));
        let mut db = Db::open(&file, &ctx)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &ctx)?;
        let failure = db
            .query(&stmt("INSERT INTO t VALUES(2) RETURNING v", vec![]), &ctx)
            .err()
            .ok_or("write query accepted")?;
        assert_eq!(id(&failure), "log.sqlite");
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &ctx)?),
            Ok(0.into())
        );
        Ok(())
    }
}
