mod constants;

use constants::{
    AUTH_STATUSES, DEFAULT_BACKOFF, DEFAULT_MAX_SENDS, DEFAULT_REQUEST_TIMEOUT_SECS,
    OPEN_PROVIDERS, QUOTA_MARKERS, QUOTA_STATUSES, SEED_MODELS, SEED_PROVIDERS, TRANSIENT_STATUSES,
};
use sc_agent_types::{
    BackoffSettings, Cancel, Error, Repository, ResponseRules, RetryPolicy, Selected, Target, Wire,
    contextual, error,
};
use sc_config::{
    ConfigError, EnvSource, FileSource, Layers, Resolved, Source, SourceKind, ValueSource,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned, de::Error as DeError};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    num::{NonZeroU32, NonZeroUsize},
    path::{Path, PathBuf},
    sync::mpsc::RecvTimeoutError,
    time::{Duration, Instant},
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

/// Seed model rows as (short name, row), in provider table order.
fn seed_models() -> Vec<(String, ModelEntry)> {
    SEED_MODELS
        .iter()
        .map(|(provider, short, id, released)| {
            (
                (*short).to_owned(),
                ModelEntry {
                    provider: (*provider).to_owned(),
                    id: (*id).to_owned(),
                    short: (*short).to_owned(),
                    released: (*released).to_owned(),
                    timeout_secs: None,
                    retry: None,
                },
            )
        })
        .collect()
}

fn default_backoff() -> BackoffSettings {
    DEFAULT_BACKOFF
}
fn default_rules() -> ResponseRules {
    ResponseRules {
        auth: AUTH_STATUSES.to_vec(),
        quota: QUOTA_STATUSES.to_vec(),
        quota_markers: QUOTA_MARKERS.iter().map(|m| (*m).to_owned()).collect(),
        transient: TRANSIENT_STATUSES
            .iter()
            .map(|(status, kind)| (*status..=*status, *kind))
            .collect(),
    }
}

