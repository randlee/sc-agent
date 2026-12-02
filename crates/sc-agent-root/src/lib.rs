//! Shared provider selection and runtime assembly.

use sc_agent_config::{DoctorInput, KeyringFn, PlanInput, Probe, ResolvedRun, RunPlan, plan_run};
use sc_agent_types::{
    Cancel, Decision, Error, Failure, Holdoffs, Llm, Repository, Resolved, ResolvedMemo,
    RunIdentity, RuntimeParts, SendEffects, SendFn, SessionLog, SessionLogReader, Wire,
};
use sc_observability::v2::Logger;
use std::{ffi::OsString, path::Path, sync::Arc};

fn sender(cancel: &Arc<Cancel>) -> Arc<SendFn> {
    sc_agent_http::sender(cancel)
}

/// A decision run and the resources needed by its owning surface.
pub struct DecisionRun {
    pub run: sc_decision_runner::Run,
    pub plan: RunPlan,
    pub logger: Arc<Logger>,
    pub owned: bool,
}

/// Assemble a decision run, allowing callers to inject a logger and effects.
///
/// # Errors
/// Returns the original planning, runtime, logger, or run-creation error.
pub fn decision_run(
    input: PlanInput<'_>,
    cancel: &Arc<Cancel>,
    keyring: Arc<KeyringFn>,
    logger: Option<Arc<Logger>>,
    configure: impl FnOnce(SendEffects) -> SendEffects,
) -> Result<DecisionRun, Error> {
    let repository = input.repository;
    let tool = input.args.tool.clone();
    let plan = plan_run(input)?;
    let mut parts = runtime(
        plan.clone(),
        repository,
        cancel,
        |api| Ok(api.decision),
        keyring,
    )?;
    parts.effects = configure(parts.effects);
    let owned = logger.is_none();
    let logger = match logger {
        Some(logger) => logger,
        None => {
            let root = sc_agent_log::log_root(&tool, &std::env::vars_os().collect::<Vec<_>>())?;
            Arc::new(sc_agent_log::default_logger(
                &sc_agent_types::Slug::new(&tool)?,
                &root,
            )?)
        }
    };
    match sc_decision_runner::Run::new(parts, logger.clone()) {
        Ok(run) => Ok(DecisionRun {
            run,
            plan,
            logger,
            owned,
        }),
        Err(original) => match owned.then(|| logger.shutdown()) {
            Some(Err(later)) => Err(sc_agent_types::contextual(original, later, None)),
            _ => Err(original),
        },
    }
}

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
    sc_agent_config::doctor_with_warnings(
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

/// Open and register the shared session log.
///
/// # Errors
/// Returns an error if the store cannot be opened or registered.
pub fn session_log(path: &Path) -> Result<Arc<dyn SessionLog>, Error> {
    sc_agent_sqlite::session_log(path)
}

/// Open a read-only session log reader without upgrading the store.
///
/// # Errors
/// Returns an error if the store cannot be opened read-only.
pub fn session_reader(path: &Path) -> Result<Arc<dyn SessionLogReader>, Error> {
    sc_agent_sqlite::session_reader(path)
}

/// The APIs provided by one wire implementation.
pub struct Api {
    pub decision: Box<dyn Decision>,
    pub llm: Option<Box<dyn Llm>>,
}

/// Selects the API implementation for the given wire.
#[must_use]
pub fn api(wire: Wire) -> Api {
    match wire {
        Wire::Jev => Api {
            decision: sc_decision_systemone::decision(),
            llm: None,
        },
        Wire::Chat => Api {
            decision: sc_openai::decision(),
            llm: Some(sc_openai::llm()),
        },
        Wire::Messages => Api {
            decision: sc_anthropic::decision(),
            llm: Some(sc_anthropic::llm()),
        },
    }
}

/// The OS keyring read through the given environment.
#[must_use]
pub fn keyring(environment: Vec<(OsString, OsString)>, cancel: &Arc<Cancel>) -> Arc<KeyringFn> {
    let cancel = cancel.clone();
    Arc::new(move |variable| {
        let lookup = |name: &str| {
            environment
                .iter()
                .find(|(key, _)| key == name)
                .ok_or(std::env::VarError::NotPresent)
                .and_then(|(_, value)| {
                    value
                        .clone()
                        .into_string()
                        .map_err(std::env::VarError::NotUnicode)
                })
        };
        sc_agent_config::os_keyring_until(variable, &cancel, &lookup)
    })
}

/// Assembles the runtime. The provider, key, project and API are resolved on first use.
///
/// # Errors
/// Returns an error if the repository's session log cannot be opened. The runtime's
/// resolver returns errors from provider selection or from `pick`.
pub fn runtime<P: ?Sized + 'static>(
    plan: RunPlan,
    repository: &Repository,
    cancel: &Arc<Cancel>,
    pick: fn(Api) -> Result<Box<P>, Error>,
    keyring: Arc<KeyringFn>,
) -> Result<RuntimeParts<P>, Error> {
    let effects = SendEffects::standard(sender(cancel), cancel.clone());
    let session = session_log(&repository.root.join(sc_agent_schema::SESSION_DB_PATH))?;
    let resolve = {
        let plan = plan.clone();
        Arc::new(move || {
            let ResolvedRun { selected, project } = plan.resolve(keyring.as_ref())?;
            Ok(Resolved {
                shape: pick(api(selected.wire))?,
                selected,
                project: sc_agent_types::Slug::new(project)?,
            })
        })
    };
    Ok(RuntimeParts {
        resolve,
        memo: ResolvedMemo::default(),
        effects,
        session,
        cancel: cancel.clone(),
        identity: RunIdentity {
            repo: plan.repo,
            agent_role: sc_agent_types::Slug::new(plan.agent_role)?,
            tool: plan.tool,
            tool_version: plan.tool_version,
            mode: plan.mode,
        },
        holdoffs: Arc::new(Holdoffs::default()),
        workers: plan.workers,
        cache: plan.cache,
        new_id: Arc::new(|| ulid::Ulid::new().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_agent_config::{PlanInput, RunArgs, plan_run};
    use sc_agent_types::{Method, error};
    use std::{fs, path::PathBuf};

    #[test]
    fn model_probe_sends_the_models_request_and_decodes_ids() -> Result<(), Error> {
        use sc_agent_types::{Reply, Target};
        use std::time::Duration;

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

    #[test]
    fn api_selects_the_decision_and_llm_for_each_wire() {
        for (wire, key_header, has_llm) in [
            (Wire::Jev, "Authorization", false),
            (Wire::Chat, "Authorization", true),
            (Wire::Messages, "x-api-key", true),
        ] {
            let selected = api(wire);
            let request = selected.decision.models();
            assert_eq!(request.method, Method::Get);
            assert_eq!(request.path, "/models");
            assert_eq!(
                request.auth.as_ref().map(|auth| auth.header_name.as_str()),
                Some(key_header)
            );
            assert_eq!(selected.llm.is_some(), has_llm);
        }
    }

    struct TestDir(PathBuf);

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn session_ports_create_and_read_the_same_store() -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            TestDir(std::env::temp_dir().join(format!("sc-agent-root-{}", ulid::Ulid::new())));
        let path = dir.0.join("session.db");
        assert!(session_reader(&path).is_err());
        assert!(!path.exists());
        let _log = session_log(&path)?;
        let reader = session_reader(&path)?;
        let rows = reader.query(
            &sc_agent_types::ReadQuery {
                sql: "SELECT 1".into(),
                params: vec![],
                versions: vec![],
            },
            &Cancel::default(),
        )?;
        assert_eq!(rows.rows.len(), 1);
        assert_eq!(rows.rows[0][0].as_i64(), Some(1));
        Ok(())
    }

    #[test]
    fn runtime_reports_no_llm_api_for_systemone() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("sc-agent-root-{}", ulid::Ulid::new()));
        fs::create_dir(&root)?;
        let dir = TestDir(root);
        fs::write(dir.0.join("sc-agent.json"), "{}")?;
        let repository = Repository {
            root: dir.0.clone(),
            identity: "test-repository".into(),
        };
        let environment = vec![("SC_ROOT_TEST_LOG_ROOT".into(), dir.0.as_os_str().to_owned())];
        let plan = plan_run(PlanInput {
            args: RunArgs {
                tool: "sc-root-test".into(),
                agent_role: "tester".into(),
                model: Some("laya".into()),
                project: Some("test-project".into()),
                config_dir: Some(dir.0.clone()),
                ..RunArgs::default()
            },
            repository: &repository,
            tool_version: "test".into(),
            mode: "send".into(),
            environment: environment.clone(),
            cache: None,
        })?;
        let parts = runtime(
            plan,
            &repository,
            &Arc::new(Cancel::default()),
            |api| {
                api.llm
                    .ok_or_else(|| error("agent.no_llm_api", "Wire has no LLM API"))
            },
            keyring(environment, &Arc::new(Cancel::default())),
        )?;

        assert!(matches!(
            (parts.resolve)(),
            Err(Error::Failure {
                id: "agent.no_llm_api",
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn runtime_uses_injected_keyring_without_environment_credentials()
    -> Result<(), Box<dyn std::error::Error>> {
        use sc_agent_config::KeyringError;
        use std::sync::atomic::{AtomicBool, Ordering};

        let root = std::env::temp_dir().join(format!("sc-agent-root-{}", ulid::Ulid::new()));
        fs::create_dir(&root)?;
        let dir = TestDir(root);
        fs::write(
            dir.0.join("sc-agent.json"),
            r#"{"providers":{"private":{"base_url":"https://private.test/v1","wire":"chat/completions","key":"PRIVATE_KEY","timeout_secs":30}},"models":{"private-model":{"provider":"private","id":"private/model","released":"2026-12-01"}}}"#,
        )?;
        let repository = Repository {
            root: dir.0.clone(),
            identity: "test-repository".into(),
        };
        let plan = plan_run(PlanInput {
            args: RunArgs {
                tool: "sc-root-test".into(),
                agent_role: "tester".into(),
                model: Some("private-model".into()),
                project: Some("test-project".into()),
                config_dir: Some(dir.0.clone()),
                ..RunArgs::default()
            },
            repository: &repository,
            tool_version: "test".into(),
            mode: "send".into(),
            environment: vec![(
                "SC_ROOT_TEST_LOG_ROOT".into(),
                dir.0.clone().into_os_string(),
            )],
            cache: None,
        })?;
        let called = Arc::new(AtomicBool::new(false));
        let was_called = called.clone();
        let keyring: Arc<KeyringFn> = Arc::new(move |variable| {
            assert_eq!(variable, "PRIVATE_KEY");
            was_called.store(true, Ordering::SeqCst);
            Ok::<_, KeyringError>("injected-secret".into())
        });
        let cancel = Arc::new(Cancel::default());
        let parts = runtime(plan, &repository, &cancel, |api| Ok(api.decision), keyring)?;

        (parts.resolve)()?;
        assert!(called.load(Ordering::SeqCst));
        Ok(())
    }
}
