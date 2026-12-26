#[path = "../src/cli.rs"]
mod cli;
use clap::Parser;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

fn load_decidr_config(
    config_dir: &Path,
    environment: &[(OsString, OsString)],
) -> Result<sc_agent_config::Configuration, sc_agent_types::Error> {
    let repository = sc_agent_types::Repository {
        root: config_dir.to_path_buf(),
        identity: "test".into(),
    };
    sc_agent_config::load_configuration(
        "decidr",
        Some(config_dir),
        &repository,
        environment,
        sc_agent_config::project_flags(Some("phase-b")),
    )
}

// Failure backstop only: successful tests advance through the request/reply protocol.
const TEST_DEADLINE: Duration = Duration::from_secs(30);

fn remaining(deadline: Instant) -> std::io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|duration| !duration.is_zero())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::TimedOut, "test deadline expired"))
}

fn command_output(
    mut command: Command,
    stdin_text: &str,
) -> Result<std::process::Output, Box<dyn std::error::Error>> {
    use std::io::Write;
    let mut child = command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    let pid = child.id();
    let input = stdin_text.as_bytes().to_vec();
    let (sender, receiver) = std::sync::mpsc::channel();
    // The worker owns Child because std wait and kill both require exclusive
    // access. On deadline failure it and the child may outlive this test.
    std::thread::spawn(move || {
        let result = (|| -> std::io::Result<std::process::Output> {
            child
                .stdin
                .take()
                .ok_or_else(|| std::io::Error::other("no stdin"))?
                .write_all(&input)?;
            child.wait_with_output()
        })();
        let _ = sender.send(result);
    });
    Ok(receiver.recv_timeout(TEST_DEADLINE).map_err(|error| {
        std::io::Error::other(format!("decidr child pid {pid} did not complete: {error}"))
    })??)
}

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
    command
        .env("DECIDR_API_KEY", marker)
        .env("DECIDR_WORKERS", "4");
    let output = command_output(command, "")?;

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
            let resolved = load_decidr_config(&config_dir, &[])?;
            assert_eq!(resolved.config.model, "jev");
            fs::write(config_dir.join("decidr.json"), r#"{"model":"haiku"}"#)?;
            let configured = load_decidr_config(&config_dir, &[])?;
            assert_eq!(configured.config.model, "haiku");
            let overrides = [("DECIDR_MODEL".into(), "jev".into())];
            let overridden = load_decidr_config(&config_dir, &overrides)?;
            assert_eq!(overridden.config.model, "jev");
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

/// Run `decidr` with `args` and `stdin_text` in an isolated environment.
fn run_decidr(
    root: &Path,
    args: &[&std::ffi::OsStr],
    envs: &[(&str, &str)],
    stdin_text: &str,
) -> Result<std::process::Output, Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_decidr"));
    command.args(args);
    isolated_command(&mut command, root);
    for (name, value) in envs {
        command.env(name, value);
    }
    command_output(command, stdin_text)
}

