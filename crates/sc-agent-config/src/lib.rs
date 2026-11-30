use sc_agent_types::{Error, error};
use serde::{Deserialize, Serialize, de::Error as DeError};
use serde_json::json;
use std::{
    ffi::OsString,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Runner {
    pub host: String,
    pub port: u16,
}
/// A configured model: the built-in provider it belongs to and the id sent on the wire.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ModelEntry {
    pub provider: String,
    pub id: String,
    #[serde(
        default,
        deserialize_with = "deserialize_model_release",
        skip_serializing_if = "Option::is_none"
    )]
    pub released: Option<String>,
}

fn deserialize_model_release<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let date = String::deserialize(deserializer)?;
    serde_json::from_value::<sc_observability::Timestamp>(json!(format!("{date}T00:00:00Z")))
        .map_err(|e| DeError::custom(format!("released must be a YYYY-MM-DD date: {e}")))?;
    Ok(Some(date))
}

#[derive(Debug)]
pub enum KeyringError {
    Read(String),
    Timeout,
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

pub fn key(
    variable: &str,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<String, Error> {
    let env = environment
        .iter()
        .find(|(name, _)| name == variable)
        .map(|(_, v)| v.to_string_lossy().into_owned());
    let dotenv = || -> Result<Option<String>, Error> {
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
    };
    let value = match env {
        Some(value) => value,
        None => match dotenv()? {
            Some(value) => value,
            None => keyring(variable).map_err(|e| match e {
                KeyringError::Read(detail) => error(
                    "secrets.keyring_read",
                    format!("The platform keyring is unavailable for {variable} : {detail}. Set {variable} in the environment or repository .env."),
                ),
                KeyringError::Timeout => error("secrets.keyring_timeout", format!("OS keychain did not answer for {variable}; it may be waiting for approval. Approve access or set {variable} in the environment or .env.")),
            })?,
        },
    };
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

#[derive(Clone, Copy, Debug, Serialize)]
pub enum Wire {
    #[serde(rename = "systemone")]
    Jev,
    #[serde(rename = "chat/completions")]
    Chat,
    #[serde(rename = "messages")]
    Messages,
}
#[derive(Debug, Serialize)]
pub struct Provider {
    pub name: &'static str,
    pub url: &'static str,
    pub key: &'static str,
    pub wire: Wire,
    pub models: &'static [(&'static str, &'static str, &'static str)],
    pub open: bool,
}
const CLAUDE: &[(&str, &str, &str)] = &[
    ("fable", "claude-fable-5-2", "2026-11-09"),
    ("haiku", "claude-haiku-5-5", "2026-10-07"),
    ("sonnet", "claude-sonnet-5-5", "2026-09-28"),
    ("opus", "claude-opus-5-5", "2026-09-22"),
];
const GPT: &[(&str, &str, &str)] = &[
    ("terra", "gpt-6.1-terra", "2026-10-26"),
    ("sol", "gpt-6.1-sol", "2026-09-29"),
    ("luna", "gpt-6-luna", "2026-09-22"),
    ("astra", "gpt-6-astra", "2026-09-03"),
];
pub const TYPESAFE: &str = "typesafe";
pub static PROVIDERS: &[Provider] = &[
    Provider {
        name: TYPESAFE,
        url: "https://api.typesafe.ai/v1",
        key: "TYPESAFE_API_KEY",
        wire: Wire::Jev,
        models: &[("jev", "jev-latest", "2026-10-14")],
        open: false,
    },
    Provider {
        name: "anthropic",
        url: "https://api.anthropic.com/v1",
        key: "ANTHROPIC_API_KEY",
        wire: Wire::Messages,
        models: CLAUDE,
        open: false,
    },
    Provider {
        name: "openai",
        url: "https://api.openai.com/v1",
        key: "OPENAI_API_KEY",
        wire: Wire::Chat,
        models: GPT,
        open: false,
    },
    Provider {
        name: "openrouter",
        url: "https://openrouter.ai/api/v1",
        key: "OPENROUTER_API_KEY",
        wire: Wire::Chat,
        models: &[
            ("fable", "anthropic/claude-fable-5.2", "2026-11-09"),
            ("terra", "openai/gpt-6.1-terra", "2026-10-26"),
            ("haiku", "anthropic/claude-haiku-5.5", "2026-10-07"),
            ("sol", "openai/gpt-6.1-sol", "2026-09-29"),
            ("sonnet", "anthropic/claude-sonnet-5.5", "2026-09-28"),
            ("opus", "anthropic/claude-opus-5.5", "2026-09-22"),
            ("luna", "openai/gpt-6-luna", "2026-09-22"),
            ("astra", "openai/gpt-6-astra", "2026-09-03"),
        ],
        open: true,
    },
    Provider {
        name: "together",
        url: "https://api.together.ai/v1",
        key: "TOGETHER_API_KEY",
        wire: Wire::Chat,
        models: &[
            ("fable", "anthropic/claude-fable-5-2", "2026-11-09"),
            ("terra", "openai/gpt-6.1-terra", "2026-10-26"),
            ("haiku", "anthropic/claude-haiku-5-5", "2026-10-07"),
            ("sol", "openai/gpt-6.1-sol", "2026-09-29"),
            ("sonnet", "anthropic/claude-sonnet-5-5", "2026-09-28"),
            ("opus", "anthropic/claude-opus-5-5", "2026-09-22"),
            ("luna", "openai/gpt-6-luna", "2026-09-22"),
            ("astra", "openai/gpt-6-astra", "2026-09-03"),
        ],
        open: true,
    },
    Provider {
        name: "nous",
        url: "https://inference-api.nousresearch.com/v1",
        key: "NOUS_API_KEY",
        wire: Wire::Chat,
        models: &[
            ("haiku", "anthropic/claude-haiku-5.5", "2026-10-07"),
            ("luna", "openai/gpt-6-luna", "2026-09-22"),
        ],
        open: true,
    },
    Provider {
        name: "laya",
        url: "",
        key: "",
        wire: Wire::Jev,
        models: &[("laya", "laya:en", "2026-09-23")],
        open: false,
    },
    Provider {
        name: "decider_4b",
        url: "",
        key: "",
        wire: Wire::Jev,
        models: &[("decider", "decider-4b-v2.1", "2026-09-24")],
        open: false,
    },
    Provider {
        name: "decider_2b",
        url: "",
        key: "",
        wire: Wire::Jev,
        models: &[("decider", "decider-2b-v11", "2026-09-24")],
        open: false,
    },
];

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
