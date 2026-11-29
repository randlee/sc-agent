use rusqlite::{
    Connection, ErrorCode,
    types::{Value as SqlValue, ValueRef},
};
use sc_agent_types::{Error, error};
use serde_json::{Number, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const SQLITE_LOCK_WAIT_LIMIT: Duration = Duration::from_secs(5);

pub struct Statement {
    pub sql: String,
    pub params: Vec<Value>,
}
pub struct Context<'a> {
    pub cancelled: &'a dyn Fn() -> bool,
    pub deadline: Instant,
    pub interval: Duration,
    pub now: &'a dyn Fn() -> Instant,
    pub wait: &'a dyn Fn(Duration) -> Result<(), Error>,
}
pub struct RegisterSchema<'a> {
    pub owner: &'a str,
    pub version: &'a str,
    pub bootstrap: &'a [Statement],
    pub read_version_sql: &'a str,
    pub create: &'a [Statement],
    pub write_version_sql: &'a str,
}
pub struct Db {
    conn: Connection,
}

fn fail(id: &'static str, text: impl ToString) -> Error {
    error(id, text)
}
fn lock_error(text: impl ToString) -> Error {
    fail(
        "log.sqlite_lock",
        format!("{}; lock wait expired", text.to_string()),
    )
}
fn deadline(ctx: &Context<'_>) -> Instant {
    (ctx.now)()
        .checked_add(SQLITE_LOCK_WAIT_LIMIT)
        .unwrap_or(ctx.deadline)
        .min(ctx.deadline)
}
fn check(ctx: &Context<'_>, end: Instant) -> Result<(), Error> {
    if (ctx.cancelled)() {
        return Err(fail("decision.cancelled", "database operation cancelled"));
    }
    if (ctx.now)() >= end {
        return Err(lock_error("SQLite operation deadline reached"));
    }
    Ok(())
}
fn locked(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(x, _) if matches!(x.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked))
}
fn wait(ctx: &Context<'_>, end: Instant, last: &rusqlite::Error) -> Result<(), Error> {
    check(ctx, end)?;
    let left = end.saturating_duration_since((ctx.now)()).min(ctx.interval);
    (ctx.wait)(left).map_err(|e| {
        fail(
            "log.sqlite_lock",
            format!("{}; waiting for SQLite lock failed", e),
        )
    })?;
    if (ctx.cancelled)() {
        return Err(fail("decision.cancelled", "database operation cancelled"));
    }
    if (ctx.now)() >= end {
        return Err(lock_error(last));
    }
    Ok(())
}
fn sqlite(e: rusqlite::Error) -> Error {
    fail("log.sqlite", e)
}
fn bind(v: &Value) -> Result<SqlValue, Error> {
    match v {
        Value::Null => Ok(SqlValue::Null),
        Value::Bool(b) => Ok(SqlValue::Integer(i64::from(*b))),
        Value::Number(n) if n.is_i64() => n
            .as_i64()
            .map(SqlValue::Integer)
            .ok_or_else(|| fail("log.sqlite_value", "invalid SQLite integer")),
        Value::Number(n) if n.is_u64() => Err(fail(
            "log.sqlite_value",
            format!("integer is outside SQLite's signed range: {n}"),
        )),
        Value::Number(n) => n
            .as_f64()
            .filter(|f| f.is_finite())
            .map(SqlValue::Real)
            .ok_or_else(|| {
                fail(
                    "log.sqlite_value",
                    format!("unsupported SQLite number: {n}"),
                )
            }),
        Value::String(s) => Ok(SqlValue::Text(s.clone())),
        _ => Err(fail(
            "log.sqlite_value",
            "SQLite parameters must be scalar values",
        )),
    }
}
fn params(s: &Statement) -> Result<Vec<SqlValue>, Error> {
    s.params.iter().map(bind).collect()
}
fn value(v: ValueRef<'_>) -> Result<Value, Error> {
    match v {
        ValueRef::Null => Ok(Value::Null),
        ValueRef::Integer(i) => Ok(Value::Number(i.into())),
        ValueRef::Real(f) if f.is_finite() => Number::from_f64(f)
            .map(Value::Number)
            .ok_or_else(|| fail("log.sqlite_value", "non-finite SQLite result")),
        ValueRef::Real(_) => Err(fail("log.sqlite_value", "non-finite SQLite result")),
        ValueRef::Text(t) => String::from_utf8(t.to_vec())
            .map(Value::String)
            .map_err(|e| fail("log.sqlite_value", e)),
        ValueRef::Blob(_) => Err(fail(
            "log.sqlite_value",
            "SQLite blob results are unsupported",
        )),
    }
}
fn is_lock(e: &Error) -> bool {
    matches!(e, Error::Failure { id: "log.sqlite", message, .. } if message.contains("database is locked") || message.contains("database is busy"))
}
fn run(conn: &Connection, s: &Statement, ctx: &Context<'_>, end: Instant) -> Result<usize, Error> {
    check(ctx, end)?;
    conn.execute(&s.sql, rusqlite::params_from_iter(params(s)?))
        .map_err(sqlite)
}
impl Db {
    pub fn open(path: &Path, ctx: &Context<'_>) -> Result<Self, Error> {
        let end = deadline(ctx);
        check(ctx, end)?;
        let conn = Connection::open(path).map_err(|e| fail("log.sqlite_open", e))?;
        conn.busy_timeout(Duration::ZERO)
            .map_err(|e| fail("log.sqlite_open", e))?;
        let db = Self { conn };
        loop {
            check(ctx, end)?;
            let result = (|| {
                db.conn.pragma_update(None, "foreign_keys", "ON")?;
                let fk: i64 = db.conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
                if fk != 1 {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                let mode: String = db
                    .conn
                    .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
                if !mode.eq_ignore_ascii_case("wal") {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                Ok(())
            })();
            match result {
                Ok(()) => return Ok(db),
                Err(e) if locked(&e) => wait(ctx, end, &e)?,
                Err(e) => return Err(fail("log.sqlite_open", e)),
            }
        }
    }
    pub fn execute(&mut self, stmt: &Statement, ctx: &Context<'_>) -> Result<usize, Error> {
        let end = deadline(ctx);
        loop {
            match run(&self.conn, stmt, ctx, end) {
                Ok(n) => return Ok(n),
                Err(e) if is_lock(&e) => {
                    let detail = rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(ErrorCode::DatabaseLocked as i32),
                        Some(e.to_string()),
                    );
                    wait(ctx, end, &detail)?;
                }
                Err(e) => return Err(e),
            }
        }
    }
    pub fn query(&mut self, stmt: &Statement, ctx: &Context<'_>) -> Result<Vec<Vec<Value>>, Error> {
        let vals = params(stmt)?;
        let end = deadline(ctx);
        loop {
            check(ctx, end)?;
            let result = (|| -> Result<Vec<Vec<Value>>, Error> {
                let mut q = self.conn.prepare(&stmt.sql).map_err(sqlite)?;
                let n = q.column_count();
                let mut rows = q
                    .query(rusqlite::params_from_iter(vals.clone()))
                    .map_err(sqlite)?;
                let mut out = Vec::new();
                while let Some(row) = rows.next().map_err(sqlite)? {
                    check(ctx, end)?;
                    let mut cells = Vec::new();
                    for i in 0..n {
                        cells.push(value(row.get_ref(i).map_err(sqlite)?)?);
                    }
                    out.push(cells);
                }
                Ok(out)
            })();
            match result {
                Ok(v) => return Ok(v),
                Err(e) if is_lock(&e) => {
                    let detail = rusqlite::Error::SqliteFailure(
                        rusqlite::ffi::Error::new(ErrorCode::DatabaseLocked as i32),
                        Some(e.to_string()),
                    );
                    wait(ctx, end, &detail)?;
                }
                Err(e) => return Err(e),
            }
        }
    }
    pub fn execute_batch(&mut self, stmts: &[Statement], ctx: &Context<'_>) -> Result<(), Error> {
        self.atomic(ctx, |c, ctx, end| {
            for s in stmts {
                run(c, s, ctx, end)?;
            }
            Ok(())
        })
    }
    pub fn register_schema(
        &mut self,
        spec: &RegisterSchema<'_>,
        ctx: &Context<'_>,
    ) -> Result<(), Error> {
        self.atomic(ctx, |c, ctx, end| {
            for s in spec.bootstrap {
                run(c, s, ctx, end)?;
            }
            check(ctx, end)?;
            let mut q = c.prepare(spec.read_version_sql).map_err(sqlite)?;
            let mut rows = q.query([spec.owner]).map_err(sqlite)?;
            let first = rows.next().map_err(sqlite)?;
            let version = if let Some(r) = first {
                let v: String = r.get(0).map_err(|e| fail("log.sqlite_schema", e))?;
                if rows.next().map_err(sqlite)?.is_some() {
                    return Err(fail("log.sqlite_schema", "multiple schema version rows"));
                }
                Some(v)
            } else {
                None
            };
            if let Some(v) = version {
                if v != spec.version {
                    return Err(fail(
                        "log.sqlite_schema",
                        format!("schema version {v} does not match {}", spec.version),
                    ));
                }
                return Ok(());
            }
            for s in spec.create {
                run(c, s, ctx, end)?;
            }
            check(ctx, end)?;
            if c.execute(spec.write_version_sql, [spec.owner, spec.version])
                .map_err(sqlite)?
                != 1
            {
                return Err(fail(
                    "log.sqlite_schema",
                    "schema version registration did not insert one row",
                ));
            }
            Ok(())
        })
    }
    fn atomic(
        &mut self,
        ctx: &Context<'_>,
        mut body: impl FnMut(&Connection, &Context<'_>, Instant) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let end = deadline(ctx);
        loop {
            check(ctx, end)?;
            match self.conn.execute_batch("BEGIN IMMEDIATE") {
                Ok(()) => {}
                Err(e) if locked(&e) => {
                    wait(ctx, end, &e)?;
                    continue;
                }
                Err(e) => return Err(sqlite(e)),
            }
            let result = body(&self.conn, ctx, end).and_then(|()| {
                check(ctx, end)?;
                self.conn.execute_batch("COMMIT").map_err(sqlite)
            });
            match result {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let retry = is_lock(&e);
                    self.conn
                        .execute_batch("ROLLBACK")
                        .map_err(|r| fail("log.sqlite", format!("{e}; rollback failed: {r}")))?;
                    if retry {
                        let detail = rusqlite::Error::SqliteFailure(
                            rusqlite::ffi::Error::new(ErrorCode::DatabaseLocked as i32),
                            Some(e.to_string()),
                        );
                        wait(ctx, end, &detail)?;
                        continue;
                    }
                    return Err(e);
                }
            }
        }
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
    fn path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "sc-agent-sqlite-{}-{}.db",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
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
            } => (category, action),
        }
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
        let wait = |_| Ok(());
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
        assert_eq!(
            db.query(&stmt("SELECT x'01'", vec![]), &context)
                .map_err(|e| id(&e)),
            Err("log.sqlite_value")
        );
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
            ("log", "Fix the named input or provider response.")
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
        let wait = |_| Ok(());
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
            n >= 5
        };
        let wait = |_| Ok(());
        let base = Instant::now();
        let now = || base;
        let context = ctx(&cancelled, base + Duration::from_secs(20), &now, &wait);
        let mut db = Db::open(&file, &context)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &context)?;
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
        let wait = |_| Ok(());
        let base = Instant::now();
        let fixed = || base;
        let setup = ctx(&never, base + Duration::from_secs(20), &fixed, &wait);
        let mut db = Db::open(&file, &setup)?;
        db.execute(&stmt("CREATE TABLE t(v)", vec![]), &setup)?;
        let reads = Cell::new(0);
        let now = || {
            let n = reads.get() + 1;
            reads.set(n);
            if n >= 4 {
                base + Duration::from_secs(20)
            } else {
                base
            }
        };
        let expiring = ctx(&never, base + Duration::from_secs(20), &now, &wait);
        let result = db.execute_batch(&[stmt("INSERT INTO t VALUES(1)", vec![])], &expiring);
        assert_eq!(result.err().as_ref().map(id), Some("log.sqlite_lock"));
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
                } else {
                    held.borrow_mut().take();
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
                let wait = |d: Duration| {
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
            assert_eq!(
                id(&failure),
                if cancel {
                    "decision.cancelled"
                } else {
                    "log.sqlite_lock"
                }
            );
            if !cancel {
                assert!(message(&failure).contains("database is locked"));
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
        }
    }
    #[test]
    fn schema_registration_is_atomic_and_version_checked() -> Result<(), Box<dyn std::error::Error>>
    {
        let file = path();
        let cancelled = || false;
        let wait = |_| Ok(());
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
        let wait = |_| Ok(());
        let base = Instant::now();
        let now = || base;
        let setup = ctx(&never, base + Duration::from_secs(20), &now, &wait);
        let mut db = Db::open(&file, &setup)?;
        let checks = Cell::new(0);
        let cancelled = || {
            let n = checks.get() + 1;
            checks.set(n);
            n >= 4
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
}
