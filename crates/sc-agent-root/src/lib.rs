//! Shared provider selection and runtime assembly.

use sc_agent_config::{ResolvedRun, RunPlan};
use sc_agent_types::{
    Cancel, Decision, Error, Holdoffs, Llm, Repository, Resolved, ResolvedMemo, RunIdentity,
    RuntimeParts, SendEffects, Wire,
};
use std::{ffi::OsString, sync::Arc};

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

/// Assembles the runtime. The provider, key, project and API are resolved on first use.
///
/// # Errors
/// Returns an error if the repository's session log cannot be opened. The runtime's
/// resolver returns errors from provider selection or from `pick`.
pub fn runtime<P: ?Sized + 'static>(
    plan: RunPlan,
    environment: Vec<(OsString, OsString)>,
    repository: &Repository,
    cancel: &Arc<Cancel>,
    pick: fn(Api) -> Result<Box<P>, Error>,
) -> Result<RuntimeParts<P>, Error> {
    let effects = SendEffects::standard(sc_agent_http::sender(cancel), cancel.clone());
    let session =
        sc_agent_sqlite::session_log(&repository.root.join(sc_agent_schema::SESSION_DB_PATH))?;
    let resolve = {
        let plan = plan.clone();
        let cancel = cancel.clone();
        let lookup = move |variable: &str| {
            environment
                .iter()
                .find(|(name, _)| name == variable)
                .ok_or(std::env::VarError::NotPresent)
                .and_then(|(_, value)| {
                    value
                        .clone()
                        .into_string()
                        .map_err(std::env::VarError::NotUnicode)
                })
        };
        let keyring =
            move |variable: &str| sc_agent_config::os_keyring_until(variable, &cancel, &lookup);
        Arc::new(move || {
            let ResolvedRun { selected, project } = plan.resolve(&keyring)?;
            Ok(Resolved {
                shape: pick(api(selected.wire))?,
                selected,
                project,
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
            agent_role: plan.agent_role,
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
            environment,
            &repository,
            &Arc::new(Cancel::default()),
            |api| {
                api.llm
                    .ok_or_else(|| error("agent.no_llm_api", "Wire has no LLM API"))
            },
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
}
