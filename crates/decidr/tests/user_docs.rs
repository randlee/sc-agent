use sc_agent_config::{load_configuration, project_flags};
use sc_agent_types::Repository;
use serde_json::Value;
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

type Test = Result<(), Box<dyn std::error::Error>>;

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "decidr-user-docs-{}-{}",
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

fn contains_subset(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => expected.iter().all(|(key, value)| {
            actual
                .get(key)
                .is_some_and(|resolved| contains_subset(value, resolved))
        }),
        (Value::Array(expected), Value::Array(actual)) => expected.iter().all(|value| {
            actual
                .iter()
                .any(|resolved| contains_subset(value, resolved))
        }),
        (Value::Number(expected), Value::Number(actual)) => expected.as_f64() == actual.as_f64(),
        _ => expected == actual,
    }
}

fn json_examples() -> Result<Vec<(PathBuf, Value)>, Box<dyn std::error::Error>> {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sc-agent-py/python/sc_agent/docs");
    let mut files = fs::read_dir(docs)?.collect::<Result<Vec<_>, _>>()?;
    files.sort_by_key(|entry| entry.path());
    let mut examples = Vec::new();
    for file in files.into_iter().filter(|file| {
        file.path()
            .extension()
            .is_some_and(|extension| extension == "md")
    }) {
        let path = file.path();
        let text = fs::read_to_string(&path)?;
        let mut block = None::<String>;
        for line in text.lines() {
            if let Some(open) = block.as_mut() {
                if line.trim() == "```" {
                    let value = serde_json::from_str(open)?;
                    examples.push((path.clone(), value));
                    block = None;
                } else {
                    open.push_str(line);
                    open.push('\n');
                }
            } else if line.trim() == "```json" {
                block = Some(String::new());
            }
        }
        assert!(
            block.is_none(),
            "unclosed JSON example in {}",
            path.display()
        );
    }
    Ok(examples)
}

fn load_doc_config(
    root: &Path,
    environment: &[(OsString, OsString)],
) -> Result<sc_agent_config::Configuration, sc_agent_types::Error> {
    let repository = Repository {
        root: root.to_path_buf(),
        identity: "user-docs-test".into(),
    };
    load_configuration(
        "decidr",
        Some(&root.join("home")),
        &repository,
        environment,
        project_flags(None),
    )
}

#[test]
fn every_json_example_loads_and_resolves_through_the_real_config_loader() -> Test {
    let examples = json_examples()?;
    assert!(!examples.is_empty(), "no JSON configuration examples found");
    let root = TempRoot::new()?;
    fs::create_dir(root.0.join(".git"))?;
    fs::create_dir_all(root.0.join(".sc/sc-agent"))?;
    fs::create_dir(root.0.join("home"))?;

    for (path, example) in examples {
        assert!(
            example.get("timeout_secs").is_none(),
            "top-level timeout_secs is not a configuration setting ({})",
            path.display()
        );
        let global_only = example.get("providers").is_some() || example.get("proxy").is_some();
        let config_path = if global_only {
            root.0.join("home/decidr.json")
        } else {
            root.0.join(".sc/sc-agent/decidr.json")
        };
        fs::write(&config_path, serde_json::to_vec(&example)?)?;
        let loaded = load_doc_config(&root.0, &[])?;
        let resolved = serde_json::to_value(&loaded.config)?;
        assert!(
            contains_subset(&example, &resolved),
            "{} did not resolve as documented: expected {example}, got {resolved}",
            path.display()
        );
        let cache = example
            .get("cache")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        assert_eq!(loaded.config.cache, cache, "{}", path.display());

        if example
            .get("providers")
            .and_then(Value::as_object)
            .is_some_and(|providers| providers.contains_key("example_local"))
        {
            let environment = vec![(
                "DECIDR_PROVIDERS__EXAMPLE_LOCAL__TIMEOUT_SECS".into(),
                "55".into(),
            )];
            let overridden = load_doc_config(&root.0, &environment)?;
            let provider = overridden
                .config
                .providers
                .iter()
                .find(|provider| provider.name == "example_local")
                .ok_or("documented provider was not resolved")?;
            assert_eq!(provider.timeout_secs, 55.0);
        }
        fs::remove_file(config_path)?;
        if global_only {
            let local_path = root.0.join(".sc/sc-agent/decidr.json");
            fs::write(&local_path, serde_json::to_vec(&example)?)?;
            let failure = load_doc_config(&root.0, &[])
                .err()
                .ok_or("global-only example accepted as local config")?;
            let sc_agent_types::Error::Failure { id, message, .. } = failure;
            assert_eq!(id, "config.invalid");
            assert_eq!(
                message.rsplit_once(": ").map(|(path, _)| Path::new(path)),
                Some(local_path.as_path()),
                "{message}"
            );
            assert!(
                message.contains(if example.get("proxy").is_some() {
                    "proxy is allowed only in global configuration"
                } else {
                    ".base_url is allowed only in global configuration"
                }),
                "{message}"
            );
            fs::remove_file(local_path)?;
        }
    }
    Ok(())
}
