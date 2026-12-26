use crate::constants::{
    AUTH_STATUSES, DEFAULT_BACKOFF, QUOTA_MARKERS, QUOTA_STATUSES, TRANSIENT_STATUSES,
};
use crate::secrets::{KeyringFn, key, provider_target};
use sc_agent_config::{
    ModelEntry, ProviderEntry, Settings, load_configuration, project_flags, seed_models,
};
use sc_agent_types::{
    Error, Repository, ResponseRules, RetryPolicy, Selected, Target, contextual, error,
};
use serde_json::json;
use std::{ffi::OsString, num::NonZeroUsize, path::PathBuf, time::Duration};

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

#[derive(Clone)]
struct Options {
    environment: Vec<(OsString, OsString)>,
    settings: Settings,
    /// A per-run override (`--timeout-secs`, `Run(timeout_secs=)`): used as given, never clamped.
    /// `None` selects the model row's timeout, else the provider row's.
    timeout: Option<Duration>,
    base_url: Option<String>,
    root: PathBuf,
}
pub(crate) fn candidates(
    name: &str,
    configured: &[ModelEntry],
    providers: &[ProviderEntry],
    seeds: &[ModelEntry],
) -> Result<Vec<(ProviderEntry, ModelEntry)>, Error> {
    let rows = seeds
        .iter()
        .chain(configured)
        .filter(|row| row.short == name || row.id == name);
    let newest = rows
        .clone()
        .map(|row| &row.released)
        .max()
        .ok_or_else(|| error("types.unknown_short_name", name))?;
    rows.filter(|row| &row.released == newest)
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
        (Some(base), Some(_)) if !sc_agent_http::is_loopback(base) => {
            Err(error("config.key_endpoint", &provider.name))
        }
        (Some(base), _) => Ok(base.clone()),
        (None, _) => Ok(provider.base_url.clone()),
    }
}
/// Pick the candidate to send to: a keyless provider first, else the first whose key is held.
/// The endpoint check precedes the one key lookup for a candidate.
fn resolve<'a>(
    found: &'a [(ProviderEntry, ModelEntry)],
    options: &Options,
    keyring: &KeyringFn,
) -> Result<(&'a ProviderEntry, &'a ModelEntry, Target), Error> {
    let candidates = found
        .iter()
        .find(|(provider, _)| provider.key.is_none())
        .map_or(found, std::slice::from_ref);
    let mut last = None;
    for (provider, row) in candidates {
        let target = provider_target(
            endpoint(provider, options)?,
            provider.key.as_deref(),
            |variable| key(variable, &options.environment, &options.root, keyring),
        );
        match target {
            Ok(target) => return Ok((provider, row, target)),
            Err(mut failure) => {
                let Error::Failure { id, .. } = &failure;
                if matches!(*id, "http.network" | "http.key_on_plain_http") {
                    return Err(failure);
                }
                if let Some(mut previous) = last.take() {
                    // Missing keys add context without replacing an earlier failure.
                    if *id == "secrets.key_missing" {
                        std::mem::swap(&mut previous, &mut failure);
                    }
                    failure = contextual(failure, previous, None);
                }
                last = Some(failure);
            }
        }
    }
    Err(last.unwrap_or_else(|| error("types.unknown_short_name", &options.settings.model)))
}
fn retry_policy(provider: &ProviderEntry, row: &ModelEntry, settings: &Settings) -> RetryPolicy {
    let model = row.retry.as_ref();
    let provider = &provider.retry;
    let max_sends = model
        .and_then(|retry| retry.max_sends)
        .or(provider.max_sends)
        .unwrap_or(settings.max_sends);
    RetryPolicy {
        max_sends: max_sends.get(),
        rules: model
            .and_then(|retry| retry.rules.clone())
            .or_else(|| provider.rules.clone())
            .unwrap_or_else(default_rules),
        backoff: model
            .and_then(|retry| retry.backoff)
            .or(provider.backoff)
            .unwrap_or(DEFAULT_BACKOFF),
    }
}
/// The `decidr.<model>-system-prompt` setting for the requested name, else for the short name
/// of the selected row; `None` when neither is set (legacy `ask`).
fn system_prompt(settings: &Settings, name: &str, provider: &str, id: &str) -> Option<String> {
    let prompts = &settings.decidr;
    let seeds = seed_models();
    let short = seeds
        .iter()
        .find(|e| e.provider == provider && e.id == id)
        .map_or(name, |entry| entry.short.as_str());
    prompts
        .get(&format!("{name}-system-prompt"))
        .or_else(|| prompts.get(&format!("{short}-system-prompt")))
        .cloned()
}
/// The candidate rows for the requested model: needs neither a key nor the project.
fn found_for(options: &Options) -> Result<Vec<(ProviderEntry, ModelEntry)>, Error> {
    candidates(
        &options.settings.model,
        &options.settings.models,
        &options.settings.providers,
        &seed_models(),
    )
}
pub(crate) fn provider_timeout(seconds: f64) -> Result<Duration, Error> {
    Duration::try_from_secs_f64(seconds).map_err(|e| error("decidr.invalid_provider_timeout", e))
}

