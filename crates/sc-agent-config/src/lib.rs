mod constants;

use constants::{
    DEFAULT_MAX_SENDS, DEFAULT_REQUEST_TIMEOUT_SECS, KEYRING_TIMEOUT, OPEN_PROVIDERS, SEED_MODELS,
    SEED_PROVIDERS,
};
use sc_agent_types::{BackoffSettings, Cancel, Error, Repository, ResponseRules, Wire, error};
use sc_config::{
    AppName, ConfigError, FileSource, Resolved, Slot, Source, SourceKind, StandardContext,
    StandardLayers, ValueSource,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned, de::Error as DeError};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    num::{NonZeroU32, NonZeroUsize},
    path::{Path, PathBuf},
    time::Duration,
};

fn seed_providers() -> Vec<ProviderEntry> {
    SEED_PROVIDERS
        .iter()
        .map(|(name, base_url, wire, key)| ProviderEntry {
            name: (*name).to_owned(),
            base_url: (*base_url).to_owned(),
            wire: *wire,
            key: (!key.is_empty()).then(|| (*key).to_owned()),
            timeout_secs: DEFAULT_REQUEST_TIMEOUT_SECS,
            retry: no_retry(),
        })
        .collect()
}

/// Seed model rows in provider table order.
#[must_use]
pub fn seed_models() -> Vec<ModelEntry> {
    SEED_MODELS
        .iter()
        .map(|(provider, short, id, released)| ModelEntry {
            provider: (*provider).to_owned(),
            id: (*id).to_owned(),
            short: (*short).to_owned(),
            released: (*released).to_owned(),
            timeout_secs: None,
            retry: None,
        })
        .collect()
}

/// Retry values a provider or model row may set; unset fields fall back to the next layer.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RetrySettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_sends: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backoff: Option<BackoffSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<ResponseRules>,
}
pub(crate) fn no_retry() -> RetrySettings {
    RetrySettings {
        max_sends: None,
        backoff: None,
        rules: None,
    }
}
fn validate_retry(retry: &RetrySettings) -> Result<(), &'static str> {
    if retry
        .backoff
        .is_some_and(|backoff| !backoff.factor.is_finite() || backoff.factor < 1.0)
    {
        return Err("backoff.factor must be finite and at least 1");
    }
    Ok(())
}
/// A configured provider; `key` is the credential variable name, never a key value.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProviderEntry {
    #[serde(default)]
    pub name: String,
    pub base_url: String,
    pub wire: Wire,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub timeout_secs: f64,
    #[serde(default = "no_retry")]
    pub retry: RetrySettings,
}
/// A configured model: the provider it belongs to and the id sent on the wire.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ModelEntry {
    #[serde(skip)]
    pub short: String,
    pub provider: String,
    pub id: String,
    #[serde(deserialize_with = "deserialize_model_release")]
    pub released: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<RetrySettings>,
}

fn deserialize_model_release<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    let date = String::deserialize(deserializer)?;
    serde_json::from_value::<sc_observability::Timestamp>(json!(format!("{date}T00:00:00Z")))
        .map_err(|e| DeError::custom(format!("released must be a YYYY-MM-DD date: {e}")))?;
    Ok(date)
}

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

