mod constants;

use constants::{
    DEFAULT_MAX_SENDS, DEFAULT_REQUEST_TIMEOUT_SECS, OPEN_PROVIDERS, SEED_MODELS, SEED_PROVIDERS,
};
use sc_agent_types::{BackoffSettings, Error, Repository, ResponseRules, Wire, error};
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
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Settings {
    project: Option<String>,
    pub workers: NonZeroUsize,
    pub model: String,
    pub timeout_secs: f64,
    pub cache: bool,
    pub max_sends: NonZeroU32,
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

fn parse_models(value: Value) -> Result<Models, serde_json::Error> {
    serde_json::from_value(value)
}

fn configured_models(files: &[PathBuf]) -> Result<Vec<(ModelEntry, String)>, Error> {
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
            let parsed = parse_models(models.clone()).map_err(|failure| {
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

    let mut combined = Vec::with_capacity(rows.len());
    for (row, source) in rows {
        if let Some(existing) =
            combined
                .iter_mut()
                .find(|(existing, _): &&mut (ModelEntry, String)| {
                    existing.short == row.short && existing.provider == row.provider
                })
        {
            *existing = (row, source);
        } else {
            combined.push((row, source));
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
        Setting::new::<Value>("models", Some(json!([]))),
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
    let model_sources = configured_models(&files)?;
    let models = model_sources
        .iter()
        .map(|(model, _)| model.clone())
        .collect::<Models>();
    let mut resolved = layers
        .env([env_prefix])
        .alias("SC_PROJECT", ["project"])
        .flags(Value::Object(flags))
        .resolve()
        .map_err(config_error)?;
    if let Some(values) = resolved.value.as_object_mut() {
        values.insert(
            "models".into(),
            serde_json::to_value(models).map_err(|failure| error("config.invalid", failure))?,
        );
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
        if row.path.first().is_some_and(|part| part == "models") {
            continue;
        }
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
    let mut rows = rows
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
        .collect::<Vec<_>>();
    let mut short_counts = BTreeMap::new();
    for (model, _) in &model_sources {
        *short_counts.entry(model.short.clone()).or_insert(0usize) += 1;
    }
    for (model, source) in model_sources {
        let prefix = if short_counts.get(&model.short) == Some(&1) {
            format!("models.{}", model.short)
        } else {
            format!("models.{}.{}", model.short, model.provider)
        };
        for (field, value) in [
            ("provider", json!(model.provider)),
            ("id", json!(model.id)),
            ("released", json!(model.released)),
        ] {
            let value = match value {
                Value::String(text) => text,
                other => other.to_string(),
            };
            rows.push(json!({
                "path": format!("{prefix}.{field}"),
                "value": value,
                "source": source.clone()
            }));
        }
    }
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
fn catalog(configuration: &Configuration) -> Result<Value, Error> {
    let providers = provider_rows(configuration)?;
    let models = model_rows(configuration)?;
    let mut catalog = Vec::new();
    for provider in providers {
        let rows = models
            .iter()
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
            "models": rows,
        }));
    }
    Ok(json!(catalog))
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
    catalog(&configuration)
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
                let config_row = if section == "providers" {
                    json!({"base_url": "https://example.test/v1", "wire": "systemone", "timeout_secs": 1, "retry": retry})
                } else {
                    json!({"short":"bad", "provider": "typesafe", "id": "model", "released":"2026-01-01", "retry": retry})
                };
                let file = if section == "providers" {
                    json!({"providers": {"bad": config_row}})
                } else {
                    json!({"models": [config_row]})
                };
                fs::write(root.0.join("sc-agent.json"), file.to_string())?;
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
        fs::write(
            root.0.join("sc-agent.json"),
            json!({"models":{"bad":{"provider":"laya","id":"bad","released":"2026-01-01"}}})
                .to_string(),
        )?;
        let failure = config("sc-test", None, Some(&root.0), &[], None, &[])
            .err()
            .ok_or("keyed model object was accepted")?;
        assert_eq!(failure_id(&failure), "config.invalid");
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
        let file = json!({"models": [{"short":"zed", "provider": "nous", "id": "n/zed", "released": "2026-11-20"}]});
        fs::write(root.0.join("sc-agent.json"), file.to_string())?;
        let configuration = config("sc-test", None, Some(&root.0), &[], None, &[])?;
        let catalog = catalog(&configuration)?;
        let nous = catalog
            .as_array()
            .and_then(|rows| rows.iter().find(|r| r["name"] == "nous"))
            .ok_or("nous row absent")?;
        assert_eq!(nous["key"], "NOUS_API_KEY");
        assert_eq!(nous["open"], true);
        assert_eq!(catalog[0]["open"], false);
        assert_eq!(nous["models"].as_array().map(Vec::len), Some(3));
        assert_eq!(nous["models"][0], json!(["zed", "n/zed", "2026-11-20"]));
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
        let file = json!({"models":[{"short":"luna", "provider":"openai","id":"my-luna","released":"2026-12-01"}]});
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
        fs::write(
            global.0.join("sc-agent.json"),
            json!({"models":[{"short":"same", "provider":"openai","id":"same-id","released":"2026-01-01"}]}).to_string(),
        )?;
        fs::write(
            local.0.join("sc-test.json"),
            json!({"models":[{"short":"same", "provider":"openai","id":"local-id","released":"2026-02-01"}]}).to_string(),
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
}