fn select_found(
    found: &[(ProviderEntry, ModelEntry)],
    options: &Options,
    keyring: &KeyringFn,
) -> Result<Selected, Error> {
    let (provider, row, target) = resolve(found, options, keyring)?;
    let timeout = match options.timeout {
        Some(timeout) => timeout,
        None => provider_timeout(row.timeout_secs.unwrap_or(provider.timeout_secs))?,
    };
    let system = system_prompt(
        &options.settings,
        &options.settings.model,
        &provider.name,
        &row.id,
    );
    let policy = retry_policy(provider, row, &options.settings);
    Ok(Selected {
        provider: provider.name.as_str().into(),
        wire: provider.wire,
        target,
        model: row.id.clone(),
        system,
        timeout,
        policy,
    })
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
    let mut flags = project_flags(args.project.as_deref());
    if let Some(count) = args.workers {
        let count = usize::try_from(count)
            .ok()
            .and_then(NonZeroUsize::new)
            .ok_or_else(|| error("decidr.invalid_workers", "workers must be positive"))?;
        flags.insert("workers".into(), json!(count));
    }
    if let Some(model) = args.model {
        flags.insert("model".into(), json!(model));
    }
    let timeout = args
        .timeout_secs
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|e| error("decidr.invalid_request_timeout", e))?;
    if let Some(seconds) = args.timeout_secs {
        flags.insert("timeout_secs".into(), json!(seconds));
    }
    let settings = load_configuration(
        &args.tool,
        args.config_dir.as_deref(),
        repository,
        &environment,
        flags,
    )?
    .config;
    let cache = settings.cache;
    let count = settings.workers.get();
    let options = Options {
        environment,
        settings,
        timeout,
        base_url: args.base_url,
        root: repository.root.clone(),
    };
    let found = found_for(&options)?;
    Ok(RunPlan {
        workers: count,
        cache: stamped_cache.unwrap_or(cache),
        repo: repository.identity.clone(),
        agent_role: args.agent_role,
        tool: args.tool,
        tool_version,
        mode,
        options,
        found,
    })
}

impl RunPlan {
    pub(crate) fn proxy(&self) -> Option<&str> {
        self.options.settings.proxy.as_deref()
    }

    pub(crate) fn environment(&self) -> &[(OsString, OsString)] {
        &self.options.environment
    }

    /// The project every response of this run is recorded under. Reads no key.
    ///
    /// # Errors
    /// `config.missing_project`.
    pub fn project(&self) -> Result<&str, Error> {
        self.options.settings.project_required()
    }

    /// The project check (`config.missing_project`, REQ-SAG-0021) first, then the provider and key
    /// selection (REQ-SAG-0102, REQ-SAG-0103) and the provider timeout.
    ///
    /// # Errors
    /// `config.missing_project`, `decidr.invalid_provider_timeout`, and every `select` failure.
    pub fn resolve(&self, keyring: &KeyringFn) -> Result<ResolvedRun, Error> {
        let project = self.project()?.to_owned();
        let selected = select_found(&self.found, &self.options, keyring)?;
        Ok(ResolvedRun { selected, project })
    }

