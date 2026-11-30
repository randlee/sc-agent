pub mod support;
use sc_agent::Cancel;
use serde_json::{Value, json};
use support::*;

#[test]
fn req_sag_0001_0004_0005_session_rows_append_with_distinct_ulids() -> Test {
    // REQ-SAG-0202 / NFR-SAG-0001: one digest per question; one file, distinct session ids.
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let stub = Stub::new((0..3).map(|_| http(200, answer())).collect())?;
    let opts = options(&root, &stub.url);
    for _ in 0..3 {
        {
            let run = run(opts.clone(), &logger)?;

            run.send(&request())
        }?;
    }
    let seen = stub.finish()?;
    assert_eq!(seen.len(), 3);
    let rows = rows(&root)?;
    assert_eq!(rows.len(), 3);
    let ids = rows
        .iter()
        .map(|row| {
            row["session_id"]
                .as_str()
                .ok_or("missing session id")?
                .parse::<ulid::Ulid>()
                .map_err(Into::into)
        })
        .collect::<Result<std::collections::BTreeSet<_>, Box<dyn std::error::Error + Send + Sync>>>(
        )?;
    assert_eq!(ids.len(), 3);
    for row in &rows {
        assert_eq!(row["repo"], opts.repo);
        assert_eq!(row["project"], "phase-b");
        assert_eq!(row["agent_role"], "rust-developer");
        assert_eq!(row["request"], request());
        assert_eq!(
            row["question_digests"]["q"],
            sc_agent_types::digest(&request(), "q")?
        );
        assert_eq!(row["result"]["value"]["answers"]["q"]["noul"], 0.123456789);
    }
    let folder = root
        .0
        .join("sessions/github.com/randlee/sc-agent/rust-developer/phase-b");
    assert_eq!(std::fs::read_dir(folder)?.count(), 1);
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0005_one_mib_request_is_recorded_whole() -> Test {
    // Owner 2026-11-21: accept a 1 MiB request and read the session row back whole.
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let stub = Stub::new(vec![http(200, answer())])?;
    let mut input = request();
    input["state"] = json!("");
    let payload = "x".repeat(1024 * 1024 - serde_json::to_vec(&input)?.len());
    input["state"] = json!(payload);
    assert_eq!(serde_json::to_vec(&input)?.len(), 1024 * 1024);
    {
        let run = run(options(&root, &stub.url), &logger)?;

        run.send(&input)
    }?;
    assert_eq!(
        stub.finish()?.first().ok_or("request not sent")?.body["state"],
        input["state"]
    );
    assert_eq!(
        rows(&root)?.first().ok_or("session not written")?["request"],
        input
    );
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0008_one_mib_jsonl_limit_preserves_accepted_event_and_decision() -> Test {
    // Owner 2026-11-21: exercise sc-observability 1.5.0 directly; propagate its exact error.
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let mut event: sc_observability::LogEvent = serde_json::from_value(
        json!({"version":"v1","timestamp":sc_observability::Timestamp::now_utc(),
        "identity":sc_observability::ProcessIdentity::default(), "service":logger.service_name(),
        "level":sc_observability::Level::Info,"target":"rust-test","action":"large-event","fields":{"payload":""}}),
    )?;
    let payload = "x".repeat(1024 * 1024 - 1 - serde_json::to_vec(&event)?.len());
    event.fields.insert("payload".into(), json!(payload));
    assert_eq!(serde_json::to_vec(&event)?.len() + 1, 1024 * 1024);
    logger.log(event.clone())?;
    let mut oversized = event.clone();
    oversized
        .fields
        .insert("payload".into(), json!(format!("{payload}x")));
    assert_eq!(serde_json::to_vec(&oversized)?.len(), 1024 * 1024);
    let refusal = logger
        .log(oversized)
        .err()
        .ok_or("oversized event accepted")?;
    assert_eq!(
        refusal.diagnostic().code.as_str(),
        "SC_OBSERVABILITY_LOGGER_INVALID_EVENT"
    );
    logger.flush()?;
    let text = std::fs::read_to_string(root.0.join("logs/rust-test.log.jsonl"))?;
    let written = text
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(written.len(), 1);
    assert_eq!(text.len(), 1024 * 1024);
    assert_eq!(
        written.first().ok_or("log event not written")?["fields"]["payload"],
        event
            .fields
            .get("payload")
            .ok_or("payload missing")?
            .clone()
    );
    let stub = Stub::new(vec![http(200, answer())])?;
    let value = {
        let run = run(options(&root, &stub.url), &logger)?;

        run.send(&request())
    }?;
    assert_eq!(value["answers"], answer()["answers"]);
    assert_eq!(stub.finish()?.len(), 1);
    assert_eq!(
        rows(&root)?.first().ok_or("decision session missing")?["result"]["ok"],
        true
    );
    logger.shutdown()?;
    Ok(())
}

#[test]
fn adr_sag_0021_send_and_report_return_logger_failures() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    logger.shutdown()?;
    let cancelled = std::sync::Arc::new(Cancel::default());
    cancelled.cancel();
    let outcome = {
        let mut run = run(options(&root, "http://127.0.0.1:1"), &logger)?;
        run.cancel = cancelled.clone();

        run.keyring = Box::new(move |_| panic!("cancelled send read a key"));
        run.send(&request())
    };
    let failure = sc_agent_types::result(outcome);
    assert_eq!(failure["error"]["id"], "decision.cancelled");
    let original = logger
        .flush()
        .err()
        .ok_or("closed logger flushed")?
        .to_string();
    let message = failure["error"]["message"]
        .as_str()
        .ok_or("flush failure message absent")?;
    assert!(message.contains(&original));
    assert!(message.contains("request cancelled"));
    let session_id = failure["error"]["session_id"]
        .as_str()
        .ok_or("missing session id")?
        .to_owned();
    let original = sc_agent_types::result(
        sc_agent_log::log(&logger, "error", json!({})).map(|()| json!(null)),
    );
    for session in [None, Some(session_id)] {
        let failure = sc_agent_log::report(
            &logger,
            Err(sc_agent_types::Error::Failure {
                id: "test.failure",
                message: "reported error".into(),
                action: "Retry later.",
                category: "other",
                attempts: None,
                session_id: session.clone(),
            }),
        );
        for field in ["id", "action", "category"] {
            assert_eq!(
                failure["error"][field],
                json!({"id":"test.failure", "action":"Retry later.", "category":"other"})[field]
            );
        }
        let message = failure["error"]["message"]
            .as_str()
            .ok_or("missing log error message")?;
        assert!(
            message.contains(
                original["error"]["message"]
                    .as_str()
                    .ok_or("missing original log error")?
            ),
            "{message}"
        );
        assert!(message.contains("log.write"), "{message}");
        assert!(message.contains("reported error"), "{message}");
        assert_eq!(
            failure["error"].get("session_id"),
            session.as_ref().map(|id| json!(id)).as_ref()
        );
    }
    Ok(())
}

#[test]
fn req_sag_0019_missing_runner_names_its_setting_layers() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let mut opts = options(&root, "http://127.0.0.1:1");
    opts.model = "laya".into();
    let failure = sc_agent_types::result({
        let run = run(opts.clone(), &logger)?;

        run.send(&request())
    });
    assert_eq!(failure["error"]["id"], "config.missing_setting");
    let message = failure["error"]["message"]
        .as_str()
        .ok_or("missing message")?;
    for layer in [
        "laya",
        "DECIDR_LAYA__HOST",
        "local decidr.json",
        "local sc-agent.json",
        "global decidr.json",
        "global sc-agent.json",
    ] {
        assert!(message.contains(layer), "{message}");
    }
    logger.shutdown()?;
    Ok(())
}

