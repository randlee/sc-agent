use crate::planning::candidates;
use crate::secrets::{KeySource, KeyringError, KeyringFn, key, key_source};
use crate::{api, keyring, sender};
use sc_agent_config::{
    Configuration, ModelEntry, ProviderEntry, load_configuration, model_rows, project_flags,
    provider_rows, seed_models,
};
use sc_agent_types::{Cancel, Error, Failure, Repository, SendFn, Target, Wire, error};
use serde::Serialize;
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path, sync::Arc, time::Duration};

/// Report provider configuration and model availability for a tool.
///
/// # Errors
/// Returns a configuration or provider error.
pub fn doctor(
    tool: &str,
    config_dir: Option<&Path>,
    project: Option<&str>,
    repository: &Repository,
    cancel: &Arc<Cancel>,
) -> Result<serde_json::Value, Error> {
    let environment = std::env::vars_os().collect::<Vec<_>>();
    let keyring = keyring(environment.clone(), cancel);
    doctor_with_warnings(
        &DoctorInput {
            tool,
            config_dir,
            project,
            repository,
            keyring: keyring.as_ref(),
            environment: &environment,
        },
        &|probe| model_ids(probe, cancel),
    )
}

/// Fetch a provider's model IDs using its models request.
///
/// # Errors
/// Returns the send or response parsing error unchanged.
pub fn model_ids(probe: &Probe, cancel: &Arc<Cancel>) -> Result<Vec<String>, Error> {
    model_ids_with(probe, &*sender(cancel))
}

fn model_ids_with(probe: &Probe, send: &SendFn) -> Result<Vec<String>, Error> {
    let request = api(probe.wire).decision.models();
    let reply = send(&request, &probe.target, probe.timeout).map_err(|failure| match failure {
        Failure::Timeout(error) | Failure::Other(error) => error,
    })?;
    sc_agent_types::model_ids(&reply)
}

/// A key that was found, by provider and variable name; never the key value.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct DetectedKey {
    pub provider: String,
    pub variable: String,
    pub source: KeySource,
}
/// The providers that hold a key, in the order of `providers` (the order `select` tries them).
pub(crate) fn detected_keys(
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
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct MissingModel {
    pub provider: String,
    pub model: String,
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
pub(crate) fn doctor_warnings(
    providers: &[ProviderEntry],
    models: &[ModelEntry],
    fetch: &dyn Fn(&ProviderEntry) -> Result<Vec<String>, Error>,
) -> Result<(Vec<MissingModel>, Vec<Value>), Error> {
    let mut warnings = Vec::new();
    let mut unchecked = Vec::new();
    for provider in providers.iter().filter(|p| p.key.is_some()) {
        match fetch(provider) {
            Ok(ids) => warnings.extend(
                ids.into_iter()
                    .filter(|id| {
                        !models
                            .iter()
                            .any(|row| row.provider == provider.name && row.id == *id)
                    })
                    .map(|model| MissingModel {
                        provider: provider.name.clone(),
                        model,
                    }),
            ),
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
    Ok((warnings, unchecked))
}

fn doctor_fields(
    tool: &str,
    configuration: &Configuration,
    repository: &Repository,
    environment: &[(OsString, OsString)],
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<serde_json::Map<String, Value>, Error> {
    let mut providers = provider_rows(configuration)?;
    let settings = &configuration.config;
    match candidates(
        &settings.model,
        &settings.models,
        &providers,
        &seed_models(),
    ) {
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
    let keys = detected_keys(&providers, environment, &repository.root, keyring)?;
    let mut fields = serde_json::Map::new();
    fields.insert("settings".into(), json!(configuration.rows));
    fields.insert("files".into(), json!(configuration.files));
    fields.insert(
        "log_root".into(),
        json!(sc_agent_log::log_root(tool, environment)?),
    );
    fields.insert("keys".into(), json!(keys));
    Ok(fields)
}
#[cfg(test)]
pub(crate) fn doctor_report(
    tool: &str,
    configuration: &Configuration,
    repository: &Repository,
    environment: &[(OsString, OsString)],
    keyring: &dyn Fn(&str) -> Result<String, KeyringError>,
) -> Result<Value, Error> {
    Ok(Value::Object(doctor_fields(
        tool,
        configuration,
        repository,
        environment,
        keyring,
    )?))
}
/// What the doctor root needs to send one provider's models request.
pub struct Probe {
    pub wire: Wire,
    pub target: Target,
    pub timeout: Duration,
}

pub(crate) struct DoctorInput<'a> {
    pub tool: &'a str,
    pub config_dir: Option<&'a Path>,
    pub project: Option<&'a str>,
    pub repository: &'a Repository,
    pub keyring: &'a KeyringFn,
    pub environment: &'a [(OsString, OsString)],
}

pub(crate) fn probe(
    provider: &ProviderEntry,
    environment: &[(OsString, OsString)],
    root: &Path,
    keyring: &KeyringFn,
) -> Result<Probe, Error> {
    let endpoint = provider.base_url.clone();
    let target = match provider.key.as_deref() {
        Some(variable) => Target::from_keyed_preflight(endpoint, variable, || {
            key(variable, environment, root, keyring)
        })?,
        None => Target::from_preflight(endpoint, || Ok(None))?,
    };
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
pub(crate) fn doctor_with_warnings(
    input: &DoctorInput<'_>,
    fetch: &dyn Fn(&Probe) -> Result<Vec<String>, Error>,
) -> Result<Value, Error> {
    let configuration = load_configuration(
        input.tool,
        input.config_dir,
        input.repository,
        input.environment,
        project_flags(input.project),
    )?;
    let mut fields = doctor_fields(
        input.tool,
        &configuration,
        input.repository,
        input.environment,
        input.keyring,
    )?;
    let models = model_rows(&configuration)?;
    let (warnings, unchecked) =
        doctor_warnings(&configuration.config.providers, &models, &|provider| {
            fetch(&probe(
                provider,
                input.environment,
                &input.repository.root,
                input.keyring,
            )?)
        })?;
    fields.insert("warnings".into(), json!(warnings));
    fields.insert("unchecked".into(), json!(unchecked));
    Ok(Value::Object(fields))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_probe_sends_the_models_request_and_decodes_ids() -> Result<(), Error> {
        use sc_agent_types::{Method, Reply, Target};

        let probe = Probe {
            wire: Wire::Jev,
            target: Target::from_preflight("https://example.test".into(), || {
                Ok(Some("key".into()))
            })?,
            timeout: Duration::from_secs(3),
        };
        let send = |request: &sc_agent_types::Request, target: &Target, timeout| {
            assert_eq!(request.method, Method::Get);
            assert_eq!(request.path, "/models");
            assert!(request.body.is_null());
            let auth = request.auth.as_ref().expect("bearer authentication");
            assert_eq!(
                (&*auth.header_name, &*auth.value_prefix),
                ("Authorization", "Bearer ")
            );
            target
                .with_send_parts(|endpoint, key| {
                    assert_eq!((endpoint, key), ("https://example.test", Some("key")));
                    Ok::<(), Error>(())
                })
                .map_err(Failure::Other)?;
            assert_eq!(timeout, Duration::from_secs(3));
            Ok(Reply {
                status: 200,
                headers: vec![],
                body: r#"{"data":[{"id":"model-a"}]}"#.into(),
            })
        };
        assert_eq!(model_ids_with(&probe, &send)?, vec!["model-a"]);
        Ok(())
    }
}
