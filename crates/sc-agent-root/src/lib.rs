//! Shared provider selection and runtime assembly.

mod planning;
pub use planning::{PlanInput, ResolvedRun, RunArgs, RunPlan, plan_run};
mod secrets;
pub use secrets::{KeySource, KeyringError, KeyringFn, keyring};
mod constants;
mod doctor;
pub use doctor::doctor;
use sc_agent_http::sender;
use sc_agent_types::{
    Cancel, Decision, Error, Holdoffs, Llm, Resolved, ResolvedMemo, RunIdentity, RuntimeParts,
    SendEffects, SessionLogReader, Wire,
};
use sc_observability::v2::Logger;
use std::{
    ffi::OsString,
    path::PathBuf,
    sync::{Arc, LazyLock},
};

/// REQ-SAG-0601: one not-before time per endpoint for the whole process, shared by every run.
static HOLDOFFS: LazyLock<Arc<Holdoffs>> = LazyLock::new(Arc::default);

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
    let tool = input.args.tool.clone();
    let plan = plan_run(input)?;
    let mut parts = runtime(plan.clone(), cancel, |api| Ok(api.decision), keyring)?;
    parts.effects = configure(parts.effects);
    let owned = logger.is_none();
    let logger = match logger {
        Some(logger) => logger,
        None => {
            let root = sc_agent_log::log_root(&tool, plan.environment())?;
            Arc::new(sc_agent_log::open_tool_logger(&tool, |_| Ok(root))?)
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

/// The session database: `sessions.sqlite3` in `folder`, else in the global folder of
/// `environment`.
///
/// # Errors
/// Returns an error if no folder is given and `environment` names none.
pub fn session_database(
    folder: Option<PathBuf>,
    environment: &[(OsString, OsString)],
) -> Result<PathBuf, Error> {
    let folder = folder.map_or_else(|| sc_agent_config::global_folder(environment), Ok)?;
    Ok(folder.join(sc_agent_schema::SESSION_DB_FILE))
}

/// A read-only session log over the database of `session_database`.
///
/// # Errors
/// Returns an error if the database path is unknown or it cannot be opened read-only.
pub fn session_reader(
    folder: Option<PathBuf>,
    environment: &[(OsString, OsString)],
) -> Result<Arc<dyn SessionLogReader>, Error> {
    sc_agent_sqlite::session_reader(&session_database(folder, environment)?)
}

/// Assembles the runtime. The provider, key, project and API are resolved on first use.
///
/// The session database is `sessions.sqlite3` in the global folder of the plan's environment
/// (`sc_agent_config::global_folder`), whatever the repository or configuration directory.
///
/// # Errors
/// Returns an error if that folder is unknown or the session log cannot be opened. The runtime's
/// resolver returns errors from provider selection or from `pick`.
pub fn runtime<P: ?Sized + 'static>(
    plan: RunPlan,
    cancel: &Arc<Cancel>,
    pick: fn(Api) -> Result<Box<P>, Error>,
    keyring: Arc<KeyringFn>,
) -> Result<RuntimeParts<P>, Error> {
    let effects = SendEffects::standard(sender(cancel, plan.proxy())?, cancel.clone());
    let database = session_database(None, plan.environment())?;
    let session = sc_agent_sqlite::session_log(&database)?;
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
        holdoffs: Arc::clone(&HOLDOFFS),
        workers: plan.workers,
        cache: plan.cache,
        new_id: Arc::new(|| ulid::Ulid::new().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_agent_types::{Method, Repository, error};
    use std::fs;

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
        assert!(sc_agent_sqlite::session_reader(&path).is_err());
        assert!(!path.exists());
        let _log = sc_agent_sqlite::session_log(&path)?;
        let reader = sc_agent_sqlite::session_reader(&path)?;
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
        let environment = vec![
            ("SC_ROOT_TEST_LOG_ROOT".into(), dir.0.as_os_str().to_owned()),
            ("SC_AGENT_HOME".into(), dir.0.as_os_str().to_owned()),
        ];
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
    fn runtimes_share_one_holdoff_map() -> Result<(), Box<dyn std::error::Error>> {
        let root = std::env::temp_dir().join(format!("sc-agent-root-{}", ulid::Ulid::new()));
        fs::create_dir(&root)?;
        let dir = TestDir(root);
        fs::write(dir.0.join("sc-agent.json"), "{}")?;
        let repository = Repository {
            root: dir.0.clone(),
            identity: "test-repository".into(),
        };
        let environment = vec![("SC_AGENT_HOME".into(), dir.0.as_os_str().to_owned())];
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
        let assemble = || {
            let cancel = Arc::new(Cancel::default());
            let lookup = keyring(environment.clone(), &cancel);
            runtime(plan.clone(), &cancel, |api| Ok(api.decision), lookup)
        };

        assert!(Arc::ptr_eq(&assemble()?.holdoffs, &assemble()?.holdoffs));
        Ok(())
    }

    #[test]
    fn runtime_uses_injected_keyring_without_environment_credentials()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::sync::atomic::{AtomicBool, Ordering};

        let root = std::env::temp_dir().join(format!("sc-agent-root-{}", ulid::Ulid::new()));
        fs::create_dir(&root)?;
        let dir = TestDir(root);
        fs::write(
            dir.0.join("sc-agent.json"),
            r#"{"providers":{"private":{"base_url":"https://private.test/v1","wire":"chat/completions","key":"PRIVATE_KEY","timeout_secs":30}},"models":[{"short":"private-model","provider":"private","id":"private/model","released":"2026-12-01"}]}"#,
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
            environment: vec![
                (
                    "SC_ROOT_TEST_LOG_ROOT".into(),
                    dir.0.clone().into_os_string(),
                ),
                ("SC_AGENT_HOME".into(), dir.0.join("home").into_os_string()),
            ],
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
        let parts = runtime(plan, &cancel, |api| Ok(api.decision), keyring)?;

        (parts.resolve)()?;
        assert!(called.load(Ordering::SeqCst));
        // One database per computer: neither the repository nor `config_dir` moves it.
        assert!(dir.0.join("home/sessions.sqlite3").is_file());
        assert!(!dir.0.join("sessions.sqlite3").exists());
        assert!(!dir.0.join(".sc").exists());
        Ok(())
    }
}
