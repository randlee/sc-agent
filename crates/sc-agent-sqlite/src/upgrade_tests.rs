#![cfg(test)]
//! Ordered forward upgrades for tool owners (ADR-SAG-0023), on real temp-file databases.
use super::*;
use sc_agent_types::Cancel;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

type Test = Result<(), Box<dyn std::error::Error>>;
static NEXT: AtomicU64 = AtomicU64::new(0);

struct File(PathBuf);
impl File {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        Self(std::env::temp_dir().join(format!(
            "sc-agent-sqlite-upgrade-{}-{n}.sqlite3",
            std::process::id()
        )))
    }
}
impl Drop for File {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm"] {
            let mut name = self.0.clone().into_os_string();
            name.push(suffix);
            let _ = std::fs::remove_file(name);
        }
    }
}
fn sql(text: &str) -> Statement {
    Statement {
        sql: text.into(),
        params: vec![],
    }
}
fn with<T>(body: impl FnOnce(&Context<'_>) -> Result<T, Error>) -> Result<T, Error> {
    let cancel = Cancel::default();
    let cancelled = || cancel.is_cancelled();
    let wait = |d: Duration| cancel.wait(d);
    body(&Context {
        cancelled: &cancelled,
        deadline: Instant::now() + Duration::from_secs(60),
        interval: Duration::from_millis(10),
        now: &Instant::now,
        wait: &wait,
    })
}
fn register(
    file: &File,
    version: &str,
    create: &[Statement],
    upgrades: &[UpgradeStep<'_>],
) -> Result<(), Error> {
    let bootstrap = [sql(
        "CREATE TABLE IF NOT EXISTS schema_versions(owner TEXT NOT NULL PRIMARY KEY, schema_version TEXT NOT NULL)",
    )];
    with(|ctx| {
        Db::open(&file.0, ctx)?.register_schema(
            &RegisterSchema {
                owner: "tool",
                version,
                bootstrap: &bootstrap,
                read_version_sql: sc_agent_schema::READ_VERSION_SQL,
                create,
                write_version_sql: sc_agent_schema::WRITE_VERSION_SQL,
                upgrades,
            },
            ctx,
        )
    })
}
fn stored(file: &File) -> Result<String, Box<dyn std::error::Error>> {
    Ok(Connection::open(&file.0)?.query_row(
        "SELECT schema_version FROM schema_versions WHERE owner = 'tool'",
        [],
        |r| r.get(0),
    )?)
}
fn columns(file: &File) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let conn = Connection::open(&file.0)?;
    let mut q = conn.prepare("SELECT name FROM pragma_table_info('t') ORDER BY cid")?;
    Ok(q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
}

#[test]
fn complete_path_runs_every_step_in_order() -> Test {
    let file = File::new();
    register(&file, "1", &[sql("CREATE TABLE t(a)")], &[])?;
    let (one, two) = (
        [sql("ALTER TABLE t ADD COLUMN b")],
        [sql("ALTER TABLE t ADD COLUMN c")],
    );
    // Listed out of order: the chain is followed by version, not by position.
    let steps = [
        UpgradeStep {
            from_version: "2",
            to_version: "3",
            statements: &two,
        },
        UpgradeStep {
            from_version: "1",
            to_version: "2",
            statements: &one,
        },
    ];
    register(&file, "3", &[sql("CREATE TABLE t(never run)")], &steps)?;
    assert_eq!(stored(&file)?, "3");
    assert_eq!(columns(&file)?, ["a", "b", "c"]);
    // Registering again at the current version changes nothing.
    register(&file, "3", &[], &steps)?;
    assert_eq!(columns(&file)?, ["a", "b", "c"]);
    Ok(())
}

#[test]
fn new_store_registers_at_current_version_without_steps() -> Test {
    let file = File::new();
    let step = [sql("ALTER TABLE t ADD COLUMN never")];
    let steps = [UpgradeStep {
        from_version: "1",
        to_version: "2",
        statements: &step,
    }];
    register(&file, "2", &[sql("CREATE TABLE t(a)")], &steps)?;
    assert_eq!(stored(&file)?, "2");
    assert_eq!(columns(&file)?, ["a"]);
    Ok(())
}

#[test]
fn incomplete_path_changes_nothing_and_reports_mismatch() -> Test {
    let file = File::new();
    register(&file, "1", &[sql("CREATE TABLE t(a)")], &[])?;
    let one = [sql("ALTER TABLE t ADD COLUMN b")];
    // 1 -> 2 exists, 2 -> 3 does not: the first step must not run.
    let steps = [UpgradeStep {
        from_version: "1",
        to_version: "2",
        statements: &one,
    }];
    let failure = register(&file, "3", &[], &steps)
        .err()
        .ok_or("expected a mismatch")?;
    let Error::Failure { id, message, .. } = failure;
    assert_eq!(id, "log.sqlite_schema");
    assert!(message.contains("does not match"), "{message}");
    assert_eq!(stored(&file)?, "1");
    assert_eq!(columns(&file)?, ["a"]);
    Ok(())
}

#[test]
fn core_style_registration_without_steps_rejects_a_mismatch() -> Test {
    let file = File::new();
    register(&file, "1", &[sql("CREATE TABLE t(a)")], &[])?;
    assert!(register(&file, "2", &[], &[]).is_err());
    assert_eq!(stored(&file)?, "1");
    Ok(())
}

#[test]
fn each_step_commits_atomically_with_its_version_update() -> Test {
    let file = File::new();
    register(&file, "1", &[sql("CREATE TABLE t(a)")], &[])?;
    let one = [sql("ALTER TABLE t ADD COLUMN b")];
    // Step 2 changes the table, then fails: none of it may remain.
    let two = [
        sql("ALTER TABLE t ADD COLUMN c"),
        sql("INSERT INTO missing VALUES(1)"),
    ];
    let steps = [
        UpgradeStep {
            from_version: "1",
            to_version: "2",
            statements: &one,
        },
        UpgradeStep {
            from_version: "2",
            to_version: "3",
            statements: &two,
        },
    ];
    assert!(register(&file, "3", &[], &steps).is_err());
    assert_eq!(stored(&file)?, "2");
    assert_eq!(columns(&file)?, ["a", "b"]);
    Ok(())
}

#[test]
fn a_cycle_in_the_steps_is_not_a_path() -> Test {
    let file = File::new();
    register(&file, "1", &[sql("CREATE TABLE t(a)")], &[])?;
    let none: [Statement; 0] = [];
    let steps = [
        UpgradeStep {
            from_version: "1",
            to_version: "2",
            statements: &none,
        },
        UpgradeStep {
            from_version: "2",
            to_version: "1",
            statements: &none,
        },
    ];
    assert!(register(&file, "3", &[], &steps).is_err());
    assert_eq!(stored(&file)?, "1");
    Ok(())
}
