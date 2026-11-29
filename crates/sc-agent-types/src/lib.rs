use sc_agent_schema::{DecisionRequest, DecisionResult, LlmRequest};
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Serialize, thiserror::Error)]
#[serde(untagged)]
#[error("{id}: {message}")]
pub enum Error {
    Failure {
        id: &'static str,
        message: String,
        action: &'static str,
        category: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        attempts: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        session_id: Option<String>,
    },
}
/// Keep an earlier error and append a later failure's detail.
pub fn after_failure(
    mut value: Value,
    completion: Result<(), impl ToString>,
    id: &'static str,
) -> Value {
    let Err(failure) = completion else {
        return value;
    };
    if let Some(detail) = value.get_mut("error").and_then(Value::as_object_mut) {
        let message = detail.get("message").and_then(Value::as_str).unwrap_or("");
        detail.insert(
            "message".into(),
            json!(format!("{message}; {id}: {}", failure.to_string())),
        );
        value
    } else {
        result(Err(error(id, failure)))
    }
}
pub fn error(id: &'static str, message: impl ToString) -> Error {
    let fix_input = "Fix the named input or provider response.";
    let retry = "Retry later.";
    let (category, action) = match id {
        "secrets.keyring_timeout" => (
            "auth",
            "Approve keychain access, or set the environment variable or .env key.",
        ),
        "secrets.keyring_read" => (
            "auth",
            "Restore platform keyring access, or set the key in the environment or repository .env.",
        ),
        "secrets.key_missing" => (
            "auth",
            "Set the key in the environment, repository .env, or platform keyring.",
        ),
        "secrets.key_malformed" | "http.auth" => ("auth", "Check the provider API key."),
        "http.network" => ("network", retry),
        "http.provider_busy" => ("busy", retry),
        "decision.api_status" => ("other", fix_input),
        "http.quota_exhausted" => ("quota", fix_input),
        "decision.cancelled" => ("cancelled", fix_input),
        "decision.response_parse" | "decision.schema_mismatch" => ("response_invalid", fix_input),
        s if s.starts_with("log.") => ("log", fix_input),
        s if s.starts_with("config.") => ("config", fix_input),
        _ => ("validation", fix_input),
    };
    Error::Failure {
        id,
        message: message.to_string(),
        category,
        action,
        attempts: None,
        session_id: None,
    }
}

pub fn result(value: Result<Value, Error>) -> Value {
    match value {
        Ok(value) => json!({"ok":true,"value":value}),
        Err(error) => json!({"ok":false,"error":error}),
    }
}

pub fn slug(value: &str) -> Result<(), Error> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || !value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err(error(
            "log.invalid_slug",
            "project and agent_role must be lowercase slugs",
        ));
    }
    Ok(())
}

pub fn digest(request: &Value, question: &str) -> Result<String, Error> {
    let mut input = request
        .as_object()
        .cloned()
        .ok_or_else(|| error("decision.request_parse", "request must be an object"))?;
    let selected = input
        .remove("questions")
        .and_then(|v| v.get(question).cloned())
        .ok_or_else(|| error("decision.request_parse", "question id missing"))?;
    input.insert("questions".into(), json!({question:selected}));
    let text = serde_json::to_vec(&input).map_err(|e| error("decision.encode", e))?;
    sc_sha::calculate_hash(sc_sha::HashInput::TextFileBytes {
        utf8_file_bytes: &text,
    })
    .map(|h| h.template().to_string())
    .map_err(|e| error("decision.encode", e))
}

pub trait Decision {
    fn decide(&self, req: &DecisionRequest) -> Result<DecisionResult, Error>;
}
pub trait Llm {
    fn call(&self, req: &LlmRequest) -> Result<Value, Error>;
}
pub const DEFAULT_SYSTEM_PROMPT: &str = "Answer every question in the decision request. Reply with one JSON object that matches the supplied schema, including probabilities and confidence.";

/// Cancellation and whole-send timeout supplied by the caller.
///
/// This context is per-thread: the cancellation callback is invoked by the
/// thread using the context and need not be `Sync`.
pub struct SendContext<'a> {
    pub cancelled: &'a dyn Fn() -> bool,
    pub timeout: std::time::Duration,
}

/// Header template supplied by the wire adapter.
#[derive(Clone, Debug)]
pub struct AuthTemplate {
    pub header_name: String,
    pub value_prefix: String,
}

/// An endpoint and credential already checked by the caller's preflight.
pub struct Target {
    endpoint: String,
    key: Option<String>,
}
impl Target {
    /// Build a target after the caller validates its endpoint and provider policy.
    ///
    /// The caller owns URL, provider, bound-origin, and plain-HTTP preflight.
    /// `lookup_key` runs exactly once after that preflight; a keyless target is
    /// represented by `Ok(None)`. The endpoint and resolved key stay private.
    ///
    /// # Errors
    /// Returns the original error from `lookup_key` without changing it.
    pub fn from_preflight(
        endpoint: String,
        lookup_key: impl FnOnce() -> Result<Option<String>, Error>,
    ) -> Result<Self, Error> {
        Ok(Self {
            endpoint,
            key: lookup_key()?,
        })
    }
    /// Lend the checked endpoint and optional key to one operation.
    ///
    /// This is the only access to the target's private endpoint and credential.
    /// The operation runs once, and its result is returned unchanged.
    ///
    /// # Errors
    /// Returns the error produced by `send` unchanged.
    pub fn with_send_parts<T, E>(
        &self,
        send: impl FnOnce(&str, Option<&str>) -> Result<T, E>,
    ) -> Result<T, E> {
        send(&self.endpoint, self.key.as_deref())
    }
}

/// One HTTP request supplied by a wire adapter.
pub struct Request {
    pub target: Target,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
    pub auth: Option<AuthTemplate>,
}
/// A received HTTP status, headers, and text body.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}
/// A timeout or another typed send failure.
#[derive(Debug)]
pub enum Failure {
    Timeout(Error),
    Other(Error),
}

#[cfg(test)]
mod tests {
    use super::SendContext;
    use std::{cell::Cell, time::Duration};

    #[test]
    fn send_context_accepts_a_per_thread_cancellation_callback() {
        let cancelled = Cell::new(false);
        let is_cancelled = || cancelled.get();
        let context = SendContext {
            cancelled: &is_cancelled,
            timeout: Duration::from_secs(1),
        };

        assert!(!(context.cancelled)());
        cancelled.set(true);
        assert!((context.cancelled)());
    }
}
