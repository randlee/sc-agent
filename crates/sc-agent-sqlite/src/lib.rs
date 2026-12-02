//! Bounded, cancellable SQLite operations and atomic schema registration.
//!
//! Lock retries use caller-provided time and wait controls, capped at five seconds.
//! Public operations return typed errors with SQLite diagnostic details.
mod log;
#[cfg(test)]
mod upgrade_tests;
pub use log::{session_log, session_reader};

use rusqlite::{
    Connection, ErrorCode,
    types::{ToSqlOutput, Value as SqlValue, ValueRef},
};
use sc_agent_types::{Error, error};
use serde_json::{Number, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// Five-second cap on accumulated lock waiting (ADR-SAG-0023).
pub const SQLITE_LOCK_WAIT_LIMIT: Duration = Duration::from_secs(5);

/// SQL and scalar JSON parameters to bind in order.
#[derive(Debug)]
pub struct Statement {
    /// SQL statement to execute.
    pub sql: String,
    /// Positional parameters.
    pub params: Vec<Value>,
}
/// Caller-controlled cancellation, deadline, clock, and lock waiting.
pub struct Context<'a> {
    /// Cancellation predicate.
    pub cancelled: &'a dyn Fn() -> bool,
    /// Caller deadline; lock waits never exceed five seconds.
    pub deadline: Instant,
    /// Maximum duration of each wait.
    pub interval: Duration,
    /// Monotonic time source.
    pub now: &'a dyn Fn() -> Instant,
    /// Cancellable wait function.
    pub wait: &'a dyn Fn(Duration) -> Result<(), Error>,
}
/// Caller-owned schema creation and version SQL.
#[derive(Debug)]
pub struct RegisterSchema<'a> {
    /// Stable owner name.
    pub owner: &'a str,
    /// Required schema version.
    pub version: &'a str,
    /// Version-catalog setup statements run before the version read on every registration; they
    /// must be idempotent.
    pub bootstrap: &'a [Statement],
    /// Version lookup SQL that binds owner as `?1` and returns zero rows or one `TEXT` row.
    pub read_version_sql: &'a str,
    /// Owner table creation statements.
    pub create: &'a [Statement],
    /// Version insertion SQL that binds owner as `?1` and version as `?2`.
    pub write_version_sql: &'a str,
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

fn lock_error(text: impl ToString) -> Error {
    error(
        "log.sqlite_lock",
        format!("{}; lock wait expired", text.to_string()),
    )
}
fn detail(mut failure: Error, text: impl std::fmt::Display) -> Error {
    let Error::Failure { message, .. } = &mut failure;
    message.push_str(&format!("; {text}"));
    failure
}
fn check(ctx: &Context<'_>, end: Instant) -> Result<(), Error> {
    if (ctx.cancelled)() {
        return Err(error("decision.cancelled", "database operation cancelled"));
    }
    if (ctx.now)() >= end {
        return Err(error(
            "log.sqlite_lock",
            "SQLite operation deadline reached",
        ));
    }
    Ok(())
}
fn locked(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(x, _) if matches!(x.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked))
}
fn wait(
    ctx: &Context<'_>,
    end: Instant,
    last: &rusqlite::Error,
    spent: &mut Duration,
) -> Result<(), Error> {
    check(ctx, end).map_err(|e| detail(e, last))?;
    let start = (ctx.now)();
    let remaining = end
        .saturating_duration_since(start)
        .min(SQLITE_LOCK_WAIT_LIMIT.saturating_sub(*spent));
    if remaining.is_zero() {
        return Err(lock_error(last));
    }
    let left = remaining.min(ctx.interval);
    (ctx.wait)(left).map_err(|e| detail(e, last))?;
    *spent = spent.saturating_add((ctx.now)().saturating_duration_since(start));
    check(ctx, end).map_err(|e| detail(e, last))?;
    if *spent >= SQLITE_LOCK_WAIT_LIMIT {
        return Err(lock_error(last));
    }
    Ok(())
}
fn sqlite(e: rusqlite::Error) -> Error {
    error("log.sqlite", e)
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
enum OperationError {
    Sql(rusqlite::Error),
    Agent(Error),
}
impl From<rusqlite::Error> for OperationError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}
impl From<Error> for OperationError {
    fn from(e: Error) -> Self {
        Self::Agent(e)
    }
}
impl OperationError {
    fn into_error(self) -> Error {
        match self {
            Self::Sql(e) => sqlite(e),
            Self::Agent(e) => e,
        }
    }
}