#[test]
fn failed_general_logger_preserves_the_successful_session() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    logger.shutdown()?;
    let stub = Stub::new(vec![http(200, answer())])?;
    let failure = sc_agent_types::result(run(options(&root, &stub.url), &logger)?.send(&request()));
    assert_eq!(failure["error"]["id"], "log.write");
    assert!(failure["error"]["session_id"].as_str().is_some());
    assert!(
        failure["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("Ok("))
    );
    assert!(
        failure["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("log.flush"))
    );
    assert_eq!(stub.finish()?.len(), 1);
    let sessions = rows(&root)?;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["result"]["ok"], true);
    assert_eq!(
        sessions[0]["result"]["value"]["answers"],
        answer()["answers"]
    );
    Ok(())
}

#[test]
fn old_session_file_survives_a_new_decision_unchanged() -> Test {
    let root = Temp::new()?;
    let old = root.0.join("sessions/example/old/project/sessions.jsonl");
    std::fs::create_dir_all(old.parent().ok_or("missing parent")?)?;
    std::fs::write(&old, "{\"old\":true}\n")?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(&old)?
        .set_times(std::fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH))?;
    let modified = std::fs::metadata(&old)?.modified()?;
    let logger = logger(&root)?;
    let stub = Stub::new(vec![http(200, answer())])?;
    {
        let run = run(options(&root, &stub.url), &logger)?;

        run.send(&request())
    }?;
    assert_eq!(stub.finish()?.len(), 1);
    assert_eq!(std::fs::read_to_string(&old)?, "{\"old\":true}\n");
    assert_eq!(std::fs::metadata(&old)?.modified()?, modified);
    assert_eq!(
        std::fs::read_dir(root.0.join("logs"))?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name() == "sessions.jsonl")
            .count(),
        0
    );
    logger.shutdown()?;
    Ok(())
}

