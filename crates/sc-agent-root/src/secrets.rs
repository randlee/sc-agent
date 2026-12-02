//! Key lookup and platform keyring adapter.

use sc_agent_types::{Cancel, Error, Target, error};
use std::{env::VarError, ffi::OsString, path::Path, sync::Arc, time::Duration};

const KEYRING_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub enum KeyringError {
    Read(String),
    Timeout,
    Cancelled,
}

impl From<String> for KeyringError {
    fn from(value: String) -> Self {
        Self::Read(value)
    }
}

pub type KeyringFn = dyn Fn(&str) -> Result<String, KeyringError> + Send + Sync;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum KeySource {
    Environment,
    DotEnv,
    Keyring,
}

fn dotenv_error(path: &Path, source: dotenvy::Error) -> Error {
    let message = match source {
        dotenvy::Error::LineParse(_, index) => {
            format!("{}: parse error at line index {index}", path.display())
        }
        dotenvy::Error::Io(source) => format!("{}: {source}", path.display()),
        dotenvy::Error::EnvVar(source) => format!("{}: {source}", path.display()),
        _ => format!("{}: invalid dotenv input", path.display()),
    };
    error("config.dotenv", message)
}

fn dotenv_value(variable: &str, root: &Path) -> Result<Option<String>, Error> {
    let path = root.join(".env");
    if !path.exists() {
        return Ok(None);
    }
    for entry in dotenvy::from_path_iter(&path).map_err(|e| dotenv_error(&path, e))? {
        let (name, value) = entry.map_err(|e| dotenv_error(&path, e))?;
        if name == variable {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

pub(crate) fn provider_target(
    endpoint: String,
    variable: Option<&str>,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &KeyringFn,
) -> Result<Target, Error> {
    match variable {
        Some(variable) => Target::from_keyed_preflight(endpoint, variable, || {
            key(variable, environment, root, keyring)
        }),
        None => Target::from_preflight(endpoint, || Ok(None)),
    }
}

fn lookup(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<(String, KeySource), Error> {
    let env =
        environment_value(environment, variable).map(|value| value.to_string_lossy().into_owned());
    let (value, source) = match env {
        Some(value) => (value, KeySource::Environment),
        None => match dotenv_value(variable, root)? {
            Some(value) => (value, KeySource::DotEnv),
            None => (
                keyring(variable).map_err(|failure| keyring_error(variable, failure))?,
                KeySource::Keyring,
            ),
        },
    };
    validated(variable, value).map(|value| (value, source))
}

/// Resolve a key from the injected environment, repository `.env`, then keyring.
pub fn key(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<String, Error> {
    lookup(variable, environment, root, keyring).map(|(value, _)| value)
}

/// Where a usable key for `variable` comes from; `None` when no source holds one.
pub fn key_source(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<Option<KeySource>, Error> {
    match lookup(variable, environment, root, keyring) {
        Ok((_, source)) => Ok(Some(source)),
        Err(Error::Failure {
            id: "secrets.key_missing",
            ..
        }) => Ok(None),
        Err(failure) => Err(failure),
    }
}

fn keyring_error(variable: &str, failure: KeyringError) -> Error {
    match failure {
        KeyringError::Read(detail) => error(
            "secrets.keyring_read",
            format!(
                "The platform keyring is unavailable for {variable} : {detail}. Set {variable} in the environment or repository .env."
            ),
        ),
        KeyringError::Timeout => error(
            "secrets.keyring_timeout",
            format!(
                "OS keychain did not answer for {variable}; it may be waiting for approval. Approve access or set {variable} in the environment or .env."
            ),
        ),
        KeyringError::Cancelled => error("decision.cancelled", "request cancelled"),
    }
}

fn validated(variable: &str, value: String) -> Result<String, Error> {
    if value.is_empty() {
        return Err(error(
            "secrets.key_missing",
            format!(
                "{variable} was not found in the environment, repository .env, or platform keyring."
            ),
        ));
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'))
    {
        return Err(error(
            "secrets.key_malformed",
            format!(
                "{variable} must contain only ASCII letters, digits, hyphen, period, underscore or tilde"
            ),
        ));
    }
    Ok(value)
}

fn keyring_wait_until(
    reader: impl FnOnce() -> Result<String, keyring::Error> + Send + 'static,
    timeout: Duration,
    cancel: &Cancel,
) -> Result<String, KeyringError> {
    cancel.check().map_err(|_| KeyringError::Cancelled)?;
    if timeout.is_zero() {
        return Err(KeyringError::Timeout);
    }
    let (sender, receiver) = crossbeam_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = sender.send(reader());
    });
    match cancel.recv_timeout(&receiver, timeout, "secrets.keyring_read") {
        Ok(Some(value)) => keyring_result(value),
        Ok(None) => Err(KeyringError::Timeout),
        Err(Error::Failure {
            id: "decision.cancelled",
            ..
        }) => Err(KeyringError::Cancelled),
        Err(Error::Failure { message, .. }) => Err(KeyringError::Read(message)),
    }
}

fn keyring_result(received: Result<String, keyring::Error>) -> Result<String, KeyringError> {
    match received {
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        other => other.map_err(|error| KeyringError::Read(error.to_string())),
    }
}

fn keyring_account(
    var: &dyn Fn(&str) -> Result<String, std::env::VarError>,
) -> Result<Option<String>, KeyringError> {
    match var("USER").or_else(|_| var("USERNAME")) {
        Ok(account) => Ok(Some(account)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(KeyringError::Read(e.to_string())),
    }
}

fn environment_value<'a>(
    environment: &'a [(OsString, OsString)],
    name: &str,
) -> Option<&'a OsString> {
    environment
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

/// The OS keyring read through the given environment.
#[must_use]
pub fn keyring(environment: Vec<(OsString, OsString)>, cancel: &Arc<Cancel>) -> Arc<KeyringFn> {
    let cancel = cancel.clone();
    Arc::new(move |variable| {
        let Some(account) = keyring_account(&|name| {
            environment_value(&environment, name)
                .ok_or(VarError::NotPresent)?
                .clone()
                .into_string()
                .map_err(VarError::NotUnicode)
        })?
        else {
            return Ok(String::new());
        };
        let variable = variable.to_owned();
        keyring_wait_until(
            move || keyring::Entry::new(&variable, &account).and_then(|entry| entry.get_password()),
            KEYRING_TIMEOUT,
            &cancel,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> std::io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "sc-agent-root-secrets-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Ok(Self(path)),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            }
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn environment(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect()
    }

    fn id(failure: &Error) -> &'static str {
        let Error::Failure { id, .. } = failure;
        id
    }

    fn no_key(_: &str) -> Result<String, KeyringError> {
        Ok(String::new())
    }

    #[test]
    fn lookup_follows_environment_dotenv_keyring_order() -> Result<(), Box<dyn std::error::Error>> {
        let root = TempRoot::new()?;
        let ring = |_: &str| Ok::<_, KeyringError>("from-ring".into());
        assert_eq!(key_source("SOME_KEY", &[], &root.0, &no_key)?, None);
        assert_eq!(
            key_source("SOME_KEY", &[], &root.0, &ring)?,
            Some(KeySource::Keyring)
        );

        fs::write(root.0.join(".env"), "SOME_KEY=from-file\n")?;
        assert_eq!(key("SOME_KEY", &[], &root.0, &ring)?, "from-file");
        assert_eq!(
            key_source("SOME_KEY", &[], &root.0, &ring)?,
            Some(KeySource::DotEnv)
        );

        let held_environment = environment(&[("SOME_KEY", "from-env")]);
        assert_eq!(
            key("SOME_KEY", &held_environment, &root.0, &ring)?,
            "from-env"
        );
        assert_eq!(
            key_source("SOME_KEY", &held_environment, &root.0, &ring)?,
            Some(KeySource::Environment)
        );

        let malformed = environment(&[("SOME_KEY", "has space")]);
        assert_eq!(
            id(&key("SOME_KEY", &malformed, &root.0, &ring).unwrap_err()),
            "secrets.key_malformed"
        );
        Ok(())
    }

    #[test]
    fn every_credential_source_enforces_the_unreserved_alphabet()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = TempRoot::new()?;
        let valid = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
        let held = environment(&[("KEY", valid)]);
        assert_eq!(key("KEY", &held, &root.0, &no_key)?, valid);
        assert_eq!(
            key_source("KEY", &held, &root.0, &no_key)?,
            Some(KeySource::Environment)
        );

        for invalid in [
            "a/b", "a+b", "a=", "a%b", "a\"b", "a\\b", "a b", "café", "x\x7f",
        ] {
            let held = environment(&[("KEY", invalid)]);
            assert_eq!(
                id(&key("KEY", &held, &root.0, &no_key).unwrap_err()),
                "secrets.key_malformed"
            );
            assert_eq!(
                id(&key_source("KEY", &held, &root.0, &no_key).unwrap_err()),
                "secrets.key_malformed"
            );
        }

        let ring = |_: &str| Ok("from/ring".into());
        assert_eq!(
            id(&key("KEY", &[], &root.0, &ring).unwrap_err()),
            "secrets.key_malformed"
        );
        fs::write(root.0.join(".env"), "KEY=from/file\n")?;
        assert_eq!(
            id(&key_source("KEY", &[], &root.0, &no_key).unwrap_err()),
            "secrets.key_malformed"
        );
        Ok(())
    }

    #[test]
    fn empty_values_do_not_fall_through_to_the_next_source()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = TempRoot::new()?;
        fs::write(root.0.join(".env"), "SOME_KEY=dotenv-secret\n")?;
        let calls = AtomicUsize::new(0);
        let ring = |_: &str| {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<_, KeyringError>("ring-secret".into())
        };
        let environment = environment(&[("SOME_KEY", "")]);
        assert_eq!(
            id(&key("SOME_KEY", &environment, &root.0, &ring).unwrap_err()),
            "secrets.key_missing"
        );
        fs::write(root.0.join(".env"), "SOME_KEY=\n")?;
        assert_eq!(
            id(&key("SOME_KEY", &[], &root.0, &ring).unwrap_err()),
            "secrets.key_missing"
        );
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[test]
    fn dotenv_parse_error_names_file_and_line_without_leaking_contents() -> std::io::Result<()> {
        let cases = [
            (
                "API_KEY=valid TRAILING_SECRET_MARKER\n",
                "TRAILING_SECRET_MARKER",
            ),
            ("PASTED_SECRET_MARKER\n", "PASTED_SECRET_MARKER"),
            (
                "API_KEY=\"unterminated SECRET_MARKER\nOTHER_API_KEY=SECOND_SECRET_MARKER\n",
                "SECRET_MARKER",
            ),
        ];
        for (contents, marker) in cases {
            let root = TempRoot::new()?;
            let path = root.0.join(".env");
            fs::write(&path, contents)?;
            let failure = key("TARGET_KEY", &[], &root.0, &|_| {
                Ok::<_, KeyringError>("fallback".into())
            })
            .unwrap_err();
            let message = failure.to_string();
            assert!(message.starts_with("config.dotenv:"), "{message}");
            assert!(message.contains(&path.display().to_string()), "{message}");
            assert!(message.contains("line index"), "{message}");
            assert!(!message.contains(marker), "secret marker leaked: {message}");
            assert!(
                !message.contains("SECOND_SECRET_MARKER"),
                "secret marker leaked: {message}"
            );
        }
        Ok(())
    }

    #[test]
    fn keyring_account_uses_the_injected_username() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            keyring_account(&|_| Err(std::env::VarError::NotPresent))
                .map_err(|error| format!("{error:?}"))?,
            None
        );
        let username = |name: &str| {
            if name == "USERNAME" {
                Ok("u".to_owned())
            } else {
                Err(std::env::VarError::NotPresent)
            }
        };
        assert_eq!(
            keyring_account(&username).map_err(|error| format!("{error:?}"))?,
            Some("u".to_owned())
        );
        assert!(keyring_account(&|_| Err(std::env::VarError::NotUnicode("x".into()))).is_err());
        Ok(())
    }

    #[test]
    fn cancellation_wakes_keyring_lookup_without_releasing_reader()
    -> Result<(), Box<dyn std::error::Error>> {
        let cancel = std::sync::Arc::new(Cancel::default());
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let (finished_tx, finished_rx) = std::sync::mpsc::channel();
        let worker_cancel = cancel.clone();
        let (result_tx, result_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = keyring_wait_until(
                move || {
                    let _ = started_tx.send(());
                    let _ = release_rx.recv();
                    let _ = finished_tx.send(());
                    Ok("released".into())
                },
                Duration::from_secs(60),
                &worker_cancel,
            );
            let _ = result_tx.send(result);
        });
        started_rx.recv_timeout(Duration::from_secs(10))?;
        cancel.cancel();
        assert!(matches!(
            result_rx.recv_timeout(Duration::from_secs(10))?,
            Err(KeyringError::Cancelled)
        ));
        assert!(matches!(
            finished_rx.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ));
        release_tx.send(())?;
        finished_rx.recv_timeout(Duration::from_secs(10))?;
        Ok(())
    }

    #[test]
    fn keyring_failure_ids_and_actions_are_preserved() {
        let timeout = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
            Err(KeyringError::Timeout)
        })
        .unwrap_err();
        assert_eq!(id(&timeout), "secrets.keyring_timeout");
        assert!(timeout.to_string().contains("Approve access"));

        let read = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
            Err(KeyringError::Read("access denied".into()))
        })
        .unwrap_err();
        assert_eq!(id(&read), "secrets.keyring_read");
        assert!(read.to_string().contains("access denied"));

        let cancelled = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
            Err(KeyringError::Cancelled)
        })
        .unwrap_err();
        assert_eq!(id(&cancelled), "decision.cancelled");
    }

    #[test]
    fn no_environment_dotenv_or_keyring_value_is_typed_as_missing() {
        let failure = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &no_key).unwrap_err();
        assert_eq!(id(&failure), "secrets.key_missing");
        assert!(failure.to_string().contains("TYPESAFE_API_KEY"));
        assert!(failure.to_string().contains("environment"));
        assert!(failure.to_string().contains(".env"));
        assert!(failure.to_string().contains("keyring"));
    }

    #[test]
    fn keyring_result_maps_no_entry_and_platform_errors() {
        assert!(matches!(
            keyring_result(Err(keyring::Error::NoEntry)),
            Ok(value) if value.is_empty()
        ));
        let failure = keyring_result(Err(keyring::Error::PlatformFailure(Box::new(
            std::io::Error::other("controlled refusal"),
        ))));
        assert!(
            matches!(failure, Err(KeyringError::Read(message)) if message.contains("controlled refusal"))
        );
    }

    #[test]
    fn zero_keyring_timeout_returns_without_spawning_reader() {
        let result = keyring_wait_until(
            || panic!("zero timeout must not spawn the reader"),
            Duration::ZERO,
            &Cancel::default(),
        );
        assert!(matches!(result, Err(KeyringError::Timeout)));
    }
}