#[test]
fn send_without_a_project_is_refused_before_any_network_send()
-> Result<(), Box<dyn std::error::Error>> {
    use std::net::TcpListener;
    let root = fresh_temp_dir("sc-agent-decidr-no-project")?;
    let _cleanup = Cleanup(root.clone());
    // A listener the provider points at: nothing may connect to it.
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let config = root.join("config");
    fs::create_dir(&config)?;
    fs::write(
        config.join("decidr.json"),
        serde_json::json!({
            "providers": {"loop": {"base_url": format!("http://127.0.0.1:{port}"),
                "wire": "systemone", "key": "LOOP_KEY", "timeout_secs": 5}},
            "models": [{"short": "loop-model", "provider": "loop", "id": "loop-model", "released": "2026-01-01"}],
        })
        .to_string(),
    )?;
    let output = run_decidr(
        &root,
        &[
            "--config-dir".as_ref(),
            config.as_os_str(),
            "send".as_ref(),
            "--agent-role".as_ref(),
            "test".as_ref(),
            "--model".as_ref(),
            "loop-model".as_ref(),
        ],
        &[("LOOP_KEY", "sk-loop-marker")],
        r#"{"questions":{"q":{"type":"noul"}}}"#,
    )?;
    assert!(!output.status.success(), "send without a project succeeded");
    let stdout = String::from_utf8(output.stdout)?;
    let envelope: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(envelope["ok"], false, "{stdout}");
    assert_eq!(
        envelope["error"]["id"], "config.missing_project",
        "{stdout}"
    );
    assert!(!stdout.contains("sk-loop-marker"));
    let accepted = listener.accept();
    assert!(
        matches!(&accepted, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
        "a connection reached the provider: {accepted:?}"
    );
    Ok(())
}

#[test]
fn send_reaches_a_loopback_provider_at_the_systemone_path_and_decodes_the_answer()
-> Result<(), Box<dyn std::error::Error>> {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };
    const ANSWER: &str = r#"{"model":"loop-answered","answers":{"q":{"type":"noul","noul":0.5}}}"#;
    let root = fresh_temp_dir("sc-agent-decidr-loopback")?;
    let _cleanup = Cleanup(root.clone());
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let (server_result, server) = std::sync::mpsc::channel();
    // std cannot cancel accept. On failure the receiver's deadline ends the test;
    // on success the worker sends its final result and has no further work.
    std::thread::spawn(move || {
        let result = (|| -> Result<String, std::io::Error> {
            let deadline = Instant::now() + TEST_DEADLINE;
            let (mut stream, _) = listener.accept()?;
            let mut received = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                stream.set_read_timeout(Some(remaining(deadline)?))?;
                let count = stream.read(&mut buffer)?;
                received.extend_from_slice(buffer.get(..count).unwrap_or_default());
                let text = String::from_utf8_lossy(&received).into_owned();
                let complete = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                    let length = head
                        .lines()
                        .filter_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(str::to_owned)
                        })
                        .find_map(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    body.len() >= length
                });
                if complete || count == 0 {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{ANSWER}",
                ANSWER.len()
            );
            let mut pending = response.as_bytes();
            while !pending.is_empty() {
                stream.set_write_timeout(Some(remaining(deadline)?))?;
                let count = stream.write(pending)?;
                if count == 0 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::WriteZero,
                        "server response write returned zero",
                    ));
                }
                pending = pending.get(count..).unwrap_or_default();
            }
            Ok(String::from_utf8_lossy(&received).into_owned())
        })();
        let _ = server_result.send(result);
    });
    let config = root.join("config");
    fs::create_dir(&config)?;
    fs::write(
        config.join("decidr.json"),
        serde_json::json!({
            "providers": {"loop": {"base_url": format!("http://127.0.0.1:{port}"),
                "wire": "systemone", "key": "LOOP_KEY", "timeout_secs": 10}},
            "models": [{"short": "loop-model", "provider": "loop", "id": "loop-model", "released": "2026-01-01"}],
        })
        .to_string(),
    )?;
    let output = run_decidr(
        &root,
        &[
            "--config-dir".as_ref(),
            config.as_os_str(),
            "--project".as_ref(),
            "loopback".as_ref(),
            "send".as_ref(),
            "--agent-role".as_ref(),
            "test".as_ref(),
            "--model".as_ref(),
            "loop-model".as_ref(),
        ],
        &[("LOOP_KEY", "sk-loop-marker")],
        r#"{"questions":{"q":{"type":"noul"}}}"#,
    )?;
    let stdout = String::from_utf8(output.stdout)?;
    assert!(
        output.status.success(),
        "send failed: {stdout} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let received = server.recv_timeout(TEST_DEADLINE)??.to_ascii_lowercase();
    assert!(
        received.starts_with("post /systemone http/1.1\r\n"),
        "{received}"
    );
    assert!(
        received.contains("authorization: bearer sk-loop-marker"),
        "{received}"
    );
    let envelope: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(envelope["ok"], true, "{stdout}");
    assert_eq!(envelope["value"]["answers"]["q"]["noul"], 0.5, "{stdout}");
    assert_eq!(envelope["value"]["model"], "loop-answered", "{stdout}");
    assert!(!stdout.contains("sk-loop-marker"));
    Ok(())
}

#[test]
fn help_prints_the_installed_user_docs_path() -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_decidr"))
        .arg("help")
        .output()?;
    let stdout = String::from_utf8(output.stdout)?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        stdout.contains("Installed user docs: crates/sc-agent-py/python/sc_agent/docs/README.md"),
        "{stdout}"
    );
    Ok(())
}
