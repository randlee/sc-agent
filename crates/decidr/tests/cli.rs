#[path = "../src/cli.rs"]
mod cli;
use clap::Parser;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn isolated_command(command: &mut Command, root: &Path) {
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("DECIDR_LOG_ROOT", root)
        .env("SC_AGENT_HOME", root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .current_dir(root);
    command.env(
        "GIT_CONFIG_GLOBAL",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    );
    #[cfg(windows)]
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", system_root);
    }
}

fn fresh_temp_dir(prefix: &str) -> Result<PathBuf, std::io::Error> {
    (0..1000)
        .map(|n| std::env::temp_dir().join(format!("{prefix}-{}-{n}", std::process::id())))
        .find(|path| fs::create_dir(path).is_ok())
        .ok_or_else(|| std::io::Error::other("cannot create test directory"))
}

struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn doctor_redacts_undeclared_api_key_from_cli_output() -> Result<(), Box<dyn std::error::Error>> {
    let root = fresh_temp_dir("sc-agent-decidr-doctor-redaction")?;
    let _cleanup = Cleanup(root.clone());
    let marker = "sk-fake-PM11-marker";
    let mut command = Command::new(env!("CARGO_BIN_EXE_decidr"));
    command.args(["doctor"]);
    isolated_command(&mut command, &root);
    let output = command
        .env("DECIDR_API_KEY", marker)
        .env("DECIDR_WORKERS", "4")
        .output()?;

    assert!(
        output.status.success(),
        "decidr doctor failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout)?;
    assert!(
        !stdout.contains(marker),
        "doctor output leaked API key: {stdout}"
    );

    let report: serde_json::Value = serde_json::from_str(&stdout)?;
    let settings = report["value"]["settings"]
        .as_array()
        .ok_or("settings were not an array in doctor output")?;
    let api_key = settings
        .iter()
        .find(|row| row["path"] == "api_key")
        .ok_or("API key setting missing from doctor output")?;
    assert_eq!(api_key["value"], "redacted");
    let workers = settings
        .iter()
        .find(|row| row["path"] == "workers")
        .ok_or("workers setting missing from doctor output")?;
    assert_eq!(workers["value"], "4");
    assert_eq!(workers["source"], "DECIDR_WORKERS");
    Ok(())
}

#[test]
fn req_sag_0004_0702_cli_accepts_project_role_timeout_and_batch_workers()
-> Result<(), Box<dyn std::error::Error>> {
    let parsed = cli::Cli::try_parse_from([
        "decidr",
        "--project",
        "phase-b",
        "send",
        "--agent-role",
        "rust-developer",
        "--timeout-secs",
        "10",
        "--batch",
        "--workers",
        "2",
    ])?;
    assert_eq!(parsed.project.as_deref(), Some("phase-b"));
    match parsed.command {
        cli::Command::Send {
            agent_role,
            timeout_secs,
            batch,
            workers,
            ..
        } => {
            assert_eq!(agent_role, "rust-developer");
            assert_eq!(timeout_secs, Some(10.0));
            assert!(batch);
            assert_eq!(workers, Some(2));
        }
        _ => return Err("send command not selected".into()),
    }
    Ok(())
}

#[test]
fn send_provider_flag_is_a_usage_error() {
    assert!(
        cli::Cli::try_parse_from([
            "decidr",
            "send",
            "--agent-role",
            "test",
            "--provider",
            "openai"
        ])
        .is_err()
    );
}
#[test]
fn local_timeout_default_is_120_seconds() -> Result<(), Box<dyn std::error::Error>> {
    let config_dir = fresh_temp_dir("sc-agent-decidr-default")?;
    let _cleanup = Cleanup(config_dir.clone());
    let parsed = cli::Cli::try_parse_from([
        "decidr",
        "--project",
        "phase-b",
        "send",
        "--agent-role",
        "test",
    ])?;
    match parsed.command {
        cli::Command::Send {
            model,
            timeout_secs,
            agent_role,
            ..
        } => {
            assert_eq!(model, None);
            assert_eq!(timeout_secs, None);
            assert_eq!(agent_role, "test");
            let resolved = sc_agent_config::config(
                "decidr",
                None,
                Some(&config_dir),
                &[],
                Some("phase-b"),
                &[],
            )?;
            assert_eq!(resolved.config.get::<String>("model")?, "jev");
            assert_eq!(resolved.config.get::<f64>("timeout_secs")?, 120.0);
            fs::write(
                config_dir.join("decidr.json"),
                r#"{"model":"haiku","timeout_secs":37.0}"#,
            )?;
            let configured = sc_agent_config::config(
                "decidr",
                None,
                Some(&config_dir),
                &[],
                Some("phase-b"),
                &[],
            )?;
            assert_eq!(configured.config.get::<String>("model")?, "haiku");
            assert_eq!(configured.config.get::<f64>("timeout_secs")?, 37.0);
            let overrides = [
                ("DECIDR_MODEL".into(), "jev".into()),
                ("DECIDR_TIMEOUT_SECS".into(), "19".into()),
            ];
            let overridden = sc_agent_config::config(
                "decidr",
                None,
                Some(&config_dir),
                &overrides,
                Some("phase-b"),
                &[],
            )?;
            assert_eq!(overridden.config.get::<String>("model")?, "jev");
            assert_eq!(overridden.config.get::<f64>("timeout_secs")?, 19.0);
            let override_cli = cli::Cli::try_parse_from([
                "decidr",
                "--project",
                "phase-b",
                "send",
                "--agent-role",
                "test",
                "--model",
                "jev",
                "--timeout-secs",
                "19",
            ])?;
            match override_cli.command {
                cli::Command::Send {
                    model,
                    timeout_secs,
                    ..
                } => {
                    assert_eq!(model.as_deref(), Some("jev"));
                    assert_eq!(timeout_secs, Some(19.0));
                }
                _ => return Err("send command not selected".into()),
            }
        }
        _ => return Err("send command not selected".into()),
    }
    Ok(())
}