struct Captures {
    events: std::sync::Mutex<Vec<sc_observability::LogEvent>>,
    name: sc_observability::SinkName,
    fail_flush: bool,
}
impl sc_observability::v2::LogSink for Captures {
    fn write(
        &self,
        event: &sc_observability::LogEvent,
    ) -> Result<(), sc_observability::v2::LogSinkError> {
        self.events
            .lock()
            .map(|mut events| events.push(event.clone()))
            .map_err(|e| sc_observability::v2::LogSinkError::Write {
                context: Box::new(sc_observability::ErrorContext::new(
                    sc_observability::error_codes::LOGGER_SINK_WRITE_FAILED,
                    e.to_string(),
                    sc_observability::Remediation::not_recoverable("test sink lock poisoned"),
                )),
            })
    }
    fn health(&self) -> sc_observability::SinkHealth {
        sc_observability::SinkHealth {
            name: self.name.clone(),
            state: sc_observability::SinkHealthState::Healthy,
            last_error: None,
        }
    }
    fn flush(&self) -> Result<(), sc_observability::v2::LogSinkError> {
        if self.fail_flush {
            return Err(sc_observability::v2::LogSinkError::Flush {
                context: Box::new(sc_observability::ErrorContext::new(
                    sc_observability::error_codes::LOGGER_SINK_WRITE_FAILED,
                    "controlled flush failure",
                    sc_observability::Remediation::not_recoverable("test flush"),
                )),
            });
        }
        Ok(())
    }
}
#[test]
fn session_write_failure_survives_later_flush_failure() -> Test {
    let root = Temp::new()?;
    std::fs::write(root.0.join("sessions"), "not a directory")?;
    let io_error = std::fs::create_dir_all(root.0.join("sessions/example"))
        .err()
        .ok_or("expected directory error")?
        .to_string();
    let sink = std::sync::Arc::new(Captures {
        events: Default::default(),
        name: sc_observability::SinkName::new("flush-failure")?,
        fail_flush: true,
    });
    let mut config = sc_observability::LoggerConfig::default_for(
        sc_observability::ServiceName::new("decidr")?,
        root.0.clone(),
    );
    config.enable_file_sink = false;
    config.enable_console_sink = false;
    let mut builder = sc_observability::v2::Logger::builder(config)?;
    builder.register_sink(sc_observability::SinkRegistration::typed(sink.clone()));
    let logger = builder.build()?;
    let stub = Stub::new(vec![http(200, answer())])?;
    let logger = std::sync::Arc::new(logger);
    let failure = sc_agent_log::report(
        &logger,
        run(options(&root, &stub.url), &logger)?.send(&request()),
    );
    assert_eq!(failure["error"]["id"], "log.session_write");
    assert!(failure["error"]["session_id"].as_str().is_some());
    let message = failure["error"]["message"]
        .as_str()
        .ok_or("missing message")?;
    assert!(message.contains("log.flush"), "{message}");
    assert!(message.contains(&io_error), "{message}");
    assert!(logger.flush().is_err());
    assert!(
        sink.events
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
            .any(|event| event.fields.get("id") == Some(&json!("log.session_write")))
    );
    assert_eq!(stub.finish()?.len(), 1);
    Ok(())
}
#[test]
fn injected_test_sink_receives_every_general_record_without_default_file() -> Test {
    let root = Temp::new()?;
    let sink = std::sync::Arc::new(Captures {
        events: Default::default(),
        name: sc_observability::SinkName::new("capture")?,
        fail_flush: false,
    });
    let mut config = sc_observability::LoggerConfig::default_for(
        sc_observability::ServiceName::new("decidr")?,
        root.0.clone(),
    );
    config.enable_file_sink = false;
    config.enable_console_sink = false;
    let mut builder = sc_observability::v2::Logger::builder(config)?;
    builder.register_sink(sc_observability::SinkRegistration::typed(sink.clone()));
    let logger = std::sync::Arc::new(builder.build()?);
    let stub = Stub::new(vec![http(200, answer())])?;
    {
        let run = run(options(&root, &stub.url), &logger)?;

        run.send(&request())
    }?;
    assert_eq!(stub.finish()?.len(), 1);
    sc_agent_log::report(
        &logger,
        Err(sc_agent_types::error("test.error", "controlled failure")),
    );
    logger.flush()?;
    let events = sink.events.lock().map_err(|e| e.to_string())?;
    assert_eq!(events.len(), 2);
    let serialized = events
        .iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(serialized[0]["action"], "decision.result");
    assert_eq!(serialized[1]["fields"]["id"], "test.error");
    assert!(!root.0.join("logs/decidr.log.jsonl").exists());
    logger.shutdown()?;
    Ok(())
}

#[test]
fn failed_calls_are_general_log_errors_without_session_rows() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let stub = Stub::new(vec![
        http(401, json!({"error":"controlled auth refusal"})),
        http(200, answer()),
    ])?;
    let client = run(options(&root, &stub.url), &logger)?;
    let failure = sc_agent_log::report(&logger, client.send(&request()));
    assert_eq!(failure["error"]["id"], "http.auth");
    assert!(!root.0.join("sessions").exists());
    client.send(&request())?;
    let sessions = rows(&root)?;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["result"]["ok"], true);
    assert_eq!(
        sessions[0]["result"]["value"]["answers"],
        answer()["answers"]
    );
    assert_eq!(stub.finish()?.len(), 2);
    logger.flush()?;
    let events = std::fs::read_to_string(root.0.join("logs/rust-test.log.jsonl"))?;
    let events = events
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(
        events
            .iter()
            .filter(|event| event["fields"]["id"] == "http.auth")
            .count(),
        1
    );
    logger.shutdown()?;
    Ok(())
}