    /// Whether the next send resolves to `provider`; the project is not checked.
    ///
    /// # Errors
    /// The selection failures of `resolve`.
    pub fn sends_to(&self, provider: &str, keyring: &KeyringFn) -> Result<bool, Error> {
        select_found(&self.found, &self.options, keyring)
            .map(|selected| selected.provider.as_str() == provider)
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    use crate::doctor::{
        DoctorInput, MissingModel, detected_keys, doctor_report, doctor_warnings,
        doctor_with_warnings,
    };
    use crate::secrets::{KeySource, KeyringError};
    use sc_agent_config::{load_configuration, project_flags};

    use crate::doctor::probe;
    use sc_agent_types::Wire;
    use serde_json::Value;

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

    fn select(options: &Options, keyring: &KeyringFn) -> Result<Selected, Error> {
        select_found(&found_for(options)?, options, keyring)
    }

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
        let repository = Repository {
            root: root.0.clone(),
            identity: "test".into(),
        };
        let mut settings = load_configuration(
            "sc-test",
            Some(&root.0),
            &repository,
            &environment,
            project_flags(None),
        )?
        .config;
        settings.model = model.into();
        Ok(Options {
            environment,
            settings,
            timeout: None,
            base_url: base_url.map(str::to_owned),
            root: root.0.clone(),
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
    fn seed_providers() -> Result<Vec<ProviderEntry>, Box<dyn std::error::Error>> {
        let root = TempRoot::new()?;
        let repository = Repository {
            root: root.0.clone(),
            identity: "test".into(),
        };
        Ok(load_configuration(
            "sc-test",
            Some(&root.0),
            &repository,
            &[],
            project_flags(None),
        )?
        .config
        .providers)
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
    fn a_short_name_resolves_to_its_newest_row_and_a_configured_row_overrides() -> Test {
        let providers = seed_providers()?;
        let seeds = vec![
            row("typesafe", "jev-old", "2026-01-01"),
            row("openrouter", "jev-new", "2026-06-01"),
            row("together", "jev-mid", "2026-03-01"),
        ];
        let found = candidates("jev", &[], &providers, &seeds)?;
        let ids = found.iter().map(|(_, r)| r.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids, ["jev-new"]);
        let by_id = candidates("jev-mid", &[], &providers, &seeds)?;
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
        let file = json!({"models": [{
            "short":"laya", "provider":"openai", "id":"new", "released":"2026-12-01"
        }]});
        let options = options(
            &root,
            &file,
            "laya",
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
    fn configured_rows_keep_duplicate_shorts_and_apply_provider_precedence() -> Test {
        let root = TempRoot::new()?;
        let file = json!({
            "providers": {
                "free": {
                    "base_url": "https://free.example.test/v1",
                    "wire": "chat/completions",
                    "timeout_secs": 30
                }
            },
            "models": [
                {"short":"shared", "provider":"openai", "id":"older", "released":"2026-11-01"},
                {"short":"shared", "provider":"anthropic", "id":"newer", "released":"2026-12-01"},
                {"short":"tie", "provider":"together", "id":"first", "released":"2026-12-01"},
                {"short":"tie", "provider":"openrouter", "id":"second", "released":"2026-12-01"},
                {"short":"free-choice", "provider":"openai", "id":"keyed", "released":"2026-12-01"},
                {"short":"free-choice", "provider":"free", "id":"keyless", "released":"2026-12-01"}
            ]
        });

        let newest = options(
            &root,
            &file,
            "shared",
            env(&[("ANTHROPIC_API_KEY", "anthropic-key")]),
            None,
        )?;
        let selected = select(&newest, &nothing)?;
        assert_eq!(
            (selected.provider.as_str(), selected.model.as_str()),
            ("anthropic", "newer")
        );

        let first_key = options(
            &root,
            &file,
            "tie",
            env(&[
                ("TOGETHER_API_KEY", "together-key"),
                ("OPENROUTER_API_KEY", "openrouter-key"),
            ]),
            None,
        )?;
        let selected = select(&first_key, &nothing)?;
        assert_eq!(
            (selected.provider.as_str(), selected.model.as_str()),
            ("together", "first")
        );

        let keyless = options(
            &root,
            &file,
            "free-choice",
            env(&[("OPENAI_API_KEY", "openai-key")]),
            None,
        )?;
        let selected = select(&keyless, &nothing)?;
        assert_eq!(
            (selected.provider.as_str(), selected.model.as_str()),
            ("free", "keyless")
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
    fn equal_release_dates_keep_provider_table_order() -> Test {
        let found = candidates("haiku", &[], &seed_providers()?, &seed_models())?;
        let names = found
            .iter()
            .map(|(p, _)| p.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["anthropic", "openrouter", "together", "nous"]);
        let unknown = candidates("nope", &[], &seed_providers()?, &seed_models());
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
        assert_eq!(selected.policy.backoff, DEFAULT_BACKOFF);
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
        let providers = seed_providers()?;
        let pick = |name: &str| providers.iter().find(|p| p.name == name).cloned();
        let (Some(keyed), Some(keyless)) = (pick("anthropic"), pick("laya")) else {
            return Err("seed providers missing".into());
        };
        let seam = |_: &str| -> Result<String, KeyringError> {
            Err(KeyringError::Read("keyring unavailable".into()))
        };
        let found = vec![
            (keyed.clone(), row("anthropic", "keyed", "2026-01-01")),
            (keyless, row("laya", "keyless", "2026-01-01")),
        ];
        let (_, row, target) = resolve(&found, &options, &seam)?;
        assert!(target.with_send_parts::<_, Error>(|_, key| Ok(key.is_none()))?);
        assert_eq!(row.id, "keyless");
        target.with_send_parts::<_, Error>(|endpoint, _| {
            assert_eq!(endpoint, "http://localhost:11435/v1");
            Ok(())
        })?;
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
        let table = &options.settings.providers;
        assert!(table.iter().any(|p| p.name == "acme"));
        assert!(table.iter().any(|p| p.name == "typesafe"), "seeds remain");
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
        let remote_tls = options(
            &root,
            &json!({}),
            "jev",
            held.clone(),
            Some("https://example.test/v1"),
        )?;
        assert_eq!(
            select(&remote_tls, &counting)
                .err()
                .as_ref()
                .map(failure_id),
            Some("config.key_endpoint")
        );
        for allowed in [
            "http://127.0.0.1:9/v1",
            "http://localhost:9/v1",
            "http://[::1]:9/v1",
        ] {
            let options = options(&root, &json!({}), "jev", held.clone(), Some(allowed))?;
            assert_eq!(
                parts(&select(&options, &counting)?),
                (allowed.into(), Some("k".into()))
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
        let found = detected_keys(&seed_providers()?, &environment, &root.0, &ring)?;
        let reported: Vec<_> = found.iter().map(|key| &key.report).collect();
        let listed = reported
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
        let text = serde_json::to_string(&reported)?;
        assert!(!text.contains("secret"), "{text}");
        Ok(())
    }

    #[test]
    fn missing_models_reports_listed_models_in_no_table_row() -> Test {
        let table = [
            row("openrouter", "a/one", "2026-01-01"),
            row("together", "a/two", "2026-01-01"),
        ];
        let providers: Vec<_> = seed_providers()?
            .into_iter()
            .filter(|p| matches!(p.name.as_str(), "openrouter" | "together"))
            .collect();
        let warnings = doctor_warnings(&providers, &table, &|provider| {
            let ids = if provider.name == "openrouter" {
                vec!["a/one", "a/new", "a/two"]
            } else {
                vec!["a/two"]
            };
            Ok(ids.into_iter().map(str::to_owned).collect())
        })?;
        assert_eq!(
            warnings,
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
        let empty = doctor_warnings(&[], &table, &|_| Ok(Vec::new()))?;
        assert!(empty.is_empty());
        Ok(())
    }

    #[test]
    fn doctor_reports_settings_files_and_detected_keys() -> Test {
        let root = TempRoot::new()?;
        let repository = Repository {
            root: root.0.clone(),
            identity: "repo".into(),
        };
        let environment = vec![
            ("TYPESAFE_API_KEY".into(), "doctor-secret".into()),
            ("SC_TEST_LOG_ROOT".into(), root.0.clone().into_os_string()),
        ];
        let configuration = load_configuration(
            "sc-test",
            Some(&root.0),
            &repository,
            &environment,
            project_flags(None),
        )?;
        assert_eq!(repository.identity, "repo");
        let report = doctor_report(
            "sc-test",
            &configuration,
            &repository,
            &environment,
            &nothing,
        )?;
        for field in ["settings", "files", "log_root", "keys"] {
            assert!(report.get(field).is_some(), "{field}");
        }
        assert_eq!(report["log_root"], root.0.to_string_lossy().as_ref());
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
        let environment = vec![
            ("ANTHROPIC_API_KEY".into(), "a".into()),
            ("OPENROUTER_API_KEY".into(), "o".into()),
            ("TYPESAFE_API_KEY".into(), "t".into()),
            ("SC_TEST_LOG_ROOT".into(), root.0.clone().into_os_string()),
        ];
        let configuration = load_configuration(
            "sc-test",
            Some(&root.0),
            &repository,
            &environment,
            project_flags(None),
        )?;
        let report = doctor_report(
            "sc-test",
            &configuration,
            &repository,
            &environment,
            &nothing,
        )?;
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
    fn model_rows_combine_file_layers_and_ignore_environment() -> Test {
        let global = TempRoot::new()?;
        let local = TempRoot::new()?;
        fs::write(
            global.0.join("sc-agent.json"),
            json!({"models":[{"short":"global-model", "provider":"openai","id":"global-id","released":"2026-01-01"}]}).to_string(),
        )?;
        let local_config = local.0.join(".sc/sc-agent");
        fs::create_dir_all(&local_config)?;
        fs::write(
            local_config.join("sc-test.json"),
            json!({"models":[{"short":"project-model", "provider":"nous","id":"project-id","released":"2026-02-01"}]}).to_string(),
        )?;
        let environment = env(&[(
            "SC_TEST_MODELS",
            r#"{"env-model":{"provider":"together","id":"env-id","released":"2026-03-01"}}"#,
        )]);
        std::fs::create_dir(local.0.join(".git"))?;
        let repository = Repository {
            root: local.0.clone(),
            identity: "test".into(),
        };
        let configuration = load_configuration(
            "sc-test",
            Some(&global.0),
            &repository,
            &environment,
            project_flags(None),
        )?;
        let models = configuration.config.models;
        for (short, provider_name) in [("global-model", "openai"), ("project-model", "nous")] {
            let found = candidates(short, &models, &seed_providers()?, &seed_models())?;
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].0.name, provider_name);
        }
        assert!(candidates("env-model", &models, &seed_providers()?, &seed_models()).is_err());
        Ok(())
    }

    #[test]
    fn a_key_set_nowhere_is_not_detected() -> Test {
        let providers = seed_providers()?;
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
        assert!(default.settings.cache);
        let off = options(&root, &json!({"cache": false}), "jev", Vec::new(), None)?;
        assert!(!off.settings.cache);
        Ok(())
    }

    #[test]
    fn doctor_warnings_lists_unlisted_models_and_returns_secret_failures() -> Test {
        let mut providers = Vec::new();
        let seeds = seed_providers()?;
        let entry = |name: &str, key: Option<&str>| ProviderEntry {
            name: name.into(),
            key: key.map(str::to_owned),
            ..seeds[0].clone()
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
            "locked" => Err(error("secrets.keyring_read", "unavailable")),
            other => Err(error("test.unexpected", other)),
        };
        let warnings = doctor_warnings(&providers[..2], &models, &fetch)?;
        assert_eq!(
            warnings,
            vec![MissingModel {
                provider: "a".into(),
                model: "new".into()
            }]
        );
        assert!(matches!(
            doctor_warnings(&providers, &models, &fetch),
            Err(Error::Failure {
                id: "secrets.keyring_read",
                ..
            })
        ));
        let broken = |_: &ProviderEntry| Err(error("http.network", "down"));
        assert!(doctor_warnings(&providers, &models, &broken).is_err());
        Ok(())
    }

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
                environment: vec![(
                    "SC_RESOLVE_TEST_LOG_ROOT".into(),
                    dir.0.clone().into_os_string(),
                )],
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
            assert_eq!(
                sc_agent_log::log_root(&plan.tool, plan.environment())?,
                dir.0
            );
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
                retry: sc_agent_config::RetrySettings {
                    max_sends: None,
                    backoff: None,
                    rules: None,
                },
            };
            let sends = AtomicUsize::new(0);
            let result = doctor_warnings(&[provider], &[], &|provider| {
                let _probe = probe(provider, |variable| key(variable, &[], &dir.0, &any_key))?;
                sends.fetch_add(1, Ordering::Relaxed);
                Ok(Vec::new())
            });
            assert_eq!(
                result.err().as_ref().map(id_of),
                Some("http.key_on_plain_http")
            );
            assert_eq!(sends.load(Ordering::Relaxed), 0);
            let mut paid = super::seed_providers()?
                .into_iter()
                .find(|p| p.name == "typesafe")
                .ok_or("missing typesafe")?;
            paid.base_url = "https://other.example/v1".into();
            let result = doctor_warnings(&[paid], &[], &|provider| {
                let _probe = probe(provider, |variable| key(variable, &[], &dir.0, &any_key))?;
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
                Err(KeyringError::Read("must not be called".to_owned()))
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
            assert_eq!(
                plan.project().err().as_ref().map(id_of),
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
        fn doctor_checks_seed_providers_and_passes_proxy_to_probes() -> Test {
            let dir = Dir::new(&json!({"proxy":"http://proxy.example:8080"}))?;
            let repo = repository(&dir);
            let asked = RefCell::new(Vec::new());
            let input = DoctorInput {
                tool: "sc-resolve-test",
                config_dir: Some(&dir.0),
                project: None,
                repository: &repo,
                keyring: &any_key,
                environment: &[(
                    "SC_RESOLVE_TEST_LOG_ROOT".into(),
                    dir.0.clone().into_os_string(),
                )],
            };
            let report = doctor_with_warnings(&input, &|probe| {
                assert_eq!(probe.proxy.as_deref(), Some("http://proxy.example:8080"));
                asked.borrow_mut().push(probe.timeout);
                Ok(vec!["brand-new-model".to_owned()])
            })?;
            let providers = super::seed_providers()?
                .iter()
                .filter(|p| p.key.is_some())
                .count();
            assert!(providers > 0);
            assert_eq!(asked.borrow().len(), providers);
            let warnings = report["warnings"].as_array().ok_or("warnings")?;
            assert_eq!(warnings.len(), providers);
            assert!(warnings.iter().all(|w| w["model"] == "brand-new-model"));
            assert!(report.get("unchecked").is_none());
            assert!(report["keys"].is_array());
            Ok(())
        }

        #[test]
        fn doctor_reuses_the_first_credential_for_its_probe() -> Test {
            let dir = Dir::new(&json!({"providers": {"acme": {
                "base_url": "https://acme.example/v1", "wire": "chat/completions",
                "key": "ACME_KEY", "timeout_secs": 1
            }}}))?;
            let repo = repository(&dir);
            let calls = std::sync::Arc::new(AtomicUsize::new(0));
            let counted = calls.clone();
            let keyring = move |variable: &str| {
                if variable == "ACME_KEY" {
                    let count = counted.fetch_add(1, Ordering::Relaxed);
                    Ok(format!("private-credential-{count}"))
                } else {
                    Ok(String::new())
                }
            };
            let input = DoctorInput {
                tool: "sc-resolve-test",
                config_dir: Some(&dir.0),
                project: None,
                repository: &repo,
                keyring: &keyring,
                environment: &[(
                    "SC_RESOLVE_TEST_LOG_ROOT".into(),
                    dir.0.clone().into_os_string(),
                )],
            };
            let probes = AtomicUsize::new(0);
            let report = doctor_with_warnings(&input, &|probe| {
                probes.fetch_add(1, Ordering::Relaxed);
                probe.target.with_send_parts(|endpoint, key| {
                    assert_eq!(endpoint, "https://acme.example/v1");
                    assert_eq!(key, Some("private-credential-0"));
                    Ok(vec!["uncatalogued".into()])
                })
            })?;
            assert_eq!(calls.load(Ordering::Relaxed), 1);
            assert_eq!(probes.load(Ordering::Relaxed), 1);
            assert_eq!(
                report["keys"],
                json!([
                    {"provider": "acme", "variable": "ACME_KEY", "source": "Keyring"}
                ])
            );
            assert_eq!(
                report["warnings"],
                json!([{"provider": "acme", "model": "uncatalogued"}])
            );
            assert!(!report.to_string().contains("private-credential"));
            Ok(())
        }

        #[test]
        fn doctor_does_not_warn_about_a_seed_model_and_skips_a_missing_key() -> Test {
            let dir = Dir::new(&json!({}))?;
            let repo = repository(&dir);
            let seeded = seed_models().into_iter().next().ok_or("no seed")?;
            let missing = |_: &str| -> Result<String, KeyringError> { Ok(String::new()) };
            let input = DoctorInput {
                tool: "sc-resolve-test",
                config_dir: Some(&dir.0),
                project: None,
                repository: &repo,
                keyring: &any_key,
                environment: &[(
                    "SC_RESOLVE_TEST_LOG_ROOT".into(),
                    dir.0.clone().into_os_string(),
                )],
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
            assert!(*sent.borrow() <= super::seed_providers()?.len());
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
                environment: &[(
                    "SC_RESOLVE_TEST_LOG_ROOT".into(),
                    dir.0.clone().into_os_string(),
                )],
            };
            let failed = doctor_with_warnings(&input, &|_| Ok(Vec::new()));
            assert_eq!(
                failed.err().as_ref().map(id_of),
                Some("decidr.invalid_provider_timeout")
            );
            Ok(())
        }
    }
}