fn mismatch(spec: &RegisterSchema<'_>, stored: Option<&str>) -> Error {
    error(
        "log.sqlite_schema",
        format!(
            "owner {}: schema version {} does not match {}",
            spec.owner,
            stored.unwrap_or("(none)"),
            spec.version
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
        Err(mismatch(spec, Some(stored)))
    }
}
fn stored_version(
    c: &Connection,
    spec: &RegisterSchema<'_>,
    ctx: &Context<'_>,
    end: Instant,
) -> Result<Option<String>, OperationError> {
    check(ctx, end)?;
    let mut q = c.prepare(spec.read_version_sql)?;
    let mut rows = q.query([spec.owner])?;
    let Some(r) = rows.next()? else {
        return Ok(None);
    };
    let v: String = r
        .get(0)
        .map_err(|e| error("log.sqlite_schema", format!("owner {}: {e}", spec.owner)))?;
    if rows.next()?.is_some() {
        return Err(error(
            "log.sqlite_schema",
            format!("owner {}: multiple schema version rows", spec.owner),
        )
        .into());
    }
    Ok(Some(v))
}
fn run(
    conn: &Connection,
    s: &Statement,
    ctx: &Context<'_>,
    end: Instant,
) -> Result<usize, OperationError> {
    check(ctx, end)?;
    let mut statement = conn.prepare(&s.sql)?;
    let values = params(s)?;
    statement
        .execute(rusqlite::params_from_iter(values))
        .map_err(OperationError::Sql)
}
fn retry<T>(
    ctx: &Context<'_>,
    end: Instant,
    sql_error_id: &'static str,
    mut attempt: impl FnMut() -> Result<T, OperationError>,
) -> Result<T, Error> {
    let mut spent = Duration::ZERO;
    loop {
        check(ctx, end)?;
        match attempt() {
            Ok(value) => return Ok(value),
            Err(OperationError::Sql(e)) if locked(&e) => {
                wait(ctx, end, &e, &mut spent)?;
            }
            Err(OperationError::Sql(e)) => {
                return Err(error(sql_error_id, e));
            }
            Err(OperationError::Agent(e)) => return Err(e),
        }
    }
}
impl Db {
    /// Open a file database with WAL and foreign keys enabled.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, or SQLite open/pragma failure.
    pub fn open(path: &Path, ctx: &Context<'_>) -> Result<Self, Error> {
        let end = ctx.deadline;
        check(ctx, end)?;
        let conn = Connection::open(path).map_err(|e| error("log.sqlite_open", e))?;
        conn.busy_timeout(Duration::ZERO)
            .map_err(|e| error("log.sqlite_open", e))?;
        let db = Self { conn };
        retry(ctx, end, "log.sqlite_open", || {
            db.conn.pragma_update(None, "foreign_keys", "ON")?;
            let fk: i64 = db.conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
            if fk != 1 {
                return Err(error(
                    "log.sqlite_open",
                    format!("PRAGMA foreign_keys expected 1, got {fk}"),
                )
                .into());
            }
            let mode: String = db
                .conn
                .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
            if !mode.eq_ignore_ascii_case("wal") {
                return Err(error(
                    "log.sqlite_open",
                    format!("PRAGMA journal_mode expected WAL, got {mode}"),
                )
                .into());
            }
            Ok(())
        })?;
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
    pub fn execute(&mut self, stmt: &Statement, ctx: &Context<'_>) -> Result<usize, Error> {
        self.atomic(ctx, |conn, ctx, end| run(conn, stmt, ctx, end))
    }
    /// Query rows with a read-only statement.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, invalid parameter or result values (`log.sqlite_value`), a
    /// non-read-only statement, or SQLite failure.
    pub fn query(&mut self, stmt: &Statement, ctx: &Context<'_>) -> Result<Vec<Vec<Value>>, Error> {
        let vals = params(stmt)?;
        let end = ctx.deadline;
        retry(ctx, end, "log.sqlite", || {
            let mut q = self.conn.prepare(&stmt.sql)?;
            if !q.readonly() {
                return Err(error("log.sqlite", "query requires a read-only statement").into());
            }
            let n = q.column_count();
            let mut rows = q.query(rusqlite::params_from_iter(&vals))?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                check(ctx, end)?;
                let mut cells = Vec::new();
                for i in 0..n {
                    let cell = row.get_ref(i).map_err(sqlite).and_then(value)?;
                    cells.push(cell);
                }
                out.push(cells);
            }
            Ok(out)
        })
    }
    /// Execute all statements atomically.
    ///
    /// # Errors
    ///
    /// Returns a typed error on cancellation, deadline expiry, a wait-callback
    /// error, invalid parameter values (`log.sqlite_value`), SQLite failure,
    /// or a statement that ends the transaction.
    pub fn execute_batch(&mut self, stmts: &[Statement], ctx: &Context<'_>) -> Result<(), Error> {
        self.atomic(ctx, |c, ctx, end| {
            for s in stmts {
                run(c, s, ctx, end)?;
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
        ctx: &Context<'_>,
    ) -> Result<(), Error> {
        let stored = self.atomic(ctx, |c, ctx, end| {
            for s in spec.bootstrap {
                run(c, s, ctx, end)?;
            }
            let Some(v) = stored_version(c, spec, ctx, end)? else {
                for s in spec.create {
                    run(c, s, ctx, end)?;
                }
                check(ctx, end)?;
                if c.execute(
                    spec.write_version_sql,
                    rusqlite::params![spec.owner, spec.version],
                )? != 1
                {
                    return Err(error(
                        "log.sqlite_schema",
                        format!(
                            "owner {}: schema version registration did not insert one row",
                            spec.owner
                        ),
                    )
                    .into());
                }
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
                self.atomic(ctx, |c, ctx, end| {
                    let now = stored_version(c, spec, ctx, end)?;
                    if now.as_deref() == Some(step.to_version) {
                        return Ok(());
                    }
                    if now.as_deref() != Some(step.from_version) {
                        return Err(mismatch(spec, now.as_deref()).into());
                    }
                    for s in step.statements {
                        run(c, s, ctx, end)?;
                    }
                    check(ctx, end)?;
                    let changed = c.execute(
                        sc_agent_schema::UPDATE_VERSION_SQL,
                        rusqlite::params![spec.owner, step.to_version, step.from_version],
                    )?;
                    if changed != 1 {
                        return Err(error(
                            "log.sqlite_schema",
                            format!(
                                "owner {}: schema version update did not change one row",
                                spec.owner
                            ),
                        )
                        .into());
                    }
                    Ok(())
                })?;
            }
        }
        Ok(())
    }
    fn atomic<T>(
        &mut self,
        ctx: &Context<'_>,
        mut body: impl FnMut(&Connection, &Context<'_>, Instant) -> Result<T, OperationError>,
    ) -> Result<T, Error> {
        let end = ctx.deadline;
        retry(ctx, end, "log.sqlite", || {
            self.conn.execute_batch("BEGIN IMMEDIATE")?;
            let result = body(&self.conn, ctx, end).and_then(|value| {
                if self.conn.is_autocommit() {
                    return Err(
                        error("log.sqlite", "caller statement ended the transaction").into(),
                    );
                }
                check(ctx, end)?;
                self.conn
                    .execute_batch("COMMIT")
                    .map_err(OperationError::Sql)?;
                Ok(value)
            });
            match result {
                Ok(value) => Ok(value),
                Err(e) => {
                    if !self.conn.is_autocommit()
                        && let Err(r) = self.conn.execute_batch("ROLLBACK")
                    {
                        return Err(OperationError::Agent(detail(
                            e.into_error(),
                            format!("rollback failed: {r}"),
                        )));
                    }
                    Err(e)
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);
    #[test]
    fn uncontended_work_does_not_consume_lock_budget() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let fixed = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected lock wait"));
        let setup = ctx(&never, start + Duration::from_secs(600), &fixed, &wait);
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        let reads = Cell::new(0);
        let now = || {
            let n = reads.get();
            reads.set(n + 1);
            start + Duration::from_secs(n * 3)
        };
        let context = ctx(&never, start + Duration::from_secs(600), &now, &wait);
        db.execute_batch(
            &[
                stmt("INSERT INTO t VALUES(1)", vec![]),
                stmt("INSERT INTO t VALUES(2)", vec![]),
            ],
            &context,
        )?;
        assert!(reads.get() * 3 > 5);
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
    fn ctx<'a>(
        cancelled: &'a dyn Fn() -> bool,
        deadline: Instant,
        now: &'a dyn Fn() -> Instant,
        wait: &'a dyn Fn(Duration) -> Result<(), Error>,
    ) -> Context<'a> {
        Context {
            cancelled,
            deadline,
            interval: Duration::from_secs(30),
            now,
            wait,
        }
    }
    fn stmt(sql: &str, params: Vec<Value>) -> Statement {
        Statement {
            sql: sql.into(),
            params,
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
        let wait = |_| Err(error("decision.cancelled", "unexpected contention"));
        let base = Instant::now();
        let now = || base;
        let context = ctx(&cancelled, base + Duration::from_secs(20), &now, &wait);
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
        let wait = |_| Err(error("decision.cancelled", "unexpected contention"));
        let base = Instant::now();
        let now = || base;
        let context = ctx(&cancelled, base + Duration::from_secs(20), &now, &wait);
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
        let checks = Cell::new(0);
        let cancelled = || {
            let n = checks.get() + 1;
            checks.set(n);
            n >= 3
        };
        let wait = |_| Err(error("decision.cancelled", "unexpected contention"));
        let base = Instant::now();
        let now = || base;
        let context = ctx(&cancelled, base + Duration::from_secs(20), &now, &wait);
        let never = || false;
        let setup = ctx(&never, base + Duration::from_secs(20), &now, &wait);
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        let result = db.execute_batch(
            &[
                stmt("INSERT INTO t VALUES(1)", vec![]),
                stmt("INSERT INTO t VALUES(2)", vec![]),
            ],
            &context,
        );
        assert_eq!(result.err().as_ref().map(id), Some("decision.cancelled"));
        let never = || false;
        let clean = ctx(&never, base + Duration::from_secs(20), &now, &wait);
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &clean)?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn batch_expiry_after_a_write_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let never = || false;
        let wait = |_| Err(error("decision.cancelled", "unexpected contention"));
        let base = Instant::now();
        let fixed = || base;
        let setup = ctx(&never, base + Duration::from_secs(20), &fixed, &wait);
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        let reads = Cell::new(0);
        let now = || {
            let n = reads.get() + 1;
            reads.set(n);
            if n >= 3 {
                base + Duration::from_secs(20)
            } else {
                base
            }
        };
        let expiring = ctx(&never, base + Duration::from_secs(20), &now, &wait);
        let result = db.execute_batch(&[stmt("INSERT INTO t VALUES(1)", vec![])], &expiring);
        let error = result.err().ok_or("expected lock expiry")?;
        assert_lock_error(&error, "SQLite operation deadline reached");
        let clean = ctx(&never, base + Duration::from_secs(20), &fixed, &wait);
        assert_eq!(
            scalar(db.query(&stmt("SELECT count(*) FROM t", vec![]), &clean)?),
            Ok(0.into())
        );
        drop(db);
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn open_lock_wait_is_injected_and_bounded_by_one_deadline()
    -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let setup = Connection::open(&file)?;
        drop(setup);
        let blocker = Connection::open(&file)?;
        blocker.execute_batch("BEGIN EXCLUSIVE")?;
        let held = RefCell::new(Some(blocker));
        let start = Instant::now();
        let clock = Cell::new(start);
        let durations = RefCell::new(Vec::new());
        let cancelled = || false;
        let now = || clock.get();
        let db = {
            let wait = |d: Duration| {
                durations.borrow_mut().push(d);
                if durations.borrow().len() == 1 {
                    clock.set(clock.get() + Duration::from_secs(4));
                } else if durations.borrow().len() == 2 {
                    held.borrow_mut().take();
                } else {
                    return Err(error("decision.cancelled", "unexpected extra wait"));
                }
                Ok(())
            };
            let context = ctx(&cancelled, start + Duration::from_secs(20), &now, &wait);
            Db::open(&file, &context)?
        };
        assert_eq!(
            durations.borrow().as_slice(),
            &[Duration::from_secs(5), Duration::from_secs(1)]
        );
        drop(db);
        drop(held.into_inner());
        fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn lock_expiry_and_cancellation_keep_sqlite_detail() -> Result<(), Box<dyn std::error::Error>> {
        for cancel in [false, true] {
            let file = path();
            let setup = Connection::open(&file)?;
            drop(setup);
            let blocker = Connection::open(&file)?;
            blocker.execute_batch("BEGIN EXCLUSIVE")?;
            let held = RefCell::new(Some(blocker));
            let start = Instant::now();
            let clock = Cell::new(start);
            let did_cancel = Cell::new(false);
            let cancelled = || did_cancel.get();
            let now = || clock.get();
            let failure = {
                let waits = Cell::new(0);
                let wait = |d: Duration| {
                    waits.set(waits.get() + 1);
                    if waits.get() > 1 {
                        return Err(error("decision.cancelled", "unexpected repeated wait"));
                    }
                    if cancel {
                        did_cancel.set(true);
                    } else {
                        clock.set(clock.get() + d);
                    }
                    let _ = &held;
                    Ok(())
                };
                let context = ctx(&cancelled, start + Duration::from_secs(20), &now, &wait);
                Db::open(&file, &context)
                    .err()
                    .ok_or("expected lock refusal")?
            };
            if cancel {
                assert_eq!(id(&failure), "decision.cancelled");
            } else {
                assert_lock_error(&failure, "database is locked");
            }
            drop(held.into_inner());
            fs::remove_file(file)?;
        }
        Ok(())
    }

    fn registration<'a>(
        owner: &'a str,
        version: &'a str,
        create: &'a [Statement],
    ) -> RegisterSchema<'a> {
        static BOOT: &[Statement] = &[];
        RegisterSchema {
            owner,
            version,
            bootstrap: BOOT,
            read_version_sql: "SELECT version FROM versions WHERE owner=?1",
            create,
            write_version_sql: "INSERT INTO versions(owner,version) VALUES(?1,?2)",
            upgrades: &[],
        }
    }
    #[test]
    fn schema_registration_is_atomic_and_version_checked() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let cancelled = || false;
        let wait = |_| Err(error("decision.cancelled", "unexpected contention"));
        let base = Instant::now();
        let now = || base;
        let context = ctx(&cancelled, base + Duration::from_secs(20), &now, &wait);
        let mut db = Db::open(&file, &context)?;
        db.execute(
            &stmt(
                "CREATE TABLE versions(owner TEXT PRIMARY KEY,version TEXT)",
                vec![],
            ),
            &context,
        )?;
        let noop = [stmt("CREATE TABLE must_not_exist(v)", vec![])];
        db.execute(
            &stmt("INSERT INTO versions VALUES('tool','1')", vec![]),
            &context,
        )?;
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
                    "SELECT count(*) FROM versions WHERE owner='new_tool'",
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
                    "SELECT version FROM versions WHERE owner=?1",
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
        let never = || false;
        let wait = |_| Err(error("decision.cancelled", "unexpected contention"));
        let base = Instant::now();
        let now = || base;
        let setup = ctx(&never, base + Duration::from_secs(20), &now, &wait);
        let mut db = Db::open(&file, &setup)?;
        let checks = Cell::new(0);
        let cancelled = || {
            let n = checks.get() + 1;
            checks.set(n);
            n >= 5
        };
        let context = ctx(&cancelled, base + Duration::from_secs(20), &now, &wait);
        let bootstrap = [stmt(
            "CREATE TABLE versions(owner TEXT PRIMARY KEY,version TEXT)",
            vec![],
        )];
        let ddl = [stmt("CREATE TABLE owner_data(v)", vec![])];
        let spec = RegisterSchema {
            owner: "tool",
            version: "1",
            bootstrap: &bootstrap,
            read_version_sql: "SELECT version FROM versions WHERE owner=?1",
            create: &ddl,
            write_version_sql: "INSERT INTO versions(owner,version) VALUES(?1,?2)",
            upgrades: &[],
        };
        let failure = db
            .register_schema(&spec, &context)
            .err()
            .ok_or("expected cancellation")?;
        assert_eq!(id(&failure), "decision.cancelled", "{}", message(&failure));
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name='versions'",
                    vec![]
                ),
                &setup
            )?),
            Ok(0.into())
        );
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name='owner_data'",
                    vec![]
                ),
                &setup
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
        let now = || start;
        let waits = Cell::new(0);
        let wait = |_| {
            waits.set(waits.get() + 1);
            Err(error("decision.cancelled", "unexpected wait"))
        };
        let ctx = ctx(&never, start + Duration::from_secs(10), &now, &wait);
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
        assert_eq!(waits.get(), 0);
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
    fn caller_wait_error_keeps_identity_and_lock_detail() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let setup = Connection::open(&file)?;
        setup.execute_batch("BEGIN EXCLUSIVE")?;
        let start = Instant::now();
        let never = || false;
        let now = || start;
        let wait = |_| Err(error("decision.cancelled", "caller stopped"));
        let ctx = ctx(&never, start + Duration::from_secs(10), &now, &wait);
        let err = Db::open(&file, &ctx).err().ok_or("expected lock")?;
        assert_eq!(id(&err), "decision.cancelled");
        assert_eq!(contract(&err).0, "cancelled");
        assert!(message(&err).contains("caller stopped"));
        assert!(message(&err).contains("locked"));
        Ok(())
    }
    #[test]
    fn execute_and_batch_retry_held_writer_and_expire_with_sqlite_detail()
    -> Result<(), Box<dyn std::error::Error>> {
        for batch in [false, true] {
            for expire in [false, true] {
                let file = path();
                let start = Instant::now();
                let clock = Cell::new(start);
                let never = || false;
                let now = || clock.get();
                let no_wait = |_| Err(error("decision.cancelled", "unexpected wait"));
                let setup = ctx(&never, start + Duration::from_secs(10), &now, &no_wait);
                let mut db = Db::open(&file, &setup)?;
                db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
                let blocker = Connection::open(&file)?;
                blocker.busy_timeout(Duration::ZERO)?;
                blocker.execute_batch("BEGIN IMMEDIATE")?;
                let held = RefCell::new(Some(blocker));
                let waits = Cell::new(0);
                let durations = RefCell::new(Vec::new());
                let wait = |d| {
                    waits.set(waits.get() + 1);
                    durations.borrow_mut().push(d);
                    if waits.get() > 2 {
                        return Err(error("decision.cancelled", "unexpected repeated wait"));
                    }
                    if waits.get() == 1 {
                        clock.set(clock.get() + Duration::from_secs(4));
                    } else if expire {
                        clock.set(clock.get() + d);
                    } else {
                        held.borrow_mut().take();
                    }
                    Ok(())
                };
                let context = ctx(&never, start + Duration::from_secs(10), &now, &wait);
                let result = if batch {
                    db.execute_batch(&[stmt("INSERT INTO t VALUES(1)", vec![])], &context)
                } else {
                    db.execute(&stmt("INSERT INTO t VALUES(1)", vec![]), &context)
                        .map(|_| ())
                };
                if expire {
                    let e = result.err().ok_or("expected expiry")?;
                    assert_lock_error(&e, "locked");
                } else {
                    result?;
                }
                assert_eq!(waits.get(), 2);
                assert_eq!(
                    &*durations.borrow(),
                    &[Duration::from_secs(5), Duration::from_secs(1)]
                );
            }
        }
        Ok(())
    }
    #[test]
    fn sqlite_automatic_rollback_preserves_original_error() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let now = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected wait"));
        let ctx = ctx(&never, start + Duration::from_secs(10), &now, &wait);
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
    fn query_and_in_transaction_lock_retry_use_controlled_wait()
    -> Result<(), Box<dyn std::error::Error>> {
        for query in [false, true] {
            for expire in [false, true] {
                let name = format!(
                    "file:sc-test-{}-{}?mode=memory&cache=shared",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                );
                let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
                    | rusqlite::OpenFlags::SQLITE_OPEN_CREATE
                    | rusqlite::OpenFlags::SQLITE_OPEN_URI
                    | rusqlite::OpenFlags::SQLITE_OPEN_SHARED_CACHE;
                let conn = Connection::open_with_flags(&name, flags)?;
                conn.busy_timeout(Duration::ZERO)?;
                conn.execute_batch(
                    "CREATE TABLE t(v); CREATE TABLE u(v); INSERT INTO t VALUES(1)",
                )?;
                let blocker = Connection::open_with_flags(&name, flags)?;
                blocker.busy_timeout(Duration::ZERO)?;
                if query {
                    blocker.execute_batch("BEGIN IMMEDIATE; UPDATE t SET v=2")?;
                } else {
                    blocker.execute_batch("BEGIN; SELECT * FROM t")?;
                }
                let held = RefCell::new(Some(blocker));
                let start = Instant::now();
                let clock = Cell::new(start);
                let never = || false;
                let now = || clock.get();
                let waits = Cell::new(0);
                let durations = RefCell::new(Vec::new());
                let wait = |d| {
                    waits.set(waits.get() + 1);
                    durations.borrow_mut().push(d);
                    if waits.get() > 2 {
                        return Err(error("decision.cancelled", "unexpected second wait"));
                    }
                    if waits.get() == 1 {
                        clock.set(clock.get() + Duration::from_secs(4));
                    } else if expire {
                        clock.set(clock.get() + d);
                    } else {
                        held.borrow_mut().take();
                    }
                    Ok(())
                };
                let ctx = ctx(&never, start + Duration::from_secs(10), &now, &wait);
                let mut db = Db { conn };
                let result = if query {
                    db.query(&stmt("SELECT v FROM t", vec![]), &ctx).map(|_| ())
                } else {
                    db.execute_batch(
                        &[
                            stmt("INSERT INTO u VALUES(3)", vec![]),
                            stmt("INSERT INTO t VALUES(3)", vec![]),
                        ],
                        &ctx,
                    )
                };
                if expire {
                    let e = result.err().ok_or("expected expiry")?;
                    assert_lock_error(&e, "locked");
                } else {
                    result?;
                }
                assert_eq!(waits.get(), 2);
                assert_eq!(
                    &*durations.borrow(),
                    &[Duration::from_secs(5), Duration::from_secs(1)]
                );
                assert!(db.conn.is_autocommit());
                if !query {
                    let count: i64 = db
                        .conn
                        .query_row("SELECT count(*) FROM u", [], |r| r.get(0))?;
                    assert_eq!(count, if expire { 0 } else { 1 });
                }
            }
        }
        Ok(())
    }
    #[test]
    fn expiry_after_schema_creation_rolls_back() -> Result<(), Box<dyn std::error::Error>> {
        let file = path();
        let start = Instant::now();
        let never = || false;
        let fixed = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected wait"));
        let setup = ctx(&never, start + Duration::from_secs(20), &fixed, &wait);
        let mut db = Db::open(&file, &setup)?;
        let reads = Cell::new(0);
        let now = || {
            let n = reads.get() + 1;
            reads.set(n);
            if n >= 6 {
                start + Duration::from_secs(20)
            } else {
                start
            }
        };
        let context = ctx(&never, start + Duration::from_secs(20), &now, &wait);
        let bootstrap = [stmt(
            "CREATE TABLE versions(owner TEXT PRIMARY KEY, version TEXT)",
            vec![],
        )];
        let create = [stmt("CREATE TABLE owner_data(v)", vec![])];
        let spec = RegisterSchema {
            owner: "tool",
            version: "1",
            bootstrap: &bootstrap,
            read_version_sql: "SELECT version FROM versions WHERE owner=?1",
            create: &create,
            write_version_sql: "INSERT INTO versions VALUES(?1,?2)",
            upgrades: &[],
        };
        let err = db
            .register_schema(&spec, &context)
            .err()
            .ok_or("expiry accepted")?;
        assert_lock_error(&err, "SQLite operation deadline reached");
        assert_eq!(
            scalar(db.query(
                &stmt(
                    "SELECT count(*) FROM sqlite_master WHERE name IN ('versions','owner_data')",
                    vec![]
                ),
                &setup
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
        let now = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected wait"));
        let context = ctx(&never, start + Duration::from_secs(10), &now, &wait);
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
        db.execute(
            &stmt(
                "CREATE TABLE versions(owner TEXT PRIMARY KEY,version TEXT)",
                vec![],
            ),
            &context,
        )?;
        db.execute(
            &stmt("INSERT INTO versions VALUES('tool','1')", vec![]),
            &context,
        )?;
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
        let cancelled_ctx = ctx(&cancelled, start + Duration::from_secs(10), &now, &wait);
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
        let now = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected wait"));
        let context = ctx(&never, start + Duration::from_secs(10), &now, &wait);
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
        let now = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected wait"));
        let ctx = ctx(&never, start + Duration::from_secs(10), &now, &wait);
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
        let now = || start;
        let wait = |_| Err(error("decision.cancelled", "unexpected wait"));
        let ctx = ctx(&never, start + Duration::from_secs(10), &now, &wait);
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
