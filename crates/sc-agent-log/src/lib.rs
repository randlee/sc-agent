#[cfg(feature = "python")]
pub mod python;

use sc_agent_types::{Error, Repository, Slug, after_failure, error, result};
use sc_observability::{Level, LoggerConfig, ServiceName, v2::Logger};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

macro_rules! event_envelope {
    ($logger:expr, $level:expr, $fields:expr $(, $action:expr)?) => {
        json!({"version":"v1", "timestamp":sc_observability::Timestamp::now_utc(),
               "service":$logger.service_name(), "identity":sc_observability::ProcessIdentity::default(),
               "target":"sc-agent", "level":$level, "fields":$fields $(, "action":$action)?})
    };
}

fn write_event(logger: &Logger, envelope: Value, invalid_id: &'static str) -> Result<(), Error> {
    let event = serde_json::from_value(envelope).map_err(|e| error(invalid_id, e))?;
    logger.log(event).map_err(|e| error("log.write", e))
}

pub fn log(logger: &Logger, action: &str, fields: Value) -> Result<(), Error> {
    let level = if action == "error" {
        Level::Error
    } else {
        Level::Info
    };
    let envelope = event_envelope!(logger, level, fields, action);
    write_event(logger, envelope, "log.invalid_event")
}

/// Write a wheel event, rejecting fields owned by the wheel.
///
/// # Errors
/// Returns an error for an invalid event or a logging failure.
pub fn log_event(logger: &Logger, supplied: Value) -> Result<(), Error> {
    let mut event = event_envelope!(logger, Level::Info, json!({}));
    let (Some(fields), Value::Object(supplied)) = (event.as_object_mut(), supplied) else {
        return Err(error("sc_agent.invalid_option", "event must be an object"));
    };
    for field in ["service", "identity", "version", "timestamp"] {
        if supplied.contains_key(field) {
            return Err(error(
                "log.write",
                format!("event field {field} is set by the wheel"),
            ));
        }
    }
    fields.extend(supplied);
    write_event(logger, event, "sc_agent.invalid_option")
}

/// Log a failed send as the one shared event: target "sc-agent", action "error", the error's fields flat.
pub fn log_failure(logger: &Logger, failure: &Error) -> Result<(), Error> {
    log(logger, "error", json!(failure))
}

/// The repository of the directory `root`, else of the working directory.
///
/// # Errors
/// `config.repo` if `root` is not a readable directory, or if no identity can be derived.
pub fn repository(root: Option<&Path>) -> Result<Repository, Error> {
    let cwd = match root {
        Some(path) => std::fs::read_dir(path)
            .and_then(|_| path.canonicalize())
            .map_err(|e| format!("{}: {e}", path.display())),
        None => std::env::current_dir().map_err(|e| e.to_string()),
    };
    repository_at(cwd.map_err(|e| error("config.repo", e))?)
}

fn repository_at(cwd: PathBuf) -> Result<Repository, Error> {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&cwd)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let git_root = git(&["rev-parse", "--show-toplevel"]);
    let origin = git_root
        .as_ref()
        .and_then(|_| git(&["remote", "get-url", "origin"]));
    let root = git_root.map(PathBuf::from).unwrap_or(cwd);
    let host = match origin {
        Some(_) => String::new(),
        None => hostname(std::process::Command::new("hostname").output())?,
    };
    let name = repository_identity(origin.as_deref(), &host, &root)?;
    Ok(Repository {
        root,
        identity: name,
    })
}
fn hostname(output: std::io::Result<std::process::Output>) -> Result<String, Error> {
    let output =
        output.map_err(|e| error("config.repo", format!("host name command failed: {e}")))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(error(
            "config.repo",
            format!("host name command failed with {}: {detail}", output.status),
        ));
    }
    let host = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!host.is_empty())
        .then_some(host)
        .ok_or_else(|| error("config.repo", "host name command returned an empty name"))
}
pub fn repository_identity(origin: Option<&str>, host: &str, root: &Path) -> Result<String, Error> {
    let remote = origin
        .map(|s| s.trim_end_matches('/').trim_end_matches(".git"))
        .map(|s| {
            s.split_once("://")
                .map_or_else(|| s.replacen(':', "/", 1), |(_, s)| s.to_owned())
        })
        .and_then(|s| {
            let (authority, path) = s.split_once('/')?;
            let authority = authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host);
            let host = match authority.split_once(':') {
                Some((host, port)) if port.parse::<u16>().is_ok() => host,
                Some(_) => return None,
                None => authority,
            };
            (!host.is_empty() && !path.contains('@')).then(|| format!("{host}/{path}"))
        });
    let name = match (origin, remote) {
        (_, Some(name)) => name,
        (Some(_), None) => return Err(error("config.repo", "invalid repository origin")),
        (None, None) => format!(
            "local/{host}/{}",
            root.file_name().unwrap_or_default().to_string_lossy()
        ),
    };
    if name
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(error("config.repo", "invalid repository identity"));
    }
    Ok(name)
}

