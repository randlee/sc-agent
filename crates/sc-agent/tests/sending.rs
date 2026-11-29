pub mod support;
use sc_agent::Cancel;
use sc_agent_config::Runner;
use serde_json::{Value, json};
use std::{
    sync::{Mutex, mpsc},
    time::Duration,
};
use support::*;

#[test]
fn req_sag_0201_0007_provider_wires_and_responses_preserve_values() -> Test {
    for (provider, model, path) in [
        ("typesafe", "jev", "/v1/systemone"),
        ("anthropic", "haiku", "/v1/messages"),
        ("openai", "luna", "/v1/chat/completions"),
        ("openrouter", "haiku", "/v1/chat/completions"),
        ("together", "luna", "/v1/chat/completions"),
        ("nous", "custom/model", "/v1/chat/completions"),
        ("laya", "laya", "/v1/systemone"),
    ] {
        let root = Temp::new()?;
        let logger = logger(&root)?;
        let raw = match provider {
            "anthropic" => json!({"content":[{"type":"text","text":answer().to_string()}]}),
            "typesafe" | "laya" => answer(),
            _ => json!({"choices":[{"message":{"content":answer().to_string()}}]}),
        };
        let stub = Stub::new(vec![http(200, raw)])?;
        let mut opts = options(&root, &stub.url);
        opts.model = model.into();
        opts.settings.values["models"][opts.model.clone()] = json!(sc_agent_config::ModelEntry {
            released: None,
            provider: provider.into(),
            id: pinned_model(provider, &opts.model)?.1,
        });
        opts.environment.extend([
            ("OPENROUTER_API_KEY".into(), "test-secret".into()),
            ("TOGETHER_API_KEY".into(), "test-secret".into()),
            ("NOUS_API_KEY".into(), "test-secret".into()),
        ]);
        if provider == "laya" {
            opts.settings.values["laya"] = json!(Runner {
                host: "127.0.0.1".into(),
                port: 1,
            });
        }
        let value = {
            let run = run(opts.clone(), &logger)?;

            run.send(&request())
        }?;
        assert_eq!(value["answers"], answer()["answers"]);
        assert_eq!(value["answers"]["q"]["noul"], 0.123456789);
        let seen = stub.finish()?;
        let first = seen.first().ok_or("request missing")?;
        assert_eq!(first.path, path);
        if ["typesafe", "laya"].contains(&provider) {
            let mut expected = request();
            expected["model"] = json!(pinned_model(provider, model)?.1);
            assert_eq!(first.body, expected);
        } else {
            let schema = if provider == "anthropic" {
                &first.body["output_config"]["format"]["schema"]
            } else {
                &first.body["response_format"]["json_schema"]["schema"]
            };
            assert_eq!(schema["required"], json!(["answers"]));
            assert_eq!(schema["properties"]["answers"]["required"], json!(["q"]));
            assert_eq!(
                schema["properties"]["answers"]["properties"]["q"]["properties"]["type"]["enum"],
                json!(["noul"])
            );
            assert!(first.body["messages"].to_string().contains("evidence"));
        }
        if provider == "anthropic" {
            assert!(
                first
                    .headers
                    .iter()
                    .any(|(k, v)| k == "x-api-key" && v == "test-secret")
            );
        } else if provider != "laya" {
            assert!(
                first
                    .headers
                    .iter()
                    .any(|(k, v)| k == "authorization" && v == "Bearer test-secret")
            );
        }
        logger.shutdown()?;
    }
    Ok(())
}

#[test]
fn req_sag_0601_busy_resends_unchanged_retry_after_and_exponential_backoff() -> Test {
    for status in [429, 502, 529] {
        let root = Temp::new()?;
        let logger = logger(&root)?;
        let replies = vec![
            Reply::Http(status, vec![("Retry-After", "1.1")], "busy".into()),
            http(status, json!({})),
            Reply::Http(status, vec![("Retry-After", "malformed")], "busy".into()),
            http(200, answer()),
        ];
        let stub = Stub::new(replies)?;
        let opts = options(&root, &stub.url);
        let waits = std::sync::Arc::new(Mutex::new(vec![]));
        let observed = waits.clone();
        let wait = move |delay| {
            if let Ok(mut seen) = observed.lock() {
                seen.push(delay);
            }
            Ok(())
        };
        let got = {
            let mut run = run(opts.clone(), &logger)?;

            run.wait = Box::new(wait);

            run.send(&request())
        }?;
        assert_eq!(got["attempts"], 4);
        let waits = waits
            .lock()
            .map(|v| v.clone())
            .map_err(|_| "wait recorder poisoned")?;
        assert_eq!(waits.first(), Some(&Duration::from_secs_f64(1.1)));
        assert_eq!(waits.get(1), Some(&Duration::from_secs(2)));
        assert_eq!(waits.get(2), Some(&Duration::from_secs(4)));
        let seen = stub.finish()?;
        assert_eq!(seen.len(), 4);
        for sent in &seen {
            assert_eq!(sent.body, seen.first().ok_or("no sends")?.body);
        }
        assert_eq!(rows(&root)?.len(), 1); // All resends belong to one session.
        logger.shutdown()?;
    }
    Ok(())
}