/// The one resolution order: environment, then repository `.env`, then the platform keyring.
fn lookup(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<(String, KeySource), Error> {
    let env = environment
        .iter()
        .find(|(name, _)| name == variable)
        .map(|(_, v)| v.to_string_lossy().into_owned());
    if let Some(value) = env {
        return Ok((value, KeySource::Environment));
    }
    if let Some(value) = dotenv_value(variable, root)? {
        return Ok((value, KeySource::DotEnv));
    }
    keyring(variable)
        .map(|value| (value, KeySource::Keyring))
        .map_err(|e| match e {
            KeyringError::Read(detail) => error(
                "secrets.keyring_read",
                format!("The platform keyring is unavailable for {variable} : {detail}. Set {variable} in the environment or repository .env."),
            ),
            KeyringError::Timeout => error("secrets.keyring_timeout", format!("OS keychain did not answer for {variable}; it may be waiting for approval. Approve access or set {variable} in the environment or .env.")),
            KeyringError::Cancelled => error("decision.cancelled", "request cancelled"),
        })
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
    if !value.is_ascii() || value.bytes().any(|b| b <= 32 || b == 127) {
        return Err(error(
            "secrets.key_malformed",
            format!("{variable} contains whitespace, controls or non-ASCII characters"),
        ));
    }
    Ok(value)
}

pub fn key(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<String, Error> {
    let (value, _) = lookup(variable, environment, root, keyring)?;
    validated(variable, value)
}

/// Where a usable key for `variable` comes from; `None` when no source holds one.
pub fn key_source(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<Option<KeySource>, Error> {
    let (value, source) = lookup(variable, environment, root, keyring)?;
    match validated(variable, value) {
        Ok(_) => Ok(Some(source)),
        Err(failure) => {
            let Error::Failure { id, .. } = &failure;
            if *id == "secrets.key_missing" {
                Ok(None)
            } else {
                Err(failure)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum KeySource {
    Environment,
    DotEnv,
    Keyring,
}
#[cfg(test)]
mod dotenv_error_tests {
    use super::{KeyringError, key};
    use std::{
        ffi::OsString,
        fs, io,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "sc-agent-config-dotenv-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Ok(Self(path)),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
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

    #[test]
    fn dotenv_parse_errors_include_path_and_index_but_not_line_contents() -> io::Result<()> {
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

            let result = key(
                "TARGET_API_KEY",
                &[] as &[(OsString, OsString)],
                &root.0,
                &|_| Ok::<String, KeyringError>("fallback".into()),
            );
            let error = result.expect_err("malformed .env must return a parse error");
            let message = error.to_string();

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
}

pub const TYPESAFE: &str = "typesafe";

type Models = Vec<ModelEntry>;
type ModelEntries = BTreeMap<String, ModelEntry>;

fn model_entries<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Models, D::Error> {
    Ok(ModelEntries::deserialize(deserializer)?
        .into_iter()
        .map(|(alias, mut row)| {
            row.short = alias;
            row
        })
        .collect())
}
fn serialize_model_entries<S: serde::Serializer>(
    rows: &Models,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(rows.iter().map(|row| (&row.short, row)))
}

type Providers = BTreeMap<String, ProviderEntry>;
type Prompts = BTreeMap<String, String>;
/// A setting's accepted key, default and Rust type, declared together.
#[derive(Clone)]
pub struct Setting {
    key: String,
    default: Option<Value>,
    validate: fn(&Value) -> Result<(), serde_json::Error>,
}
impl Setting {
    pub fn new<T: DeserializeOwned>(key: impl Into<String>, default: Option<Value>) -> Self {
        Self {
            key: key.into(),
            default,
            validate: |v| T::deserialize(v).map(drop),
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Settings {
    project: Option<String>,
    pub workers: NonZeroUsize,
    pub model: String,
    pub timeout_secs: f64,
    pub cache: bool,
    pub max_sends: NonZeroU32,
    #[serde(
        deserialize_with = "model_entries",
        serialize_with = "serialize_model_entries"
    )]
    pub models: Models,
    pub decidr: Prompts,
    #[serde(rename = "providers")]
    configured_providers: Providers,
    #[serde(skip)]
    pub providers: Vec<ProviderEntry>,
    #[serde(skip)]
    tool: String,
}
fn prefix(tool: &str) -> String {
    format!("{}_", tool.to_uppercase().replace('-', "_"))
}
fn layers(tool: &str) -> String {
    format!(
        "local {tool}.local.json, local {tool}.json, local sc-agent.json, global {tool}.local.json, global {tool}.json, or global sc-agent.json"
    )
}
fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |value, key| value.get(key))
}
impl Settings {
    pub fn project_required(&self) -> Result<&str, Error> {
        self.project
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                let files = layers(&self.tool);
                error(
                    "config.missing_project",
                    format!("Set project/phase through --project, SC_PROJECT, {files}"),
                )
            })
    }
}
pub struct Configuration {
    pub config: Settings,
    pub rows: Vec<Value>,
    pub files: Vec<Value>,
}
fn config_error(failure: ConfigError) -> Error {
    error("config.invalid", failure)
}
fn has_environment_source(resolved: &Resolved, path: &str) -> bool {
    let path = path.split('.').collect::<Vec<_>>();
    resolved.rows().iter().any(|row| {
        row.source.kind == SourceKind::Env
            && row.path.len() >= path.len()
            && row
                .path
                .iter()
                .zip(&path)
                .all(|(segment, expected)| segment == expected)
    })
}
fn invalid_setting(resolved: &Resolved, path: &str, failure: impl ToString) -> Error {
    let rows = resolved
        .rows()
        .into_iter()
        .filter(|row| {
            let key = row.path.join(".");
            key == path || key.starts_with(&format!("{path}."))
        })
        .collect::<Vec<_>>();
    let sources = rows
        .into_iter()
        .map(|row| row.source.name)
        .collect::<Vec<_>>()
        .join(", ");
    error(
        "config.invalid",
        format!("{path} from {sources}: {}", failure.to_string()),
    )
}

pub fn config(
    tool: &str,
    local: Option<&Path>,
    global: Option<&Path>,
    environment: &[(OsString, OsString)],
    project: Option<&str>,
    extra: &[Setting],
) -> Result<Configuration, Error> {
    config_with_flags(
        tool,
        local,
        global,
        environment,
        project_flags(project),
        extra,
    )
}

#[must_use]
pub fn project_flags(project: Option<&str>) -> serde_json::Map<String, Value> {
    project
        .into_iter()
        .map(|project| ("project".into(), json!(project)))
        .collect()
}

fn config_with_flags(
    tool: &str,
    local: Option<&Path>,
    global: Option<&Path>,
    environment: &[(OsString, OsString)],
    flags: serde_json::Map<String, Value>,
    extra: &[Setting],
) -> Result<Configuration, Error> {
    let mut schema = vec![
        Setting::new::<Option<String>>("project", Some(Value::Null)),
        Setting::new::<NonZeroUsize>("workers", Some(json!(8))),
        Setting::new::<ModelEntries>("models", Some(json!({}))),
        Setting::new::<Providers>("providers", Some(json!({}))),
        Setting::new::<NonZeroU32>("max_sends", Some(json!(DEFAULT_MAX_SENDS))),
        Setting::new::<Prompts>("decidr", Some(json!({}))),
        Setting::new::<String>("model", Some(json!("jev"))),
        Setting::new::<f64>("timeout_secs", Some(json!(120))),
        Setting::new::<bool>("cache", Some(json!(true))),
    ];
    schema.extend_from_slice(extra);
    let env_prefix = prefix(tool);
    let variables = environment
        .iter()
        .filter(|(name, _)| {
            let key = name
                .to_str()
                .and_then(|name| name.strip_prefix(env_prefix.as_str()))
                .and_then(|key| key.split("__").next())
                .unwrap_or("")
                .to_ascii_lowercase();
            !matches!(key.as_str(), "log_root" | "models")
        })
        .cloned()
        .collect();
    let family = AppName::new("sc-agent").map_err(config_error)?;
    let product = AppName::new(tool).map_err(config_error)?;
    let context = StandardContext::new(family, vec![product.clone()], variables);
    let context = match global {
        Some(directory) => context.with_home(directory),
        None => context,
    };
    // The file report includes absent layers, which sc-config's provenance omits.
    let variable = |variable: &str| {
        environment
            .iter()
            .find(|(name, value)| name == variable && !value.is_empty())
            .map(|(_, value)| PathBuf::from(value))
    };
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let global = global
        .map(Path::to_path_buf)
        .or_else(|| variable("SC_AGENT_HOME"))
        .or_else(|| variable(home).map(|path| path.join(".sc-agent")))
        .ok_or_else(|| error("config.home", "Home directory unavailable"))?;
    let accepted = || schema.iter().map(|d| d.key.split('.').collect::<Vec<_>>());
    let file = |path| FileSource::new(path).optional().accepts(accepted());
    let paths = |folder: &Path| {
        [
            folder.join("sc-agent.json"),
            folder.join(format!("{tool}.json")),
            folder.join(format!("{tool}.local.json")),
        ]
    };
    // Only the tool has a .local.json override in the global folder.
    let mut files = Vec::from(paths(&global));
    let mut layers = StandardLayers::new(context)
        .user()
        .accepts(&product, accepted())
        .insert(Slot::System, file(global.join("sc-agent.json")));
    for Setting { key, default, .. } in &schema {
        if let Some(value) = default {
            let keys = key.rsplit('.');
            let value = keys.fold(value.clone(), |value, key| json!({key:value}));
            layers = layers.insert(
                Slot::Defaults,
                ValueSource::new(Source::default("default"), value),
            );
        }
    }
    if let Some(folder) = local {
        for path in paths(folder) {
            layers = layers.insert(Slot::User, file(path.clone()));
            files.push(path);
        }
    }
    let resolved = layers
        .env([env_prefix])
        .alias("SC_PROJECT", ["project"])
        .flags(Value::Object(flags))
        .resolve()
        .map_err(config_error)?;
    for declaration in &schema {
        let path = &declaration.key;
        if let Some(value) = at(&resolved.value, path) {
            (declaration.validate)(value).map_err(|e| {
                let detail = if has_environment_source(&resolved, path) {
                    "invalid value".to_owned()
                } else {
                    e.to_string()
                };
                invalid_setting(&resolved, path, detail)
            })?;
        }
    }
    let mut config = Settings::deserialize(&resolved.value)
        .map_err(|failure| error("config.invalid", failure))?;
    config.tool = tool.into();
    Duration::try_from_secs_f64(config.timeout_secs)
        .map_err(|e| invalid_setting(&resolved, "timeout_secs", e))?;
    config.providers = provider_table(&config.configured_providers)?;
    for provider in &config.providers {
        validate_retry(&provider.retry).map_err(|e| {
            invalid_setting(&resolved, &format!("providers.{}.retry", provider.name), e)
        })?;
    }
    for model in &config.models {
        if let Some(retry) = &model.retry {
            validate_retry(retry).map_err(|e| {
                invalid_setting(&resolved, &format!("models.{}.retry", model.short), e)
            })?;
        }
    }
    let prompt_start = schema.len();
    let builtin = seed_models();
    let names = builtin
        .iter()
        .flat_map(|entry| [entry.short.as_str(), entry.id.as_str()]);
    for model in names.chain(config.models.iter().map(|entry| entry.short.as_str())) {
        let key = format!("decidr.{model}-system-prompt");
        schema.push(Setting::new::<String>(key, None));
    }
    let prompts = at(&resolved.value, "decidr").and_then(Value::as_object);
    for (prompt, _) in prompts.into_iter().flatten() {
        let path = format!("decidr.{prompt}");
        if !schema.iter().skip(prompt_start).any(|d| d.key == path) {
            return Err(invalid_setting(&resolved, &path, "unknown setting"));
        }
    }
    let mut rows = schema
        .iter()
        .filter(|d| at(&resolved.value, &d.key).is_none())
        .map(|d| (d.key.clone(), (Value::Null, Source::default("default"))))
        .collect::<BTreeMap<_, _>>();
    let declared = schema
        .iter()
        .map(|declaration| {
            declaration
                .key
                .split('.')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect::<std::collections::BTreeSet<Vec<String>>>();
    for row in resolved.rows() {
        let path = row.path.join(".");
        let model_row = row.path.len() > 1
            && row
                .path
                .first()
                .is_some_and(|part| matches!(part.as_str(), "models" | "providers"));
        let value = if declared.contains(&row.path) || model_row {
            row.value
        } else {
            Value::String("redacted".into())
        };
        rows.insert(path, (value, row.source));
    }
    let rows = rows
        .into_iter()
        .map(|(path, (value, source))| {
            let value = match value {
                Value::Null => "unset".into(),
                Value::String(text) => text,
                other => other.to_string(),
            };
            let source = if source.kind == SourceKind::Flag {
                format!("--{}", path.replace('_', "-"))
            } else {
                source.name
            };
            json!({"path":path,"value":value,"source":source})
        })
        .collect();
    files.reverse();
    let files = files
        .into_iter()
        .map(|path| json!({"exists":path.exists(),"path":path}))
        .collect();
    Ok(Configuration {
        config,
        rows,
        files,
    })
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

/// The keyring account (the user name), or `None` when the environment names no user: a key
/// can only have been stored under a user name, so with none there is no entry.
fn keyring_account(
    var: &dyn Fn(&str) -> Result<String, std::env::VarError>,
) -> Result<Option<String>, KeyringError> {
    match var("USER").or_else(|_| var("USERNAME")) {
        Ok(account) => Ok(Some(account)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(e) => Err(KeyringError::Read(e.to_string())),
    }
}

pub fn os_keyring_until(
    variable: &str,
    cancel: &Cancel,
    var: &dyn Fn(&str) -> Result<String, std::env::VarError>,
) -> Result<String, KeyringError> {
    let variable = variable.to_owned();
    let Some(account) = keyring_account(var)? else {
        return Ok(String::new());
    };
    keyring_wait_until(
        move || keyring::Entry::new(&variable, &account).and_then(|entry| entry.get_password()),
        KEYRING_TIMEOUT,
        cancel,
    )
}

#[cfg(test)]
mod keyring_timeout_test {
    use super::*;
    #[test]
    fn account_lookup_uses_the_supplied_environment() -> Result<(), Box<dyn std::error::Error>> {
        for variable in ["USER", "USERNAME"] {
            let environment = [(variable, "plan-account")];
            let lookup = |name: &str| {
                environment
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_owned())
                    .ok_or(std::env::VarError::NotPresent)
            };
            assert_eq!(
                keyring_account(&lookup).map_err(|e| format!("{e:?}"))?,
                Some("plan-account".into())
            );
        }
        let requested = std::cell::RefCell::new(Vec::new());
        let absent = |name: &str| {
            requested.borrow_mut().push(name.to_owned());
            Err(std::env::VarError::NotPresent)
        };
        assert_eq!(
            os_keyring_until("FAKE_PROVIDER_KEY", &Cancel::default(), &absent)
                .map_err(|e| format!("{e:?}"))?,
            ""
        );
        assert_eq!(*requested.borrow(), ["USER", "USERNAME"]);
        Ok(())
    }
    #[test]
    fn cancelling_a_blocked_keyring_read_returns_before_the_reader()
    -> Result<(), Box<dyn std::error::Error>> {
        let cancel = std::sync::Arc::new(sc_agent_types::Cancel::default());
        let (started, waiting) = std::sync::mpsc::channel();
        let (release, blocked) = std::sync::mpsc::channel();
        let (finished, observed) = std::sync::mpsc::channel();
        let worker_cancel = cancel.clone();
        let (completed, result_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = keyring_wait_until(
                move || {
                    let _ = started.send(());
                    let _ = blocked.recv();
                    let _ = finished.send(());
                    Ok("released".into())
                },
                Duration::from_secs(60),
                &worker_cancel,
            );
            let _ = completed.send(result);
        });
        waiting.recv_timeout(Duration::from_secs(10))?;
        cancel.cancel();
        let received = result_rx.recv_timeout(Duration::from_secs(10));
        let reader_was_blocked = matches!(
            observed.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        );
        release.send(())?;
        let result = received?;
        assert!(matches!(result, Err(KeyringError::Cancelled)), "{result:?}");
        assert!(reader_was_blocked);
        observed.recv_timeout(Duration::from_secs(10))?;
        Ok(())
    }

    #[test]
    fn cancelled_keyring_lookup_returns_decision_cancelled() {
        let result = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
            Err(KeyringError::Cancelled)
        });
        let failure = serde_json::to_value(result.err()).ok();
        assert_eq!(
            failure
                .as_ref()
                .and_then(|value| value.get("id"))
                .and_then(Value::as_str),
            Some("decision.cancelled")
        );
    }

    #[test]
    fn nonresponding_reader_is_a_typed_timeout() -> Result<(), Box<dyn std::error::Error>> {
        let (release, blocked) = std::sync::mpsc::channel::<()>();
        let value = keyring_wait_until(
            move || {
                let _ = blocked.recv();
                Ok("late key".into())
            },
            Duration::from_millis(1),
            &Cancel::default(),
        );
        drop(release);
        let result = key(
            "TYPESAFE_API_KEY",
            &[],
            Path::new("/nonexistent"),
            &|_| match value {
                Err(KeyringError::Timeout) => Err(KeyringError::Timeout),
                _ => Err(KeyringError::Read("unexpected".into())),
            },
        );
        let error = serde_json::to_value(result.err()).ok();
        assert_eq!(
            error
                .as_ref()
                .and_then(|e| e.get("category"))
                .and_then(Value::as_str),
            Some("auth")
        );
        assert!(
            error
                .as_ref()
                .and_then(|e| e.get("action"))
                .and_then(Value::as_str)
                .is_some_and(|s| s.contains("Approve"))
        );
        assert_eq!(
            error
                .as_ref()
                .and_then(|e| e.get("id"))
                .and_then(Value::as_str),
            Some("secrets.keyring_timeout")
        );
        assert!(
            error
                .as_ref()
                .and_then(|e| e.get("action"))
                .and_then(Value::as_str)
                .is_some_and(|s| s.contains(".env"))
        );
        Ok(())
    }

    #[test]
    fn keyring_wait_zero_timeout_does_not_wait_for_reader() {
        let value = keyring_wait_until(|| Ok("ready".into()), Duration::ZERO, &Cancel::default());
        assert!(matches!(value, Err(KeyringError::Timeout)), "{value:?}");
    }

    #[test]
    fn reader_failure_keeps_read_error() -> Result<(), Box<dyn std::error::Error>> {
        let value = keyring_result(Err(keyring::Error::PlatformFailure(Box::new(
            std::io::Error::other("controlled refusal"),
        ))));
        let result = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
            Err(match &value {
                Err(KeyringError::Read(message)) => KeyringError::Read(message.clone()),
                _ => KeyringError::Timeout,
            })
        });
        let error = serde_json::to_value(result.err()).ok();
        assert_eq!(
            error
                .as_ref()
                .and_then(|e| e.get("id"))
                .and_then(Value::as_str),
            Some("secrets.keyring_read")
        );
        let message = error
            .as_ref()
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .ok_or("keyring read message absent")?;
        assert!(message.contains("platform keyring is unavailable"));
        assert!(message.contains("TYPESAFE_API_KEY"));
        assert!(message.contains(".env"));
        assert!(message.contains("controlled refusal"));
        Ok(())
    }

    #[test]
    fn missing_key_names_environment_dotenv_and_keyring() -> Result<(), Box<dyn std::error::Error>>
    {
        let value = keyring_result(Err(keyring::Error::NoEntry)).map_err(|e| format!("{e:?}"))?;
        assert!(value.is_empty());
        let result = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
            Ok(value.clone())
        });
        let error = serde_json::to_value(result.err()).ok();
        assert_eq!(
            error
                .as_ref()
                .and_then(|e| e.get("id"))
                .and_then(Value::as_str),
            Some("secrets.key_missing")
        );
        let message = error
            .as_ref()
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .ok_or("missing-key message absent")?;
        assert!(message.contains("TYPESAFE_API_KEY"));
        assert!(message.contains("environment"));
        assert!(message.contains(".env"));
        assert!(message.contains("keyring"));
        Ok(())
    }

    #[test]
    fn unavailable_platform_keyring_has_env_and_dotenv_fallbacks()
    -> Result<(), Box<dyn std::error::Error>> {
        let errors = [
            keyring::Error::NoStorageAccess(Box::new(std::io::Error::other("denied"))),
            keyring::Error::PlatformFailure(Box::new(std::io::Error::other("missing service"))),
        ];
        for cause in errors {
            let detail = match keyring_result(Err(cause)) {
                Err(KeyringError::Read(detail)) => detail,
                other => return Err(format!("keyring error lost: {other:?}").into()),
            };
            let result = key("TYPESAFE_API_KEY", &[], Path::new("/nonexistent"), &|_| {
                Err(KeyringError::Read(detail.clone()))
            });
            let error = serde_json::to_value(result.err())?;
            assert_eq!(error["id"], "secrets.keyring_read");
            let message = error["message"].as_str().ok_or("keyring message absent")?;
            assert!(message.contains("platform keyring is unavailable"));
            assert!(message.contains("TYPESAFE_API_KEY"));
            assert!(message.contains(".env"));
            assert!(message.contains(&detail), "{message}");
            assert!(
                error["action"]
                    .as_str()
                    .is_some_and(|action| action.contains(".env"))
            );
        }
        Ok(())
    }
}

pub type KeyringFn = dyn Fn(&str) -> Result<String, KeyringError> + Send + Sync;

/// Configured providers add rows; existing names and key variables cannot be reused.
fn provider_table(configured: &Providers) -> Result<Vec<ProviderEntry>, Error> {
    let mut table = seed_providers();
    for (name, entry) in configured {
        let mut entry = entry.clone();
        if table.iter().any(|p| p.name == *name) {
            return Err(error("config.provider_exists", name));
        }
        if entry.base_url.trim().is_empty() {
            return Err(error(
                "config.invalid",
                format!("provider {name} base_url must be non-empty"),
            ));
        }
        if let Some(variable) = &entry.key
            && table.iter().any(|p| {
                p.key
                    .as_ref()
                    .is_some_and(|key| key.eq_ignore_ascii_case(variable))
            })
        {
            return Err(error(
                "config.key_variable_shared",
                format!("provider {name} key variable {variable}"),
            ));
        }
        entry.name.clone_from(name);
        table.push(entry);
    }
    Ok(table)
}
pub fn provider_rows(configuration: &Configuration) -> Result<Vec<ProviderEntry>, Error> {
    Ok(configuration.config.providers.clone())
}
pub fn model_rows(configuration: &Configuration) -> Result<Vec<ModelEntry>, Error> {
    let mut rows = seed_models();
    rows.extend(configuration.config.models.iter().cloned());
    rows.sort_by_key(|row| std::cmp::Reverse(row.released.clone()));
    Ok(rows)
}
/// Load configuration for a repository using the supplied environment and run flags.
///
/// # Errors
/// Returns an error identifying a malformed setting or an unavailable config directory.
pub fn load_configuration(
    tool: &str,
    config_dir: Option<&Path>,
    repository: &Repository,
    environment: &[(OsString, OsString)],
    flags: serde_json::Map<String, Value>,
) -> Result<Configuration, Error> {
    let local = repository.root.join(".sc/sc-agent");
    let local = repository
        .root
        .join(".git")
        .exists()
        .then_some(local.as_path());
    config_with_flags(tool, local, config_dir, environment, flags, &[])
}
fn catalog(settings: &Settings) -> Value {
    let seeds = seed_models();
    let mut catalog = Vec::new();
    for provider in &settings.providers {
        let models = seeds
            .iter()
            .chain(&settings.models)
            .filter(|entry| entry.provider == provider.name)
            .map(|entry| json!([entry.short, entry.id, entry.released]))
            .collect::<Vec<_>>();
        catalog.push(json!({
            "name": provider.name,
            "url": provider.base_url,
            "key": provider.key.as_deref().unwrap_or(""),
            "wire": provider.wire,
            "timeout_secs": provider.timeout_secs,
            "open": OPEN_PROVIDERS.contains(&provider.name.as_str()),
            "models": models,
        }));
    }
    json!(catalog)
}
pub fn model_catalog(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    repository: &Repository,
    environment: &[(OsString, OsString)],
) -> Result<Value, Error> {
    let configuration = load_configuration(
        tool,
        config_dir,
        repository,
        environment,
        project_flags(project),
    )?;
    Ok(catalog(&configuration.config))
}
#[cfg(test)]
mod config_tests {
    use super::*;
    use std::{
        fs, io,
        sync::atomic::{AtomicUsize, Ordering},
    };

    type Test = Result<(), Box<dyn std::error::Error>>;

    struct TempRoot(PathBuf);
    impl TempRoot {
        fn new() -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            loop {
                let path = std::env::temp_dir().join(format!(
                    "sc-agent-config-select-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Ok(Self(path)),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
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

    fn env(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect()
    }
    fn nothing(_: &str) -> Result<String, KeyringError> {
        Ok(String::new())
    }
    fn failure_id(failure: &Error) -> &'static str {
        let Error::Failure { id, .. } = failure;
        id
    }

    #[test]
    fn invalid_retry_settings_are_rejected_at_load() -> Test {
        let root = TempRoot::new()?;
        for factor in [-2.0, 0.5] {
            for section in ["providers", "models"] {
                let retry =
                    json!({"backoff": {"initial_secs": 1.0, "factor": factor, "jitter": false}});
                let row = if section == "providers" {
                    json!({"base_url": "https://example.test/v1", "wire": "systemone", "timeout_secs": 1, "retry": retry})
                } else {
                    json!({"provider": "typesafe", "id": "model", "released":"2026-01-01", "retry": retry})
                };
                fs::write(
                    root.0.join("sc-agent.json"),
                    json!({section: {"bad": row}}).to_string(),
                )?;
                let failure = config("sc-test", None, Some(&root.0), &[], None, &[])
                    .err()
                    .ok_or("invalid factor accepted")?;
                assert_eq!(failure_id(&failure), "config.invalid");
                assert!(failure.to_string().contains("backoff.factor"));
            }
        }
        fs::write(
            root.0.join("sc-agent.json"),
            r#"{"providers":{"bad":{"base_url":"https://example.test","wire":"systemone","timeout_secs":1,"retry":{"backoff":{"initial_secs":1,"factor":NaN,"jitter":false}}}}}"#,
        )?;
        assert!(config("sc-test", None, Some(&root.0), &[], None, &[]).is_err());
        let retry = RetrySettings {
            max_sends: None,
            backoff: Some(BackoffSettings {
                initial: Duration::from_secs(1),
                factor: f64::NAN,
                jitter: false,
            }),
            rules: None,
        };
        assert!(validate_retry(&retry).is_err());
        fs::write(root.0.join("sc-agent.json"), json!({"providers":{"bad":{"base_url":"https://example.test", "wire":"systemone", "timeout_secs":1,"retry":{"max_sends":0}}}}).to_string())?;
        assert!(config("sc-test", None, Some(&root.0), &[], None, &[]).is_err());
        Ok(())
    }
    #[test]
    fn invalid_provider_and_model_rows_are_rejected() -> Test {
        let root = TempRoot::new()?;
        for file in [
            json!({"providers":{"bad":{"base_url":"", "wire":"systemone", "timeout_secs":1}}}),
            json!({"models":{"bad": {"provider":"laya", "id":"bad"}}}),
            json!({"models":{"bad": {"provider":"laya", "id":"bad", "released":"2026-02-30"}}}),
            json!({"providers":{
                "a":{"base_url":"https://a.test", "wire":"systemone", "key":"SHARED", "timeout_secs":1},
                "b":{"base_url":"https://b.test", "wire":"systemone", "key":"SHARED", "timeout_secs":1}
            }}),
        ] {
            fs::write(root.0.join("sc-agent.json"), file.to_string())?;
            assert!(config("sc-test", None, Some(&root.0), &[], None, &[]).is_err());
        }
        Ok(())
    }

    #[test]
    fn configured_provider_cannot_claim_builtin_key_variable() -> Test {
        let root = TempRoot::new()?;
        for variable in ["ANTHROPIC_API_KEY", "anthropic_api_key"] {
            let file = json!({"providers": {"fake": {"base_url": "http://localhost:1234/v1", "wire": "messages", "key": variable, "timeout_secs": 30}}});
            fs::write(root.0.join("sc-agent.json"), file.to_string())?;
            let failure = config("sc-test", None, Some(&root.0), &[], None, &[])
                .err()
                .ok_or("builtin key was accepted")?;
            assert_eq!(failure_id(&failure), "config.key_variable_shared");
            assert!(failure.to_string().contains("fake"));
            assert!(failure.to_string().contains(variable));
        }
        Ok(())
    }

    #[test]
    fn key_source_follows_environment_then_dotenv_then_keyring() -> Test {
        let root = TempRoot::new()?;
        let ring = |_: &str| Ok::<_, KeyringError>("from-ring".to_owned());
        let source = |environment: &[(OsString, OsString)],
                      keyring: &dyn Fn(&str) -> Result<String, KeyringError>| {
            key_source("SOME_KEY", environment, &root.0, keyring)
        };
        assert_eq!(source(&[], &nothing)?, None);
        assert_eq!(source(&[], &ring)?, Some(KeySource::Keyring));
        fs::write(root.0.join(".env"), "SOME_KEY=from-file\n")?;
        assert_eq!(source(&[], &ring)?, Some(KeySource::DotEnv));
        let held = env(&[("SOME_KEY", "from-env")]);
        assert_eq!(source(&held, &ring)?, Some(KeySource::Environment));
        let malformed = env(&[("SOME_KEY", "has space")]);
        assert!(
            source(&malformed, &ring).is_err_and(|e| failure_id(&e) == "secrets.key_malformed")
        );
        let timeout = |_: &str| Err(KeyringError::Timeout);
        fs::remove_file(root.0.join(".env"))?;
        assert!(source(&[], &timeout).is_err_and(|e| failure_id(&e) == "secrets.keyring_timeout"));
        Ok(())
    }

    #[test]
    fn empty_environment_and_dotenv_credentials_do_not_fall_through() -> Test {
        let root = TempRoot::new()?;
        fs::write(root.0.join(".env"), "SOME_KEY=dotenv-secret\n")?;
        let calls = AtomicUsize::new(0);
        let ring = |_: &str| {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<String, KeyringError>("ring-secret".into())
        };
        let held = env(&[("SOME_KEY", "")]);
        assert_eq!(
            key("SOME_KEY", &held, &root.0, &ring)
                .err()
                .as_ref()
                .map(failure_id),
            Some("secrets.key_missing")
        );
        fs::write(root.0.join(".env"), "SOME_KEY=\n")?;
        assert_eq!(
            key("SOME_KEY", &[], &root.0, &ring)
                .err()
                .as_ref()
                .map(failure_id),
            Some("secrets.key_missing")
        );
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[test]
    fn tool_project_environment_overrides_file_and_flag_overrides_environment() -> Test {
        let root = TempRoot::new()?;
        fs::write(
            root.0.join("sc-agent.json"),
            json!({"project":"file"}).to_string(),
        )?;
        let environment = env(&[("SC_TEST_PROJECT", "environment")]);
        let loaded = config("sc-test", None, Some(&root.0), &environment, None, &[])?;
        assert_eq!(loaded.config.project_required()?, "environment");
        let flagged = config(
            "sc-test",
            None,
            Some(&root.0),
            &environment,
            Some("flag"),
            &[],
        )?;
        assert_eq!(flagged.config.project_required()?, "flag");
        Ok(())
    }

    #[test]
    fn the_model_catalog_lists_seed_and_configured_rows_per_provider() -> Test {
        let root = TempRoot::new()?;
        let file = json!({"models": {"zed": {"provider": "nous", "id": "n/zed", "released": "2026-11-20"}}});
        fs::write(root.0.join("sc-agent.json"), file.to_string())?;
        let configuration = config("sc-test", None, Some(&root.0), &[], None, &[])?;
        let catalog = catalog(&configuration.config);
        let nous = catalog
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["name"] == "nous"))
            .ok_or("nous row absent")?;
        assert_eq!(nous["key"], "NOUS_API_KEY");
        assert_eq!(nous["open"], true);
        assert_eq!(catalog[0]["open"], false);
        assert_eq!(nous["models"].as_array().map(Vec::len), Some(3));
        assert_eq!(nous["models"][2], json!(["zed", "n/zed", "2026-11-20"]));
        Ok(())
    }
    #[test]
    fn configured_rows_add_to_seeds_and_provider_replacement_is_rejected() -> Test {
        let root = TempRoot::new()?;
        let duplicate = json!({"providers":{"openai":{"base_url":"https://o.example/v1","wire":"chat/completions","timeout_secs":9}}});
        fs::write(root.0.join("sc-agent.json"), duplicate.to_string())?;
        assert!(
            config("sc-test", None, Some(&root.0), &[], None, &[])
                .err()
                .is_some_and(|e| failure_id(&e) == "config.provider_exists")
        );
        let file = json!({"models":{"luna": {"provider":"openai","id":"my-luna","released":"2026-12-01"}}});
        fs::write(root.0.join("sc-agent.json"), file.to_string())?;
        let configuration = config("sc-test", None, Some(&root.0), &[], None, &[])?;
        assert_eq!(provider_rows(&configuration)?.len(), seed_providers().len());
        let models = model_rows(&configuration)?;
        assert!(models.iter().any(|m| m.id == "my-luna"));
        assert!(models.iter().any(|m| m.id == "gpt-6-luna"));
        assert_eq!(models.len(), seed_models().len() + 1);
        Ok(())
    }

    #[test]
    fn more_specific_model_row_replaces_the_same_short_and_provider() -> Test {
        let global = TempRoot::new()?;
        let local = TempRoot::new()?;
        let row = json!({"provider":"openai","id":"same-id","released":"2026-01-01"});
        fs::write(
            global.0.join("sc-agent.json"),
            json!({"models":{"same":row}}).to_string(),
        )?;
        fs::write(
            local.0.join("sc-test.json"),
            json!({"models":{"same": {"provider":"openai","id":"local-id","released":"2026-02-01"}}}).to_string(),
        )?;

        let configuration = config("sc-test", Some(&local.0), Some(&global.0), &[], None, &[])?;
        let models = configuration.config.models;
        let matches = models
            .iter()
            .filter(|model| model.short == "same")
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, "local-id");
        Ok(())
    }

    #[test]
    fn keyring_account_uses_the_injected_username() -> Test {
        use std::env::VarError;
        assert_eq!(
            keyring_account(&|_| Err(VarError::NotPresent)).map_err(|e| format!("{e:?}"))?,
            None
        );
        let username = |name: &str| {
            if name == "USERNAME" {
                Ok("u".to_owned())
            } else {
                Err(VarError::NotPresent)
            }
        };
        assert_eq!(
            keyring_account(&username).map_err(|e| format!("{e:?}"))?,
            Some("u".to_owned())
        );
        assert!(keyring_account(&|_| Err(VarError::NotUnicode("x".into()))).is_err());
        Ok(())
    }
}