/// Resolve the log directory from the caller's environment snapshot.
///
/// # Errors
/// Returns `config.home` when the snapshot specifies neither a log root nor a home.
pub fn log_root(
    name: &str,
    environment: &[(std::ffi::OsString, std::ffi::OsString)],
) -> Result<PathBuf, Error> {
    let variable = format!("{}_LOG_ROOT", name.to_uppercase().replace('-', "_"));
    let get = |variable: &str| {
        environment
            .iter()
            .find(|(name, value)| name == variable && !value.is_empty())
            .map(|(_, value)| PathBuf::from(value))
    };
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    get(&variable)
        .or_else(|| get(home).map(|home| home.join(".sc-agent")))
        .ok_or_else(|| error("config.home", "Home directory unavailable"))
}

pub fn default_logger(name: &Slug, root: &Path) -> Result<Logger, Error> {
    let mut config = LoggerConfig::default_for(
        ServiceName::new(name.as_str()).map_err(|e| error("config.logger", e))?,
        root.to_path_buf(),
    );
    config.enable_console_sink = false;
    Logger::new(config).map_err(|e| error("config.logger", e))
}

pub fn report(logger: &Logger, outcome: Result<Value, Error>) -> Value {
    let logged = match &outcome {
        Err(original) => log_failure(logger, original),
        Ok(_) => Ok(()),
    };
    after_failure(result(outcome), logged, "log.write")
}

/// Open a tool logger, run an operation, and return its final envelope.
pub fn respond(
    name: &str,
    log_root: impl FnOnce(&str) -> Result<PathBuf, Error>,
    run: impl FnOnce(&Logger) -> Result<Value, Error>,
) -> Value {
    match open_tool_logger(name, log_root) {
        Ok(logger) => respond_with_logger(&logger, true, run),
        Err(error) => result(Err(error)),
    }
}

/// Validate the tool name, resolve its log root, and open its default logger.
///
/// # Errors
/// Returns the name validation, log root resolution, or logger initialization error.
pub fn open_tool_logger(
    name: &str,
    log_root: impl FnOnce(&str) -> Result<PathBuf, Error>,
) -> Result<Logger, Error> {
    let name = Slug::new(name)?;
    default_logger(&name, &log_root(name.as_str())?)
}

fn respond_with_logger(
    logger: &Logger,
    owned: bool,
    run: impl FnOnce(&Logger) -> Result<Value, Error>,
) -> Value {
    finish(logger, owned, report(logger, run(logger)))
}

/// Flush the logger and shut it down when owned, preserving the result envelope.
pub fn finish(logger: &Logger, owned: bool, value: Value) -> Value {
    let value = after_failure(value, logger.flush(), "log.flush");
    if owned {
        after_failure(value, logger.shutdown(), "log.shutdown")
    } else {
        value
    }
}

/// Report and flush through an optional borrowed logger.
#[cfg(feature = "python")]
pub fn report_optional(logger: Option<&Logger>, outcome: Result<Value, Error>) -> Value {
    match logger {
        Some(logger) => finish(logger, false, report(logger, outcome)),
        None => result(outcome),
    }
}