#[test]
fn req_sag_0601_0017_busy_and_network_exhaustion_report_five_sends() -> Test {
    for network in [false, true] {
        let root = Temp::new()?;
        let logger = logger(&root)?;
        let stub = Stub::new(
            (0..5)
                .map(|_| {
                    if network {
                        Reply::Disconnect
                    } else {
                        http(529, json!({"error":"busy"}))
                    }
                })
                .collect(),
        )?;
        let waits = std::sync::Arc::new(Mutex::new(vec![]));
        let got = sc_agent_types::result({
            let mut run = run(options(&root, &stub.url), &logger)?;

            let waits = waits.clone();
            let _cancel = run.cancel.clone();
            run.wait = Box::new(move |delay| {
                if let Ok(mut w) = waits.lock() {
                    w.push(delay);
                }
                Ok(())
            });

            run.send(&request())
        });
        assert_eq!(
            got["error"]["id"],
            if network {
                "http.network"
            } else {
                "http.provider_busy"
            }
        );
        assert_eq!(
            got["error"]["category"],
            if network { "network" } else { "busy" }
        );
        assert_eq!(got["error"]["attempts"], 5);
        assert_eq!(got["error"]["action"], "Retry later.");
        assert_eq!(stub.finish()?.len(), 5);
        assert_eq!(
            waits
                .lock()
                .map(|v| v.clone())
                .map_err(|_| "wait recorder poisoned")?,
            vec![1, 2, 4, 8]
                .into_iter()
                .map(Duration::from_secs)
                .collect::<Vec<_>>()
        );
        logger.shutdown()?;
    }
    Ok(())
}

#[test]
fn req_sag_0002_0601_auth_quota_are_not_retried_and_remote_text_is_redacted_whole() -> Test {
    for (status, body, id, category) in [
        (
            401,
            "complete prefix test-secret exact suffix",
            "http.auth",
            "auth",
        ),
        (
            402,
            "complete quota response",
            "http.quota_exhausted",
            "quota",
        ),
        (
            429,
            "insufficient_quota unchanged response",
            "http.quota_exhausted",
            "quota",
        ),
        (
            529,
            "credit balance exhausted",
            "http.quota_exhausted",
            "quota",
        ),
    ] {
        let root = Temp::new()?;
        let logger = logger(&root)?;
        let stub = Stub::new(vec![Reply::Http(status, vec![], body.into())])?;
        let got = sc_agent_log::report(&logger, {
            let run = run(options(&root, &stub.url), &logger)?;

            run.send(&request())
        });
        assert_eq!(got["error"]["id"], id);
        assert_eq!(got["error"]["category"], category);
        assert_eq!(
            got["error"]["message"],
            body.replace("test-secret", "[redacted]")
        );
        assert_eq!(got["error"]["attempts"], 1);
        assert_eq!(stub.finish()?.len(), 1);
        logger.flush()?;
        let general = std::fs::read_to_string(root.0.join("logs/rust-test.log.jsonl"))?;
        assert!(!general.contains("test-secret"));
        assert!(!root.0.join("sessions").exists());
        let errors = general
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(
            errors
                .iter()
                .filter(|e| e["action"] == "error" && e["fields"]["id"] == id)
                .count(),
            1
        );
        logger.shutdown()?;
    }
    Ok(())
}

