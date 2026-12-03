//! A single blocking HTTP send with caller-supplied preflight and cancellation.
use sc_agent_types::{Cancel, Error, Failure, Method, Reply, Request, SendFn, Target, error};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn network(detail: impl ToString) -> Failure {
    Failure::Other(error("http.network", detail))
}
fn with_context(mut failure: Failure, context: &str) -> Failure {
    let (Failure::Timeout(inner) | Failure::Other(inner)) = &mut failure;
    let Error::Failure { message, .. } = inner;
    *message = format!("{context}: {message}");
    failure
}
fn transport_error(e: ureq::Error) -> Failure {
    if matches!(e, ureq::Error::Timeout(_)) {
        Failure::Timeout(error("http.network", e))
    } else {
        network(e)
    }
}
fn send_error(error: ureq::Error) -> Failure {
    with_context(transport_error(error), "sending HTTP request")
}
fn read_error(error: ureq::Error) -> Failure {
    with_context(transport_error(error), "reading HTTP response body")
}
fn agent(proxy: Option<ureq::Proxy>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(proxy)
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .new_agent()
}
fn redact(text: &mut String, key: Option<&str>) {
    if let Some(key) = key {
        *text = text.replace(key, "[redacted]");
    }
}
fn redact_failure(mut failure: Failure, key: Option<&str>) -> Failure {
    let (Failure::Timeout(inner) | Failure::Other(inner)) = &mut failure;
    let Error::Failure {
        message, causes, ..
    } = inner;
    redact(message, key);
    for cause in causes.iter_mut() {
        redact(cause, key);
    }
    failure
}
/// One send, fully resolved and owned so a worker thread can run it.
struct Prepared {
    method: Method,
    url: String,
    headers: Vec<(String, String)>,
    body: serde_json::Value,
    key: Option<String>,
}
fn prepare(request: &Request, target: &Target) -> Result<Prepared, Failure> {
    target.with_send_parts(|endpoint, key| {
        let key = key.filter(|key| !key.is_empty());
        let mut headers = request.headers.clone();
        if let (Some(template), Some(key)) = (&request.auth, key) {
            headers.push((
                template.header_name.clone(),
                format!("{}{key}", template.value_prefix),
            ));
        }
        Ok(Prepared {
            method: request.method,
            url: format!(
                "{}/{}",
                endpoint.trim_end_matches('/'),
                request.path.trim_start_matches('/')
            ),
            headers,
            body: request.body.clone(),
            key: key.map(str::to_owned),
        })
    })
}
fn perform_with(
    prepared: Prepared,
    send: impl FnOnce(&Prepared) -> Result<Reply, Failure>,
) -> Result<Reply, Failure> {
    let key = prepared.key.as_deref();
    let mut reply = send(&prepared).map_err(|failure| redact_failure(failure, key))?;
    redact(&mut reply.body, key);
    for (_, value) in &mut reply.headers {
        redact(value, key);
    }
    Ok(reply)
}
fn transport(agent: &ureq::Agent, prepared: Prepared, timeout: Duration) -> Result<Reply, Failure> {
    perform_with(prepared, |p| {
        let (method, body) = match p.method {
            Method::Get => (ureq::http::Method::GET, Vec::new()),
            Method::Post => (
                ureq::http::Method::POST,
                serde_json::to_vec(&p.body)
                    .map_err(|failure| send_error(ureq::Error::Json(failure)))?,
            ),
        };
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(p.url.as_str());
        for (name, value) in &p.headers {
            request = request.header(name, value);
        }
        let request = request
            .body(body)
            .map_err(|failure| send_error(failure.into()))?;
        let request = agent
            .configure_request(request)
            .timeout_global(Some(timeout))
            .build();
        let mut response = agent.run(request).map_err(send_error)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.to_string(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect();
        let body = response
            .body_mut()
            .with_config()
            .lossy_utf8(true)
            .read_to_string()
            .map_err(read_error)?;
        Ok(Reply {
            status,
            headers,
            body,
        })
    })
}
type WorkerResult = crossbeam_channel::Receiver<Result<Reply, Failure>>;

fn start_worker(
    agent: ureq::Agent,
    prepared: Prepared,
    timeout: Duration,
) -> Result<WorkerResult, Failure> {
    let (sender, receiver) = crossbeam_channel::bounded(1);
    std::thread::Builder::new()
        .spawn(move || {
            let _ = sender.send(transport(&agent, prepared, timeout));
        })
        .map_err(|e| with_context(network(e), "starting HTTP worker"))?;
    Ok(receiver)
}
fn dispatch(
    request: &Request,
    target: &Target,
    timeout: Duration,
    cancel: &Cancel,
    start: impl FnOnce(Prepared, Duration) -> Result<WorkerResult, Failure>,
) -> Result<Reply, Failure> {
    let prepared = prepare(request, target)?;
    if Instant::now().checked_add(timeout).is_none() {
        return Err(network(format!(
            "HTTP timeout {timeout:?} exceeds supported range"
        )));
    }
    cancel.check().map_err(Failure::Other)?;
    receive(cancel, &start(prepared, timeout)?)
}

fn receive(cancel: &Cancel, receiver: &WorkerResult) -> Result<Reply, Failure> {
    cancel
        .recv(receiver, "http.network")
        .map_err(|error| match error {
            Error::Failure {
                id: "http.network", ..
            } => with_context(Failure::Other(error), "waiting for HTTP worker result"),
            _ => Failure::Other(error),
        })?
}
fn is_loopback(url: &str) -> bool {
    url.parse::<ureq::http::Uri>().is_ok_and(|uri| {
        uri.host().is_some_and(|host| {
            host.eq_ignore_ascii_case("localhost")
                || host
                    .trim_matches(['[', ']'])
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        })
    })
}
fn agent_for<'a>(url: &str, direct: &'a ureq::Agent, proxied: &'a ureq::Agent) -> &'a ureq::Agent {
    if is_loopback(url) { direct } else { proxied }
}
fn configured_proxy(proxy: Option<&str>) -> Result<Option<ureq::Proxy>, Error> {
    let proxy = match proxy {
        None => None,
        Some("env") => ureq::Proxy::try_from_env(),
        Some(url) => {
            Some(ureq::Proxy::new(url).map_err(|_| error("config.invalid", "invalid proxy URL"))?)
        }
    };
    match proxy {
        Some(proxy) if proxy.username().is_some() || proxy.password().is_some() => Err(error(
            "config.invalid",
            "proxy credentials are not supported",
        )),
        proxy => Ok(proxy),
    }
}
/// Reuse an HTTP agent for single sends. Each send uses the caller's preflight
/// target and whole-send timeout, preserves all response statuses, and disables
/// redirects. Cancellation wakes the caller while the worker may still be in
/// flight. Returned bodies, header values and errors redact the attached key.
/// Proxies are disabled unless configured, and loopback targets are always direct.
/// # Errors
/// Returns `config.invalid` when the proxy URL cannot be parsed.
pub fn sender(cancel: &Arc<Cancel>, proxy: Option<&str>) -> Result<Arc<SendFn>, Error> {
    let direct = agent(None);
    let proxied = agent(configured_proxy(proxy)?);
    let cancel = cancel.clone();
    Ok(Arc::new(move |request, target, timeout| {
        dispatch(request, target, timeout, &cancel, |job, limit| {
            start_worker(agent_for(&job.url, &direct, &proxied).clone(), job, limit)
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_agent_types::AuthTemplate;
    use std::cell::Cell;

    fn request(path: &str, key: Option<&str>) -> Result<(Request, Target), Error> {
        Ok((
            Request {
                method: Method::Post,
                path: path.into(),
                headers: vec![],
                body: serde_json::json!({"test":true}),
                auth: Some(AuthTemplate::bearer()),
            },
            Target::new("https://example.test".into(), key.map(str::to_owned))?,
        ))
    }
    fn prepared(path: &str, key: Option<&str>) -> Result<Prepared, Error> {
        let (request, target) = request(path, key)?;
        prepare(&request, &target).map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })
    }
    fn failure_fields(f: &Failure) -> (&str, &str, &str, &str) {
        let e = match f {
            Failure::Timeout(e) | Failure::Other(e) => e,
        };
        let Error::Failure {
            id,
            category,
            action,
            message,
            ..
        } = e;
        (id, category.as_str(), action, message)
    }
    #[test]
    fn proxy_off_by_default_and_loopback_always_direct() {
        const CHILD: &str = "SC_HTTP_PROXY_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::proxy_off_by_default_and_loopback_always_direct",
                ])
                .env(CHILD, "1")
                .env("HTTPS_PROXY", "http://proxy.example:8080")
                .env_remove("ALL_PROXY")
                .env_remove("all_proxy")
                .env("NO_PROXY", "bypass.example")
                .status()
                .expect("run isolated proxy test");
            assert!(status.success());
            return;
        }
        let direct = agent(configured_proxy(None).unwrap());
        assert!(direct.config().proxy().is_none());
        let env_proxy = configured_proxy(Some("env"))
            .unwrap()
            .expect("environment proxy");
        assert!(env_proxy.is_no_proxy(&"https://bypass.example/".parse().unwrap()));
        assert!(!env_proxy.is_no_proxy(&"https://other.example/".parse().unwrap()));
        let proxied = agent(Some(ureq::Proxy::new("http://proxy.example:8080").unwrap()));
        assert!(proxied.config().proxy().is_some());
        for url in [
            "http://localhost:3/",
            "http://127.3.4.5:3/",
            "http://[::1]:3/",
        ] {
            assert!(
                agent_for(url, &direct, &proxied).config().proxy().is_none(),
                "{url}"
            );
        }
        assert!(
            agent_for("https://example.test/", &direct, &proxied)
                .config()
                .proxy()
                .is_some()
        );
    }
    #[test]
    fn environment_proxy_credentials_are_rejected_without_leaking() {
        const CHILD: &str = "SC_HTTP_AUTH_PROXY_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::environment_proxy_credentials_are_rejected_without_leaking",
                ])
                .env(CHILD, "1")
                .env("ALL_PROXY", "http://user:secret@proxy.example:8080")
                .status()
                .expect("run isolated credential test");
            assert!(status.success());
            return;
        }
        let error = match configured_proxy(Some("env")) {
            Ok(_) => panic!("credentialed env proxy accepted"),
            Err(error) => error,
        };
        let Error::Failure { id, message, .. } = error;
        assert_eq!(id, "config.invalid");
        assert!(!message.contains("secret"));
    }
    #[test]
    fn invalid_proxy_error_omits_credentials() {
        let cancel = Arc::new(Cancel::default());
        let error = match sender(&cancel, Some("http://user:secret@")) {
            Ok(_) => panic!("invalid proxy accepted"),
            Err(error) => error,
        };
        let Error::Failure { id, message, .. } = error;
        assert_eq!(id, "config.invalid");
        assert!(!message.contains("secret"));
        let error = match sender(&cancel, Some("http://user:secret@proxy.example:8080")) {
            Ok(_) => panic!("credentialed proxy accepted"),
            Err(error) => error,
        };
        let Error::Failure { id, message, .. } = error;
        assert_eq!(id, "config.invalid");
        assert!(!message.contains("secret"));
    }
    #[test]
    fn agent_configuration_preserves_statuses_and_disables_redirects() {
        let client = agent(None);
        assert_eq!(client.config().max_redirects(), 0);
        assert!(!client.config().http_status_as_error());
    }

    #[test]
    fn production_receive_wakes_when_a_pending_send_is_cancelled() {
        let cancel = Arc::new(Cancel::default());
        let (worker, receiver) = crossbeam_channel::bounded(1);
        let (started, ready) = crossbeam_channel::bounded(1);
        let (finished, result) = crossbeam_channel::bounded(1);
        let waiting = cancel.clone();
        std::thread::spawn(move || {
            if started.send(()).is_ok() {
                let _ = finished.send(receive(&waiting, &receiver));
            }
        });
        // The channels drive the test. These deadlines only bound a failure.
        let backstop = Duration::from_secs(5);
        ready
            .recv_timeout(backstop)
            .expect("receive thread did not start");
        cancel.cancel();
        let failure = result
            .recv_timeout(backstop)
            .expect("receive did not return after cancellation")
            .expect_err("pending receive succeeded after cancellation");
        assert_eq!(failure_fields(&failure).0, "decision.cancelled");
        drop(worker);
    }

    #[test]
    fn disconnected_worker_error_names_the_failed_operation() -> Result<(), Error> {
        let (req, target) = request("/v1", None)?;
        let result = dispatch(
            &req,
            &target,
            Duration::from_secs(1),
            &Cancel::default(),
            |_, _| {
                let (sender, receiver) = crossbeam_channel::unbounded::<Result<Reply, Failure>>();
                drop(sender);
                Ok(receiver)
            },
        );
        let Err(failure) = result else {
            panic!("accepted a disconnected worker")
        };
        assert_eq!(failure_fields(&failure).0, "http.network");
        assert_eq!(failure_fields(&failure).1, "network");
        assert_eq!(
            failure_fields(&failure).2,
            "Check the provider endpoint and network connection, then retry."
        );
        assert!(
            failure_fields(&failure)
                .3
                .contains("waiting for HTTP worker result")
        );
        Ok(())
    }
    #[test]
    fn unrepresentable_timeout_never_starts_worker() -> Result<(), Error> {
        let started = Cell::new(false);
        let (req, target) = request("/v1", None)?;
        let result = dispatch(&req, &target, Duration::MAX, &Cancel::default(), |_, _| {
            started.set(true);
            Err(network("worker started"))
        });
        let Err(failure) = result else {
            panic!("overflowing timeout accepted")
        };
        assert_eq!(failure_fields(&failure).0, "http.network");
        assert!(failure_fields(&failure).3.contains("timeout"));
        assert!(!started.get());
        Ok(())
    }
    #[test]
    fn cancellation_wins_when_the_worker_result_is_already_ready() {
        let cancel = Cancel::default();
        let (worker, receiver) = crossbeam_channel::bounded(1);
        worker
            .send(Ok(Reply {
                status: 200,
                headers: vec![],
                body: "ok".into(),
            }))
            .expect("worker result should fit");
        cancel.cancel();
        let failure = receive(&cancel, &receiver).expect_err("cancelled send returned a reply");
        assert_eq!(failure_fields(&failure).0, "decision.cancelled");
        assert_eq!(failure_fields(&failure).1, "cancelled");
    }
    #[test]
    fn replies_auth_and_failures_are_redacted_without_reclassification() -> Result<(), Error> {
        for status in [401, 429] {
            let reply = perform_with(prepared("/v1", Some("topsecret"))?, |p| {
                assert_eq!(p.url, "https://example.test/v1");
                assert_eq!(
                    p.headers,
                    vec![("Authorization".into(), "Bearer topsecret".into())]
                );
                Ok(Reply {
                    status,
                    headers: vec![("X-Echo".into(), "prefix topsecret suffix".into())],
                    body: "before topsecret after".into(),
                })
            });
            let reply = reply.map_err(|f| match f {
                Failure::Timeout(e) | Failure::Other(e) => e,
            })?;
            assert_eq!(reply.status, status);
            assert_eq!(reply.body, "before [redacted] after");
            assert_eq!(reply.headers[0].1, "prefix [redacted] suffix");
        }
        let failure = perform_with(prepared("/v1", Some("topsecret"))?, |_| {
            Err(Failure::Timeout(error(
                "http.network",
                "before topsecret after",
            )))
        });
        let Err(failure) = failure else {
            panic!("expected timeout")
        };
        assert!(matches!(failure, Failure::Timeout(_)));
        assert_eq!(
            failure_fields(&failure),
            (
                "http.network",
                "network",
                "Check the provider endpoint and network connection, then retry.",
                "before [redacted] after"
            )
        );
        let failure = perform_with(prepared("/v1", Some("topsecret"))?, |_| {
            Err(Failure::Other(error(
                "http.network",
                "before topsecret after",
            )))
        });
        let Err(failure) = failure else {
            panic!("expected other failure")
        };
        assert!(matches!(failure, Failure::Other(_)));
        assert_eq!(
            failure_fields(&failure),
            (
                "http.network",
                "network",
                "Check the provider endpoint and network connection, then retry.",
                "before [redacted] after"
            )
        );
        Ok(())
    }
    #[test]
    fn key_in_structured_cause_is_redacted_in_all_output() {
        let failure =
            sc_agent_types::contextual(error("http.network", "original"), "token secret-123", None);
        let redacted = redact_failure(Failure::Other(failure), Some("secret-123"));
        let Failure::Other(error) = redacted else {
            unreachable!("expected other failure")
        };
        let encoded = serde_json::to_value(&error).expect("serialize error");
        assert_eq!(encoded["message"], "original; token [redacted]");
        assert_eq!(encoded["causes"], serde_json::json!(["token [redacted]"]));
        assert!(!error.to_string().contains("secret-123"));
    }

    #[test]
    fn unreserved_key_is_redacted_in_structured_body_and_header_values() -> Result<(), Error> {
        let key = "aZ09-._~";
        let body = serde_json::json!({"error": key}).to_string();
        let reply = perform_with(prepared("/v1", Some(key))?, |_| {
            Ok(Reply {
                status: 401,
                headers: vec![("x-echo".into(), format!("echo {key} {key}"))],
                body,
            })
        })
        .map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })?;
        assert_eq!(reply.body, r#"{"error":"[redacted]"}"#);
        assert_eq!(
            reply.headers,
            vec![("x-echo".into(), "echo [redacted] [redacted]".into())]
        );
        Ok(())
    }
    #[test]
    fn timeout_and_other_errors_keep_network_contract() {
        let a = transport_error(ureq::Error::Timeout(ureq::Timeout::Global));
        assert!(matches!(a, Failure::Timeout(_)));
        assert_eq!(
            (
                failure_fields(&a).0,
                failure_fields(&a).1,
                failure_fields(&a).2
            ),
            (
                "http.network",
                "network",
                "Check the provider endpoint and network connection, then retry."
            )
        );
        let b = transport_error(ureq::Error::BadUri("controlled failure".into()));
        assert!(matches!(b, Failure::Other(_)));
        assert!(failure_fields(&b).3.contains("controlled failure"));
        assert_eq!(
            (
                failure_fields(&b).0,
                failure_fields(&b).1,
                failure_fields(&b).2
            ),
            (
                "http.network",
                "network",
                "Check the provider endpoint and network connection, then retry."
            )
        );
    }
    #[test]
    fn operation_errors_preserve_ids_variants_and_step_context() {
        let cases = [
            (
                send_error as fn(ureq::Error) -> Failure,
                "sending HTTP request",
            ),
            (read_error, "reading HTTP response body"),
        ];
        for (map_error, operation) in cases {
            let other = map_error(ureq::Error::BadUri("controlled failure".into()));
            assert!(matches!(other, Failure::Other(_)));
            assert_eq!(failure_fields(&other).0, "http.network");
            assert!(failure_fields(&other).3.contains(operation));
            assert!(failure_fields(&other).3.contains("controlled failure"));

            let timeout = map_error(ureq::Error::Timeout(ureq::Timeout::Global));
            assert!(matches!(timeout, Failure::Timeout(_)));
            assert_eq!(failure_fields(&timeout).0, "http.network");
            assert!(failure_fields(&timeout).3.contains(operation));
        }
    }
    #[test]
    fn failed_preflight_lookup_is_preserved_and_called_once() {
        let calls = Cell::new(0);
        let result = Target::from_keyed_preflight("https://example.test".into(), "KEY", || {
            calls.set(calls.get() + 1);
            Err(error("secrets.key_missing", "lookup failed"))
        });
        let Err(Error::Failure { id, message, .. }) = result else {
            panic!("lookup accepted")
        };
        assert_eq!(calls.get(), 1);
        assert_eq!(id, "secrets.key_missing");
        assert_eq!(message, "lookup failed");
    }
    #[test]
    fn dispatch_handles_ready_and_pre_dispatch_cancellation() -> Result<(), Error> {
        let cancel = Cancel::default();
        let timeout = Duration::from_secs(2);
        let (req, target) = request("/v1", None)?;
        let value = dispatch(&req, &target, timeout, &cancel, |_, timeout| {
            assert_eq!(timeout, Duration::from_secs(2));
            let (tx, rx) = crossbeam_channel::unbounded();
            tx.send(Ok(Reply {
                status: 401,
                headers: vec![],
                body: "denied".into(),
            }))
            .map_err(network)?;
            Ok(rx)
        });
        assert_eq!(value.ok().map(|r| r.status), Some(401));
        let started = Cell::new(false);
        cancel.cancel();
        let value = dispatch(&req, &target, timeout, &cancel, |_, _| {
            started.set(true);
            Err(network("unexpected"))
        });
        let Err(failure) = value else {
            panic!("accepted cancelled send")
        };
        assert_eq!(failure_fields(&failure).0, "decision.cancelled");
        assert!(!started.get());
        let reply = perform_with(prepared("/v1", Some(""))?, |p| {
            assert!(p.headers.is_empty());
            Ok(Reply {
                status: 204,
                headers: vec![("X-Empty-Key".into(), "unchanged".into())],
                body: "unchanged".into(),
            })
        });
        let reply = reply.map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })?;
        assert_eq!(reply.status, 204);
        assert_eq!(reply.body, "unchanged");
        assert_eq!(
            reply.headers,
            vec![("X-Empty-Key".into(), "unchanged".into())]
        );
        Ok(())
    }
    #[test]
    fn prepare_keeps_the_request_method_and_auth() -> Result<(), Error> {
        let (mut req, target) = request("/models", Some("topsecret"))?;
        req.method = Method::Get;
        let get = prepare(&req, &target).map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })?;
        assert_eq!(get.method, Method::Get);
        assert_eq!(get.url, "https://example.test/models");
        assert_eq!(
            get.headers,
            vec![("Authorization".into(), "Bearer topsecret".into())]
        );
        assert_eq!(prepared("/v1", None)?.method, Method::Post);
        Ok(())
    }
}