#[cfg(test)]
mod tests {
    use sc_agent_types::result;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };
    type Test = Result<(), Box<dyn std::error::Error + Send + Sync>>;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> std::io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "sc-agent-log-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Ok(Self(path)),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            }
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn temporary_directory_is_removed_after_early_error() -> Test {
        fn fail_with_temp(_root: TempDir) -> Result<(), &'static str> {
            Err("controlled error")
        }
        let root = TempDir::new()?;
        let path = root.0.clone();
        let failed = fail_with_temp(root);
        assert!(failed.is_err());
        assert!(!path.exists());
        Ok(())
    }

    #[test]
    fn invalid_git_origin_is_an_error_not_a_local_identity() -> Test {
        for origin in ["not-a-url", "ssh://host:bad/repo", "https:///repo"] {
            let failure =
                super::repository_identity(Some(origin), "host", std::path::Path::new("work"))
                    .err()
                    .ok_or("invalid origin accepted")?;
            assert_eq!(result(Err(failure))["error"]["id"], "config.repo");
        }
        assert_eq!(
            super::repository_identity(None, "host", std::path::Path::new("work"))?,
            "local/host/work"
        );
        assert_eq!(
            super::repository_identity(
                Some("https://github.com/randlee/sc-agent.git"),
                "host",
                std::path::Path::new("work")
            )?,
            "github.com/randlee/sc-agent"
        );
        Ok(())
    }

    #[test]
    fn repository_accepts_git_repo_without_origin() -> Test {
        let dir = TempDir::new()?;
        let output = std::process::Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&dir.0)
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "git init failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }

        let repository = super::repository_at(dir.0.clone())?;
        assert_eq!(
            std::fs::canonicalize(&repository.root)?,
            std::fs::canonicalize(&dir.0)?
        );
        assert!(repository.identity.starts_with("local/"));
        assert!(
            repository
                .identity
                .ends_with(dir.0.file_name().unwrap().to_string_lossy().as_ref())
        );
        Ok(())
    }

    #[test]
    fn default_logger_rejects_an_invalid_name_before_touching_the_root() -> Test {
        let dir = TempDir::new()?;
        let root = dir.0.join("never-created");
        let failure = sc_agent_types::Slug::new("../bad")
            .and_then(|name| super::default_logger(&name, &root))
            .err()
            .ok_or("invalid logger name accepted")?;
        let value = result(Err(failure));
        assert_eq!(value["error"]["id"], "log.invalid_slug");
        assert!(!root.exists());
        Ok(())
    }

    fn failure(attempts: Option<u32>, session_id: Option<String>) -> sc_agent_types::Error {
        sc_agent_types::Error::Failure {
            id: "http.network",
            message: "refused".into(),
            action: "retry",
            category: sc_agent_types::Category::Network,
            attempts,
            session_id,
            causes: Box::default(),
        }
    }

    #[test]
    fn failure_event_fields_are_flat_with_optional_attempts_and_session() -> Test {
        let set = serde_json::json!(failure(Some(3), Some("S1".into())));
        assert_eq!(
            set,
            serde_json::json!({"id":"http.network","message":"refused","action":"retry","category":"network","attempts":3,"session_id":"S1"})
        );
        assert!(set.get("error").is_none());
        let unset = serde_json::json!(failure(None, None));
        assert!(unset.get("attempts").is_none() && unset.get("session_id").is_none());
        assert_eq!(unset["id"], "http.network");
        Ok(())
    }

    #[test]
    fn log_failure_writes_through_a_real_logger() -> Test {
        let root = TempDir::new()?;
        let logger =
            super::default_logger(&sc_agent_types::Slug::new("sc-agent-log-test")?, &root.0)?;
        super::log_failure(&logger, &failure(Some(3), Some("S1".into())))?;
        logger.flush()?;
        Ok(())
    }

    #[cfg(feature = "python")]
    #[test]
    fn python_response_uses_the_injected_logger_instance() -> Test {
        use super::python::{PyLogger, logger_for, respond};
        use pyo3::prelude::*;
        use std::sync::Arc;

        let root = TempDir::new()?;
        let logger = Arc::new(super::default_logger(
            &sc_agent_types::Slug::new("sc-agent-log-test")?,
            &root.0,
        )?);
        Python::initialize();
        Python::attach(|py| -> Test {
            let handle = Bound::new(py, PyLogger(Arc::clone(&logger)))?.into_any();
            let given = Some(&handle);
            assert!(Arc::ptr_eq(
                &logger,
                &logger_for(given, "unused", |_| Ok(root.0.clone()))?
            ));
            let value = respond(
                py,
                given,
                "unused",
                "sc_agent",
                |_| Ok(root.0.clone()),
                |actual| {
                    assert!(std::ptr::eq(actual, logger.as_ref()));
                    Ok(serde_json::Value::Null)
                },
            );
            assert!(value.bind(py).get_item("ok")?.extract::<bool>()?);
            Ok(())
        })?;
        logger.flush()?;
        Ok(())
    }

    #[test]
    fn hostname_command_failure_is_a_typed_config_error() -> Test {
        let failure = super::hostname(Err(std::io::Error::other("controlled hostname failure")))
            .err()
            .ok_or("hostname failure accepted")?;
        let value = result(Err(failure));
        assert_eq!(value["error"]["id"], "config.repo");
        assert!(
            value["error"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("controlled hostname failure"))
        );
        Ok(())
    }
}