/// Retry values a provider or model row may set; unset fields fall back to the next layer.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RetrySettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_sends: Option<u32>,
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
    if retry.max_sends == Some(0) {
        return Err("max_sends must be positive");
    }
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
/// A key that was found, by provider and variable name; never the key value.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DetectedKey {
    pub provider: String,
    pub variable: String,
    pub source: KeySource,
}
/// The providers that hold a key, in the order of `providers` (the order `select` tries them).
pub fn detected_keys(
    providers: &[ProviderEntry],
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<Vec<DetectedKey>, Error> {
    let mut found = Vec::new();
    for provider in providers {
        let Some(variable) = provider.key.as_deref() else {
            continue;
        };
        if let Some(source) = key_source(variable, environment, root, keyring)? {
            found.push(DetectedKey {
                provider: provider.name.clone(),
                variable: variable.to_owned(),
                source,
            });
        }
    }
    Ok(found)
}
/// The model ids one provider's models endpoint returned.
#[derive(Clone, Debug)]
pub struct ProviderModels {
    pub provider: String,
    pub models: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MissingModel {
    pub provider: String,
    pub model: String,
}
/// Every listed model that no model-table row names for that provider.
pub fn missing_models(listed: &[ProviderModels], models: &[ModelEntry]) -> Vec<MissingModel> {
    listed
        .iter()
        .flat_map(|list| {
            list.models
                .iter()
                .filter(|model| {
                    !models
                        .iter()
                        .any(|row| row.provider == list.provider && row.id == **model)
                })
                .map(|model| MissingModel {
                    provider: list.provider.clone(),
                    model: model.clone(),
                })
        })
        .collect()
}

/// REQ-SAG-0503: for every keyed provider, fetch its model list and warn about each listed model
/// that no model row names. Returns `(warnings, unchecked)`.
///
/// `fetch` resolves the provider's key itself. `secrets.key_missing` from it means the key is set
/// nowhere: the provider is skipped, not reported. Any other `secrets.*` failure (keyring
/// unavailable, timeout, malformed key) puts the provider in `unchecked` as
/// `{"provider", "id", "message"}`. Every other failure is returned. Providers with no key
/// variable are skipped.
///
/// # Errors
/// The first non-`secrets.*` failure `fetch` returns.
pub fn doctor_warnings(
    providers: &[ProviderEntry],
    models: &[ModelEntry],
    fetch: &dyn Fn(&ProviderEntry) -> Result<Vec<String>, Error>,
) -> Result<(Vec<MissingModel>, Vec<Value>), Error> {
    let mut listed = Vec::new();
    let mut unchecked = Vec::new();
    for provider in providers.iter().filter(|p| p.key.is_some()) {
        match fetch(provider) {
            Ok(ids) => listed.push(ProviderModels {
                provider: provider.name.clone(),
                models: ids,
            }),
            Err(Error::Failure {
                id: "secrets.key_missing",
                ..
            }) => {}
            Err(Error::Failure { id, message, .. }) if id.starts_with("secrets.") => {
                unchecked.push(json!({"provider": provider.name, "id": id, "message": message}));
            }
            Err(failure) => return Err(failure),
        }
    }
    Ok((missing_models(&listed, models), unchecked))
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
#[derive(Clone, Debug, Serialize)]
pub struct Settings {
    pub values: Value,
    #[serde(skip)]
    pub tool: String,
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
    pub fn get<'a, T: Deserialize<'a>>(&'a self, path: &str) -> Result<T, Error> {
        T::deserialize(at(&self.values, path).unwrap_or(&Value::Null))
            .map_err(|e| error("config.invalid", format!("{path}: {e}")))
    }
    pub fn project_required(&self) -> Result<&str, Error> {
        self.get::<Option<&str>>("project")?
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

fn configured_models(
    files: &[PathBuf],
    env_prefix: &str,
    environment: &[(OsString, OsString)],
) -> Result<Models, Error> {
    let mut rows = Vec::<(ModelEntry, String)>::new();
    for path in files {
        if !path.exists() {
            continue;
        }
        let contents = std::fs::read(path)
            .map_err(|failure| error("config.invalid", format!("{}: {failure}", path.display())))?;
        let value: Value = serde_json::from_slice(&contents)
            .map_err(|failure| error("config.invalid", format!("{}: {failure}", path.display())))?;
        if let Some(models) = value.get("models") {
            let parsed: Models = serde_json::from_value(models.clone()).map_err(|failure| {
                error(
                    "config.invalid",
                    format!("models from {}: {failure}", path.display()),
                )
            })?;
            rows.extend(
                parsed
                    .into_iter()
                    .map(|row| (row, path.display().to_string())),
            );
        }
    }
    let env_name = format!("{env_prefix}MODELS");
    if let Some((_, value)) = environment.iter().find(|(name, _)| {
        name.to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(&env_name))
    }) {
        let text = value.to_str().ok_or_else(|| {
            error(
                "config.invalid",
                format!("{env_name} must be valid UTF-8 JSON"),
            )
        })?;
        let json: Value = serde_json::from_str(text)
            .map_err(|failure| error("config.invalid", format!("{env_name}: {failure}")))?;
        let parsed: Models = serde_json::from_value(json)
            .map_err(|failure| error("config.invalid", format!("{env_name}: {failure}")))?;
        rows.extend(parsed.into_iter().map(|row| (row, env_name.clone())));
    }

    let mut combined = Vec::with_capacity(rows.len());
    for (row, _) in rows {
        if let Some(existing) = combined.iter_mut().find(|existing: &&mut ModelEntry| {
            existing.short == row.short && existing.provider == row.provider
        }) {
            *existing = row;
        } else {
            combined.push(row);
        }
    }
    Ok(combined)
}

pub fn config(
    tool: &str,
    local: Option<&Path>,
    global: Option<&Path>,
    environment: &[(OsString, OsString)],
    project: Option<&str>,
    extra: &[Setting],
) -> Result<Configuration, Error> {
    let mut schema = vec![
        Setting::new::<Option<String>>("project", Some(Value::Null)),
        Setting::new::<NonZeroUsize>("workers", Some(json!(8))),
        Setting::new::<Models>("models", Some(json!([]))),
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
            key != "log_root"
        })
        .cloned()
        .collect();
    let global = global
        .map(Path::to_path_buf)
        .or_else(|| {
            environment
                .iter()
                .find(|(name, value)| name == "SC_AGENT_HOME" && !value.is_empty())
                .map(|(_, value)| PathBuf::from(value))
        })
        .map_or_else(home_root, Ok)?;
    let mut layers = Layers::new();
    for Setting { key, default, .. } in &schema {
        if let Some(value) = default {
            let keys = key.rsplit('.');
            let value = keys.fold(value.clone(), |value, key| json!({key:value}));
            let source = ValueSource::new(Source::default("default"), value);
            layers = layers.push(source);
        }
    }
    let mut files = Vec::new();
    for folder in [Some(global.as_path()), local].into_iter().flatten() {
        for name in [
            "sc-agent.json".into(),
            format!("{tool}.json"),
            format!("{tool}.local.json"),
        ] {
            let path = folder.join(name);
            files.push(path.clone());
            layers = layers.push(
                FileSource::new(path)
                    .optional()
                    .accepts(schema.iter().map(|d| d.key.split('.').collect::<Vec<_>>())),
            );
        }
    }
    let flags = project.map_or(json!({}), |project| json!({"project":project}));
    let flags = ValueSource::new(Source::flag("--project"), flags);
    let models = configured_models(&files, &env_prefix, environment)?;
    let mut resolved = layers
        .push(EnvSource::new(env_prefix, variables).alias("SC_PROJECT", ["project"]))
        .push(flags)
        .resolve()
        .map_err(config_error)?;
    let model_values =
        serde_json::to_value(models).map_err(|failure| error("config.invalid", failure))?;
    if let Some(values) = resolved.value.as_object_mut() {
        values.insert("models".into(), model_values);
    }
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
    let config = Settings {
        values: resolved.value.clone(),
        tool: tool.into(),
    };
    Duration::try_from_secs_f64(config.get("timeout_secs")?)
        .map_err(|e| invalid_setting(&resolved, "timeout_secs", e))?;
    let providers = provider_table(&config)?;
    let models = config.get::<Models>("models")?;
    for provider in &providers {
        validate_retry(&provider.retry).map_err(|e| {
            invalid_setting(&resolved, &format!("providers.{}.retry", provider.name), e)
        })?;
    }
    for model in &models {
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
        .flat_map(|(short, entry)| [short.as_str(), entry.id.as_str()]);
    for model in names.chain(models.iter().map(|entry| entry.short.as_str())) {
        let key = format!("decidr.{model}-system-prompt");
        schema.push(Setting::new::<String>(key, None));
    }
    let mut prompt_sources = vec![resolved.clone()];
    for path in &files {
        let input = Layers::new().push(FileSource::new(path).optional());
        prompt_sources.push(input.resolve().map_err(config_error)?);
    }
    for source in prompt_sources {
        let prompts = at(&source.value, "decidr").and_then(Value::as_object);
        for (prompt, _) in prompts.into_iter().flatten() {
            let path = format!("decidr.{prompt}");
            if !schema.iter().skip(prompt_start).any(|d| d.key == path) {
                return Err(invalid_setting(&source, &path, "unknown setting"));
            }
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
            json!({"path":path,"value":value,"source":source.name})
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
fn home_root() -> Result<PathBuf, Error> {
    std::env::home_dir()
        .map(|home| home.join(".sc-agent"))
        .ok_or_else(|| error("config.home", "Home directory unavailable"))
}
pub fn log_root(name: &str) -> Result<PathBuf, Error> {
    std::env::var_os(format!("{}LOG_ROOT", prefix(name)))
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .map_or_else(home_root, Ok)
}
fn log_root_from(name: &str, environment: &[(OsString, OsString)]) -> Result<PathBuf, Error> {
    let variable = format!("{}LOG_ROOT", prefix(name));
    environment
        .iter()
        .find(|(name, _)| name == variable.as_str())
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .map_or_else(home_root, Ok)
}
fn keyring_wait_until(
    reader: impl FnOnce() -> Result<String, keyring::Error> + Send + 'static,
    timeout: Duration,
    cancel: &Cancel,
) -> Result<String, KeyringError> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = sender.send(reader());
    });
    let start = Instant::now();
    loop {
        cancel.check().map_err(|_| KeyringError::Cancelled)?;
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(KeyringError::Timeout);
        }
        match receiver.recv_timeout(remaining.min(Duration::from_millis(20))) {
            Err(RecvTimeoutError::Timeout) => {}
            result => return keyring_result(result),
        }
    }
}

fn keyring_result(
    received: Result<Result<String, keyring::Error>, RecvTimeoutError>,
) -> Result<String, KeyringError> {
    match received {
        Ok(Err(keyring::Error::NoEntry)) => Ok(String::new()),
        Ok(value) => value.map_err(|error| KeyringError::Read(error.to_string())),
        Err(RecvTimeoutError::Timeout) => Err(KeyringError::Timeout),
        Err(error) => Err(KeyringError::Read(error.to_string())),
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

pub fn os_keyring(variable: &str) -> Result<String, KeyringError> {
    os_keyring_until(variable, &Cancel::default(), &|name| std::env::var(name))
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
        Duration::from_secs(15),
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
        let value = keyring_result(Err(RecvTimeoutError::Timeout));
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
    fn keyring_wait_zero_timeout_does_not_wait_for_reader() -> Result<(), Box<dyn std::error::Error>>
    {
        let (release, reader_gate) = std::sync::mpsc::channel();
        let watchdog_release = release.clone();
        let (done, watchdog_done) = std::sync::mpsc::channel();
        let watchdog = std::thread::spawn(move || {
            if watchdog_done.recv_timeout(Duration::from_secs(30)).is_err() {
                let _ = watchdog_release.send(());
                true
            } else {
                false
            }
        });
        let value = keyring_wait_until(
            move || {
                let _ = reader_gate.recv();
                Ok("released".into())
            },
            Duration::ZERO,
            &Cancel::default(),
        );
        let _ = release.send(());
        let _ = done.send(());
        let fired = watchdog.join().map_err(|_| "keyring watchdog panicked")?;
        assert!(!fired, "keyring watchdog fired");
        assert!(matches!(value, Err(KeyringError::Timeout)), "{value:?}");
        Ok(())
    }

    #[test]
    fn reader_failure_keeps_read_error() -> Result<(), Box<dyn std::error::Error>> {
        let value = keyring_result(Ok(Err(keyring::Error::PlatformFailure(Box::new(
            std::io::Error::other("controlled refusal"),
        )))));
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
        let value =
            keyring_result(Ok(Err(keyring::Error::NoEntry))).map_err(|e| format!("{e:?}"))?;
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
            let detail = match keyring_result(Ok(Err(cause))) {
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

    #[test]
    fn production_timeout_is_fifteen_seconds() {
        let source = include_str!("lib.rs");
        let production = source
            .split("pub fn os_keyring(")
            .nth(1)
            .and_then(|s| s.split("#[cfg(test)]").next());
        assert!(production.is_some_and(|s| s.contains("Duration::from_secs(15)")));
    }
}

#[derive(Clone)]
pub struct Options {
    pub environment: Vec<(OsString, OsString)>,
    pub settings: Settings,
    pub model: String,
    pub agent_role: String,
    /// A per-run override (`--timeout-secs`, `Run(timeout_secs=)`): used as given, never clamped.
    /// `None` selects the model row's timeout, else the provider row's.
    pub timeout: Option<Duration>,
    pub base_url: Option<String>,
    pub root: PathBuf,
    pub log_root: PathBuf,
    pub repo: String,
    /// The `cache` setting: serve repeated requests from the session store.
    pub cache: bool,
}
pub type KeyringFn = dyn Fn(&str) -> Result<String, KeyringError> + Send + Sync;

/// Configured providers add rows; existing names and key variables cannot be reused.
fn provider_table(settings: &Settings) -> Result<Vec<ProviderEntry>, Error> {
    let configured = settings
        .get::<Option<Providers>>("providers")?
        .unwrap_or_default();
    let mut table = seed_providers();
    for (name, mut entry) in configured {
        if table.iter().any(|p| p.name == name) {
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
        entry.name = name;
        table.push(entry);
    }
    Ok(table)
}
pub fn provider_rows(configuration: &Configuration) -> Result<Vec<ProviderEntry>, Error> {
    provider_table(&configuration.config)
}
pub fn model_rows(configuration: &Configuration) -> Result<Vec<ModelEntry>, Error> {
    let mut rows = seed_models()
        .into_iter()
        .map(|(_, entry)| entry)
        .collect::<Vec<_>>();
    rows.extend(configuration.config.get::<Models>("models")?);
    rows.sort_by_key(|row| std::cmp::Reverse(row.released.clone()));
    Ok(rows)
}
fn candidates(
    name: &str,
    configured: &Models,
    providers: &[ProviderEntry],
    seeds: &[(String, ModelEntry)],
) -> Result<Vec<(ProviderEntry, ModelEntry)>, Error> {
    let mut rows = seeds
        .iter()
        .map(|(_, row)| row)
        .chain(configured.iter())
        .filter(|row| row.short == name || row.id == name)
        .collect::<Vec<_>>();
    rows.sort_by_key(|row| std::cmp::Reverse(&row.released));
    let Some(newest) = rows.first().map(|row| row.released.clone()) else {
        return Err(error("types.unknown_short_name", name));
    };
    rows.into_iter()
        .filter(|row| row.released == newest)
        .map(|row| {
            let provider = providers
                .iter()
                .find(|provider| provider.name == row.provider)
                .cloned()
                .ok_or_else(|| {
                    error(
                        "config.provider_missing",
                        format!("add provider {}", row.provider),
                    )
                })?;
            Ok((provider, row.clone()))
        })
        .collect()
}
fn endpoint(provider: &ProviderEntry, options: &Options) -> Result<String, Error> {
    match (&options.base_url, &provider.key) {
        (Some(_), Some(_)) => Err(error("config.key_endpoint", &provider.name)),
        (Some(base), None) => Ok(base.clone()),
        (None, _) => Ok(provider.base_url.clone()),
    }
}
/// REQ-SAG-0013: a plain-http endpoint on a non-loopback host must not carry a key.
fn check_key_destination(variable: &str, endpoint: &str) -> Result<(), Error> {
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| error("http.network", format!("endpoint {endpoint} has no scheme")))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(inner) => inner.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    if host.is_empty() {
        return Err(error("http.network", "endpoint has no host"));
    }
    let host = host.to_ascii_lowercase();
    let loopback = host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    if !scheme.eq_ignore_ascii_case("https") && !loopback {
        return Err(error(
            "http.key_on_plain_http",
            format!("{variable} is never sent to the plain-http host {host}"),
        ));
    }
    Ok(())
}
struct Resolution {
    provider: ProviderEntry,
    row: ModelEntry,
    endpoint: String,
    key: Option<String>,
}
/// Pick the candidate to send to: a keyless provider first, else the first whose key is held.
/// The endpoint check precedes the one key lookup for a candidate.
fn resolve(
    found: Vec<(ProviderEntry, ModelEntry)>,
    options: &Options,
    keyring: &KeyringFn,
) -> Result<Resolution, Error> {
    if let Some((provider, row)) = found.iter().find(|(p, _)| p.key.is_none()) {
        return Ok(Resolution {
            endpoint: endpoint(provider, options)?,
            provider: provider.clone(),
            row: row.clone(),
            key: None,
        });
    }
    let mut last = None;
    for (provider, row) in &found {
        let Some(variable) = provider.key.as_deref() else {
            continue;
        };
        let endpoint = endpoint(provider, options)?;
        check_key_destination(variable, &endpoint)?;
        match key(variable, &options.environment, &options.root, keyring) {
            Ok(value) => {
                return Ok(Resolution {
                    provider: provider.clone(),
                    row: row.clone(),
                    endpoint,
                    key: Some(value),
                });
            }
            Err(mut failure) => {
                if let Some(mut previous) = last.take() {
                    // Missing keys add context without replacing an earlier failure.
                    let Error::Failure { id, .. } = &failure;
                    if *id == "secrets.key_missing" {
                        std::mem::swap(&mut previous, &mut failure);
                    }
                    failure = contextual(failure, previous, None);
                }
                last = Some(failure);
            }
        }
    }
    Err(last.unwrap_or_else(|| error("types.unknown_short_name", &options.model)))
}
fn retry_policy(
    provider: &ProviderEntry,
    row: &ModelEntry,
    settings: &Settings,
) -> Result<RetryPolicy, Error> {
    let model = row.retry.clone().unwrap_or_else(crate::no_retry);
    let provider = provider.retry.clone();
    let max_sends = match model.max_sends.or(provider.max_sends) {
        Some(count) => count,
        None => settings
            .get::<Option<u32>>("max_sends")?
            .unwrap_or(DEFAULT_MAX_SENDS),
    };
    if max_sends == 0 {
        return Err(error("config.invalid", "max_sends: must be positive"));
    }
    Ok(RetryPolicy {
        max_sends,
        rules: model.rules.or(provider.rules).unwrap_or_else(default_rules),
        backoff: model
            .backoff
            .or(provider.backoff)
            .unwrap_or_else(default_backoff),
    })
}
/// The `decidr.<model>-system-prompt` setting for the requested name, else for the short name
/// of the selected row; `None` when neither is set (legacy `ask`).
fn system_prompt(
    settings: &Settings,
    name: &str,
    provider: &str,
    id: &str,
) -> Result<Option<String>, Error> {
    let prompts = settings.get::<Prompts>("decidr")?;
    let seeds = seed_models();
    let short = seeds
        .iter()
        .find(|(_, e)| e.provider == provider && e.id == id)
        .map_or(name, |(short, _)| short.as_str());
    Ok(prompts
        .get(&format!("{name}-system-prompt"))
        .or_else(|| prompts.get(&format!("{short}-system-prompt")))
        .cloned())
}
/// Resolve the model and provider (REQ-SAG-0102, REQ-SAG-0103), check where the key may go
/// (REQ-SAG-0013), look the key up once and return the values a runtime needs.
pub fn select(options: &Options, keyring: &KeyringFn) -> Result<Selected, Error> {
    select_found(found_for(options)?, options, keyring)
}
/// The candidate rows for the requested model: needs neither a key nor the project.
fn found_for(options: &Options) -> Result<Vec<(ProviderEntry, ModelEntry)>, Error> {
    let providers = provider_table(&options.settings)?;
    let configured = options
        .settings
        .get::<Option<Models>>("models")?
        .unwrap_or_default();
    candidates(&options.model, &configured, &providers, &seed_models())
}
fn select_found(
    found: Vec<(ProviderEntry, ModelEntry)>,
    options: &Options,
    keyring: &KeyringFn,
) -> Result<Selected, Error> {
    let Resolution {
        provider,
        row,
        endpoint,
        key,
    } = resolve(found, options, keyring)?;
    let timeout = match options.timeout {
        Some(timeout) => timeout,
        None => Duration::try_from_secs_f64(row.timeout_secs.unwrap_or(provider.timeout_secs))
            .map_err(|e| error("decidr.invalid_provider_timeout", e))?,
    };
    let system = system_prompt(&options.settings, &options.model, &provider.name, &row.id)?;
    let policy = retry_policy(&provider, &row, &options.settings)?;
    let target = Target::from_preflight(endpoint, || Ok(key))?;
    Ok(Selected {
        provider: provider.name.into(),
        wire: provider.wire,
        target,
        model: row.id,
        system,
        timeout,
        policy,
    })
}

pub struct Loaded {
    pub configuration: Configuration,
    pub repository: Repository,
    pub environment: Vec<(OsString, OsString)>,
}
fn load_with(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    repository: &Repository,
    environment: Vec<(OsString, OsString)>,
) -> Result<Loaded, Error> {
    let local = repository.root.join(".sc/sc-agent");
    let local = repository
        .root
        .join(".git")
        .exists()
        .then_some(local.as_path());
    Ok(Loaded {
        configuration: config(tool, local, config_dir, &environment, project, &[])?,
        repository: Repository {
            root: repository.root.clone(),
            identity: repository.identity.clone(),
        },
        environment,
    })
}
pub fn load(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    repository: &Repository,
) -> Result<Loaded, Error> {
    let environment = std::env::vars_os().collect::<Vec<_>>();
    load_with(tool, config_dir, project, repository, environment)
}
fn catalog(settings: &Settings) -> Result<Value, Error> {
    let configured = settings
        .get::<Option<Models>>("models")?
        .unwrap_or_default();
    let seeds = seed_models();
    let mut catalog = Vec::new();
    for provider in provider_table(settings)? {
        let seeded = seeds.iter().map(|(alias, entry)| (alias, entry));
        let added = configured.iter().map(|entry| (&entry.short, entry));
        let models = seeded
            .chain(added)
            .filter(|(_, entry)| entry.provider == provider.name)
            .map(|(alias, entry)| json!([alias, entry.id, entry.released]))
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
    Ok(json!(catalog))
}
pub fn model_catalog(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    repository: &Repository,
) -> Result<Value, Error> {
    let loaded = load(tool, config_dir, project, repository)?;
    catalog(&loaded.configuration.config)
}
fn doctor_fields(
    tool: &str,
    loaded: &Loaded,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<serde_json::Map<String, Value>, Error> {
    let mut providers = provider_rows(&loaded.configuration)?;
    let model = loaded.configuration.config.get::<String>("model")?;
    let configured = loaded.configuration.config.get::<Models>("models")?;
    match candidates(&model, &configured, &providers, &seed_models()) {
        Ok(ordered) => providers.sort_by_key(|provider| {
            ordered
                .iter()
                .position(|(candidate, _)| candidate.name == provider.name)
                .unwrap_or(usize::MAX)
        }),
        Err(Error::Failure {
            id: "types.unknown_short_name",
            ..
        }) => {}
        Err(failure) => return Err(failure),
    }
    let keys = detected_keys(
        &providers,
        &loaded.environment,
        &loaded.repository.root,
        keyring,
    )?;
    let mut fields = serde_json::Map::new();
    fields.insert("settings".into(), json!(loaded.configuration.rows));
    fields.insert("files".into(), json!(loaded.configuration.files));
    fields.insert("log_root".into(), json!(log_root(tool)?));
    fields.insert("keys".into(), json!(keys));
    Ok(fields)
}
fn doctor_report(
    tool: &str,
    loaded: &Loaded,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<Value, Error> {
    Ok(Value::Object(doctor_fields(tool, loaded, keyring)?))
}
pub fn doctor(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    repository: &Repository,
) -> Result<Value, Error> {
    let loaded = load(tool, config_dir, project, repository)?;
    doctor_report(tool, &loaded, &os_keyring)
}

#[cfg(test)]
mod selection_tests {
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
    /// Options over a temp config directory holding `sc-agent.json` with `file`.
    fn options(
        root: &TempRoot,
        file: &Value,
        model: &str,
        environment: Vec<(OsString, OsString)>,
        base_url: Option<&str>,
    ) -> Result<Options, Box<dyn std::error::Error>> {
        fs::write(root.0.join("sc-agent.json"), file.to_string())?;
        let configuration = config("sc-test", None, Some(&root.0), &environment, None, &[])?;
        Ok(Options {
            environment,
            settings: configuration.config,
            model: model.into(),
            agent_role: "tester".into(),
            timeout: None,
            base_url: base_url.map(str::to_owned),
            root: root.0.clone(),
            log_root: root.0.clone(),
            repo: "repo".into(),
            cache: true,
        })
    }
    fn parts(selected: &Selected) -> (String, Option<String>) {
        selected
            .target
            .with_send_parts(|endpoint, key| {
                Ok::<_, Error>((endpoint.to_owned(), key.map(str::to_owned)))
            })
            .unwrap_or_default()
    }
    fn failure_id(failure: &Error) -> &'static str {
        let Error::Failure { id, .. } = failure;
        id
    }

    #[test]
    fn default_transient_statuses_retry_busy_but_not_500() {
        let rules = default_rules();
        for status in [429, 502, 503, 504, 529] {
            assert!(
                rules
                    .transient
                    .iter()
                    .any(|(range, _)| range.contains(&status)),
                "{status}"
            );
        }
        assert!(
            !rules
                .transient
                .iter()
                .any(|(range, _)| range.contains(&500))
        );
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
                    json!({"short":"bad", "provider": "typesafe", "id": "model", "released":"2026-01-01", "retry": retry})
                };
                fs::write(
                    root.0.join("sc-agent.json"),
                    if section == "providers" {
                        json!({section: {"bad": row}})
                    } else {
                        json!({section: [row]})
                    }
                    .to_string(),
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
    fn row(provider: &str, id: &str, released: &str) -> ModelEntry {
        ModelEntry {
            short: "jev".into(),
            provider: provider.into(),
            id: id.into(),
            released: released.into(),
            timeout_secs: None,
            retry: None,
        }
    }

    #[test]
    fn a_short_name_resolves_to_its_newest_row_and_a_configured_row_overrides() -> Test {
        let providers = seed_providers();
        let seeds = vec![
            ("jev".to_owned(), row("typesafe", "jev-old", "2026-01-01")),
            ("jev".to_owned(), row("openrouter", "jev-new", "2026-06-01")),
            ("jev".to_owned(), row("together", "jev-mid", "2026-03-01")),
        ];
        let found = candidates("jev", &Models::new(), &providers, &seeds)?;
        let ids = found.iter().map(|(_, r)| r.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids, ["jev-new"]);
        let by_id = candidates("jev-mid", &Models::new(), &providers, &seeds)?;
        assert_eq!(by_id.len(), 1);

        let configured = vec![row("anthropic", "mine", "2026-11-01")];
        let found = candidates("jev", &configured, &providers, &seeds)?;
        assert_eq!(found.len(), 1);
        assert!(matches!(found.first(), Some((p, r)) if p.name == "anthropic" && r.id == "mine"));
        Ok(())
    }

    #[test]
    fn newest_date_is_chosen_before_keyless_preference() -> Test {
        let root = TempRoot::new()?;
        let file = json!({"models": [
            {"short":"choice", "provider":"laya", "id":"old", "released":"2026-01-01"},
            {"short":"choice", "provider":"openai", "id":"new", "released":"2026-02-01"}
        ]});
        let options = options(
            &root,
            &file,
            "choice",
            env(&[("OPENAI_API_KEY", "key")]),
            None,
        )?;
        let selected = select(&options, &nothing)?;
        assert_eq!(
            (selected.provider.as_str(), selected.model.as_str()),
            ("openai", "new")
        );
        Ok(())
    }

    #[test]
    fn keyless_base_url_override_is_allowed() -> Test {
        let root = TempRoot::new()?;
        let options = options(
            &root,
            &json!({}),
            "laya",
            env(&[]),
            Some("http://other.test/v1"),
        )?;
        assert_eq!(
            parts(&select(&options, &nothing)?),
            ("http://other.test/v1".into(), None)
        );
        Ok(())
    }

    #[test]
    fn invalid_provider_and_model_rows_are_rejected() -> Test {
        let root = TempRoot::new()?;
        for file in [
            json!({"providers":{"bad":{"base_url":"", "wire":"systemone", "timeout_secs":1}}}),
            json!({"models":[{"short":"bad", "provider":"laya", "id":"bad"}]}),
            json!({"models":[{"short":"bad", "provider":"laya", "id":"bad", "released":"2026-02-30"}]}),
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
    fn equal_release_dates_keep_provider_table_order() -> Test {
        let found = candidates("haiku", &Models::new(), &seed_providers(), &seed_models())?;
        let names = found
            .iter()
            .map(|(p, _)| p.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["anthropic", "openrouter", "together", "nous"]);
        let unknown = candidates("nope", &Models::new(), &seed_providers(), &seed_models());
        assert!(unknown.is_err_and(|e| failure_id(&e) == "types.unknown_short_name"));
        Ok(())
    }

    #[test]
    fn jev_selects_the_seed_row_and_looks_its_key_up_once() -> Test {
        let root = TempRoot::new()?;
        let options = options(
            &root,
            &json!({}),
            "jev",
            env(&[("TYPESAFE_API_KEY", "k1")]),
            None,
        )?;
        static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
        LOOKUPS.store(0, Ordering::Relaxed);
        let selected = select(&options, &|_| {
            LOOKUPS.fetch_add(1, Ordering::Relaxed);
            Ok(String::new())
        })?;
        assert_eq!(selected.provider.as_str(), "typesafe");
        assert_eq!(selected.model, "jev-latest");
        assert!(matches!(selected.wire, Wire::Jev));
        assert_eq!(selected.timeout, Duration::from_secs(120));
        assert_eq!(selected.policy.max_sends, 5);
        assert_eq!(
            parts(&selected),
            (
                "https://api.typesafe.ai/v1".to_owned(),
                Some("k1".to_owned())
            )
        );
        assert_eq!(
            LOOKUPS.load(Ordering::Relaxed),
            0,
            "the environment answered; the keyring was not asked"
        );
        Ok(())
    }

    #[test]
    fn a_configured_model_row_overrides_jev_and_its_row_sets_timeout_and_retry() -> Test {
        let root = TempRoot::new()?;
        let file = json!({"models": [{"short":"jev", "provider": "openrouter", "id": "x/jev", "released":"2026-12-01", "timeout_secs": 7.5,
            "retry": {"max_sends": 2}}]});
        let options = options(
            &root,
            &file,
            "jev",
            env(&[("OPENROUTER_API_KEY", "k2")]),
            None,
        )?;
        let selected = select(&options, &nothing)?;
        assert_eq!(selected.provider.as_str(), "openrouter");
        assert_eq!(selected.model, "x/jev");
        assert_eq!(selected.timeout, Duration::from_secs_f64(7.5));
        assert_eq!(selected.policy.max_sends, 2);
        assert_eq!(selected.policy.backoff, default_backoff());
        Ok(())
    }

    #[test]
    fn the_first_provider_whose_key_is_held_wins_and_missing_keys_keep_context() -> Test {
        let root = TempRoot::new()?;
        let held = options(
            &root,
            &json!({}),
            "haiku",
            env(&[("TOGETHER_API_KEY", "t")]),
            None,
        )?;
        let selected = select(&held, &nothing)?;
        assert_eq!(selected.provider.as_str(), "together");
        assert_eq!(selected.model, "anthropic/claude-haiku-5-5");

        let none = options(&root, &json!({}), "haiku", env(&[]), None)?;
        let failure = select(&none, &nothing).err().ok_or("no key must fail")?;
        assert_eq!(failure_id(&failure), "secrets.key_missing");
        assert!(
            failure.to_string().contains("ANTHROPIC_API_KEY"),
            "{failure}"
        );
        Ok(())
    }

    #[test]
    fn a_keyless_candidate_beats_a_keyed_one_and_is_never_looked_up() -> Test {
        let root = TempRoot::new()?;
        let options = options(
            &root,
            &json!({}),
            "x",
            env(&[("ANTHROPIC_API_KEY", "held")]),
            None,
        )?;
        let providers = seed_providers();
        let pick = |name: &str| providers.iter().find(|p| p.name == name).cloned();
        let (Some(keyed), Some(keyless)) = (pick("anthropic"), pick("laya")) else {
            return Err("seed providers missing".into());
        };
        let runner = json!({"decider_4b": {"host": "localhost", "port": 9}});
        let options = Options {
            settings: Settings {
                values: runner,
                tool: "sc-test".into(),
            },
            ..options
        };
        let seam = |_: &str| -> Result<String, KeyringError> { Err(KeyringError::Timeout) };
        let found = vec![
            (keyed.clone(), row("anthropic", "keyed", "2026-01-01")),
            (keyless, row("laya", "keyless", "2026-01-01")),
        ];
        let picked = resolve(found, &options, &seam)?;
        assert!(picked.key.is_none());
        assert_eq!(picked.row.id, "keyless");
        assert_eq!(picked.endpoint, "http://localhost:11435/v1");
        Ok(())
    }

    #[test]
    fn a_provider_added_purely_by_configuration_is_selectable() -> Test {
        let root = TempRoot::new()?;
        let file = json!({
            "providers": {"acme": {"base_url": "https://acme.test/v1", "wire": "chat/completions",
                "key": "ACME_KEY", "timeout_secs": 30, "retry": {"max_sends": 4}}},
            "models": [{"short":"zed", "provider": "acme", "id": "acme/zed", "released":"2026-12-01", "retry": {"max_sends": 3}}],
        });
        let options = options(&root, &file, "zed", env(&[("ACME_KEY", "ak")]), None)?;
        let selected = select(&options, &nothing)?;
        assert_eq!(selected.provider.as_str(), "acme");
        assert_eq!(selected.model, "acme/zed");
        assert!(matches!(selected.wire, Wire::Chat));
        assert_eq!(selected.timeout, Duration::from_secs(30));
        assert_eq!(selected.policy.max_sends, 3);
        assert_eq!(
            parts(&selected),
            ("https://acme.test/v1".to_owned(), Some("ak".to_owned()))
        );
        let table = provider_table(&options.settings)?;
        assert!(table.iter().any(|p| p.name == "acme"));
        assert!(table.iter().any(|p| p.name == "typesafe"), "seeds remain");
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
    fn a_model_naming_an_unknown_provider_fails_when_selected() -> Test {
        let root = TempRoot::new()?;
        let options = options(
            &root,
            &json!({"models": [{"short":"zed", "provider":"ghost", "id":"g", "released":"2026-01-01"}]}),
            "zed",
            env(&[]),
            None,
        )?;
        let failure = select(&options, &nothing)
            .err()
            .ok_or("missing provider accepted")?;
        assert_eq!(failure_id(&failure), "config.provider_missing");
        assert!(failure.to_string().contains("ghost"));
        Ok(())
    }

    #[test]
    fn a_paid_provider_key_never_goes_to_an_override() -> Test {
        let root = TempRoot::new()?;
        let held = env(&[("TYPESAFE_API_KEY", "k")]);
        static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
        LOOKUPS.store(0, Ordering::Relaxed);
        let counting = |_: &str| {
            LOOKUPS.fetch_add(1, Ordering::Relaxed);
            Ok(String::new())
        };
        let remote = options(
            &root,
            &json!({}),
            "jev",
            held.clone(),
            Some("http://example.test/v1"),
        )?;
        let failure = select(&remote, &counting)
            .err()
            .ok_or("plain http must fail")?;
        assert_eq!(failure_id(&failure), "config.key_endpoint");
        assert!(!failure.to_string().contains("\"k\""));
        for refused in [
            "http://127.0.0.1:9/v1",
            "http://localhost:9/v1",
            "http://[::1]:9/v1",
            "https://example.test/v1",
        ] {
            let options = options(&root, &json!({}), "jev", held.clone(), Some(refused))?;
            assert_eq!(
                select(&options, &counting).err().as_ref().map(failure_id),
                Some("config.key_endpoint")
            );
        }
        let built_in = options(&root, &json!({}), "jev", held, None)?;
        assert_eq!(
            parts(&select(&built_in, &counting)?),
            ("https://api.typesafe.ai/v1".into(), Some("k".into()))
        );
        assert_eq!(LOOKUPS.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[test]
    fn paid_provider_key_is_not_given_to_https_override() -> Test {
        let root = TempRoot::new()?;
        let opts = options(
            &root,
            &json!({}),
            "jev",
            env(&[("TYPESAFE_API_KEY", "test-key")]),
            Some("https://other.example/v1"),
        )?;
        let selected = select(&opts, &nothing);
        assert!(
            selected.is_err(),
            "paid key was accepted for an override endpoint"
        );
        let configured = options(
            &root,
            &json!({"providers": {"typesafe": {"base_url": "https://other.example/v1", "wire": "systemone", "key": "TYPESAFE_API_KEY", "timeout_secs": 30}}}),
            "jev",
            env(&[("TYPESAFE_API_KEY", "test-key")]),
            None,
        );
        assert!(
            configured
                .err()
                .is_some_and(|e| e.to_string().contains("config.provider_exists"))
        );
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
    fn detected_keys_list_holders_in_table_order_with_source_and_no_value() -> Test {
        let root = TempRoot::new()?;
        fs::write(root.0.join(".env"), "ANTHROPIC_API_KEY=file-secret\n")?;
        let environment = env(&[("OPENAI_API_KEY", "env-secret")]);
        let ring = |variable: &str| {
            Ok::<_, KeyringError>(if variable == "NOUS_API_KEY" {
                "ring-secret".into()
            } else {
                String::new()
            })
        };
        let found = detected_keys(&seed_providers(), &environment, &root.0, &ring)?;
        let listed = found
            .iter()
            .map(|d| (d.provider.as_str(), d.variable.as_str(), d.source))
            .collect::<Vec<_>>();
        assert_eq!(
            listed,
            [
                ("anthropic", "ANTHROPIC_API_KEY", KeySource::DotEnv),
                ("openai", "OPENAI_API_KEY", KeySource::Environment),
                ("nous", "NOUS_API_KEY", KeySource::Keyring),
            ]
        );
        let text = serde_json::to_string(&found)?;
        assert!(!text.contains("secret"), "{text}");
        Ok(())
    }

    #[test]
    fn missing_models_reports_listed_models_in_no_table_row() {
        let table = [
            row("openrouter", "a/one", "2026-01-01"),
            row("together", "a/two", "2026-01-01"),
        ];
        let listed = [
            ProviderModels {
                provider: "openrouter".into(),
                models: vec!["a/one".into(), "a/new".into(), "a/two".into()],
            },
            ProviderModels {
                provider: "together".into(),
                models: vec!["a/two".into()],
            },
        ];
        assert_eq!(
            missing_models(&listed, &table),
            [
                MissingModel {
                    provider: "openrouter".into(),
                    model: "a/new".into()
                },
                MissingModel {
                    provider: "openrouter".into(),
                    model: "a/two".into()
                },
            ]
        );
        assert!(missing_models(&[], &table).is_empty());
    }

    #[test]
    fn doctor_reports_settings_files_log_root_and_detected_keys() -> Test {
        let root = TempRoot::new()?;
        let repository = Repository {
            root: root.0.clone(),
            identity: "repo".into(),
        };
        let environment = env(&[("TYPESAFE_API_KEY", "doctor-secret")]);
        let loaded = load_with("sc-test", Some(&root.0), None, &repository, environment)?;
        assert_eq!(loaded.repository.identity, "repo");
        let report = doctor_report("sc-test", &loaded, &nothing)?;
        for field in ["settings", "files", "log_root", "keys"] {
            assert!(report.get(field).is_some(), "{field}");
        }
        assert_eq!(
            report["keys"],
            json!([{"provider": "typesafe", "variable": "TYPESAFE_API_KEY", "source": "Environment"}])
        );
        assert!(!report.to_string().contains("doctor-secret"));
        Ok(())
    }

    #[test]
    fn doctor_lists_keys_in_default_model_candidate_order_then_remaining() -> Test {
        let root = TempRoot::new()?;
        fs::write(
            root.0.join("sc-agent.json"),
            json!({"model": "custom", "models": [{"short":"custom", "provider": "openrouter", "id": "vendor/custom", "released":"2026-12-01"}]}).to_string(),
        )?;
        let repository = Repository {
            root: root.0.clone(),
            identity: "repo".into(),
        };
        let environment = env(&[
            ("ANTHROPIC_API_KEY", "a"),
            ("OPENROUTER_API_KEY", "o"),
            ("TYPESAFE_API_KEY", "t"),
        ]);
        let loaded = load_with("sc-test", Some(&root.0), None, &repository, environment)?;
        let report = doctor_report("sc-test", &loaded, &nothing)?;
        let names = report["keys"]
            .as_array()
            .ok_or("missing keys")?
            .iter()
            .filter_map(|key| key["provider"].as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["openrouter", "typesafe", "anthropic"]);
        Ok(())
    }

    #[test]
    fn the_model_catalog_lists_seed_and_configured_rows_per_provider() -> Test {
        let root = TempRoot::new()?;
        let file = json!({"models": [{"short":"zed", "provider": "nous", "id": "n/zed", "released": "2026-11-20"}]});
        let options = options(&root, &file, "jev", env(&[]), None)?;
        let catalog = catalog(&options.settings)?;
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
    fn the_per_model_system_prompt_is_found_by_requested_name_or_short_name() -> Test {
        let root = TempRoot::new()?;
        let keys = env(&[("OPENAI_API_KEY", "k")]);
        let file = json!({"decidr": {"luna-system-prompt": "be brief", "gpt-6-luna-system-prompt": "exact"}});
        let by_short = select(
            &options(&root, &file, "luna", keys.clone(), None)?,
            &nothing,
        )?;
        assert_eq!(by_short.system.as_deref(), Some("be brief"));
        let by_id = select(
            &options(&root, &file, "gpt-6-luna", keys.clone(), None)?,
            &nothing,
        )?;
        assert_eq!(by_id.system.as_deref(), Some("exact"));
        let unset = select(&options(&root, &json!({}), "luna", keys, None)?, &nothing)?;
        assert_eq!(unset.system, None);
        Ok(())
    }

    #[test]
    fn a_caller_timeout_is_used_unclamped_else_the_model_then_provider_row() -> Test {
        let root = TempRoot::new()?;
        let keys = env(&[("OPENAI_API_KEY", "k")]);
        let file = json!({"models": [{"short":"luna", "provider": "openai", "id": "gpt-6-luna", "released":"2026-12-01", "timeout_secs": 7.5}]});
        let mut chosen = options(&root, &file, "luna", keys, None)?;
        assert_eq!(
            select(&chosen, &nothing)?.timeout,
            Duration::from_secs_f64(7.5)
        );
        chosen.timeout = Some(Duration::from_secs(900));
        assert_eq!(select(&chosen, &nothing)?.timeout, Duration::from_secs(900));
        chosen.timeout = Some(Duration::ZERO);
        assert_eq!(select(&chosen, &nothing)?.timeout, Duration::ZERO);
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
        let file = json!({"models":[{"short":"luna","provider":"openai","id":"my-luna","released":"2026-12-01"}]});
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
    fn model_rows_combine_global_project_and_environment_layers() -> Test {
        let global = TempRoot::new()?;
        let local = TempRoot::new()?;
        fs::write(
            global.0.join("sc-agent.json"),
            json!({"models":[{"short":"global-model","provider":"openai","id":"global-id","released":"2026-01-01"}]}).to_string(),
        )?;
        fs::write(
            local.0.join("sc-test.json"),
            json!({"models":[{"short":"project-model","provider":"nous","id":"project-id","released":"2026-02-01"}]}).to_string(),
        )?;
        let environment = env(&[(
            "SC_TEST_MODELS",
            r#"[{"short":"env-model","provider":"together","id":"env-id","released":"2026-03-01"}]"#,
        )]);
        let configuration = config(
            "sc-test",
            Some(&local.0),
            Some(&global.0),
            &environment,
            None,
            &[],
        )?;
        let models = configuration.config.get::<Models>("models")?;
        for (short, provider_name) in [
            ("global-model", "openai"),
            ("project-model", "nous"),
            ("env-model", "together"),
        ] {
            let found = candidates(short, &models, &seed_providers(), &seed_models())?;
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].0.name, provider_name);
        }
        Ok(())
    }

    #[test]
    fn more_specific_model_row_replaces_the_same_short_and_provider() -> Test {
        let global = TempRoot::new()?;
        let local = TempRoot::new()?;
        let row =
            json!({"short":"same","provider":"openai","id":"same-id","released":"2026-01-01"});
        fs::write(
            global.0.join("sc-agent.json"),
            json!({"models":[row.clone()]}).to_string(),
        )?;
        fs::write(
            local.0.join("sc-test.json"),
            json!({"models":[{"short":"same","provider":"openai","id":"local-id","released":"2026-02-01"}]}).to_string(),
        )?;

        let configuration = config("sc-test", Some(&local.0), Some(&global.0), &[], None, &[])?;
        let models = configuration.config.get::<Models>("models")?;
        let matches = models
            .iter()
            .filter(|model| model.short == "same")
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, "local-id");
        Ok(())
    }

    #[test]
    fn a_key_set_nowhere_is_not_detected() -> Test {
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
        let providers = seed_providers();
        let root = TempRoot::new()?;
        let no_entry = |_: &str| -> Result<String, KeyringError> { Ok(String::new()) };
        assert!(detected_keys(&providers, &[], &root.0, &no_entry)?.is_empty());
        let denied =
            |_: &str| -> Result<String, KeyringError> { Err(KeyringError::Read("denied".into())) };
        assert!(detected_keys(&providers, &[], &root.0, &denied).is_err());
        Ok(())
    }

    #[test]
    fn cache_defaults_to_true_and_a_file_can_set_false() -> Test {
        let root = TempRoot::new()?;
        let default = options(&root, &json!({}), "jev", Vec::new(), None)?;
        assert!(default.settings.get::<bool>("cache")?);
        let off = options(&root, &json!({"cache": false}), "jev", Vec::new(), None)?;
        assert!(!off.settings.get::<bool>("cache")?);
        Ok(())
    }

    #[test]
    fn doctor_warnings_lists_unlisted_models_and_separates_unchecked_providers() -> Test {
        let mut providers = Vec::new();
        let entry = |name: &str, key: Option<&str>| ProviderEntry {
            name: name.into(),
            key: key.map(str::to_owned),
            ..seed_providers()[0].clone()
        };
        providers.extend([
            entry("a", Some("A_KEY")),
            entry("none", Some("NONE_KEY")),
            entry("keyless", None),
            entry("locked", Some("LOCKED_KEY")),
        ]);
        let models = vec![row("a", "known", "2026-01-01")];
        let fetch = |p: &ProviderEntry| match p.name.as_str() {
            "a" => Ok(vec!["known".to_owned(), "new".to_owned()]),
            "none" => Err(error("secrets.key_missing", "absent")),
            "locked" => Err(error("secrets.keyring_timeout", "waiting")),
            other => Err(error("test.unexpected", other)),
        };
        let (warnings, unchecked) = doctor_warnings(&providers, &models, &fetch)?;
        assert_eq!(
            warnings,
            vec![MissingModel {
                provider: "a".into(),
                model: "new".into()
            }]
        );
        assert_eq!(
            unchecked,
            vec![
                json!({"provider": "locked", "id": "secrets.keyring_timeout", "message": "waiting"})
            ]
        );
        let broken = |_: &ProviderEntry| Err(error("http.network", "down"));
        assert!(doctor_warnings(&providers, &models, &broken).is_err());
        Ok(())
    }
}

pub fn workers(value: impl TryInto<usize>) -> Result<usize, Error> {
    NonZeroUsize::new(value.try_into().unwrap_or(0))
        .map(NonZeroUsize::get)
        .ok_or_else(|| error("decidr.invalid_workers", "workers must be positive"))
}

#[derive(Default)]
pub struct RunArgs {
    pub tool: String,
    pub agent_role: String,
    pub model: Option<String>,
    pub project: Option<String>,
    pub config_dir: Option<PathBuf>,
    pub timeout_secs: Option<f64>,
    pub workers: Option<i64>,
    pub base_url: Option<String>,
}

/// Everything `plan_run` needs besides the files.
pub struct PlanInput<'a> {
    pub args: RunArgs,
    pub repository: &'a Repository,
    pub tool_version: String,
    pub mode: String,
    pub environment: Vec<(OsString, OsString)>,
    /// `Some` replaces the `cache` setting in the plan (the wheel's stamp); `None` keeps it.
    pub cache: Option<bool>,
}

/// What a run needs before any key or the project is known: validated options and the candidate
/// provider rows. The public fields are the run's fixed values for the roots to read.
#[derive(Clone)]
pub struct RunPlan {
    pub workers: usize,
    pub cache: bool,
    pub repo: String,
    pub agent_role: String,
    pub tool: String,
    pub tool_version: String,
    pub mode: String,
    options: Options,
    found: Vec<(ProviderEntry, ModelEntry)>,
}

/// The provider selection and project of one send.
pub struct ResolvedRun {
    pub selected: Selected,
    pub project: String,
}

/// Load configuration, apply and validate the caller's options and find the candidate providers.
/// Reads no key and no project: it never calls the keyring.
///
/// # Errors
/// Configuration, `decidr.invalid_workers`, `decidr.invalid_request_timeout` (the caller's
/// `timeout_secs`), `types.unknown_short_name`, `types.unknown_provider`, `config.invalid`.
pub fn plan_run(input: PlanInput<'_>) -> Result<RunPlan, Error> {
    let PlanInput {
        args,
        repository,
        tool_version,
        mode,
        environment,
        cache: stamped_cache,
    } = input;
    let loaded = load_with(
        &args.tool,
        args.config_dir.as_deref(),
        args.project.as_deref(),
        repository,
        environment,
    )?;
    let log_root = log_root_from(&args.tool, &loaded.environment)?;
    let mut settings = loaded.configuration.config;
    if let Some(count) = args.workers
        && let Some(value) = settings.values.get_mut("workers")
    {
        *value = json!(workers(count)?);
    }
    let default_model = settings.get::<String>("model");
    let model = match args.model {
        Some(model) => model,
        None => default_model?,
    };
    let timeout = args
        .timeout_secs
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|e| error("decidr.invalid_request_timeout", e))?;
    let cache = settings.get::<bool>("cache")?;
    let count = workers(settings.get::<usize>("workers")?)?;
    let options = Options {
        environment: loaded.environment,
        settings,
        model,
        agent_role: args.agent_role,
        timeout,
        base_url: args.base_url,
        root: repository.root.clone(),
        log_root,
        repo: repository.identity.clone(),
        cache,
    };
    let found = found_for(&options)?;
    Ok(RunPlan {
        workers: count,
        cache: stamped_cache.unwrap_or(cache),
        repo: options.repo.clone(),
        agent_role: options.agent_role.clone(),
        tool: args.tool,
        tool_version,
        mode,
        options,
        found,
    })
}

impl RunPlan {
    /// The project check (`config.missing_project`, REQ-SAG-0021) first, then the provider and key
    /// selection (REQ-SAG-0102, REQ-SAG-0103) and the provider timeout.
    ///
    /// # Errors
    /// `config.missing_project`, `decidr.invalid_provider_timeout`, and every `select` failure.
    pub fn resolve(&self, keyring: &KeyringFn) -> Result<ResolvedRun, Error> {
        let project = self.options.settings.project_required()?.to_owned();
        let selected = select_found(self.found.clone(), &self.options, keyring)?;
        Ok(ResolvedRun { selected, project })
    }

    /// Whether the next send resolves to `provider`; the project is not checked.
    ///
    /// # Errors
    /// The selection failures of `resolve`.
    pub fn sends_to(&self, provider: &str, keyring: &KeyringFn) -> Result<bool, Error> {
        select_found(self.found.clone(), &self.options, keyring)
            .map(|selected| selected.provider.as_str() == provider)
    }
}

/// What the doctor root needs to send one provider's models request.
pub struct Probe {
    pub wire: Wire,
    pub target: Target,
    pub timeout: Duration,
}

pub struct DoctorInput<'a> {
    pub tool: &'a str,
    pub config_dir: Option<&'a Path>,
    pub project: Option<&'a str>,
    pub repository: &'a Repository,
    pub keyring: &'a KeyringFn,
}

fn probe(
    provider: &ProviderEntry,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &KeyringFn,
) -> Result<Probe, Error> {
    let variable = provider.key.as_deref();
    if let Some(variable) = variable {
        check_key_destination(variable, &provider.base_url)?;
    }
    let target = Target::from_preflight(provider.base_url.clone(), || {
        variable
            .map(|variable| key(variable, environment, root, keyring))
            .transpose()
    })?;
    let timeout = Duration::try_from_secs_f64(provider.timeout_secs)
        .map_err(|e| error("decidr.invalid_provider_timeout", e))?;
    Ok(Probe {
        wire: provider.wire,
        target,
        timeout,
    })
}

/// REQ-SAG-0503: the doctor report plus `warnings` and `unchecked`. Every seed provider and
/// model row, as overridden by configuration, is checked. `fetch` only sends the models request
/// and returns the listed ids; key lookup and the timeout are done here.
///
/// # Errors
/// Configuration and key failures per `doctor_warnings`, and whatever `fetch` returns.
pub fn doctor_with_warnings(
    input: &DoctorInput<'_>,
    fetch: &dyn Fn(&Probe) -> Result<Vec<String>, Error>,
) -> Result<Value, Error> {
    let loaded = load(
        input.tool,
        input.config_dir,
        input.project,
        input.repository,
    )?;
    let mut fields = doctor_fields(input.tool, &loaded, input.keyring)?;
    let providers = provider_rows(&loaded.configuration)?;
    let models = model_rows(&loaded.configuration)?;
    let root = &loaded.repository.root;
    let (warnings, unchecked) = doctor_warnings(&providers, &models, &|provider| {
        fetch(&probe(provider, &loaded.environment, root, input.keyring)?)
    })?;
    fields.insert("warnings".into(), json!(warnings));
    fields.insert("unchecked".into(), json!(unchecked));
    Ok(Value::Object(fields))
}

#[cfg(test)]
mod resolve_tests {
    use super::*;
    use std::{
        cell::RefCell,
        fs, io,
        sync::atomic::{AtomicUsize, Ordering},
    };

    type Test = Result<(), Box<dyn std::error::Error>>;

    struct Dir(PathBuf);
    impl Dir {
        fn new(file: &Value) -> io::Result<Self> {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "sc-agent-config-resolve-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path)?;
            fs::write(path.join("sc-agent.json"), file.to_string())?;
            Ok(Self(path))
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn any_key(_: &str) -> Result<String, KeyringError> {
        Ok("test-key".into())
    }
    fn repository(dir: &Dir) -> Repository {
        Repository {
            root: dir.0.clone(),
            identity: "repo-id".into(),
        }
    }
    fn input<'a>(
        dir: &Dir,
        repository: &'a Repository,
        edit: impl FnOnce(&mut RunArgs),
    ) -> PlanInput<'a> {
        let mut args = RunArgs {
            tool: "sc-resolve-test".into(),
            agent_role: "tester".into(),
            project: Some("proj".into()),
            config_dir: Some(dir.0.clone()),
            ..RunArgs::default()
        };
        edit(&mut args);
        PlanInput {
            args,
            repository,
            tool_version: "9.9".into(),
            mode: "send".into(),
            environment: Vec::new(),
            cache: None,
        }
    }
    fn id_of(failure: &Error) -> &'static str {
        let Error::Failure { id, .. } = failure;
        id
    }
    fn plan_id(plan: Result<RunPlan, Error>) -> Option<&'static str> {
        plan.err().as_ref().map(id_of)
    }

    #[test]
    fn plan_uses_injected_environment_not_process_credentials() -> Test {
        const CHILD: &str = "SC_PLAN_ENV_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "resolve_tests::plan_uses_injected_environment_not_process_credentials",
                ])
                .env(CHILD, "1")
                .env("TYPESAFE_API_KEY", "ambient-secret")
                .env("SC_RESOLVE_TEST_LOG_ROOT", "ambient-log-root")
                .output()?;
            assert!(
                output.status.success(),
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return Ok(());
        }
        let dir = Dir::new(&json!({}))?;
        let repo = repository(&dir);
        let mut given = input(&dir, &repo, |_| {});
        given.environment = vec![(
            "SC_RESOLVE_TEST_LOG_ROOT".into(),
            dir.0.as_os_str().to_owned(),
        )];
        let plan = plan_run(given)?;
        assert_eq!(plan.options.log_root, dir.0);
        let missing = |_: &str| -> Result<String, KeyringError> { Ok(String::new()) };
        assert_eq!(
            plan.resolve(&missing).err().as_ref().map(id_of),
            Some("secrets.key_missing")
        );
        Ok(())
    }

    #[test]
    fn doctor_probe_refuses_plain_http_key_before_fetch() -> Test {
        let dir = Dir::new(&json!({}))?;
        let provider = ProviderEntry {
            name: "remote".into(),
            base_url: "http://example.com/v1".into(),
            wire: Wire::Jev,
            key: Some("REMOTE_KEY".into()),
            timeout_secs: 1.0,
            retry: no_retry(),
        };
        let sends = AtomicUsize::new(0);
        let result = doctor_warnings(&[provider], &[], &|provider| {
            let _probe = probe(provider, &[], &dir.0, &any_key)?;
            sends.fetch_add(1, Ordering::Relaxed);
            Ok(Vec::new())
        });
        assert_eq!(
            result.err().as_ref().map(id_of),
            Some("http.key_on_plain_http")
        );
        assert_eq!(sends.load(Ordering::Relaxed), 0);
        let mut paid = seed_providers()
            .into_iter()
            .find(|p| p.name == "typesafe")
            .ok_or("missing typesafe")?;
        paid.base_url = "https://other.example/v1".into();
        let result = doctor_warnings(&[paid], &[], &|provider| {
            let _probe = probe(provider, &[], &dir.0, &any_key)?;
            sends.fetch_add(1, Ordering::Relaxed);
            Ok(Vec::new())
        });
        assert!(result.is_ok());
        assert_eq!(sends.load(Ordering::Relaxed), 1);
        Ok(())
    }

    #[test]
    fn plan_holds_the_fixed_values_and_resolve_the_selection_and_project() -> Test {
        let dir = Dir::new(&json!({"workers": 3, "cache": false}))?;
        let repo = repository(&dir);
        let plan = plan_run(input(&dir, &repo, |a| {
            a.timeout_secs = Some(12.5);
        }))?;
        assert_eq!((plan.workers, plan.cache), (3, false));
        assert_eq!(
            [
                plan.repo.as_str(),
                &plan.agent_role,
                &plan.tool,
                &plan.tool_version,
                &plan.mode
            ],
            ["repo-id", "tester", "sc-resolve-test", "9.9", "send"]
        );
        let got = plan.resolve(&any_key)?;
        assert_eq!(got.project, "proj");
        assert!(!got.selected.policy.backoff.jitter);
        assert_eq!(got.selected.timeout, Duration::from_secs_f64(12.5));
        assert!(plan.sends_to(got.selected.provider.as_str(), &any_key)?);
        assert!(!plan.sends_to("no-such-provider", &any_key)?);
        Ok(())
    }

    #[test]
    fn plan_needs_no_project_and_never_calls_the_keyring() -> Test {
        let dir = Dir::new(&json!({}))?;
        let repo = repository(&dir);
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        let counted = std::sync::Arc::clone(&calls);
        let tripwire = move |_: &str| -> Result<String, KeyringError> {
            counted.fetch_add(1, Ordering::Relaxed);
            Err(KeyringError::from("must not be called".to_owned()))
        };
        let plan = plan_run(input(&dir, &repo, |a| {
            a.project = None;
        }))?;
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        // sends_to resolves the provider without the project check; it does need the key.
        let provider = plan
            .found
            .first()
            .map(|(p, _)| p.name.clone())
            .ok_or("none")?;
        assert!(plan.sends_to(&provider, &any_key)?);
        // resolve checks the project first, so the tripwire is not reached either.
        assert_eq!(
            plan.resolve(&tripwire).err().as_ref().map(id_of),
            Some("config.missing_project")
        );
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        Ok(())
    }

    #[test]
    fn plan_applies_the_workers_override_the_model_and_the_stamped_cache() -> Test {
        let dir = Dir::new(&json!({"workers": 3}))?;
        let repo = repository(&dir);
        let mut given = input(&dir, &repo, |a| {
            a.workers = Some(5);
            a.model = Some("luna".into());
        });
        given.cache = Some(false);
        let plan = plan_run(given)?;
        assert_eq!((plan.workers, plan.cache), (5, false));
        assert_eq!(plan.resolve(&any_key)?.selected.provider.as_str(), "openai");
        Ok(())
    }

    #[test]
    fn plan_rejects_bad_arguments_without_a_project_or_key() -> Test {
        let dir = Dir::new(&json!({}))?;
        let repo = repository(&dir);
        let unknown = plan_run(input(&dir, &repo, |a| {
            a.model = Some("no-such-model".into());
            a.project = None;
        }));
        assert_eq!(plan_id(unknown), Some("types.unknown_short_name"));
        let none = plan_run(input(&dir, &repo, |a| {
            a.workers = Some(0);
        }));
        assert_eq!(plan_id(none), Some("decidr.invalid_workers"));
        let timeout = plan_run(input(&dir, &repo, |a| {
            a.timeout_secs = Some(-1.0);
        }));
        assert_eq!(plan_id(timeout), Some("decidr.invalid_request_timeout"));
        Ok(())
    }

    #[test]
    fn a_bad_provider_row_timeout_is_found_by_resolve_with_the_provider_id() -> Test {
        let rows = Dir::new(&json!({"providers": {"custom": {
            "base_url": "https://example.test/v1", "wire": "systemone", "key": "CUSTOM_KEY",
            "timeout_secs": -5}}, "models":[{"short":"bad", "provider":"custom", "id":"bad", "released":"2026-12-01"}]}))?;
        let repo = repository(&rows);
        let plan = plan_run(input(&rows, &repo, |a| {
            a.model = Some("bad".into());
        }))?;
        assert_eq!(
            plan.resolve(&any_key).err().as_ref().map(id_of),
            Some("decidr.invalid_provider_timeout")
        );
        Ok(())
    }

    #[test]
    fn resolve_reports_the_missing_project_before_the_missing_key() -> Test {
        let dir = Dir::new(&json!({}))?;
        let repo = repository(&dir);
        let no_key = |_: &str| -> Result<String, KeyringError> { Ok(String::new()) };
        let plan = plan_run(input(&dir, &repo, |a| {
            a.project = None;
        }))?;
        assert_eq!(
            plan.resolve(&no_key).err().as_ref().map(id_of),
            Some("config.missing_project")
        );
        let mut with_project = plan_run(input(&dir, &repo, |_| {}))?;
        // This case has no credentials in any source, including the caller's environment.
        with_project.options.environment.clear();
        assert_eq!(
            with_project.resolve(&no_key).err().as_ref().map(id_of),
            Some("secrets.key_missing")
        );
        Ok(())
    }

    #[test]
    fn doctor_checks_seed_providers_and_seed_models_when_nothing_is_configured() -> Test {
        let dir = Dir::new(&json!({}))?;
        let repo = repository(&dir);
        let asked = RefCell::new(Vec::new());
        let input = DoctorInput {
            tool: "sc-resolve-test",
            config_dir: Some(&dir.0),
            project: None,
            repository: &repo,
            keyring: &any_key,
        };
        let report = doctor_with_warnings(&input, &|probe| {
            asked.borrow_mut().push(probe.timeout);
            Ok(vec!["brand-new-model".to_owned()])
        })?;
        let providers = seed_providers().iter().filter(|p| p.key.is_some()).count();
        assert!(providers > 0);
        assert_eq!(asked.borrow().len(), providers);
        let warnings = report["warnings"].as_array().ok_or("warnings")?;
        assert_eq!(warnings.len(), providers);
        assert!(warnings.iter().all(|w| w["model"] == "brand-new-model"));
        assert!(
            report["unchecked"]
                .as_array()
                .ok_or("unchecked")?
                .is_empty()
        );
        assert!(report["keys"].is_array());
        Ok(())
    }

    #[test]
    fn doctor_does_not_warn_about_a_seed_model_and_skips_a_missing_key() -> Test {
        let dir = Dir::new(&json!({}))?;
        let repo = repository(&dir);
        let seeded = seed_models().into_iter().next().ok_or("no seed")?.1;
        let missing = |_: &str| -> Result<String, KeyringError> { Ok(String::new()) };
        let input = DoctorInput {
            tool: "sc-resolve-test",
            config_dir: Some(&dir.0),
            project: None,
            repository: &repo,
            keyring: &any_key,
        };
        let report = doctor_with_warnings(&input, &|_| Ok(vec![seeded.id.clone()]))?;
        let named = report["warnings"].as_array().ok_or("warnings")?;
        assert!(
            named
                .iter()
                .all(|w| w["provider"] != seeded.provider || w["model"] != seeded.id)
        );
        let quiet = DoctorInput {
            keyring: &missing,
            ..input
        };
        let sent = RefCell::new(0);
        doctor_with_warnings(&quiet, &|_| {
            *sent.borrow_mut() += 1;
            Ok(Vec::new())
        })?;
        assert!(*sent.borrow() <= seed_providers().len());
        Ok(())
    }

    #[test]
    fn doctor_reports_a_bad_provider_timeout_with_the_provider_id() -> Test {
        let dir = Dir::new(&json!({"providers": {"acme": {
            "base_url": "https://acme.example/v1", "wire": "chat/completions",
            "key": "ACME_KEY", "timeout_secs": -1}}}))?;
        let repo = repository(&dir);
        let input = DoctorInput {
            tool: "sc-resolve-test",
            config_dir: Some(&dir.0),
            project: None,
            repository: &repo,
            keyring: &any_key,
        };
        let failed = doctor_with_warnings(&input, &|_| Ok(Vec::new()));
        assert_eq!(
            failed.err().as_ref().map(id_of),
            Some("decidr.invalid_provider_timeout")
        );
        Ok(())
    }
}