#[test]
fn invalid_utf8_provider_error_keeps_status_and_surrounding_text() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let replies = (0..5)
        .map(|_| {
            Reply::Raw(
                401,
                vec![("Content-Type", "text/plain")],
                b"before\xffafter".to_vec(),
            )
        })
        .collect();
    let stub = Stub::new(replies)?;
    let failure = sc_agent_types::result(run(options(&root, &stub.url), &logger)?.send(&request()));
    let requests = stub.finish()?;
    assert_eq!(failure["error"]["id"], "http.auth");
    assert_eq!(failure["error"]["message"], "before?after");
    assert_eq!(failure["error"]["attempts"], 1);
    assert_eq!(requests.len(), 1);
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0002_provider_error_over_ten_mib_is_preserved() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let detail = "x".repeat(10 * 1024 * 1024 + 1);
    let stub = Stub::new(vec![http(401, json!({"error":detail}))])?;
    let mut opts = options(&root, &stub.url);
    // Failure-only hang guard, not a throughput target; the response content decides success.
    // Keep the first transport failure rather than retrying an exhausted one-reply stub.
    opts.timeout = Duration::from_secs(600);
    opts.settings.values["max_sends"] = json!(1);
    let failure = sc_agent_types::result(run(opts, &logger)?.send(&request()));
    let stub_outcome = stub.finish();
    let error = &failure["error"];
    let message = error["message"].as_str().unwrap_or_default();
    let diagnostic = format!(
        "id={}, attempts={}, message_bytes={}, prefix={:?}, stub={:?}",
        error["id"],
        error["attempts"],
        message.len(),
        message.chars().take(160).collect::<String>(),
        stub_outcome,
    );
    assert_eq!(error["id"], "http.auth", "{diagnostic}");
    assert!(message.contains(&detail), "{diagnostic}");
    assert_eq!(stub_outcome?.len(), 1);
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0010_0011_cancel_during_retry_keeps_positions_without_session_rows() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let stub = Stub::new(vec![Reply::Http(
        429,
        vec![("Retry-After", "600")],
        "busy".into(),
    )])?;
    let cancel = std::sync::Arc::new(Cancel::default());
    let waits = std::sync::Arc::new(Mutex::new(vec![]));
    let completed = Mutex::new(vec![]);
    let got = {
        let mut run = run(options(&root, &stub.url), &logger)?;
        run.cancel = cancel.clone();
        let waits = waits.clone();
        let cancel = run.cancel.clone();
        run.wait = Box::new(move |delay| {
            if let Ok(mut seen) = waits.lock() {
                seen.push(delay);
            }
            cancel.cancel();
            cancel.wait(Duration::from_secs(600)) // Already signalled: no real wait, regardless of scheduling.
        });

        run.send_batch(&vec![request(); 3], &|index, value| {
            if let Ok(mut seen) = completed.lock() {
                seen.push((index, value.clone()));
            }
        })
    }?;
    assert!(cancel.is_cancelled());
    assert_eq!(stub.finish()?.len(), 1);
    let results = got.as_array().ok_or("batch results missing")?;
    assert_eq!(results.len(), 3);
    for (index, result) in results.iter().enumerate() {
        assert_eq!(
            result["result"]["error"]["attempts"],
            if index == 0 { 1 } else { 0 }
        );
        let id = result["result"]["error"]["session_id"]
            .as_str()
            .ok_or("cancelled result has no session id")?;
        id.parse::<ulid::Ulid>()?;
        assert_eq!(result["index"], index);
        assert_eq!(result["result"]["error"]["id"], "decision.cancelled");
    }
    assert_eq!(
        completed
            .into_inner()
            .map_err(|_| "completion recorder poisoned")?
            .len(),
        3
    );
    assert_eq!(
        waits
            .lock()
            .map(|v| v.clone())
            .map_err(|_| "wait recorder poisoned")?,
        vec![Duration::from_secs(600)]
    );
    assert!(!root.0.join("sessions").exists());
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0011_precancel_never_reads_a_key_and_invalid_tags_write_no_row() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let mut opts = options(&root, "http://127.0.0.1:1/v1");
    let cancel = std::sync::Arc::new(Cancel::default());
    cancel.cancel();
    opts.environment.clear();
    let keys = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let got = sc_agent_types::result({
        let mut run = run(opts.clone(), &logger)?;
        run.cancel = cancel.clone();

        let keys = keys.clone();
        run.keyring = Box::new(move |_| {
            keys.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err(sc_agent_config::KeyringError::Read(
                "unexpected lookup".into(),
            ))
        });
        run.send(&request())
    });
    assert_eq!(got["error"]["id"], "decision.cancelled");
    assert_eq!(keys.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert!(!root.0.join("sessions").exists());
    // REQ-SAG-0004: invalid/missing project or invalid role is refused without creating a session.
    for invalid_role in [false, true] {
        let isolated = Temp::new()?;
        let mut bad = options(&isolated, "http://127.0.0.1:1/v1");
        if invalid_role {
            bad.agent_role = "Phase B".into();
        } else {
            bad.settings.values["project"] = json!("Phase B");
        }
        let error = {
            let run = run(bad.clone(), &logger)?;

            run.send(&request())
        }
        .err()
        .ok_or("invalid tag accepted")?;
        assert_eq!(serde_json::to_value(error)?["id"], "log.invalid_slug");
        assert!(!isolated.0.join("sessions").exists());
    }
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0702_batch_continues_after_failed_item_and_preserves_positions() -> Test {
    // ADR-SAG-0001: one failed request does not stop the stream.
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let stub = Stub::new(vec![
        http(401, json!({"error":"denied"})),
        http(200, answer()),
    ])?;
    let seen = Mutex::new(vec![]);
    let got = {
        let run = run(options(&root, &stub.url), &logger)?;

        run.send_batch(&vec![request(); 2], &|index, value| {
            if let Ok(mut items) = seen.lock() {
                items.push((index, value["ok"].clone()));
            }
        })
    }?;
    assert_eq!(got[0]["index"], 0);
    assert_eq!(got[0]["result"]["error"]["id"], "http.auth");
    assert_eq!(got[1]["index"], 1);
    assert_eq!(got[1]["result"]["ok"], true);
    assert_eq!(
        seen.into_inner()
            .map_err(|_| "callback recorder poisoned")?,
        vec![(0, json!(false)), (1, json!(true))]
    );
    assert_eq!(stub.finish()?.len(), 2);
    let sessions = rows(&root)?;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["result"]["ok"], true);
    assert_eq!(
        sessions[0]["result"]["value"]["answers"],
        answer()["answers"]
    );
    let mut invalid = options(&root, "http://127.0.0.1:1/v1");
    invalid.settings.values["workers"] = json!(0);
    assert_eq!(
        sc_agent_types::result({
            let run = run(invalid.clone(), &logger)?;

            run.send_batch(&[], &|_, _| {})
        })["error"]["id"],
        "decidr.invalid_workers"
    );
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0702_two_workers_reach_controlled_keyring_before_either_is_released() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let stub = Stub::new(vec![http(200, answer()), http(200, answer())])?;
    let mut opts = options(&root, &stub.url);
    opts.environment.clear();
    opts.settings.values["workers"] = json!(2);
    enum Event {
        Arrived(std::thread::ThreadId),
        Done,
    }
    let (arrivals, arrived) = mpsc::channel();
    let completion = arrivals.clone();
    let (finished, watchdog_done) = mpsc::channel();
    let phase = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let watchdog_phase = phase.clone();
    let watchdog = std::thread::spawn(move || {
        if matches!(
            watchdog_done.recv_timeout(Duration::from_secs(30)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            use std::io::Write;
            let _ = writeln!(
                std::io::stderr(),
                "two_workers_reach_controlled_keyring watchdog fired; phase={}",
                watchdog_phase.load(std::sync::atomic::Ordering::SeqCst)
            );
            std::process::abort();
        }
    });
    let (release, permits) = mpsc::channel();
    let permits = Mutex::new(permits);
    let permit_error = std::sync::Arc::new(Mutex::new(None));
    let recorded_error = permit_error.clone();
    let keys = move |_: &str| {
        arrivals
            .send(Event::Arrived(std::thread::current().id()))
            .map_err(|e| e.to_string())?;
        if let Err(error) = permits.lock().map_err(|e| e.to_string())?.recv() {
            *recorded_error.lock().map_err(|e| e.to_string())? =
                Some(format!("missing keyring release permit: {error}"));
            return Err("platform keyring is unavailable".to_owned().into());
        }
        Ok("test-secret".into())
    };
    let (result, workers) = std::thread::scope(
        |scope| -> Result<_, Box<dyn std::error::Error + Send + Sync>> {
            let logger = &logger;
            let work = scope.spawn(move || {
                let result = (|| {
                    let mut run = run(opts.clone(), logger)?;
                    run.keyring = Box::new(keys);
                    run.send_batch(&vec![request(); 2], &|_, _| {})
                })();
                let _ = completion.send(Event::Done);
                result
            });
            let workers = (|| -> Result<Vec<_>, Box<dyn std::error::Error + Send + Sync>> {
                let mut workers = Vec::new();
                for _ in 0..2 {
                    match arrived.recv()? {
                        Event::Arrived(id) => workers.push(id),
                        Event::Done => {
                            return Err("batch finished before both workers arrived".into());
                        }
                    }
                }
                Ok(workers)
            })();
            phase.store(1, std::sync::atomic::Ordering::SeqCst);
            if workers.is_ok() {
                for _ in 0..2 {
                    release.send(())?;
                }
            }
            drop(release);
            let result = work.join().map_err(|_| "batch panicked")??;
            let _ = finished.send(());
            watchdog.join().map_err(|_| "watchdog panicked")?;
            Ok((result, workers))
        },
    )?;
    let permit_error = permit_error
        .lock()
        .map(|value| value.clone())
        .map_err(|_| "keyring permit error recorder poisoned")?;
    let workers = workers?;
    assert_eq!(permit_error, None, "keyring permit failed");
    assert_ne!(workers.first(), workers.last());
    assert_eq!(result.as_array().ok_or("missing batch results")?.len(), 2);
    assert_eq!(stub.finish()?.len(), 2);
    logger.shutdown()?;
    Ok(())
}

#[test]
fn req_sag_0002_session_write_failure_is_reported_only_for_successful_calls() -> Test {
    for status in [200, 401] {
        let root = Temp::new()?;
        let logger = logger(&root)?;
        std::fs::write(root.0.join("sessions"), "controlled directory obstruction")?;
        let body = if status == 200 {
            answer()
        } else {
            json!({"error":"provider message stays whole"})
        };
        let stub = Stub::new(vec![http(status, body.clone())])?;
        let outcome = sc_agent_log::report(&logger, {
            let run = run(options(&root, &stub.url), &logger)?;

            run.send(&request())
        });
        if status == 200 {
            assert_eq!(outcome["error"]["id"], "log.session_write");
            let message = outcome["error"]["message"]
                .as_str()
                .ok_or("write failure message missing")?;
            assert!(message.contains("original outcome: Ok("));
            assert!(message.contains("0.123456789"));
        } else {
            assert_eq!(outcome["error"]["id"], "http.auth");
            assert_eq!(outcome["error"]["message"], body.to_string());
            outcome["error"]["session_id"]
                .as_str()
                .ok_or("failed request lacks ULID")?
                .parse::<ulid::Ulid>()?;
        }
        assert_eq!(stub.finish()?.len(), 1);
        logger.flush()?;
        let text = std::fs::read_to_string(root.0.join("logs/rust-test.log.jsonl"))?;
        let events = text
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(
            events
                .iter()
                .filter(|event| event["fields"]["id"] == "log.session_write")
                .count(),
            usize::from(status == 200)
        );
        assert_eq!(
            events
                .iter()
                .filter(|event| event["action"] == "error")
                .count(),
            1
        );
        assert_eq!(
            std::fs::read_to_string(root.0.join("sessions"))?,
            "controlled directory obstruction"
        );
        logger.shutdown()?;
    }
    Ok(())
}

#[test]
fn cancel_after_a_lower_layer_error_keeps_it() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let mut opts = options(&root, "http://127.0.0.1:1/v1");
    opts.environment.clear();
    let cancel = std::sync::Arc::new(Cancel::default());
    let failure = sc_agent_types::result({
        let mut run = run(opts.clone(), &logger)?;
        run.cancel = cancel.clone();

        let cancel = run.cancel.clone();
        run.keyring = Box::new(move |_| {
            cancel.cancel();
            Err(sc_agent_config::KeyringError::Read(
                "controlled failure".into(),
            ))
        });
        run.send(&request())
    });
    assert_eq!(failure["error"]["id"], "secrets.keyring_read");
    assert!(cancel.is_cancelled());
    logger.shutdown()?;
    Ok(())
}

#[test]
fn resolving_and_sending_read_the_selected_credential_once() -> Test {
    let root = Temp::new()?;
    let logger = logger(&root)?;
    let text = answer().to_string();
    let stub = Stub::new(vec![http(
        200,
        json!({
            "content":[{"type":"text","text":text}],
            "choices":[{"message":{"content":text}}]
        }),
    )])?;
    let mut opts = options(&root, &stub.url);
    opts.model = "haiku".into();
    opts.environment.clear();
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let called = reads.clone();
    let mut client = run(opts, &logger)?;
    client.keyring = Box::new(move |_| {
        if called.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Ok("controlled-secret".into())
        } else {
            Err(sc_agent_config::KeyringError::Read(
                "credential read more than once".into(),
            ))
        }
    });
    let outcome = client.send(&request());
    assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(outcome?["answers"], answer()["answers"]);
    assert_eq!(stub.finish()?.len(), 1);
    logger.shutdown()?;
    Ok(())
}
