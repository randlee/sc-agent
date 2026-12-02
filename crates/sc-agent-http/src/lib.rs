//! A single blocking HTTP send with caller-supplied preflight and cancellation.
use sc_agent_types::{Cancel, Error, Failure, Method, Reply, Request, SendContext, Target, error};
use std::{
    net::IpAddr,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

/// Maximum wait between worker-result polls, bounding cancellation-check delay.
const CANCELLATION_CHECK_INTERVAL: Duration = Duration::from_millis(20);

fn network(detail: impl ToString) -> Failure {
    Failure::Other(error("http.network", detail))
}
fn with_context(mut failure: Failure, context: &str) -> Failure {
    match &mut failure {
        Failure::Timeout(inner) | Failure::Other(inner) => {
            let Error::Failure { message, .. } = inner;
            *message = format!("{context}: {message}");
        }
    }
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
fn cancelled() -> Failure {
    Failure::Other(error("decision.cancelled", "request cancelled"))
}
fn proxy_for_target(
    target: &ureq::http::Uri,
    environment_proxy: Option<ureq::Proxy>,
) -> Option<ureq::Proxy> {
    if target.host().is_some_and(|host| {
        host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    }) {
        None
    } else {
        environment_proxy
    }
}
fn agent(timeout: Duration, target: &str, environment_proxy: Option<ureq::Proxy>) -> ureq::Agent {
    let proxy = target
        .parse::<ureq::http::Uri>()
        .map_or(environment_proxy.clone(), |uri| {
            proxy_for_target(&uri, environment_proxy)
        });
    ureq::Agent::config_builder()
        .proxy(proxy)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .build()
        .new_agent()
}
fn valid_path(path: &str) -> Result<(), Failure> {
    if path.is_empty() || path.starts_with("//") || path.contains('\\') || path.contains('#') {
        return Err(network("invalid origin-relative request path"));
    }
    let uri = path
        .parse::<ureq::http::Uri>()
        .map_err(|e| network(format!("invalid origin-relative request path: {e}")))?;
    if uri.scheme().is_none() && uri.authority().is_none() && uri.path().starts_with('/') {
        Ok(())
    } else {
        Err(network("invalid origin-relative request path"))
    }
}
fn json_escaped(value: &str) -> Option<String> {
    let serialized = serde_json::to_string(value).ok()?;
    Some(serialized.strip_prefix('"')?.strip_suffix('"')?.to_owned())
}
fn hex_digit(nibble: u8, lowercase: bool) -> char {
    let digit = if nibble < 10 {
        b'0' + nibble
    } else {
        (if lowercase { b'a' } else { b'A' }) + (nibble - 10)
    };
    char::from(digit)
}
fn url_encoded(value: &str, form: bool, lowercase: bool) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else if form && byte == b' ' {
            encoded.push('+');
        } else {
            encoded.push('%');
            encoded.push(hex_digit(byte >> 4, lowercase));
            encoded.push(hex_digit(byte & 0x0f, lowercase));
        }
    }
    encoded
}
fn redact(text: &mut String, key: Option<&str>) {
    let Some(key) = key.filter(|key| !key.is_empty()) else {
        return;
    };
    let mut variants = vec![key.to_owned()];
    let mut escaped = key.to_owned();
    // Response text may be JSON and then escaped again while the provider error is formatted.
    for _ in 0..2 {
        let Some(next) = json_escaped(&escaped) else {
            break;
        };
        if next == escaped {
            break;
        }
        variants.push(next.clone());
        escaped = next;
    }
    for value in variants.clone() {
        for form in [false, true] {
            for lowercase in [false, true] {
                let encoded = url_encoded(&value, form, lowercase);
                if encoded != value {
                    variants.push(encoded);
                }
            }
        }
    }
    variants.sort();
    variants.dedup();
    variants.sort_by_key(|value| std::cmp::Reverse(value.len()));
    for variant in variants {
        if text.contains(&variant) {
            *text = text.replace(&variant, "[redacted]");
        }
    }
}
fn redact_failure(mut failure: Failure, key: Option<&str>) -> Failure {
    match &mut failure {
        Failure::Timeout(inner) | Failure::Other(inner) => {
            let Error::Failure {
                message, causes, ..
            } = inner;
            redact(message, key);
            for cause in causes.iter_mut() {
                redact(cause, key);
            }
        }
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
        valid_path(&request.path).map_err(|failure| {
            let mut path = request.path.clone();
            redact(&mut path, key);
            let escaped_path = format!("{path:?}");
            let failure = with_context(
                failure,
                &format!("refused HTTP request path {escaped_path}"),
            );
            redact_failure(failure, key)
        })?;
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
    match send(&prepared) {
        Ok(mut reply) => {
            redact(&mut reply.body, key);
            for (name, value) in &mut reply.headers {
                if key.is_some_and(|key| {
                    name.to_ascii_lowercase()
                        .contains(&key.to_ascii_lowercase())
                }) {
                    *name = "[redacted]".into();
                } else {
                    redact(name, key);
                }
                redact(value, key);
            }
            Ok(reply)
        }
        Err(failure) => Err(redact_failure(failure, key)),
    }
}
fn transport(prepared: Prepared, timeout: Duration) -> Result<Reply, Failure> {
    perform_with(prepared, |p| {
        let agent = agent(timeout, &p.url, ureq::Proxy::try_from_env());
        let mut response = match p.method {
            Method::Get => {
                let mut get = agent.get(&p.url);
                for (name, value) in &p.headers {
                    get = get.header(name, value);
                }
                get.call()
            }
            Method::Post => {
                let mut post = agent.post(&p.url);
                for (name, value) in &p.headers {
                    post = post.header(name, value);
                }
                post.send_json(&p.body)
            }
        }
        .map_err(send_error)?;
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
fn wait_with(
    ctx: &SendContext<'_>,
    mut poll: impl FnMut() -> Result<Option<Result<Reply, Failure>>, String>,
) -> Result<Reply, Failure> {
    loop {
        if (ctx.cancelled)() {
            return Err(cancelled());
        }
        match poll() {
            Ok(Some(result)) => {
                if (ctx.cancelled)() {
                    return Err(cancelled());
                }
                return result;
            }
            Ok(None) => {}
            Err(e) => return Err(with_context(network(e), "waiting for HTTP worker result")),
        }
    }
}
fn start_worker(
    prepared: Prepared,
    timeout: Duration,
) -> Result<mpsc::Receiver<Result<Reply, Failure>>, Failure> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let work = Box::new(move || {
        let _ = sender.send(transport(prepared, timeout));
    });
    std::thread::Builder::new()
        .spawn(work)
        .map_err(|e| with_context(network(e), "starting HTTP worker"))?;
    Ok(receiver)
}
fn dispatch(
    request: &Request,
    target: &Target,
    ctx: &SendContext<'_>,
    start: impl FnOnce(Prepared, Duration) -> Result<mpsc::Receiver<Result<Reply, Failure>>, Failure>,
) -> Result<Reply, Failure> {
    let prepared = prepare(request, target)?;
    if Instant::now().checked_add(ctx.timeout).is_none() {
        return Err(network(format!(
            "HTTP timeout {:?} exceeds supported range",
            ctx.timeout
        )));
    }
    if (ctx.cancelled)() {
        return Err(cancelled());
    }
    let receiver = start(prepared, ctx.timeout)?;
    wait_with(ctx, || {
        match receiver.recv_timeout(CANCELLATION_CHECK_INTERVAL) {
            Ok(value) => Ok(Some(value)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    })
}
/// Send one blocking HTTP request using a preflight-validated target. A `Get`
/// request ignores its body.
///
/// The caller must validate the endpoint, provider, bound origin, and plain-HTTP
/// policy before constructing the target. This function validates that the
/// request path is origin-relative before starting a worker, performs one send,
/// applies `ctx.timeout` to the whole send and body read, and does not follow
/// redirects. Every received status, including non-success statuses, is
/// returned in `Reply` for the caller to classify. Cancellation abandons a
/// worker that may still be in flight. Attached keys are redacted from returned
/// bodies, headers, and errors. Environment proxy settings are honored except for
/// loopback targets (`127.0.0.0/8`, `::1`, and `localhost`), which connect directly.
///
/// # Errors
/// Returns `Failure::Timeout` for a send timeout. Invalid paths, worker failures,
/// and other transport errors return `Failure::Other` with id `http.network`;
/// a timeout too large to represent as a deadline also returns `Failure::Other`
/// with id `http.network`, and the caller must supply a smaller timeout;
/// cancellation returns `Failure::Other` with id `decision.cancelled`.
pub fn send_once(
    request: &Request,
    target: &Target,
    ctx: &SendContext<'_>,
) -> Result<Reply, Failure> {
    dispatch(request, target, ctx, start_worker)
}

/// The type of `SendEffects::send`'s target, as `sc-agent-types` declares it.
type SendFn = dyn Fn(&Request, &Target, Duration) -> Result<Reply, Failure> + Send + Sync;
/// The production sender for `SendEffects::send`: each call runs `send_once`
/// with the given timeout and `cancel` as its cancellation signal.
///
/// A key stays inside the `Target` passed to each call and is used exactly as
/// `send_once` uses it; the sender holds no key.
#[must_use]
pub fn sender(cancel: &Arc<Cancel>) -> Arc<SendFn> {
    let cancel = cancel.clone();
    Arc::new(move |request, target, timeout| {
        let cancelled = || cancel.is_cancelled();
        send_once(
            request,
            target,
            &SendContext {
                cancelled: &cancelled,
                timeout,
            },
        )
    })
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
                auth: Some(AuthTemplate {
                    header_name: "Authorization".into(),
                    value_prefix: "Bearer ".into(),
                }),
            },
            Target::from_preflight("https://example.test".into(), || Ok(key.map(str::to_owned)))?,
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
    fn agent_configuration_covers_the_whole_send() {
        let timeout = Duration::from_secs(7);
        let proxy = ureq::Proxy::new("http://proxy.example.test:8080").unwrap();
        let client = agent(timeout, "https://example.test/v1", Some(proxy.clone()));
        assert_eq!(client.config().proxy(), Some(&proxy));
        assert_eq!(client.config().timeouts().global, Some(timeout));
        assert_eq!(client.config().max_redirects(), 0);
        assert!(!client.config().http_status_as_error());

        let loopback = agent(timeout, "http://127.0.0.1:9000/v1", Some(proxy));
        assert_eq!(loopback.config().proxy(), None);
    }
    #[test]
    fn environment_proxy_is_selected_by_target_without_opening_a_socket() {
        let proxy = ureq::Proxy::new("http://proxy.example.test:8080").unwrap();
        for target in [
            "http://127.0.0.1:9000",
            "http://127.42.0.1:9000",
            "https://[::1]:9000",
            "http://localhost:9000",
        ] {
            let uri = target.parse().unwrap();
            assert_eq!(
                proxy_for_target(&uri, Some(proxy.clone())),
                None,
                "{target}"
            );
        }
        let uri = "https://api.example.test/v1".parse().unwrap();
        assert_eq!(proxy_for_target(&uri, Some(proxy.clone())), Some(proxy));
    }
    #[test]
    fn invalid_paths_never_start_a_worker() -> Result<(), Error> {
        let started = Cell::new(false);
        let never = || false;
        let ctx = SendContext {
            cancelled: &never,
            timeout: Duration::from_secs(1),
        };
        for path in [
            "",
            "//evil.test/x",
            "https://evil.test/x",
            "/x#fragment",
            "/x\\evil",
            "/bad path",
        ] {
            let (req, target) = request(path, None)?;
            let value = dispatch(&req, &target, &ctx, |_, _| {
                started.set(true);
                Err(network("started"))
            });
            if path == "/bad path" {
                let Err(ref failure) = value else {
                    panic!("invalid URI accepted")
                };
                assert!(failure_fields(failure).3.contains("invalid uri character"));
            }
            assert!(value.is_err(), "accepted {path}");
            assert!(!started.get());
        }
        Ok(())
    }
    #[test]
    fn disconnected_worker_error_names_the_failed_operation() -> Result<(), Error> {
        let checks = Cell::new(0);
        let cancelled = || {
            let next = checks.get() + 1;
            checks.set(next);
            next > 2
        };
        let ctx = SendContext {
            cancelled: &cancelled,
            timeout: Duration::from_secs(1),
        };
        let (req, target) = request("/v1", None)?;
        let result = dispatch(&req, &target, &ctx, |_, _| {
            let (sender, receiver) = mpsc::channel::<Result<Reply, Failure>>();
            drop(sender);
            Ok(receiver)
        });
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
    fn refused_path_is_escaped_and_key_redacted_before_worker_start() -> Result<(), Error> {
        let started = Cell::new(false);
        let never = || false;
        let ctx = SendContext {
            cancelled: &never,
            timeout: Duration::from_secs(1),
        };
        let (req, target) = request("/v1/SkTopSecret\n#bad", Some("SkTopSecret"))?;
        let result = dispatch(&req, &target, &ctx, |_, _| {
            started.set(true);
            Err(network("worker started"))
        });
        let Err(failure) = result else {
            panic!("accepted an invalid path")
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
                .contains("refused HTTP request path")
        );
        assert!(failure_fields(&failure).3.contains(r"\n"));
        assert!(failure_fields(&failure).3.contains("[redacted]"));
        assert!(!failure_fields(&failure).3.contains("SkTopSecret"));
        assert!(!started.get());
        Ok(())
    }
    #[test]
    fn unrepresentable_timeout_never_starts_worker() -> Result<(), Error> {
        let started = Cell::new(false);
        let never = || false;
        let ctx = SendContext {
            cancelled: &never,
            timeout: Duration::MAX,
        };
        let (req, target) = request("/v1", None)?;
        let result = dispatch(&req, &target, &ctx, |_, _| {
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
    fn scripted_wait_checks_cancellation_before_and_after_ready() {
        let count = Cell::new(0);
        let cancelled = || {
            count.set(count.get() + 1);
            count.get() == 2
        };
        let ctx = SendContext {
            cancelled: &cancelled,
            timeout: Duration::from_secs(1),
        };
        let result = wait_with(&ctx, || {
            Ok(Some(Ok(Reply {
                status: 200,
                headers: vec![],
                body: "ok".into(),
            })))
        });
        let Err(failure) = result else {
            panic!("accepted ready reply after cancellation")
        };
        assert_eq!(failure_fields(&failure).0, "decision.cancelled");
        assert_eq!(failure_fields(&failure).1, "cancelled");
        let never = || false;
        let ctx = SendContext {
            cancelled: &never,
            timeout: Duration::from_secs(1),
        };
        let mut calls = 0;
        let reply = wait_with(&ctx, || {
            calls += 1;
            if calls == 1 {
                Ok(None)
            } else {
                Ok(Some(Ok(Reply {
                    status: 429,
                    headers: vec![],
                    body: "busy".into(),
                })))
            }
        });
        assert_eq!(reply.map(|r| r.status).ok(), Some(429));
    }
    #[test]
    fn scripted_wait_cancels_after_pending_poll() {
        let polls = Cell::new(0);
        let cancelled = || polls.get() > 0;
        let ctx = SendContext {
            cancelled: &cancelled,
            timeout: Duration::from_secs(1),
        };
        let result = wait_with(&ctx, || {
            let call = polls.get() + 1;
            polls.set(call);
            if call == 1 {
                Ok(None)
            } else {
                Err("poll repeated after cancellation".into())
            }
        });
        let Err(failure) = result else {
            panic!("accepted a reply after cancellation")
        };
        assert_eq!(failure_fields(&failure).0, "decision.cancelled");
        assert_eq!(polls.get(), 1);
    }
    #[test]
    fn scripted_wait_returns_poll_errors_as_network_failures() {
        let never = || false;
        let ctx = SendContext {
            cancelled: &never,
            timeout: Duration::from_secs(1),
        };
        let mut polls = 0;
        let result = wait_with(&ctx, || {
            polls += 1;
            if polls == 1 {
                Err("worker disconnected".into())
            } else {
                Ok(Some(Ok(Reply {
                    status: 200,
                    headers: vec![],
                    body: "unexpected".into(),
                })))
            }
        });
        let Err(Failure::Other(error)) = result else {
            panic!("poll error was not returned as Failure::Other")
        };
        let failure = Failure::Other(error);
        assert_eq!(failure_fields(&failure).0, "http.network");
        assert_eq!(failure_fields(&failure).1, "network");
        assert_eq!(polls, 1);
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
    fn json_escaped_key_in_reply_is_redacted() -> Result<(), Error> {
        let key = r#"secret"quoted\path"#;
        let serialized = serde_json::to_string(key).map_err(|source| error("test.json", source))?;
        let escaped = &serialized[1..serialized.len() - 1];
        let reply = perform_with(prepared("/v1", Some(key))?, |_| {
            Ok(Reply {
                status: 401,
                headers: vec![],
                body: format!(r#"{{"error":"{escaped}"}}"#),
            })
        })
        .map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })?;
        assert_eq!(reply.body, r#"{"error":"[redacted]"}"#);
        assert!(!reply.body.contains(escaped));
        Ok(())
    }
    #[test]
    fn url_encoded_key_in_reply_is_redacted() -> Result<(), Error> {
        let key = "secret/path with space";
        let reply = perform_with(prepared("/v1", Some(key))?, |_| {
            Ok(Reply {
                status: 401,
                headers: vec![],
                body: r#"{"error":"secret%2Fpath%20with%20space"}"#.into(),
            })
        })
        .map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })?;
        assert_eq!(reply.body, r#"{"error":"[redacted]"}"#);
        assert!(!reply.body.contains("secret%2Fpath%20with%20space"));
        Ok(())
    }
    #[test]
    fn escaped_error_body_key_is_redacted() -> Result<(), Error> {
        let key = r#"secret"quoted\path"#;
        let serialized = serde_json::to_string(key).map_err(|source| error("test.json", source))?;
        let escaped = &serialized[1..serialized.len() - 1];
        let body = format!(r#"{{"error":"{escaped}"}}"#);
        let failure = perform_with(prepared("/v1", Some(key))?, |_| {
            Err(Failure::Other(error(
                "http.network",
                format!("provider error body: {body:?}"),
            )))
        });
        let Err(failure) = failure else {
            panic!("expected provider failure")
        };
        assert_eq!(failure_fields(&failure).0, "http.network");
        let message = failure_fields(&failure).3;
        assert!(message.contains("[redacted]"), "{message}");
        assert!(!message.contains(key), "{message}");
        assert!(!message.contains(escaped), "{message}");
        Ok(())
    }
    #[test]
    fn echoed_header_name_is_redacted_ascii_case_insensitively() -> Result<(), Error> {
        let reply = perform_with(prepared("/v1", Some("SkTopSecret"))?, |_| {
            Ok(Reply {
                status: 200,
                headers: vec![("sktopsecret".into(), "echoed".into())],
                body: "ok".into(),
            })
        })
        .map_err(|failure| match failure {
            Failure::Timeout(error) | Failure::Other(error) => error,
        })?;
        assert_eq!(reply.headers, vec![("[redacted]".into(), "echoed".into())]);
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
        let result = Target::from_preflight("https://example.test".into(), || {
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
        let never = || false;
        let context = SendContext {
            cancelled: &never,
            timeout: Duration::from_secs(2),
        };
        let (req, target) = request("/v1", None)?;
        let value = dispatch(&req, &target, &context, |_, timeout| {
            assert_eq!(timeout, Duration::from_secs(2));
            let (tx, rx) = mpsc::channel();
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
        let yes = || true;
        let context = SendContext {
            cancelled: &yes,
            timeout: Duration::from_secs(2),
        };
        let value = dispatch(&req, &target, &context, |_, _| {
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
