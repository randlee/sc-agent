use sc_agent_schema::{
    Answer, CacheKey, DecisionRequest, DecisionResult, LlmRequest, MessageRow, NewResponseRow,
    RequestDigest, ResponseRow, RunEndRow, RunEntryRecord, RunEntryRow, RunId, RunRecord, RunRow,
    SchemaVersionRow, SessionId, SessionRecord, SuccessfulQuery,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fmt::Display,
    hash::{BuildHasher, RandomState},
    ops::RangeInclusive,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// The category of an error. This is the one table of categories, their consumer codes and
/// retryability (REQ-SAG-0017, ADR-SAG-0019 decision 6).
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Busy,
    Quota,
    Auth,
    Network,
    ResponseInvalid,
    Validation,
    Cancelled,
    Config,
    Log,
    Other,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Busy,
        Category::Quota,
        Category::Auth,
        Category::Network,
        Category::ResponseInvalid,
        Category::Validation,
        Category::Cancelled,
        Category::Config,
        Category::Log,
        Category::Other,
    ];
    /// The category name as it appears in serialized errors.
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Busy => "busy",
            Category::Quota => "quota",
            Category::Auth => "auth",
            Category::Network => "network",
            Category::ResponseInvalid => "response_invalid",
            Category::Validation => "validation",
            Category::Cancelled => "cancelled",
            Category::Config => "config",
            Category::Log => "log",
            Category::Other => "other",
        }
    }
    /// The code a consumer reports for this category.
    pub fn code(self) -> &'static str {
        match self {
            Category::Busy => "DECIDR.OVERLOADED",
            Category::Quota => "DECIDR.RATE_LIMITED",
            Category::Auth => "AUTH.CREDENTIALS",
            Category::Network => "DECIDR.NETWORK",
            Category::ResponseInvalid => "DECIDR.RESPONSE_INVALID",
            Category::Validation => "DECIDR.VALIDATION",
            Category::Cancelled => "CANCELED",
            Category::Config => "DECIDR.CONFIG",
            Category::Log => "DECIDR.LOG",
            Category::Other => "DECIDR.ERROR",
        }
    }
    /// Worth resubmitting as a new call later: true only for `busy` and `network`.
    pub fn retryable(self) -> bool {
        matches!(self, Category::Busy | Category::Network)
    }
}

#[derive(Debug)]
pub enum Error {
    Failure {
        id: &'static str,
        message: String,
        action: &'static str,
        category: Category,
        attempts: Option<u32>,
        session_id: Option<String>,
        causes: Box<Vec<String>>,
    },
}
impl Error {
    fn combined_message(message: &str, causes: &[String]) -> String {
        let mut combined = message.to_owned();
        for cause in causes {
            combined.push_str("; ");
            combined.push_str(cause);
        }
        combined
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Failure {
            id,
            message,
            causes,
            ..
        } = self;
        write!(
            formatter,
            "{id}: {}",
            Self::combined_message(message, causes)
        )
    }
}
impl std::error::Error for Error {}
impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let Self::Failure {
            id,
            message,
            action,
            category,
            attempts,
            session_id,
            causes,
        } = self;
        let mut fields = serializer.serialize_struct("Failure", 7)?;
        fields.serialize_field("id", id)?;
        fields.serialize_field("message", &Self::combined_message(message, causes))?;
        fields.serialize_field("action", action)?;
        fields.serialize_field("category", category)?;
        if let Some(attempts) = attempts {
            fields.serialize_field("attempts", attempts)?;
        }
        if let Some(session_id) = session_id {
            fields.serialize_field("session_id", session_id)?;
        }
        if !causes.is_empty() {
            fields.serialize_field("causes", causes)?;
        }
        fields.end()
    }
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
        let cause = format!("{id}: {}", failure.to_string());
        let message = detail.get("message").and_then(Value::as_str).unwrap_or("");
        detail.insert("message".into(), json!(format!("{message}; {cause}")));
        let causes = detail.entry("causes").or_insert_with(|| json!([]));
        if let Some(causes) = causes.as_array_mut() {
            causes.push(json!(cause));
        }
        value
    } else {
        result(Err(error(id, failure)))
    }
}
/// The id of a failure caused by a poisoned lock.
pub const LOCK_POISONED: &str = "internal.lock_poisoned";

const ERROR_ACTION: &str = "Fix the named input or provider response.";
const ERROR_IDS: &[(&str, Category, &str)] = &[
    (
        "agent.no_llm_api",
        Category::Validation,
        "Choose a provider that supports the LLM API.",
    ),
    (
        "agent.not_last_turn",
        Category::Validation,
        "Resume the latest reply or use fork to branch from this reply.",
    ),
    (
        "config.dotenv",
        Category::Config,
        "Correct the named .env file and retry.",
    ),
    (
        "config.home",
        Category::Config,
        "Set a home directory or an explicit configuration directory.",
    ),
    (
        "config.identity",
        Category::Config,
        "Provide the missing run identity field.",
    ),
    (
        "config.invalid",
        Category::Config,
        "Correct the named configuration setting and retry.",
    ),
    (
        "config.key_endpoint",
        Category::Config,
        "Remove the base URL override for the keyed provider.",
    ),
    (
        "config.key_variable_shared",
        Category::Config,
        "Assign each provider a different credential variable.",
    ),
    (
        "config.logger",
        Category::Config,
        "Correct the logger name or configuration and retry.",
    ),
    (
        "config.missing_project",
        Category::Config,
        "Set the project through a flag, environment, or configuration file.",
    ),
    (
        "config.missing_setting",
        Category::Config,
        "Set the named required setting in one of the listed layers.",
    ),
    (
        "config.provider_exists",
        Category::Config,
        "Choose a new provider name instead of an existing one.",
    ),
    (
        "config.provider_missing",
        Category::Config,
        "Add a provider row for the named provider.",
    ),
    (
        "config.repo",
        Category::Config,
        "Correct the repository location or origin and retry.",
    ),
    (
        "decidr.input_read",
        Category::Validation,
        "Provide readable input on standard input.",
    ),
    (
        "decidr.invalid_provider_timeout",
        Category::Validation,
        "Set the provider timeout to a valid nonnegative duration.",
    ),
    (
        "decidr.invalid_request_timeout",
        Category::Validation,
        "Set the request timeout to a valid nonnegative duration.",
    ),
    (
        "decidr.invalid_workers",
        Category::Validation,
        "Set workers to a positive integer.",
    ),
    (
        "decidr.signal",
        Category::Validation,
        "Check signal handling and retry the command.",
    ),
    (
        "decidr.usage",
        Category::Validation,
        "Correct the command arguments and consult decidr help.",
    ),
    (
        "decision.api_status",
        Category::Other,
        "Inspect the provider status and response before retrying.",
    ),
    (
        "decision.cancelled",
        Category::Cancelled,
        "Start a new run if the request is still needed.",
    ),
    (
        "decision.encode",
        Category::Validation,
        "Provide a request that can be encoded as JSON.",
    ),
    (
        "decision.request_parse",
        Category::Validation,
        "Correct the request JSON and its question fields.",
    ),
    (
        "decision.response_parse",
        Category::ResponseInvalid,
        "Inspect the provider response and retry with a compatible provider.",
    ),
    (
        "decision.schema_mismatch",
        Category::ResponseInvalid,
        "Check that the provider answers match the request schema.",
    ),
    (
        "http.auth",
        Category::Auth,
        "Check the provider API key and account access.",
    ),
    (
        "http.key_on_plain_http",
        Category::Validation,
        "Use HTTPS or a loopback endpoint for requests carrying a key.",
    ),
    (
        "http.network",
        Category::Network,
        "Check the provider endpoint and network connection, then retry.",
    ),
    (
        "http.provider_busy",
        Category::Busy,
        "Wait for the provider to become available and retry.",
    ),
    (
        "http.quota_exhausted",
        Category::Quota,
        "Restore provider quota or credits before retrying.",
    ),
    (
        LOCK_POISONED,
        Category::Other,
        "A thread panicked while holding a lock; restart the run.",
    ),
    (
        "llm.request_invalid",
        Category::Validation,
        "Correct the LLM request and its required fields.",
    ),
    (
        "llm.resume_unavailable",
        Category::Validation,
        "Resume a stored reply that can be continued.",
    ),
    (
        "llm.session_unknown",
        Category::Validation,
        "Use the session ID of an existing stored reply.",
    ),
    (
        "log.flush",
        Category::Log,
        "Restore access to the log destination and retry the flush.",
    ),
    (
        "log.invalid_event",
        Category::Log,
        "Correct the log event fields and retry.",
    ),
    (
        "log.invalid_slug",
        Category::Log,
        "Use lowercase letters, digits, hyphens, underscores, or dots in the named slug.",
    ),
    (
        "log.shutdown",
        Category::Log,
        "Restore access to the log destination and retry shutdown.",
    ),
    (
        "log.sqlite",
        Category::Log,
        "Correct the SQLite operation using the reported detail.",
    ),
    (
        "log.sqlite_lock",
        Category::Log,
        "Wait for the session database lock to clear and retry.",
    ),
    (
        "log.sqlite_open",
        Category::Log,
        "Check the session database path and directory permissions.",
    ),
    (
        "log.sqlite_read",
        Category::Log,
        "Check the session database and the read query.",
    ),
    (
        "log.sqlite_schema",
        Category::Log,
        "Upgrade or repair the session database schema.",
    ),
    (
        "log.sqlite_value",
        Category::Log,
        "Check the stored SQLite value and its expected type.",
    ),
    (
        "log.sqlite_write",
        Category::Log,
        "Check the session database permissions and available disk space.",
    ),
    (
        "log.write",
        Category::Log,
        "Restore access to the log destination and retry the write.",
    ),
    (
        "sc_agent.callback",
        Category::Validation,
        "Correct the Python callback or its return value.",
    ),
    (
        "sc_agent.invalid_option",
        Category::Validation,
        "Correct the named Python argument and retry.",
    ),
    (
        "sc_agent.not_found",
        Category::Validation,
        "Use an identifier that exists in the session store.",
    ),
    (
        "sc_agent.read_decode",
        Category::Validation,
        "Check the stored row and requested column types.",
    ),
    (
        "sc_agent.result_load",
        Category::Validation,
        "Check that Python can decode the returned JSON result.",
    ),
    (
        "secrets.key_malformed",
        Category::Auth,
        "Correct the provider API key format in its credential source.",
    ),
    (
        "secrets.key_missing",
        Category::Auth,
        "Set the key in the environment, repository .env, or platform keyring.",
    ),
    (
        "secrets.keyring_read",
        Category::Auth,
        "Restore platform keyring access, or set the key in the environment or repository .env.",
    ),
    (
        "secrets.keyring_timeout",
        Category::Auth,
        "Approve keychain access, or set the environment variable or .env key.",
    ),
    (
        "treesitter.capture",
        Category::Validation,
        "Check the query captures and source text encoding.",
    ),
    (
        "treesitter.file_read",
        Category::Validation,
        "Provide a readable source file path.",
    ),
    (
        "treesitter.parse",
        Category::Validation,
        "Check the language and source text before parsing again.",
    ),
    (
        "treesitter.query_compile",
        Category::Validation,
        "Correct the tree-sitter query for the selected language.",
    ),
    (
        "treesitter.unknown_language",
        Category::Validation,
        "Choose a language listed by sitr languages.",
    ),
    (
        "treesitter.unknown_query",
        Category::Validation,
        "Choose a query listed by sitr queries for the language.",
    ),
    (
        "treesitter.usage",
        Category::Validation,
        "Correct the sitr arguments and consult its help.",
    ),
    (
        "types.unknown_provider",
        Category::Validation,
        "Choose a configured provider name.",
    ),
    (
        "types.unknown_short_name",
        Category::Validation,
        "Choose a model name or ID from the model table.",
    ),
];

pub fn error(id: &'static str, message: impl ToString) -> Error {
    let registered = ERROR_IDS.iter().find(|(known_id, _, _)| *known_id == id);
    debug_assert!(registered.is_some(), "unregistered error id: {id}");
    let (category, action) = registered
        .map(|(_, category, action)| (*category, *action))
        .unwrap_or((Category::Other, ERROR_ACTION));
    Error::Failure {
        id,
        message: message.to_string(),
        category,
        action,
        attempts: None,
        session_id: None,
        causes: Box::default(),
    }
}

pub fn result(value: Result<Value, Error>) -> Value {
    match value {
        Ok(value) => json!({"ok":true,"value":value}),
        Err(error) => json!({"ok":false,"error":error}),
    }
}

/// A validated lowercase path-safe name.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(transparent)]
pub struct Slug(String);

impl Slug {
    /// Validate and retain a slug.
    pub fn new(value: impl Into<String>) -> Result<Self, Error> {
        let value = value.into();
        slug(&value)?;
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Display for Slug {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}
fn slug(value: &str) -> Result<(), Error> {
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

/// The provider selected for a model request.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ProviderName(String);
impl ProviderName {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl From<String> for ProviderName {
    fn from(value: String) -> Self {
        Self(value)
    }
}
impl From<&str> for ProviderName {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}
impl std::fmt::Display for ProviderName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
/// Digest of one question within a decision request.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct QuestionDigest(String);
impl QuestionDigest {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub fn digest(request: &Value, question: &str) -> Result<QuestionDigest, Error> {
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
    .map(|h| QuestionDigest(h.template().to_string()))
    .map_err(|e| error("decision.encode", e))
}

/// The request-level digest used for the cache key and for LLM requests.
///
/// # Errors
/// Returns `decision.encode` when the request cannot be serialized or hashed.
pub fn request_digest(request: &Value) -> Result<RequestDigest, Error> {
    let text = serde_json::to_vec(request).map_err(|e| error("decision.encode", e))?;
    sc_sha::calculate_hash(sc_sha::HashInput::TextFileBytes {
        utf8_file_bytes: &text,
    })
    .map(|h| RequestDigest(h.template().to_string()))
    .map_err(|e| error("decision.encode", e))
}

pub const DEFAULT_SYSTEM_PROMPT: &str = "Answer every question in the decision request. Reply with one JSON object that matches the supplied schema, including probabilities and confidence.";

/// Cancellation and whole-send timeout supplied by the caller.
///
/// Per-thread: each sending thread builds its own `SendContext` from the shared
/// cancel signal; its callback need not be `Sync`.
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
impl AuthTemplate {
    /// `Authorization: Bearer <key>`.
    #[must_use]
    pub fn bearer() -> Self {
        Self::header("Authorization", "Bearer ")
    }
    /// The key sent in header `name` after `prefix`.
    #[must_use]
    pub fn header(name: &str, prefix: &str) -> Self {
        Self {
            header_name: name.into(),
            value_prefix: prefix.into(),
        }
    }
}

/// Whether a URL host is a loopback IP address or localhost.
#[must_use]
pub fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// REQ-SAG-0013: a plain-http endpoint on a non-loopback host must not carry a key.
fn check_key_destination(variable: &str, endpoint: &str) -> Result<(), Error> {
    let (scheme, rest) = endpoint
        .split_once("://")
        .ok_or_else(|| error("http.network", format!("endpoint {endpoint} has no scheme")))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    let host = match authority.strip_prefix('[') {
        Some(inner) => inner.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    if host.is_empty() {
        return Err(error("http.network", "endpoint has no host"));
    }
    let host = host.to_ascii_lowercase();
    if !scheme.eq_ignore_ascii_case("https") && !is_loopback_host(&host) {
        return Err(error(
            "http.key_on_plain_http",
            format!("{variable} is never sent to the plain-http host {host}"),
        ));
    }
    Ok(())
}
/// An endpoint and credential already checked by the caller's preflight.
pub struct Target {
    endpoint: String,
    key: Option<String>,
}
impl Target {
    /// Build a target from an optional credential.
    ///
    /// When credential lookup must occur only after the endpoint is checked,
    /// use [Self::from_keyed_preflight].
    ///
    /// # Errors
    /// Returns the lookup error or an invalid credential destination.
    pub fn from_preflight(
        endpoint: String,
        lookup_key: impl FnOnce() -> Result<Option<String>, Error>,
    ) -> Result<Self, Error> {
        let key = lookup_key()?;
        if key.is_some() {
            check_key_destination("credential", &endpoint)?;
        }
        Ok(Self { endpoint, key })
    }

    /// Check the endpoint before looking up its required credential.
    ///
    /// # Errors
    /// Returns an invalid credential destination or the lookup error.
    pub fn from_keyed_preflight(
        endpoint: String,
        variable: &str,
        lookup_key: impl FnOnce() -> Result<String, Error>,
    ) -> Result<Self, Error> {
        check_key_destination(variable, &endpoint)?;
        Ok(Self {
            endpoint,
            key: Some(lookup_key()?),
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

/// The HTTP method of a request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    Get,
    Post,
}

/// One HTTP request supplied by a wire adapter.
pub struct Request {
    pub method: Method,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
    pub auth: Option<AuthTemplate>,
}
impl Request {
    /// A body-less GET of `path` (which starts with "/").
    #[must_use]
    pub fn get(path: &str, auth: AuthTemplate) -> Self {
        Self {
            method: Method::Get,
            path: path.into(),
            headers: Vec::new(),
            body: Value::Null,
            auth: Some(auth),
        }
    }
    /// A POST of `path` (which starts with "/") carrying `body` as JSON.
    #[must_use]
    pub fn post_json(path: &str, body: Value, auth: AuthTemplate) -> Self {
        Self {
            method: Method::Post,
            path: path.into(),
            headers: Vec::new(),
            body,
            auth: Some(auth),
        }
        .with_header(CONTENT_TYPE_HEADER, JSON_CONTENT_TYPE)
    }
    /// This request with one more header.
    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}
const CONTENT_TYPE_HEADER: &str = "Content-Type";
const JSON_CONTENT_TYPE: &str = "application/json";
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

/// A decoded value with what the answer row stores about the reply.
#[derive(Clone, Debug, PartialEq)]
pub struct Decoded<T> {
    pub value: T,
    pub model_answered: Option<String>,
    pub usage: Option<Value>,
}
/// An open extension point for adding a decision API shape.
pub trait Decision: Send + Sync {
    fn prepare(&self, req: &DecisionRequest, ctx: &PrepareContext) -> Result<Request, Error>;
    fn decode(&self, reply: &Reply) -> Result<Decoded<DecisionResult>, Error>;
    /// Builds the provider request used to list models.
    fn models(&self) -> Request;
}
/// An open extension point for adding an LLM API shape.
pub trait Llm: Send + Sync {
    fn prepare(&self, req: &LlmRequest, ctx: &PrepareContext) -> Result<Request, Error>;
    fn decode(&self, reply: &Reply) -> Result<Decoded<Value>, Error>;
}

/// What a provider error means for retrying.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ProviderErrorKind {
    Overloaded,
    RateLimited,
    ServerError,
    Timeout,
    Network,
    Authentication,
    Quota,
    ContextOverflow,
    Aborted,
    Other,
}
/// Durations as seconds, a JSON number.
mod secs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
    use std::time::Duration;

    pub fn serialize<S: Serializer>(value: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
        value.as_secs_f64().serialize(serializer)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
        Duration::try_from_secs_f64(f64::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}
/// Exponential backoff values supplied by config.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct BackoffSettings {
    #[serde(rename = "initial_secs", with = "secs")]
    pub initial: Duration,
    pub factor: f64,
    pub jitter: bool,
}
/// How replies are classified; the values come from config.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ResponseRules {
    pub auth: Vec<u16>,
    pub quota: Vec<u16>,
    pub quota_markers: Vec<String>,
    pub transient: Vec<(RangeInclusive<u16>, ProviderErrorKind)>,
}
/// Send limit, classification and backoff for one provider.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RetryPolicy {
    pub max_sends: u32,
    pub rules: ResponseRules,
    pub backoff: BackoffSettings,
}
/// What a shape needs to build a request.
#[derive(Clone, Debug)]
pub struct PrepareContext {
    pub model: String,
    pub system: Option<String>,
}
/// One shared not-before deadline per endpoint.
#[derive(Default)]
pub struct Holdoffs {
    deadlines: Mutex<BTreeMap<String, Instant>>,
}

/// Per-send state for `resend`.
pub struct ResendState<'a> {
    pub cancel: &'a Cancel,
    pub attempts: u32,
    pub holdoffs: &'a Holdoffs,
    pub provider: &'a ProviderName,
    pub timeout: Duration,
}
/// The type of `SendEffects::send`: one send of a request to a target within a timeout.
pub type SendFn = dyn Fn(&Request, &Target, Duration) -> Result<Reply, Failure> + Send + Sync;
type WaitFn = dyn Fn(Duration) -> Result<(), Error> + Send + Sync;
type NowFn = dyn Fn() -> Instant + Send + Sync;
/// Mints one fresh id (a run id or a session id) per call.
pub type NewIdFn = dyn Fn() -> String + Send + Sync;
/// The three effects of a send, all injectable. The retry delay is not one of them: `resend` computes
/// it from the resolved policy's backoff.
#[derive(Clone)]
pub struct SendEffects {
    pub send: Arc<SendFn>,
    pub wait: Arc<WaitFn>,
    pub now: Arc<NowFn>,
}

/// The wire shape of a selected model.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum Wire {
    #[serde(rename = "systemone")]
    Jev,
    #[serde(rename = "chat/completions")]
    Chat,
    #[serde(rename = "messages")]
    Messages,
}
/// A resolved model selection.
pub struct Selected {
    pub provider: ProviderName,
    pub wire: Wire,
    pub target: Target,
    pub model: String,
    pub system: Option<String>,
    pub timeout: Duration,
    pub policy: RetryPolicy,
}
/// The repository root and identity.
#[derive(Clone, Debug)]
pub struct Repository {
    pub root: PathBuf,
    pub identity: String,
}
/// Who is running, recorded with every response.
#[derive(Clone, Debug)]
pub struct RunIdentity {
    pub repo: String,
    pub agent_role: Slug,
    pub tool: String,
    pub tool_version: String,
    pub mode: String,
}
/// Everything a send needs that depends on the provider key or the project.
pub struct Resolved<P: ?Sized> {
    pub selected: Selected,
    pub shape: Box<P>,
    pub project: Slug,
}
/// Resolves the project, provider, key and wire shape; the composition root supplies it.
pub type ResolveFn<P> = dyn Fn() -> Result<Resolved<P>, Error> + Send + Sync;
/// The first successful resolution of a run; start it with `ResolvedMemo::default()`.
pub struct ResolvedMemo<P: ?Sized>(Mutex<Option<Arc<Resolved<P>>>>);
impl<P: ?Sized> Default for ResolvedMemo<P> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}
/// Tracks whether the run-end row has already been written.
#[derive(Default)]
pub struct RunEnd(Mutex<bool>);

/// Everything a runtime needs, as plain owned data.
pub struct RuntimeParts<P: ?Sized> {
    pub resolve: Arc<ResolveFn<P>>,
    pub memo: ResolvedMemo<P>,
    pub effects: SendEffects,
    pub session: Arc<dyn SessionLog>,
    pub cancel: Arc<Cancel>,
    pub identity: RunIdentity,
    pub holdoffs: Arc<Holdoffs>,
    pub workers: usize,
    pub cache: bool,
    /// Mints run ids and session ids; the composition root supplies it.
    pub new_id: Arc<NewIdFn>,
}
/// A read statement with its parameters and expected schema versions.
#[derive(Clone, Debug)]
pub struct ReadQuery {
    pub sql: String,
    pub params: Vec<Value>,
    pub versions: Vec<SchemaVersionRow>,
}
/// Rows returned by a read statement.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadRows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}
/// Read-only port over the session log.
pub trait SessionLogReader: Send + Sync {
    fn query(&self, query: &ReadQuery, cancel: &Cancel) -> Result<ReadRows, Error>;
}
/// Write port over the session log.
pub trait SessionLog: Send + Sync {
    fn record_run(&self, run: &RunRow, cancel: &Cancel) -> Result<(), Error>;
    fn record_success(&self, query: SuccessfulQuery<'_>, cancel: &Cancel) -> Result<(), Error>;
    fn record_cached_entry(&self, entry: &RunEntryRow, cancel: &Cancel) -> Result<(), Error>;
    fn lookup_cached(
        &self,
        key: CacheKey<'_>,
        cancel: &Cancel,
    ) -> Result<Option<ResponseRow>, Error>;
    fn record_run_end(&self, end: &RunEndRow, cancel: &Cancel) -> Result<(), Error>;
}

struct CancelState {
    state: Mutex<bool>,
    changed: Condvar,
}

/// An owned view of a cancellation signal, for callbacks that must be `'static`.
#[derive(Clone)]
pub struct CancelWait {
    inner: Arc<CancelState>,
}
impl CancelWait {
    pub fn is_cancelled(&self) -> bool {
        self.inner.state.lock().map_or(true, |state| *state)
    }

    /// Wait until cancellation or the duration expires, returning whether it was cancelled.
    pub fn wait(&self, delay: Duration) -> Result<bool, Error> {
        let state = self
            .inner
            .state
            .lock()
            .map_err(|e| error(LOCK_POISONED, e))?;
        let (state, _) = self
            .inner
            .changed
            .wait_timeout_while(state, delay, |state| !*state)
            .map_err(|e| error(LOCK_POISONED, e))?;
        Ok(*state)
    }
}

pub struct Cancel {
    state: Arc<CancelState>,
    cancel_sender: Mutex<Option<crossbeam_channel::Sender<()>>>,
    cancel_receiver: crossbeam_channel::Receiver<()>,
}
impl Default for Cancel {
    fn default() -> Self {
        let (sender, receiver) = crossbeam_channel::bounded(0);
        Self {
            state: Arc::new(CancelState {
                state: Mutex::new(false),
                changed: Condvar::new(),
            }),
            cancel_sender: Mutex::new(Some(sender)),
            cancel_receiver: receiver,
        }
    }
}
impl Cancel {
    fn signal(&self, mut state: MutexGuard<'_, bool>) {
        *state = true;
        self.state.changed.notify_all();
    }
    pub fn cancel(&self) {
        if let Ok(state) = self.state.state.lock() {
            self.signal(state);
        } else {
            self.state.changed.notify_all();
        }
        drop(
            self.cancel_sender
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take(),
        );
    }
    pub fn is_cancelled(&self) -> bool {
        self.state.state.lock().map_or(true, |state| *state)
    }
    pub fn wait_handle(&self) -> CancelWait {
        CancelWait {
            inner: Arc::clone(&self.state),
        }
    }
    pub fn check(&self) -> Result<(), Error> {
        match self.is_cancelled() {
            true => Err(error("decision.cancelled", "request cancelled")),
            false => Ok(()),
        }
    }
    pub fn recv<T>(
        &self,
        receiver: &crossbeam_channel::Receiver<T>,
        id: &'static str,
    ) -> Result<T, Error> {
        self.check()?;
        crossbeam_channel::select_biased! {
            recv(self.cancel_receiver) -> _ => Err(error("decision.cancelled", "request cancelled")),
            recv(receiver) -> value => {
                self.check()?;
                value.map_err(|e| error(id, e))
            }
        }
    }
    pub fn recv_timeout<T>(
        &self,
        receiver: &crossbeam_channel::Receiver<T>,
        timeout: Duration,
        disconnect_id: &'static str,
    ) -> Result<Option<T>, Error> {
        self.check()?;
        crossbeam_channel::select_biased! {
            recv(self.cancel_receiver) -> _ => Err(error("decision.cancelled", "request cancelled")),
            recv(receiver) -> value => {
                self.check()?;
                value.map(Some).map_err(|e| error(disconnect_id, e))
            }
            default(timeout) => {
                self.check()?;
                Ok(None)
            }
        }
    }
    pub fn lock<'a, T>(&self, mutex: &'a Mutex<T>) -> Result<MutexGuard<'a, T>, Error> {
        mutex.lock().map_err(|e| error(LOCK_POISONED, e))
    }
    pub fn wait(&self, delay: Duration) -> Result<(), Error> {
        self.wait_handle().wait(delay)?;
        Ok(())
    }
}

pub fn contextual(mut failure: Error, context: impl Display, session: Option<&str>) -> Error {
    let Error::Failure {
        causes, session_id, ..
    } = &mut failure;
    causes.push(context.to_string());
    *session_id = session.map(str::to_owned).or_else(|| session_id.take());
    failure
}
pub fn schema(request: &Value, response: &Value) -> Result<(), Error> {
    fn check_shape(value: &Value, shape: &Value, path: &str) -> Result<(), Error> {
        if let Some(values) = shape.get("enum").and_then(Value::as_array)
            && !values.contains(value)
        {
            return Err(error(
                "decision.schema_mismatch",
                format!("{path}: value is outside requested choices"),
            ));
        }
        if let Some(properties) = shape.get("properties").and_then(Value::as_object)
            && !value.is_null()
        {
            let fields = value.as_object().ok_or_else(|| {
                error(
                    "decision.schema_mismatch",
                    format!("{path}: expected an object"),
                )
            })?;
            for key in shape
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if !fields.contains_key(key) {
                    return Err(error(
                        "decision.schema_mismatch",
                        format!("{path}.{key}: required field is missing"),
                    ));
                }
            }
            for (key, child) in fields {
                if let Some(rule) = properties.get(key) {
                    check_shape(child, rule, &format!("{path}.{key}"))?;
                } else if shape.get("additionalProperties").and_then(Value::as_bool) == Some(false)
                {
                    return Err(error(
                        "decision.schema_mismatch",
                        format!("{path}.{key}: unexpected field"),
                    ));
                }
            }
        }
        Ok(())
    }
    let questions = request
        .get("questions")
        .and_then(Value::as_object)
        .ok_or_else(|| error("decision.request_parse", "questions must be an object"))?;
    let answers = response
        .get("answers")
        .and_then(Value::as_object)
        .ok_or_else(|| error("decision.schema_mismatch", "answers must be an object"))?;
    if questions.len() != answers.len() {
        return Err(error(
            "decision.schema_mismatch",
            "answer ids do not match question ids",
        ));
    }
    for (id, question) in questions {
        let answer = answers
            .get(id)
            .ok_or_else(|| error("decision.schema_mismatch", format!("missing answer {id}")))?;
        let typed =
            decode_answer(answer).map_err(|e| contextual(e, format!("answer {id}"), None))?;
        check_probability_rules(id, &typed)?;
        check_shape(answer, &answer_schema(question), id)?;
    }
    Ok(())
}
/// Decode one answer value into the typed answer (tagged by `type`).
pub fn decode_answer(value: &Value) -> Result<Answer, Error> {
    serde_json::from_value(value.clone())
        .map_err(|e| error("decision.schema_mismatch", format!("invalid answer: {e}")))
}
// T3: probability rules, the same as the consumer fixture validator.
fn probability_ok(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}
fn probabilities_ok(values: &BTreeMap<String, f64>) -> bool {
    values.values().all(|value| probability_ok(*value))
}
fn check_probability_rules(id: &str, answer: &Answer) -> Result<(), Error> {
    let bad = |what: &str| Err(error("decision.schema_mismatch", format!("{id}: {what}")));
    match answer {
        Answer::Noul { noul } if !probability_ok(*noul) => bad("noul must be within 0 to 1"),
        Answer::Choice {
            confidence,
            probabilities,
            ..
        } => {
            if !probability_ok(*confidence) {
                return bad("confidence must be within 0 to 1");
            }
            if !probabilities_ok(probabilities) {
                return bad("each probability must be within 0 to 1");
            }
            let sum: f64 = probabilities.values().sum();
            if (sum - 1.0).abs() > 0.01 * probabilities.len().max(1) as f64 {
                return bad("probabilities must sum to 1");
            }
            Ok(())
        }
        Answer::Score {
            confidence,
            probabilities,
            ..
        } => {
            if !probability_ok(*confidence) {
                return bad("confidence must be within 0 to 1");
            }
            if !probabilities_ok(probabilities) {
                return bad("each probability must be within 0 to 1");
            }
            Ok(())
        }
        Answer::Box {
            confidence: Some(confidence),
            ..
        } if !probability_ok(*confidence) => bad("confidence must be within 0 to 1"),
        _ => Ok(()),
    }
}
pub fn answer_schema(question: &Value) -> Value {
    let kind = question.get("type").and_then(Value::as_str).unwrap_or("");
    let names = match question.get("criteria") {
        Some(Value::Object(values)) if kind == "choice" => values.keys().cloned().collect(),
        Some(Value::Array(values)) if kind != "choice" => (0..values.len())
            .map(|index| index.to_string())
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let object = |value_type| {
        json!({
            "type":"object",
            "properties":names.iter().map(|name|(name.clone(),json!({"type":value_type}))).collect::<BTreeMap<_,_>>(),
            "required":names,
            "additionalProperties":false
        })
    };
    let mut fields = serde_json::Map::new();
    fields.insert("type".into(), json!({"type":"string","enum":[kind]}));
    match kind {
        "choice" | "score" => {
            fields.insert("confidence".into(), json!({"type":"number"}));
            fields.insert("probabilities".into(), object("number"));
            if kind == "choice" {
                fields.insert("choice".into(), json!({"type":"string","enum":names}));
            } else {
                fields.insert("score".into(), json!({"type":"number"}));
                fields.insert("legend".into(), object("string"));
            }
        }
        "box" => {
            fields.insert("box".into(),json!({
                    "type":["object","null"],
                    "properties":(["top","bottom","left","right"].into_iter().map(|name|(name,json!({"type":"number"}))).collect::<BTreeMap<_,_>>()),
                    "required":["top","bottom","left","right"],"additionalProperties":false
                }));
            fields.insert("confidence".into(), json!({"type":["number","null"]}));
        }
        _ => {
            fields.insert("noul".into(), json!({"type":"number"}));
        }
    }
    let required = fields.keys().cloned().collect::<Vec<_>>();
    json!({"type":"object","properties":fields,"required":required,"additionalProperties":false})
}
const RETRY_AFTER: &str = "retry-after";
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);

impl Holdoffs {
    fn deadline(&self, cancel: &Cancel, endpoint: &str) -> Result<Option<Instant>, Error> {
        Ok(cancel.lock(&self.deadlines)?.get(endpoint).copied())
    }
    fn defer(&self, cancel: &Cancel, endpoint: &str, until: Instant) -> Result<(), Error> {
        let mut deadlines = cancel.lock(&self.deadlines)?;
        let deadline = deadlines.entry(endpoint.to_owned()).or_insert(until);
        *deadline = (*deadline).max(until);
        Ok(())
    }
}

/// A reply and the number of sends it took.
pub struct Sent {
    pub reply: Reply,
    pub attempts: u32,
}
/// One successful exchange, as the session log records it.
pub struct Exchange<'a> {
    pub run_id: &'a RunId,
    pub entry_seq: i64,
    pub session_id: &'a SessionId,
    pub request: &'a Value,
    pub sha: &'a RequestDigest,
    pub decoded: &'a Decoded<Value>,
}
impl Error {
    /// The number of sends made before this failure, when known.
    #[must_use]
    pub fn attempts(&self) -> Option<u32> {
        let Self::Failure { attempts, .. } = self;
        *attempts
    }
}
impl<P: ?Sized> RuntimeParts<P> {
    /// Mint a run id and write its run row.
    ///
    /// # Errors
    /// The session log's error.
    pub fn start_run(&self) -> Result<RunId, Error> {
        let run_id = RunId((self.new_id)());
        let row = RunRow {
            run_id: run_id.clone(),
            tool: self.identity.tool.clone(),
            mode: self.identity.mode.clone(),
        };
        self.session.record_run(&row, &self.cancel)?;
        Ok(run_id)
    }
    /// A fresh session id.
    #[must_use]
    pub fn new_session_id(&self) -> SessionId {
        SessionId((self.new_id)())
    }
    /// The project, selection and wire shape: resolved on first use, then reused.
    ///
    /// A failed resolution is returned and not remembered, so a later call tries again.
    ///
    /// # Errors
    /// The resolver's error unchanged, cancellation, or the poisoned-lock error.
    pub fn resolved(&self) -> Result<Arc<Resolved<P>>, Error> {
        let mut memo = self.cancel.lock(&self.memo.0)?;
        self.cancel.check()?;
        if let Some(found) = memo.as_ref() {
            return Ok(Arc::clone(found));
        }
        let fresh = Arc::new((self.resolve)()?);
        self.cancel.check()?;
        *memo = Some(Arc::clone(&fresh));
        Ok(fresh)
    }
    /// Send `request` with the resolved target, policy and holdoffs.
    ///
    /// # Errors
    /// The resolution error unchanged (nothing is sent), or the `resend` failure,
    /// with `attempts` set whenever a send was made.
    pub fn send(&self, request: &Request) -> Result<Sent, Error> {
        let resolved = self.resolved().map_err(|failure| {
            if self.cancel.is_cancelled() || is_cancelled_error(&failure) {
                attempted(failure, 0)
            } else {
                failure
            }
        })?;
        let selected = &resolved.selected;
        let mut state = ResendState {
            cancel: &self.cancel,
            attempts: 0,
            holdoffs: &self.holdoffs,
            provider: &selected.provider,
            timeout: selected.timeout,
        };
        let sent = resend(
            request,
            &selected.target,
            &selected.policy,
            &mut state,
            &self.effects,
        );
        match sent {
            Ok(reply) => Ok(Sent {
                reply,
                attempts: state.attempts,
            }),
            Err(failure) if state.attempts > 0 && failure.attempts().is_none() => {
                Err(attempted(failure, state.attempts))
            }
            Err(failure) => Err(failure),
        }
    }
    /// Record one successful exchange: message, response and run entry.
    ///
    /// # Errors
    /// The session log's error.
    pub fn record_call(&self, call: &Exchange<'_>) -> Result<(), Error> {
        let resolved = self.resolved()?;
        let identity = &self.identity;
        let message = MessageRow {
            request_sha256: call.sha.clone(),
            request_json: call.request.clone(),
        };
        let response = NewResponseRow {
            session_id: call.session_id.clone(),
            request_sha256: call.sha.clone(),
            model_requested: resolved.selected.model.clone(),
            model_answered: call.decoded.model_answered.clone(),
            provider: resolved.selected.provider.as_str().to_owned(),
            repo: identity.repo.clone(),
            project: resolved.project.as_str().to_owned(),
            agent_role: identity.agent_role.as_str().to_owned(),
            tool: identity.tool.clone(),
            tool_version: identity.tool_version.clone(),
            usage_json: call.decoded.usage.clone(),
            result_json: call.decoded.value.clone(),
        };
        let entry = RunEntryRow {
            run_id: call.run_id.clone(),
            entry_seq: call.entry_seq,
            request_sha256: call.sha.clone(),
            session_id: call.session_id.clone(),
            cached: false,
        };
        self.session.record_success(
            SuccessfulQuery {
                request: &message,
                response: &response,
                entry: &entry,
            },
            &self.cancel,
        )
    }
    /// Write the run end row at most once, retaining retry on failure.
    ///
    /// # Errors
    /// The lock or session log error.
    pub fn end_run_once(&self, ended: &RunEnd, run_id: &RunId) -> Result<(), Error> {
        ended
            .0
            .lock()
            .map_err(|e| error(LOCK_POISONED, e))
            .and_then(|mut ended| {
                if !*ended {
                    self.end_run(run_id)?;
                    *ended = true;
                }
                Ok(())
            })
    }

    /// Write the run end row (the caller decides whether a run may end).
    ///
    /// # Errors
    /// The session log's error.
    pub fn end_run(&self, run_id: &RunId) -> Result<(), Error> {
        let end = RunEndRow {
            run_id: run_id.clone(),
        };
        self.session.record_run_end(&end, &self.cancel)
    }
}

fn next_delay_with_max_sends(
    settings: &BackoffSettings,
    max_sends: u32,
) -> Arc<dyn Fn(u32) -> Duration + Send + Sync> {
    let max_attempt = max_sends.saturating_sub(1).max(1);
    let settings = *settings;
    let factor = settings.factor;
    let random = RandomState::new();
    Arc::new(move |attempt| {
        let attempt = attempt.max(1).min(max_attempt);
        let seconds = settings.initial.as_secs_f64() * factor.powf(f64::from(attempt - 1));
        let mut delay = Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX);
        if settings.jitter && !delay.is_zero() {
            let random_fraction = (random.hash_one(attempt) >> 11) as f64 / ((1u64 << 53) as f64);
            let jitter_seconds = delay.as_secs_f64() * random_fraction;
            let jitter = Duration::try_from_secs_f64(jitter_seconds).unwrap_or(Duration::MAX);
            delay = delay.saturating_add(jitter);
        }
        delay
    })
}

impl SendEffects {
    /// The production effects: the caller's send, `cancel`'s wait and the real clock.
    #[must_use]
    pub fn standard(send: Arc<SendFn>, cancel: Arc<Cancel>) -> Self {
        Self {
            send,
            wait: Arc::new(move |delay| cancel.wait(delay)),
            now: Arc::new(Instant::now),
        }
    }
}

/// The reply body parsed as JSON.
///
/// # Errors
/// `decision.response_parse` when the body is not JSON.
pub fn json_body(reply: &Reply) -> Result<Value, Error> {
    serde_json::from_str(&reply.body)
        .map_err(|e| error("decision.response_parse", format!("{e}: {}", reply.body)))
}

/// Model ids from a model-list reply.
///
/// # Errors
/// `decision.response_parse` when the reply is not a model list.
pub fn model_ids(reply: &Reply) -> Result<Vec<String>, Error> {
    json_body(reply)?
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| error("decision.response_parse", "model list has no data array"))?
        .iter()
        .map(|row| {
            row.get("id")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| error("decision.response_parse", "model row has no id"))
        })
        .collect()
}

/// The JSON the model wrote at `pointer` in the reply, with the model name and usage.
///
/// # Errors
/// `decision.response_parse` when the reply has no text at `pointer` or the text is not JSON.
pub fn decoded_text(reply: &Reply, pointer: &str) -> Result<Decoded<Value>, Error> {
    let body = json_body(reply)?;
    let text = body
        .pointer(pointer)
        .and_then(|value| {
            value.as_str().or_else(|| {
                value
                    .as_array()?
                    .iter()
                    .find_map(|block| block.get("text")?.as_str())
            })
        })
        .ok_or_else(|| {
            error(
                "decision.response_parse",
                format!("provider reply has no text: {body}"),
            )
        })?;
    Ok(Decoded {
        value: serde_json::from_str(text)
            .map_err(|e| error("decision.response_parse", format!("{e}: {text}")))?,
        model_answered: body.get("model").and_then(Value::as_str).map(str::to_owned),
        usage: body.get("usage").cloned(),
    })
}

/// The `LlmRequest` for a decision request: one answers schema, the system prompt, the request as the user message.
#[must_use]
pub fn decision_llm_request(req: &DecisionRequest, ctx: &PrepareContext) -> LlmRequest {
    let questions = req
        .get("questions")
        .and_then(Value::as_object)
        .into_iter()
        .flatten();
    let answers = questions
        .map(|(id, question)| (id, answer_schema(question)))
        .collect::<BTreeMap<_, _>>();
    LlmRequest {
        system: Some(
            ctx.system
                .clone()
                .unwrap_or_else(|| DEFAULT_SYSTEM_PROMPT.into()),
        ),
        messages: json!([{"role":"user","content":req.to_string()}]),
        schema: Some(json!({
            "type":"object", "required":["answers"], "additionalProperties":false,
            "properties":{"answers":{"type":"object","properties":answers,"required":answers.keys().collect::<Vec<_>>(),"additionalProperties":false}}
        })),
    }
}

/// Classify a failed reply against the supplied rules; a success is `None`.
pub fn classify(reply: &Reply, rules: &ResponseRules) -> Option<ProviderErrorKind> {
    if (200..300).contains(&reply.status) {
        return None;
    }
    if rules.auth.contains(&reply.status) {
        return Some(ProviderErrorKind::Authentication);
    }
    let body = reply.body.to_lowercase();
    if rules.quota.contains(&reply.status)
        || rules
            .quota_markers
            .iter()
            .any(|marker| body.contains(&marker.to_lowercase()))
    {
        return Some(ProviderErrorKind::Quota);
    }
    rules
        .transient
        .iter()
        .find(|(range, _)| range.contains(&reply.status))
        .map(|(_, kind)| *kind)
}

fn is_cancelled_error(error: &Error) -> bool {
    let Error::Failure { id, .. } = error;
    *id == "decision.cancelled"
}

fn attempted(mut failure: Error, sends: u32) -> Error {
    let Error::Failure { attempts, .. } = &mut failure;
    *attempts = Some(sends);
    failure
}

fn retry_after(reply: &Reply) -> Option<Duration> {
    reply
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(RETRY_AFTER))
        .and_then(|(_, value)| {
            let seconds = value.trim().parse::<f64>().ok()?;
            if !seconds.is_finite() {
                return None;
            }
            Duration::try_from_secs_f64(seconds.clamp(0.0, MAX_RETRY_AFTER.as_secs_f64())).ok()
        })
}

fn reply_error(reply: &Reply, kind: Option<ProviderErrorKind>) -> Error {
    let id = match kind {
        Some(ProviderErrorKind::Authentication) => "http.auth",
        Some(ProviderErrorKind::Quota) => "http.quota_exhausted",
        Some(
            ProviderErrorKind::Overloaded
            | ProviderErrorKind::RateLimited
            | ProviderErrorKind::ServerError,
        ) => "http.provider_busy",
        Some(ProviderErrorKind::Timeout | ProviderErrorKind::Network) => "http.network",
        _ => "decision.api_status",
    };
    error(id, format!("status {}: {}", reply.status, reply.body))
}

/// Send until success, a non-retryable failure, cancellation, or `policy.max_sends`.
///
/// # Errors
/// Returns the final failure with the number of sends made in `attempts`.
pub fn resend(
    req: &Request,
    target: &Target,
    policy: &RetryPolicy,
    state: &mut ResendState<'_>,
    effects: &SendEffects,
) -> Result<Reply, Error> {
    let last = policy.max_sends.max(1);
    let backoff_delay = next_delay_with_max_sends(&policy.backoff, last);
    let mut attempt = 1;
    let mut owed = false;
    // The failure of the send whose retry is pending; a failing wait or holdoff is added to it.
    let mut pending: Option<Error> = None;
    loop {
        state
            .cancel
            .check()
            .map_err(|e| attempted(e, state.attempts))?;
        while let Some(deadline) = state.holdoffs.deadline(state.cancel, &target.endpoint)? {
            let delay = deadline.saturating_duration_since((effects.now)());
            if delay.is_zero() && !owed {
                break;
            }
            owed = false;
            (effects.wait)(delay).map_err(|e| match pending.take() {
                Some(original) if !state.cancel.is_cancelled() && !is_cancelled_error(&e) => {
                    contextual(original, e, None)
                }
                _ => attempted(e, state.attempts),
            })?;
            state
                .cancel
                .check()
                .map_err(|e| attempted(e, state.attempts))?;
        }
        state.attempts = attempt;
        let (kind, failure, after) = match (effects.send)(req, target, state.timeout) {
            Ok(reply) if (200..300).contains(&reply.status) => return Ok(reply),
            Ok(reply) => {
                let kind = classify(&reply, &policy.rules);
                (kind, reply_error(&reply, kind), retry_after(&reply))
            }
            Err(Failure::Timeout(e)) => (Some(ProviderErrorKind::Timeout), e, None),
            Err(Failure::Other(e)) => (Some(ProviderErrorKind::Network), e, None),
        };
        let failure = attempted(failure, attempt);
        let retryable = matches!(
            kind,
            Some(
                ProviderErrorKind::Overloaded
                    | ProviderErrorKind::RateLimited
                    | ProviderErrorKind::ServerError
                    | ProviderErrorKind::Timeout
                    | ProviderErrorKind::Network
            )
        );
        if !retryable || attempt >= last {
            return Err(failure);
        }
        let delay = after.unwrap_or_else(|| backoff_delay(attempt));
        let Some(until) = (effects.now)().checked_add(delay) else {
            return Err(contextual(
                failure,
                "retry deadline exceeds the supported clock range",
                None,
            ));
        };
        if let Err(e) = state.holdoffs.defer(state.cancel, &target.endpoint, until) {
            return Err(if state.cancel.is_cancelled() || is_cancelled_error(&e) {
                e
            } else {
                contextual(failure, e, None)
            });
        }
        pending = Some(failure);
        owed = true;
        attempt = attempt.saturating_add(1);
    }
}

const SQLITE_SCHEMA: &str = "log.sqlite_schema";

fn column_error(name: &str, what: &str) -> Error {
    error(SQLITE_SCHEMA, format!("column {name}: {what}"))
}
fn cell<'a>(rows: &ReadRows, row: &'a [Value], name: &str) -> Result<&'a Value, Error> {
    let index = rows
        .columns
        .iter()
        .position(|column| column == name)
        .ok_or_else(|| column_error(name, "missing"))?;
    row.get(index)
        .ok_or_else(|| column_error(name, "row is shorter than the columns"))
}
fn text(rows: &ReadRows, row: &[Value], name: &str) -> Result<String, Error> {
    cell(rows, row, name)?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| column_error(name, "expected text"))
}
fn optional_text(rows: &ReadRows, row: &[Value], name: &str) -> Result<Option<String>, Error> {
    match cell(rows, row, name)? {
        Value::Null => Ok(None),
        Value::String(value) => Ok(Some(value.clone())),
        _ => Err(column_error(name, "expected text or null")),
    }
}
fn integer(rows: &ReadRows, row: &[Value], name: &str) -> Result<i64, Error> {
    cell(rows, row, name)?
        .as_i64()
        .ok_or_else(|| column_error(name, "expected an integer"))
}
fn flag(rows: &ReadRows, row: &[Value], name: &str) -> Result<bool, Error> {
    match cell(rows, row, name)? {
        Value::Bool(value) => Ok(*value),
        other => match other.as_i64() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            _ => Err(column_error(name, "expected 0, 1 or a boolean")),
        },
    }
}
fn json_cell(value: &Value, name: &str) -> Result<Value, Error> {
    match value {
        Value::String(text) => {
            serde_json::from_str(text).map_err(|e| column_error(name, &e.to_string()))
        }
        other => Ok(other.clone()),
    }
}
fn json(rows: &ReadRows, row: &[Value], name: &str) -> Result<Value, Error> {
    match cell(rows, row, name)? {
        Value::Null => Err(column_error(name, "expected JSON, found null")),
        value => json_cell(value, name),
    }
}
fn optional_json(rows: &ReadRows, row: &[Value], name: &str) -> Result<Option<Value>, Error> {
    match cell(rows, row, name)? {
        Value::Null => Ok(None),
        value => json_cell(value, name).map(Some),
    }
}
fn response_from(
    rows: &ReadRows,
    row: &[Value],
    tool_column: &str,
) -> Result<ResponseRow, Error> {
    let request_sha256 = RequestDigest(text(rows, row, "request_sha256")?);
    Ok(ResponseRow {
        insert_seq: integer(rows, row, "insert_seq")?,
        row: NewResponseRow {
            session_id: SessionId(text(rows, row, "session_id")?),
            request_sha256,
            model_requested: text(rows, row, "model_requested")?,
            model_answered: optional_text(rows, row, "model_answered")?,
            provider: text(rows, row, "provider")?,
            repo: text(rows, row, "repo")?,
            project: text(rows, row, "project")?,
            agent_role: text(rows, row, "agent_role")?,
            tool: text(rows, row, tool_column)?,
            tool_version: text(rows, row, "tool_version")?,
            usage_json: optional_json(rows, row, "usage_json")?,
            result_json: json(rows, row, "result_json")?,
        },
    })
}

/// Decode the response row selected by the cache query.
///
/// # Errors
/// Returns `log.sqlite_schema` for a missing column or a cell of the wrong type.
pub fn response_record(rows: &ReadRows) -> Result<Option<ResponseRow>, Error> {
    rows.rows
        .first()
        .map(|row| response_from(rows, row, "tool"))
        .transpose()
}

fn session_from(rows: &ReadRows, row: &[Value], tool_column: &str) -> Result<SessionRecord, Error> {
    let response = response_from(rows, row, tool_column)?;
    let request_sha256 = response.row.request_sha256.clone();
    Ok(SessionRecord {
        message: MessageRow {
            request_sha256: request_sha256.clone(),
            request_json: json(rows, row, "request_json")?,
        },
        response,
    })
}

/// Decode rows produced by `sc_agent_schema::SESSION_BY_ID_SQL`.
///
/// # Errors
/// Returns `log.sqlite_schema` for a missing column or a cell of the wrong type.
pub fn session_record(rows: &ReadRows) -> Result<Option<SessionRecord>, Error> {
    rows.rows
        .first()
        .map(|row| session_from(rows, row, "tool"))
        .transpose()
}

/// Decode rows produced by `sc_agent_schema::RUN_BY_ID_SQL`.
///
/// # Errors
/// Returns `log.sqlite_schema` for a missing column or a cell of the wrong type.
pub fn run_record(rows: &ReadRows) -> Result<Option<RunRecord>, Error> {
    let Some(first) = rows.rows.first() else {
        return Ok(None);
    };
    let mut entries = Vec::new();
    for row in &rows.rows {
        if cell(rows, row, "entry_seq")?.is_null() {
            continue;
        }
        let session = session_from(rows, row, "response_tool")?;
        entries.push(RunEntryRecord {
            entry: RunEntryRow {
                run_id: RunId(text(rows, row, "run_id")?),
                entry_seq: integer(rows, row, "entry_seq")?,
                request_sha256: session.message.request_sha256.clone(),
                session_id: session.response.row.session_id.clone(),
                cached: flag(rows, row, "cached")?,
            },
            session,
        });
    }
    Ok(Some(RunRecord {
        run: RunRow {
            run_id: RunId(text(rows, first, "run_id")?),
            tool: text(rows, first, "run_tool")?,
            mode: text(rows, first, "mode")?,
        },
        ended: flag(rows, first, "ended")?,
        entries,
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn rules() -> ResponseRules {
        ResponseRules {
            auth: vec![401, 403],
            quota: vec![402],
            quota_markers: vec!["insufficient_quota".into()],
            transient: vec![
                (429..=429, ProviderErrorKind::RateLimited),
                (529..=529, ProviderErrorKind::Overloaded),
                (500..=599, ProviderErrorKind::ServerError),
            ],
        }
    }
    fn reply(status: u16, body: &str) -> Reply {
        Reply {
            status,
            headers: vec![],
            body: body.into(),
        }
    }
    fn policy(max_sends: u32) -> RetryPolicy {
        RetryPolicy {
            max_sends,
            rules: rules(),
            backoff: BackoffSettings {
                initial: Duration::from_secs(10),
                factor: 2.0,
                jitter: false,
            },
        }
    }

    struct Script {
        clock: Arc<Mutex<Instant>>,
        waits: Arc<Mutex<Vec<Duration>>>,
        sends: Arc<Mutex<u32>>,
        effects: SendEffects,
    }
    fn script(replies: Vec<Result<Reply, Failure>>) -> Script {
        let clock = Arc::new(Mutex::new(Instant::now()));
        let waits = Arc::new(Mutex::new(Vec::new()));
        let sends = Arc::new(Mutex::new(0u32));
        let queue = Arc::new(Mutex::new(
            replies
                .into_iter()
                .collect::<std::collections::VecDeque<_>>(),
        ));
        let effects = SendEffects {
            send: {
                let (queue, sends) = (queue.clone(), sends.clone());
                Arc::new(move |_, _, _| {
                    *sends.lock().unwrap() += 1;
                    queue.lock().unwrap().pop_front().unwrap_or_else(|| {
                        Err(Failure::Other(error("http.network", "script empty")))
                    })
                })
            },
            wait: {
                let (clock, waits) = (clock.clone(), waits.clone());
                Arc::new(move |delay| {
                    waits.lock().unwrap().push(delay);
                    *clock.lock().unwrap() += delay;
                    Ok(())
                })
            },
            now: {
                let clock = clock.clone();
                Arc::new(move || *clock.lock().unwrap())
            },
        };
        Script {
            clock,
            waits,
            sends,
            effects,
        }
    }
    fn request() -> Request {
        Request {
            method: Method::Post,
            path: "x".into(),
            headers: vec![],
            body: json!({}),
            auth: None,
        }
    }
    fn target() -> Target {
        Target::from_preflight("http://h".into(), || Ok(None)).unwrap()
    }
    fn target_for(endpoint: &str) -> Target {
        Target::from_preflight(endpoint.into(), || Ok(None)).unwrap()
    }
    fn run(
        script: &Script,
        policy: &RetryPolicy,
        cancel: &Cancel,
        holdoffs: &Holdoffs,
    ) -> (Result<Reply, Error>, u32) {
        run_for("p", script, policy, cancel, holdoffs)
    }
    fn run_for(
        provider: &str,
        script: &Script,
        policy: &RetryPolicy,
        cancel: &Cancel,
        holdoffs: &Holdoffs,
    ) -> (Result<Reply, Error>, u32) {
        run_for_target(provider, &target(), script, policy, cancel, holdoffs)
    }
    fn run_for_target(
        provider: &str,
        target: &Target,
        script: &Script,
        policy: &RetryPolicy,
        cancel: &Cancel,
        holdoffs: &Holdoffs,
    ) -> (Result<Reply, Error>, u32) {
        let provider_name = ProviderName::new(provider);
        let mut state = ResendState {
            cancel,
            attempts: 0,
            holdoffs,
            provider: &provider_name,
            timeout: Duration::from_secs(5),
        };
        let out = resend(&request(), target, policy, &mut state, &script.effects);
        (out, state.attempts)
    }
    fn attempts(error: &Error) -> Option<u32> {
        let Error::Failure { attempts, .. } = error;
        *attempts
    }
    fn id(error: &Error) -> &'static str {
        let Error::Failure { id, .. } = error;
        id
    }

    #[test]
    fn classify_orders_auth_quota_transient() {
        let r = rules();
        assert_eq!(classify(&reply(200, "insufficient_quota"), &r), None);
        assert_eq!(
            classify(&reply(401, ""), &r),
            Some(ProviderErrorKind::Authentication)
        );
        assert_eq!(
            classify(&reply(402, ""), &r),
            Some(ProviderErrorKind::Quota)
        );
        assert_eq!(
            classify(&reply(429, "Insufficient_Quota left"), &r),
            Some(ProviderErrorKind::Quota)
        );
        assert_eq!(
            classify(&reply(429, ""), &r),
            Some(ProviderErrorKind::RateLimited)
        );
        assert_eq!(
            classify(&reply(503, ""), &r),
            Some(ProviderErrorKind::ServerError)
        );
        assert_eq!(
            classify(&reply(529, ""), &r),
            Some(ProviderErrorKind::Overloaded)
        );
        assert_eq!(classify(&reply(400, ""), &r), None);
    }

    #[test]
    fn resend_returns_first_success_without_waiting() {
        let s = script(vec![Ok(reply(200, "ok"))]);
        let (out, n) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        assert_eq!(out.unwrap().body, "ok");
        assert_eq!(n, 1);
        assert!(s.waits.lock().unwrap().is_empty());
    }

    #[test]
    fn resend_retries_transient_with_next_delay() {
        let s = script(vec![
            Ok(reply(503, "")),
            Err(Failure::Timeout(error("http.network", "t"))),
            Err(Failure::Other(error("http.network", "n"))),
            Ok(reply(200, "ok")),
        ]);
        let (out, n) = run(&s, &policy(4), &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert_eq!(n, 4);
        assert_eq!(
            *s.waits.lock().unwrap(),
            vec![
                Duration::from_secs(10),
                Duration::from_secs(20),
                Duration::from_secs(40)
            ]
        );
    }

    #[test]
    fn resend_stops_at_max_sends_with_attempts() {
        let s = script(vec![
            Ok(reply(500, "a")),
            Ok(reply(500, "b")),
            Ok(reply(500, "c")),
        ]);
        let (out, _) = run(&s, &policy(2), &Cancel::default(), &Holdoffs::default());
        let e = out.unwrap_err();
        assert_eq!(attempts(&e), Some(2));
        assert_eq!(id(&e), "http.provider_busy");
        assert_eq!(*s.sends.lock().unwrap(), 2);
    }

    #[test]
    fn resend_never_retries_auth_quota_or_other() {
        for (status, want) in [
            (401, "http.auth"),
            (402, "http.quota_exhausted"),
            (400, "decision.api_status"),
        ] {
            let s = script(vec![Ok(reply(status, "")), Ok(reply(200, "ok"))]);
            let (out, _) = run(&s, &policy(5), &Cancel::default(), &Holdoffs::default());
            let e = out.unwrap_err();
            assert_eq!(id(&e), want);
            assert_eq!(attempts(&e), Some(1));
            assert_eq!(*s.sends.lock().unwrap(), 1);
        }
    }

    #[test]
    fn retry_after_sets_shared_deadline_exactly() {
        let mut limited = reply(429, "");
        limited.headers.push(("Retry-After".into(), "7".into()));
        let s = script(vec![Ok(limited), Ok(reply(200, "ok"))]);
        let holdoffs = Holdoffs::default();
        let start = *s.clock.lock().unwrap();
        let (out, _) = run(&s, &policy(3), &Cancel::default(), &holdoffs);
        assert!(out.is_ok());
        // The wait is the Retry-After value, not next_delay (10 s).
        assert_eq!(*s.waits.lock().unwrap(), vec![Duration::from_secs(7)]);
        let deadline = holdoffs
            .deadline(&Cancel::default(), "http://h")
            .unwrap()
            .unwrap();
        assert_eq!(deadline, start + Duration::from_secs(7));
    }

    #[test]
    fn huge_retry_after_is_capped_at_thirty_seconds() {
        let mut limited = reply(429, "");
        limited
            .headers
            .push(("Retry-After".into(), "1.8e19".into()));
        let s = script(vec![Ok(limited), Ok(reply(200, "ok"))]);
        let (out, sends) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert_eq!(sends, 2);
        assert_eq!(*s.waits.lock().unwrap(), vec![Duration::from_secs(30)]);
    }

    #[test]
    fn non_finite_retry_after_values_fall_back_within_the_cap() {
        for value in ["NaN", "inf", "-inf"] {
            let mut limited = reply(429, "");
            limited.headers.push(("Retry-After".into(), value.into()));
            let s = script(vec![Ok(limited), Ok(reply(200, "ok"))]);
            let (out, sends) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
            assert!(out.is_ok(), "{value}");
            assert_eq!(sends, 2, "{value}");
            assert_eq!(
                *s.waits.lock().unwrap(),
                vec![Duration::from_secs(10)],
                "{value}"
            );
            assert!(
                s.waits
                    .lock()
                    .unwrap()
                    .iter()
                    .all(|wait| *wait <= Duration::from_secs(30))
            );
        }
    }

    #[test]
    fn negative_retry_after_is_clamped_to_zero() {
        let mut limited = reply(429, "");
        limited.headers.push(("Retry-After".into(), "-1".into()));
        let s = script(vec![Ok(limited), Ok(reply(200, "ok"))]);
        let (out, sends) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert_eq!(sends, 2);
        assert_eq!(*s.waits.lock().unwrap(), vec![Duration::ZERO]);
    }

    fn duration_from_nanos(nanos: u128) -> Duration {
        Duration::new(
            (nanos / 1_000_000_000) as u64,
            (nanos % 1_000_000_000) as u32,
        )
    }

    fn latest_addable_instant(now: Instant) -> Instant {
        let (mut low, mut high) = (0, Duration::MAX.as_nanos());
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if now.checked_add(duration_from_nanos(middle)).is_some() {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        now.checked_add(duration_from_nanos(low)).unwrap()
    }

    #[test]
    fn retry_deadline_overflow_returns_the_busy_error_without_waiting() {
        let mut limited = reply(429, "");
        limited.headers.push(("Retry-After".into(), "30".into()));
        let s = script(vec![Ok(limited), Ok(reply(200, "ok"))]);
        let latest = latest_addable_instant(Instant::now());
        let mut effects = s.effects.clone();
        effects.now = Arc::new(move || latest);
        let s = Script { effects, ..s };
        let (out, sends) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        let failure = out.unwrap_err();
        assert_eq!(id(&failure), "http.provider_busy");
        assert_eq!(attempts(&failure), Some(1));
        assert!(
            failure
                .to_string()
                .contains("retry deadline exceeds the supported clock range")
        );
        assert_eq!(sends, 1);
        assert!(s.waits.lock().unwrap().is_empty());
    }

    #[test]
    fn holdoff_is_scoped_to_endpoint() {
        let s = script(vec![Ok(reply(200, "ok"))]);
        let holdoffs = Holdoffs::default();
        let now = *s.clock.lock().unwrap();
        let first = target_for("http://one.example/v1");
        holdoffs
            .defer(
                &Cancel::default(),
                &first.endpoint,
                now + Duration::from_secs(4),
            )
            .unwrap();
        let (out, _) = run_for_target("p", &first, &s, &policy(3), &Cancel::default(), &holdoffs);
        assert!(out.is_ok());
        assert_eq!(*s.waits.lock().unwrap(), vec![Duration::from_secs(4)]);
        let second = target_for("http://two.example/v1");
        assert_eq!(
            holdoffs
                .deadline(&Cancel::default(), &second.endpoint)
                .unwrap(),
            None
        );
    }

    #[test]
    fn cancellation_stops_before_next_send() {
        let cancel = Arc::new(Cancel::default());
        let s = script(vec![Ok(reply(503, "")), Ok(reply(200, "ok"))]);
        let mut effects = s.effects.clone();
        let inner = effects.wait.clone();
        let flag = cancel.clone();
        effects.wait = Arc::new(move |d| {
            flag.cancel();
            inner(d)
        });
        let s = Script { effects, ..s };
        let (out, _) = run(&s, &policy(5), &cancel, &Holdoffs::default());
        let e = out.unwrap_err();
        assert_eq!(id(&e), "decision.cancelled");
        assert_eq!(attempts(&e), Some(1));
        assert_eq!(*s.sends.lock().unwrap(), 1);
    }

    fn with_failing_wait(s: Script) -> Script {
        let mut effects = s.effects.clone();
        effects.wait = Arc::new(move |_| Err(error("sc_agent.callback", "sleep exploded")));
        Script { effects, ..s }
    }

    #[test]
    fn the_retry_delay_comes_from_the_policy_backoff() {
        let s = script(vec![
            Ok(reply(503, "")),
            Ok(reply(503, "")),
            Ok(reply(200, "ok")),
        ]);
        let mut p = policy(3);
        p.backoff.initial = Duration::from_secs(3);
        let (out, _) = run(&s, &p, &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert_eq!(
            *s.waits.lock().unwrap(),
            vec![Duration::from_secs(3), Duration::from_secs(6)]
        );
    }

    #[test]
    fn a_failing_wait_before_a_retry_keeps_the_send_error_and_adds_the_wait_text() {
        let s = with_failing_wait(script(vec![Ok(reply(503, "busy body"))]));
        let (out, n) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        let failure = out.unwrap_err();
        assert_eq!(
            json!(failure)["message"],
            "status 503: busy body; sc_agent.callback: sleep exploded"
        );
        let Error::Failure {
            id,
            message,
            attempts,
            causes,
            ..
        } = failure;
        assert_eq!(id, "http.provider_busy");
        assert_eq!(attempts, Some(1));
        assert_eq!(n, 1);
        assert_eq!(message, "status 503: busy body");
        assert_eq!(causes.as_ref(), &["sc_agent.callback: sleep exploded"]);
        assert_eq!(*s.sends.lock().unwrap(), 1);
    }

    #[test]
    fn a_failing_wait_with_no_retry_pending_returns_the_wait_error() {
        let s = with_failing_wait(script(vec![Ok(reply(200, "ok"))]));
        let holdoffs = Holdoffs::default();
        let now = *s.clock.lock().unwrap();
        holdoffs
            .defer(&Cancel::default(), "http://h", now + Duration::from_secs(4))
            .unwrap();
        let (out, n) = run(&s, &policy(3), &Cancel::default(), &holdoffs);
        let e = out.unwrap_err();
        assert_eq!(id(&e), "sc_agent.callback");
        assert_eq!(attempts(&e), Some(0));
        assert_eq!(n, 0);
        assert_eq!(*s.sends.lock().unwrap(), 0);
    }

    #[test]
    fn a_failing_wait_after_cancellation_is_not_combined_with_the_send_error() {
        let cancel = Arc::new(Cancel::default());
        let s = script(vec![Ok(reply(503, "")), Ok(reply(200, "ok"))]);
        let mut effects = s.effects.clone();
        let flag = cancel.clone();
        effects.wait = Arc::new(move |_| {
            flag.cancel();
            Err(error("sc_agent.callback", "sleep exploded"))
        });
        let s = Script { effects, ..s };
        let (out, _) = run(&s, &policy(5), &cancel, &Holdoffs::default());
        let e = out.unwrap_err();
        assert_eq!(id(&e), "sc_agent.callback");
        assert_eq!(attempts(&e), Some(1));
        assert_eq!(*s.sends.lock().unwrap(), 1);
    }

    #[test]
    fn next_delay_without_jitter_is_exponential() {
        let delay = next_delay_with_max_sends(
            &BackoffSettings {
                initial: Duration::from_secs(2),
                factor: 2.0,
                jitter: false,
            },
            u32::MAX,
        );
        assert_eq!(delay(1), Duration::from_secs(2));
        assert_eq!(delay(2), Duration::from_secs(4));
        assert_eq!(delay(9), Duration::from_secs(512));
    }

    #[test]
    fn next_delay_caps_at_the_last_retry_allowed_by_policy() {
        let delay = next_delay_with_max_sends(
            &BackoffSettings {
                initial: Duration::from_secs(2),
                factor: 2.0,
                jitter: false,
            },
            3,
        );
        assert_eq!(delay(1), Duration::from_secs(2));
        assert_eq!(delay(2), Duration::from_secs(4));
        assert_eq!(delay(3), Duration::from_secs(4));
        assert_eq!(delay(u32::MAX), Duration::from_secs(4));
    }

    #[test]
    fn next_delay_saturates_when_the_checked_duration_does_not_fit() {
        let delay = next_delay_with_max_sends(
            &BackoffSettings {
                initial: Duration::from_secs(1),
                factor: 1.0e300,
                jitter: false,
            },
            5,
        );
        assert_eq!(delay(2), Duration::MAX);
    }

    #[test]
    fn next_delay_with_jitter_stays_near_the_curve() {
        let delay = next_delay_with_max_sends(
            &BackoffSettings {
                initial: Duration::from_secs(2),
                factor: 2.0,
                jitter: true,
            },
            u32::MAX,
        );
        let d = delay(2);
        assert!(
            d >= Duration::from_secs(4) && d <= Duration::from_secs(8),
            "{d:?}"
        );
    }

    #[test]
    fn cancel_signals_and_wait_wakes() {
        let cancel = Cancel::default();
        assert!(cancel.check().is_ok());
        cancel.cancel();
        assert!(cancel.is_cancelled());
        assert_eq!(id(&cancel.check().unwrap_err()), "decision.cancelled");
        cancel.wait(Duration::from_secs(60)).unwrap();
    }

    #[test]
    fn contextual_error_keeps_ordered_structured_causes() {
        let failure = contextual(
            contextual(error("http.network", "boom"), "first", None),
            "second",
            None,
        );
        assert_eq!(failure.to_string(), "http.network: boom; first; second");
        let encoded = json!(failure);
        assert_eq!(encoded["message"], "boom; first; second");
        assert_eq!(encoded["causes"], json!(["first", "second"]));
        let Error::Failure { message, .. } = failure;
        assert_eq!(message, "boom");
    }

    #[test]
    fn after_failure_appends_ordered_causes_without_losing_message() {
        let original = result(Err(error("http.network", "boom")));
        let first = after_failure(original, Err::<(), _>("first"), "log.write");
        let second = after_failure(first, Err::<(), _>("second"), "log.flush");
        assert_eq!(
            second["error"]["message"],
            "boom; log.write: first; log.flush: second"
        );
        assert_eq!(
            second["error"]["causes"],
            json!(["log.write: first", "log.flush: second"])
        );
    }

    #[test]
    fn contextual_appends_and_sets_session() {
        let e = contextual(error("http.network", "boom"), "while sending", Some("S1"));
        assert_eq!(json!(e)["message"], "boom; while sending");
        let Error::Failure {
            message,
            session_id,
            causes,
            ..
        } = e;
        assert_eq!(message, "boom");
        assert_eq!(causes.as_ref(), &["while sending"]);
        assert_eq!(session_id.as_deref(), Some("S1"));
    }

    #[test]
    fn schema_accepts_matching_and_rejects_bad_answers() {
        let request = json!({"questions":{"q":{"type":"choice","criteria":{"a":"x","b":"y"}}}});
        let good = json!({"answers":{"q":{"type":"choice","choice":"a","confidence":0.9,"probabilities":{"a":0.9,"b":0.1}}}});
        assert!(schema(&request, &good).is_ok());
        let bad = json!({"answers":{"q":{"type":"choice","choice":"z","confidence":0.9,"probabilities":{"a":0.9,"b":0.1}}}});
        assert_eq!(
            id(&schema(&request, &bad).unwrap_err()),
            "decision.schema_mismatch"
        );
        assert_eq!(
            answer_schema(&json!({"type":"noul"}))["required"],
            json!(["noul", "type"])
        );
    }

    #[test]
    fn holdoff_is_reread_after_wait() {
        let s = script(vec![Ok(reply(200, "ok"))]);
        let holdoffs = Arc::new(Holdoffs::default());
        let start = *s.clock.lock().unwrap();
        holdoffs
            .defer(
                &Cancel::default(),
                "http://h",
                start + Duration::from_secs(4),
            )
            .unwrap();
        let mut effects = s.effects.clone();
        let inner = effects.wait.clone();
        let shared = holdoffs.clone();
        let extended = Arc::new(Mutex::new(false));
        effects.wait = Arc::new(move |d| {
            let mut done = extended.lock().unwrap();
            if !*done {
                *done = true;
                shared
                    .defer(
                        &Cancel::default(),
                        "http://h",
                        start + Duration::from_secs(10),
                    )
                    .unwrap();
            }
            inner(d)
        });
        let s = Script { effects, ..s };
        let (out, n) = run(&s, &policy(3), &Cancel::default(), &holdoffs);
        assert!(out.is_ok());
        assert_eq!(n, 1);
        assert_eq!(
            *s.waits.lock().unwrap(),
            vec![Duration::from_secs(4), Duration::from_secs(6)]
        );
        assert_eq!(*s.sends.lock().unwrap(), 1);
    }

    #[test]
    fn fallback_delay_sets_shared_holdoff() {
        let first = script(vec![Ok(reply(503, "")), Ok(reply(200, "ok"))]);
        let holdoffs = Holdoffs::default();
        let start = *first.clock.lock().unwrap();
        let shared_endpoint = target_for("http://shared.example/v1");
        let (out, _) = run_for_target(
            "provider-a",
            &shared_endpoint,
            &first,
            &policy(3),
            &Cancel::default(),
            &holdoffs,
        );
        assert!(out.is_ok());
        assert_eq!(*first.waits.lock().unwrap(), vec![Duration::from_secs(10)]);
        let deadline = holdoffs
            .deadline(&Cancel::default(), &shared_endpoint.endpoint)
            .unwrap()
            .unwrap();
        assert_eq!(deadline, start + Duration::from_secs(10));

        let same_endpoint = script(vec![Ok(reply(200, "ok"))]);
        *same_endpoint.clock.lock().unwrap() = start;
        let (out, _) = run_for_target(
            "provider-b",
            &shared_endpoint,
            &same_endpoint,
            &policy(3),
            &Cancel::default(),
            &holdoffs,
        );
        assert!(out.is_ok());
        assert_eq!(
            *same_endpoint.waits.lock().unwrap(),
            vec![Duration::from_secs(10)]
        );

        let different_endpoint = target_for("http://other.example/v1");
        let separate = script(vec![Ok(reply(200, "ok"))]);
        *separate.clock.lock().unwrap() = start;
        let (out, _) = run_for_target(
            "provider-a",
            &different_endpoint,
            &separate,
            &policy(3),
            &Cancel::default(),
            &holdoffs,
        );
        assert!(out.is_ok());
        assert!(separate.waits.lock().unwrap().is_empty());
    }

    #[test]
    fn cancel_during_holdoff_keeps_attempts() {
        let s = script(vec![Ok(reply(503, "")), Ok(reply(200, "ok"))]);
        let mut effects = s.effects.clone();
        effects.wait = Arc::new(|_| Err(error("decision.cancelled", "request cancelled")));
        let s = Script { effects, ..s };
        let (out, n) = run(&s, &policy(5), &Cancel::default(), &Holdoffs::default());
        let e = out.unwrap_err();
        assert_eq!(id(&e), "decision.cancelled");
        assert_eq!(attempts(&e), Some(1));
        assert_eq!(n, 1);
        assert_eq!(*s.sends.lock().unwrap(), 1);
    }

    #[test]
    fn next_delay_is_exponential_without_jitter() {
        let delay = next_delay_with_max_sends(
            &BackoffSettings {
                initial: Duration::from_secs(1),
                factor: 2.0,
                jitter: false,
            },
            u32::MAX,
        );
        for (attempt, secs) in [1u32, 2, 3, 4, 5, 6, 7]
            .into_iter()
            .zip([1u64, 2, 4, 8, 16, 32, 64])
        {
            assert_eq!(
                delay(attempt),
                Duration::from_secs(secs),
                "attempt {attempt}"
            );
        }
    }

    #[test]
    fn backoff_reads_seconds() {
        let settings: BackoffSettings =
            serde_json::from_value(json!({"initial_secs":1.5,"factor":2.0,"jitter":false}))
                .unwrap();
        assert_eq!(settings.initial, Duration::from_millis(1500));
        let back: BackoffSettings =
            serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
        assert_eq!(back, settings);
        assert!(
            serde_json::from_value::<BackoffSettings>(
                json!({"initial_secs":-1,"factor":2.0,"jitter":false})
            )
            .is_err()
        );
    }

    #[test]
    fn wire_uses_landed_names() {
        for (wire, name) in [
            (Wire::Jev, "systemone"),
            (Wire::Chat, "chat/completions"),
            (Wire::Messages, "messages"),
        ] {
            assert_eq!(serde_json::to_value(wire).unwrap(), json!(name));
            assert_eq!(serde_json::from_value::<Wire>(json!(name)).unwrap(), wire);
        }
    }

    #[test]
    fn request_digest_is_stable() {
        let a = request_digest(&json!({"a":1,"b":[2]})).unwrap();
        assert_eq!(a, request_digest(&json!({"a":1,"b":[2]})).unwrap());
        assert_ne!(a, request_digest(&json!({"a":2,"b":[2]})).unwrap());
    }

    const SESSION_COLUMNS: [&str; 14] = [
        "insert_seq",
        "session_id",
        "request_sha256",
        "model_requested",
        "model_answered",
        "provider",
        "repo",
        "project",
        "agent_role",
        "tool",
        "tool_version",
        "usage_json",
        "result_json",
        "request_json",
    ];
    fn session_cells(seq: i64, session: &str) -> Vec<Value> {
        vec![
            json!(seq),
            json!(session),
            json!(format!("sha-{session}")),
            json!("model-a"),
            json!("model-b"),
            json!("prov"),
            json!("repo"),
            json!("proj"),
            json!("role"),
            json!("tool"),
            json!("1.0"),
            json!("{\"tokens\":3}"),
            json!({"answers":{}}),
            json!("{\"questions\":{}}"),
        ]
    }
    fn session_rows(rows: Vec<Vec<Value>>) -> ReadRows {
        ReadRows {
            columns: SESSION_COLUMNS.iter().map(|c| (*c).to_owned()).collect(),
            rows,
        }
    }

    #[test]
    fn session_record_decodes_one_session() {
        let rows = session_rows(vec![session_cells(7, "S1")]);
        let record = session_record(&rows).unwrap().unwrap();
        assert_eq!(record.response.insert_seq, 7);
        assert_eq!(record.message.request_json, json!({"questions":{}}));
        assert_eq!(
            record.message.request_sha256,
            RequestDigest("sha-S1".into())
        );
        let row = record.response.row;
        assert_eq!(row.session_id, SessionId("S1".into()));
        assert_eq!(row.model_answered.as_deref(), Some("model-b"));
        assert_eq!(row.usage_json, Some(json!({"tokens":3})));
        assert_eq!(row.result_json, json!({"answers":{}}));
        assert_eq!(row.tool, "tool");
    }

    #[test]
    fn session_record_unknown_id_is_none() {
        assert_eq!(session_record(&session_rows(vec![])).unwrap(), None);
    }

    #[test]
    fn session_record_missing_column_is_error() {
        let mut rows = session_rows(vec![session_cells(1, "S1")]);
        rows.columns.retain(|c| c != "provider");
        rows.rows[0].remove(5);
        assert_eq!(id(&session_record(&rows).unwrap_err()), "log.sqlite_schema");
        let mut wrong = session_rows(vec![session_cells(1, "S1")]);
        wrong.rows[0][0] = json!("not a number");
        assert_eq!(
            id(&session_record(&wrong).unwrap_err()),
            "log.sqlite_schema"
        );
    }

    fn run_rows(entries: &[(Option<i64>, &str)], ended: Value) -> ReadRows {
        let mut columns = vec!["run_id", "run_tool", "mode", "ended", "entry_seq", "cached"];
        columns.extend(SESSION_COLUMNS.iter().map(
            |c| {
                if *c == "tool" { "response_tool" } else { *c }
            },
        ));
        let rows = entries
            .iter()
            .map(|(seq, session)| {
                let mut row = vec![
                    json!("R1"),
                    json!("run-tool"),
                    json!("mode"),
                    ended.clone(),
                    json!(seq),
                    json!(1),
                ];
                if seq.is_some() {
                    row.extend(session_cells(seq.unwrap_or(0) + 10, session));
                } else {
                    row.extend(SESSION_COLUMNS.iter().map(|_| Value::Null));
                }
                row
            })
            .collect();
        ReadRows {
            columns: columns.into_iter().map(str::to_owned).collect(),
            rows,
        }
    }

    #[test]
    fn run_record_has_entries_in_order() {
        let rows = run_rows(&[(Some(1), "S1"), (Some(2), "S2")], json!(1));
        let record = run_record(&rows).unwrap().unwrap();
        assert_eq!(record.run.run_id, RunId("R1".into()));
        assert_eq!(record.run.tool, "run-tool");
        assert_eq!(record.run.mode, "mode");
        assert!(record.ended);
        let seqs: Vec<i64> = record.entries.iter().map(|e| e.entry.entry_seq).collect();
        assert_eq!(seqs, vec![1, 2]);
        assert!(record.entries[0].entry.cached);
        assert_eq!(record.entries[1].session.response.row.session_id.0, "S2");
        assert_eq!(record.entries[1].entry.session_id.0, "S2");
    }

    #[test]
    fn run_record_empty_run_and_unknown_run() {
        let rows = run_rows(&[(None, "")], json!(false));
        let record = run_record(&rows).unwrap().unwrap();
        assert!(record.entries.is_empty());
        assert!(!record.ended);
        assert_eq!(run_record(&run_rows(&[], json!(0))).unwrap(), None);
    }

    #[test]
    fn run_record_missing_column_is_error() {
        let mut rows = run_rows(&[(Some(1), "S1")], json!(0));
        let index = rows.columns.iter().position(|c| c == "run_tool").unwrap();
        rows.columns.remove(index);
        rows.rows[0].remove(index);
        assert_eq!(id(&run_record(&rows).unwrap_err()), "log.sqlite_schema");
    }

    #[test]
    fn model_ids_and_json_body() {
        let ok = reply(200, r#"{"data":[{"id":"m1"},{"id":"m2"}]}"#);
        assert_eq!(
            model_ids(&ok).unwrap(),
            vec!["m1".to_string(), "m2".to_string()]
        );
        for bad in [r#"{"nope":1}"#, r#"{"data":[{"x":1}]}"#, "not json"] {
            let Error::Failure { id, .. } = model_ids(&reply(200, bad)).unwrap_err();
            assert_eq!(id, "decision.response_parse");
        }
        assert_eq!(json_body(&ok).unwrap()["data"][0]["id"], "m1");
    }

    #[test]
    fn decoded_text_reads_pointer_model_and_usage() {
        let wrapped = reply(
            200,
            r#"{"choices":[{"message":{"content":"{\"a\":1}"}}],"model":"gpt-y","usage":{"total_tokens":5}}"#,
        );
        let out = decoded_text(&wrapped, "/choices/0/message/content").unwrap();
        assert_eq!(out.value, json!({"a":1}));
        assert_eq!(out.model_answered.as_deref(), Some("gpt-y"));
        assert_eq!(out.usage, Some(json!({"total_tokens":5})));
        let blocks = reply(200, r#"{"content":[{"type":"text","text":"{\"b\":2}"}]}"#);
        let out = decoded_text(&blocks, "/content").unwrap();
        assert_eq!(
            (out.value, out.model_answered, out.usage),
            (json!({"b":2}), None, None)
        );
        let Error::Failure { id, .. } = decoded_text(&blocks, "/missing").unwrap_err();
        assert_eq!(id, "decision.response_parse");
        let Error::Failure { id, .. } =
            decoded_text(&reply(200, r#"{"content":"not json"}"#), "/content").unwrap_err();
        assert_eq!(id, "decision.response_parse");
    }

    #[test]
    fn decision_llm_request_uses_context_system_else_default() {
        let req = json!({"questions":{"q1":{"type":"choice","criteria":{"a":"x","b":"y"}}}});
        let ctx = |system: Option<&str>| PrepareContext {
            model: "m".into(),
            system: system.map(str::to_owned),
        };
        let custom = decision_llm_request(&req, &ctx(Some("be brief")));
        assert_eq!(custom.system.as_deref(), Some("be brief"));
        let default = decision_llm_request(&req, &ctx(None));
        assert_eq!(default.system.as_deref(), Some(DEFAULT_SYSTEM_PROMPT));
        assert_eq!(
            default.messages,
            json!([{"role":"user","content":req.to_string()}])
        );
        let schema = default.schema.unwrap();
        assert_eq!(schema["required"], json!(["answers"]));
        assert_eq!(schema["properties"]["answers"]["required"], json!(["q1"]));
        assert_eq!(
            schema["properties"]["answers"]["properties"]["q1"],
            answer_schema(&req["questions"]["q1"])
        );
    }

    #[test]
    fn standard_effects_wait_on_cancel() {
        let cancel = Arc::new(Cancel::default());
        let send: Arc<SendFn> = Arc::new(|_, _, _| Ok(reply(200, "{}")));
        let effects = SendEffects::standard(send, cancel.clone());
        cancel.cancel();
        assert!((effects.wait)(Duration::from_secs(60)).is_ok());
        assert!(cancel.check().is_err());
    }

    #[derive(Default)]
    struct Log {
        calls: Mutex<Vec<String>>,
        fail_end: std::sync::atomic::AtomicBool,
    }
    impl SessionLog for Log {
        fn record_run(&self, run: &RunRow, _: &Cancel) -> Result<(), Error> {
            let line = format!("run {} {} {}", run.run_id.0, run.tool, run.mode);
            self.calls.lock().unwrap().push(line);
            Ok(())
        }
        fn record_success(&self, query: SuccessfulQuery<'_>, _: &Cancel) -> Result<(), Error> {
            let (r, e) = (query.response, query.entry);
            let line = format!(
                "success {} {} {} {} {:?} {} {} {}",
                e.run_id.0,
                e.entry_seq,
                e.session_id.0,
                r.model_requested,
                r.model_answered,
                r.provider,
                r.result_json,
                query.request.request_json
            );
            self.calls.lock().unwrap().push(line);
            Ok(())
        }
        fn record_cached_entry(&self, _: &RunEntryRow, _: &Cancel) -> Result<(), Error> {
            Ok(())
        }
        fn lookup_cached(&self, _: CacheKey<'_>, _: &Cancel) -> Result<Option<ResponseRow>, Error> {
            Ok(None)
        }
        fn record_run_end(&self, end: &RunEndRow, _: &Cancel) -> Result<(), Error> {
            if self.fail_end.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(error("log.write", "controlled failure"));
            }
            self.calls
                .lock()
                .unwrap()
                .push(format!("end {}", end.run_id.0));
            Ok(())
        }
    }
    fn resolved_value(max_sends: u32) -> Resolved<()> {
        Resolved {
            selected: Selected {
                provider: "p".into(),
                wire: Wire::Chat,
                target: target(),
                model: "m".into(),
                system: None,
                timeout: Duration::from_secs(5),
                policy: policy(max_sends),
            },
            shape: Box::new(()),
            project: Slug::new("proj").unwrap(),
        }
    }
    fn parts(script: &Script, log: &Arc<Log>, max_sends: u32) -> RuntimeParts<()> {
        parts_resolving(script, log, Arc::new(move || Ok(resolved_value(max_sends))))
    }
    fn parts_resolving(
        script: &Script,
        log: &Arc<Log>,
        resolve: Arc<ResolveFn<()>>,
    ) -> RuntimeParts<()> {
        parts_resolving_with_cancel(script, log, resolve, Arc::new(Cancel::default()))
    }
    fn parts_resolving_with_cancel(
        script: &Script,
        log: &Arc<Log>,
        resolve: Arc<ResolveFn<()>>,
        cancel: Arc<Cancel>,
    ) -> RuntimeParts<()> {
        let counter = Arc::new(Mutex::new(0u32));
        RuntimeParts {
            resolve,
            memo: ResolvedMemo::default(),
            effects: script.effects.clone(),
            session: log.clone(),
            cancel,
            identity: RunIdentity {
                repo: "r".into(),
                agent_role: Slug::new("role").unwrap(),
                tool: "tool".into(),
                tool_version: "1".into(),
                mode: "mode".into(),
            },
            holdoffs: Arc::new(Holdoffs::default()),
            workers: 1,
            cache: false,
            new_id: Arc::new(move || {
                let mut n = counter.lock().unwrap();
                *n += 1;
                format!("id{n}")
            }),
        }
    }
    fn calls(log: &Log) -> Vec<String> {
        log.calls.lock().unwrap().clone()
    }

    #[test]
    fn start_run_uses_injected_ids_and_records_the_row() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let p = parts(&s, &log, 1);
        assert_eq!(p.start_run().unwrap(), RunId("id1".into()));
        assert_eq!(p.new_session_id(), SessionId("id2".into()));
        assert_eq!(calls(&log), vec!["run id1 tool mode"]);
    }

    #[test]
    fn send_reports_attempts_on_success_and_on_failure() {
        let log = Arc::new(Log::default());
        let s = script(vec![Ok(reply(503, "x")), Ok(reply(200, "{}"))]);
        let sent = parts(&s, &log, 3).send(&request()).unwrap();
        assert_eq!((sent.reply.status, sent.attempts), (200, 2));
        let s = script(vec![Ok(reply(401, "no"))]);
        let failure = parts(&s, &log, 3).send(&request()).err().unwrap();
        assert_eq!((id(&failure), failure.attempts()), ("http.auth", Some(1)));
        let p = parts(&s, &log, 3);
        p.cancel.cancel();
        assert_eq!(p.send(&request()).err().unwrap().attempts(), Some(0));
    }

    #[test]
    fn resolved_memoizes_success_and_retries_after_failure() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let calls_made = Arc::new(AtomicUsize::new(0));
        let counted = calls_made.clone();
        let p = parts_resolving(
            &s,
            &log,
            Arc::new(move || match counted.fetch_add(1, Ordering::SeqCst) {
                0 => Err(error("secrets.key_missing", "no key")),
                _ => Ok(resolved_value(1)),
            }),
        );
        assert_eq!(id(&p.resolved().err().unwrap()), "secrets.key_missing");
        assert_eq!(calls_made.load(Ordering::SeqCst), 1);
        let first = p.resolved().unwrap();
        let second = p.resolved().unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(calls_made.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn concurrent_first_resolutions_resolve_once() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let calls_made = Arc::new(AtomicUsize::new(0));
        let counted = calls_made.clone();
        let p = parts_resolving(
            &s,
            &log,
            Arc::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(resolved_value(1))
            }),
        );
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| p.resolved().map(|_| ()));
            }
        });
        assert_eq!(calls_made.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn cancel_during_first_resolution_interrupts_resolver() {
        let (s, log) = (script(vec![Ok(reply(200, "{}"))]), Arc::new(Log::default()));
        let cancel = Arc::new(Cancel::default());
        let resolver_cancel = cancel.clone();
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (_continue_tx, continue_rx) = crossbeam_channel::unbounded();
        let continue_rx = Mutex::new(continue_rx);
        let p = parts_resolving_with_cancel(
            &s,
            &log,
            Arc::new(move || {
                started_tx.send(()).unwrap();
                let receiver = continue_rx.lock().unwrap();
                resolver_cancel.recv(&receiver, "test.resolve")?;
                Ok(resolved_value(1))
            }),
            cancel,
        );

        std::thread::scope(|scope| {
            let send = scope.spawn(|| p.send(&request()));
            started_rx.recv().unwrap();
            p.cancel.cancel();
            let failure = send.join().unwrap().err().unwrap();
            assert_eq!(id(&failure), "decision.cancelled");
        });
        assert_eq!(*s.sends.lock().unwrap(), 0);
    }

    #[test]
    fn send_with_a_failing_resolver_returns_its_error_and_sends_nothing() {
        let log = Arc::new(Log::default());
        let s = script(vec![Ok(reply(200, "{}"))]);
        let p = parts_resolving(
            &s,
            &log,
            Arc::new(|| Err(error("config.missing_project", "no project"))),
        );
        let failure = p.send(&request()).err().unwrap();
        assert_eq!(id(&failure), "config.missing_project");
        assert_eq!(failure.attempts(), None);
        assert_eq!(*s.sends.lock().unwrap(), 0);
        assert!(s.waits.lock().unwrap().is_empty());
        assert!(
            p.holdoffs
                .deadline(&p.cancel, "http://h")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn run_end_guard_closes_only_once() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let p = parts(&s, &log, 1);
        let guard = RunEnd::default();
        let run = RunId("R".into());
        p.end_run_once(&guard, &run).unwrap();
        p.end_run_once(&guard, &run).unwrap();
        assert_eq!(calls(&log), vec!["end R"]);
    }

    #[test]
    fn end_run_once_writes_one_end_for_repeated_calls() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let p = parts(&s, &log, 1);
        let ended = RunEnd::default();
        let run = RunId("run".into());
        p.end_run_once(&ended, &run).unwrap();
        p.end_run_once(&ended, &run).unwrap();
        assert_eq!(calls(&log), vec!["end run"]);
        assert!(*ended.0.lock().unwrap());
    }

    #[test]
    fn end_run_once_leaves_failure_retryable() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let p = parts(&s, &log, 1);
        let ended = RunEnd::default();
        let run = RunId("run".into());
        log.fail_end
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(p.end_run_once(&ended, &run).is_err());
        assert!(!*ended.0.lock().unwrap());
        log.fail_end
            .store(false, std::sync::atomic::Ordering::SeqCst);
        p.end_run_once(&ended, &run).unwrap();
        assert_eq!(calls(&log), vec!["end run"]);
    }

    #[test]
    fn start_run_and_end_run_need_no_resolution() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let p = parts_resolving(
            &s,
            &log,
            Arc::new(|| Err(error("secrets.key_missing", "no key"))),
        );
        let run = p.start_run().unwrap();
        p.end_run(&run).unwrap();
        assert_eq!(calls(&log), vec!["run id1 tool mode", "end id1"]);
    }

    #[test]
    fn retry_after_zero_waits_exactly_once_before_the_second_send() {
        let mut limited = reply(429, "");
        limited.headers.push(("Retry-After".into(), "0".into()));
        let s = script(vec![Ok(limited), Ok(reply(200, "ok"))]);
        let (out, n) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert_eq!(n, 2);
        assert_eq!(*s.waits.lock().unwrap(), vec![Duration::ZERO]);
        assert_eq!(*s.sends.lock().unwrap(), 2);
    }

    #[test]
    fn a_positive_delay_on_a_virtual_clock_waits_exactly_that_delay_once() {
        let s = script(vec![Ok(reply(503, "")), Ok(reply(200, "ok"))]);
        let (out, _) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert_eq!(*s.waits.lock().unwrap(), vec![Duration::from_secs(10)]);
    }

    #[test]
    fn a_first_send_with_no_holdoff_makes_no_wait_call() {
        let s = script(vec![Ok(reply(200, "ok"))]);
        let (out, _) = run(&s, &policy(3), &Cancel::default(), &Holdoffs::default());
        assert!(out.is_ok());
        assert!(s.waits.lock().unwrap().is_empty());
    }

    #[test]
    fn a_past_shared_holdoff_makes_no_wait_call() {
        let s = script(vec![Ok(reply(200, "ok"))]);
        let holdoffs = Holdoffs::default();
        let past = *s.clock.lock().unwrap();
        holdoffs
            .defer(&Cancel::default(), "http://h", past)
            .unwrap();
        *s.clock.lock().unwrap() += Duration::from_secs(1);
        let (out, _) = run(&s, &policy(3), &Cancel::default(), &holdoffs);
        assert!(out.is_ok());
        assert!(s.waits.lock().unwrap().is_empty());
    }

    #[test]
    fn lock_poisoned_is_in_the_existing_other_category() {
        let Error::Failure {
            category, action, ..
        } = error(LOCK_POISONED, "x");
        assert_eq!(category, Category::Other);
        assert_eq!(
            action,
            "A thread panicked while holding a lock; restart the run."
        );
    }

    #[test]
    fn record_call_writes_one_success_row_with_every_field() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        let p = parts(&s, &log, 1);
        let decoded = Decoded {
            value: json!({"a": 1}),
            model_answered: Some("m2".into()),
            usage: None,
        };
        p.record_call(&Exchange {
            run_id: &RunId("R".into()),
            entry_seq: 4,
            session_id: &SessionId("S".into()),
            request: &json!({"q": 1}),
            sha: &RequestDigest("sha".into()),
            decoded: &decoded,
        })
        .unwrap();
        assert_eq!(
            calls(&log),
            vec![r#"success R 4 S m Some("m2") p {"a":1} {"q":1}"#]
        );
    }

    #[test]
    fn end_run_writes_the_run_end_row() {
        let (s, log) = (script(vec![]), Arc::new(Log::default()));
        parts(&s, &log, 1).end_run(&RunId("R".into())).unwrap();
        assert_eq!(calls(&log), vec!["end R"]);
    }

    #[test]
    #[allow(clippy::panic)]
    fn poisoned_lock_has_its_own_id() {
        let mutex = Arc::new(Mutex::new(0));
        let held = mutex.clone();
        let _ = std::thread::spawn(move || {
            let _guard = held.lock();
            panic!("poison the lock");
        })
        .join();
        let failure = Cancel::default().lock(&mutex).err().unwrap();
        assert_eq!(id(&failure), "internal.lock_poisoned");
        assert_eq!(id(&failure), LOCK_POISONED);
    }

    #[test]
    fn recv_selects_data_or_cancellation() {
        let cancel = Arc::new(Cancel::default());
        let (data_tx, data_rx) = crossbeam_channel::bounded(1);
        data_tx.send(42).unwrap();
        assert_eq!(cancel.recv(&data_rx, "decidr.input_read").unwrap(), 42);
        std::thread::scope(|scope| {
            let (ready_tx, ready_rx) = std::sync::mpsc::channel();
            let waiting = cancel.clone();
            let waiter = scope.spawn(move || {
                ready_tx.send(()).unwrap();
                waiting.recv(&data_rx, "decidr.input_read")
            });
            ready_rx.recv().unwrap();
            cancel.cancel();
            assert_eq!(
                id(&waiter.join().unwrap().unwrap_err()),
                "decision.cancelled"
            );
        });
    }

    #[test]
    fn cancelled_lock_still_acquires_an_unpoisoned_mutex() {
        let cancel = Cancel::default();
        let mutex = Mutex::new(7);
        cancel.cancel();
        assert_eq!(*cancel.lock(&mutex).unwrap(), 7);
    }

    #[test]
    fn disconnected_receive_keeps_the_requested_error_id() {
        let (sender, receiver) = crossbeam_channel::bounded::<()>(1);
        drop(sender);
        let failure = Cancel::default()
            .recv(&receiver, "decidr.input_read")
            .unwrap_err();
        assert_eq!(id(&failure), "decidr.input_read");
    }

    #[test]
    fn provider_and_question_digest_have_distinct_types() {
        let provider = ProviderName::new("typesafe");
        assert_eq!(provider.as_str(), "typesafe");
        let question: QuestionDigest =
            digest(&json!({"questions":{"q":{"type":"noul"}}}), "q").unwrap();
        assert!(!question.as_str().is_empty());
        assert_eq!(json!(provider), json!("typesafe"));
        assert_eq!(json!(question), json!(question.as_str()));
    }

    #[test]
    fn slug_newtype_validates_on_construction() {
        let slug = Slug::new("phase-a").expect("valid slug");
        assert_eq!(slug.as_str(), "phase-a");
        for invalid in ["", ".", "..", "Upper", "bad/path", "white space"] {
            assert!(Slug::new(invalid).is_err(), "accepted {invalid:?}");
        }
    }

    #[test]
    fn wait_reports_poisoned_cancellation_lock() {
        let cancel = Arc::new(Cancel::default());
        let worker_cancel = Arc::clone(&cancel);
        let joined = std::thread::spawn(move || {
            let _guard = worker_cancel.state.state.lock().unwrap();
            std::panic::resume_unwind(Box::new("poison cancellation lock"));
        })
        .join();
        assert!(joined.is_err());
        let failure = cancel
            .wait(Duration::ZERO)
            .expect_err("poison must be reported");
        assert_eq!(id(&failure), LOCK_POISONED);
    }

    #[test]
    fn request_builders_set_method_path_auth_and_headers() {
        let get = Request::get("/models", AuthTemplate::bearer());
        assert_eq!((get.method, get.path.as_str()), (Method::Get, "/models"));
        assert!(get.headers.is_empty() && get.body.is_null());
        let auth = get.auth.unwrap();
        assert_eq!(
            (auth.header_name.as_str(), auth.value_prefix.as_str()),
            ("Authorization", "Bearer ")
        );
        let post = Request::post_json("/x", json!({"k": 1}), AuthTemplate::header("x-api-key", ""))
            .with_header("v", "2");
        assert_eq!(post.method, Method::Post);
        assert_eq!(post.body, json!({"k": 1}));
        assert_eq!(
            post.headers,
            vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("v".to_string(), "2".to_string())
            ]
        );
        assert_eq!(post.auth.unwrap().header_name, "x-api-key");
    }

    #[test]
    fn category_table_is_complete_and_exact() {
        let expected = [
            (Category::Busy, "busy", "DECIDR.OVERLOADED", true),
            (Category::Quota, "quota", "DECIDR.RATE_LIMITED", false),
            (Category::Auth, "auth", "AUTH.CREDENTIALS", false),
            (Category::Network, "network", "DECIDR.NETWORK", true),
            (
                Category::ResponseInvalid,
                "response_invalid",
                "DECIDR.RESPONSE_INVALID",
                false,
            ),
            (
                Category::Validation,
                "validation",
                "DECIDR.VALIDATION",
                false,
            ),
            (Category::Cancelled, "cancelled", "CANCELED", false),
            (Category::Config, "config", "DECIDR.CONFIG", false),
            (Category::Log, "log", "DECIDR.LOG", false),
            (Category::Other, "other", "DECIDR.ERROR", false),
        ];
        assert_eq!(expected.len(), Category::ALL.len());
        for (category, name, code, retryable) in expected {
            assert!(Category::ALL.contains(&category));
            assert_eq!(category.as_str(), name);
            assert_eq!(category.code(), code);
            assert_eq!(category.retryable(), retryable);
            assert_eq!(serde_json::to_value(category).unwrap(), json!(name));
            assert_eq!(
                serde_json::from_value::<Category>(json!(name)).unwrap(),
                category
            );
        }
    }

    #[test]
    fn error_json_uses_the_known_id_table() {
        assert_eq!(
            json!(error("http.network", "m")),
            json!({"id":"http.network","message":"m","action":"Check the provider endpoint and network connection, then retry.","category":"network"})
        );
        assert_eq!(
            json!(error("http.provider_busy", "m")),
            json!({"id":"http.provider_busy","message":"m","action":"Wait for the provider to become available and retry.","category":"busy"})
        );
        assert_eq!(
            json!(error("decision.schema_mismatch", "m")),
            json!({"id":"decision.schema_mismatch","message":"m","action":"Check that the provider answers match the request schema.","category":"response_invalid"})
        );
        assert_eq!(
            json!(error("llm.request_invalid", "m")),
            json!({"id":"llm.request_invalid","message":"m","action":"Correct the LLM request and its required fields.","category":"validation"})
        );
        assert_eq!(
            json!(error("treesitter.unknown_language", "m")),
            json!({"id":"treesitter.unknown_language","message":"m","action":"Choose a language listed by sitr languages.","category":"validation"})
        );
        assert_eq!(
            json!(error("log.sqlite_lock", "m")),
            json!({"id":"log.sqlite_lock","message":"m","action":"Wait for the session database lock to clear and retry.","category":"log"})
        );
    }

    #[test]
    fn decode_answer_reads_each_kind() {
        let choice = decode_answer(
            &json!({"type":"choice","choice":"a","confidence":0.5,"probabilities":{"a":1.0}}),
        );
        assert!(matches!(choice, Ok(Answer::Choice { .. })));
        let score = decode_answer(
            &json!({"type":"score","score":3,"confidence":0.5,"legend":{"0":"x"},"probabilities":{"0":1.0}}),
        );
        assert!(matches!(score, Ok(Answer::Score { .. })));
        let noul = decode_answer(&json!({"type":"noul","noul":0.25}));
        assert!(matches!(noul, Ok(Answer::Noul { .. })));
        let bounds = decode_answer(
            &json!({"type":"box","box":{"top":1,"bottom":2,"left":3,"right":4},"confidence":null}),
        );
        assert!(matches!(
            bounds,
            Ok(Answer::Box {
                r#box: Some(_),
                confidence: None
            })
        ));
    }

    #[test]
    fn decode_answer_allows_a_null_box_and_rejects_bad_tags() {
        let null_box = decode_answer(&json!({"type":"box","box":null,"confidence":null}));
        assert!(matches!(null_box, Ok(Answer::Box { r#box: None, .. })));
        for bad in [
            json!({"noul":0.5}),
            json!({"type":"mystery","noul":0.5}),
            json!(3),
        ] {
            let failure = decode_answer(&bad).unwrap_err();
            assert_eq!(id(&failure), "decision.schema_mismatch");
        }
    }

    fn rule_check(question: Value, answer: Value) -> Result<(), Error> {
        schema(
            &json!({"questions":{"q":question}}),
            &json!({"answers":{"q":answer}}),
        )
    }
    fn choice_question() -> Value {
        json!({"type":"choice","criteria":{"a":"x","b":"y"}})
    }
    fn choice(confidence: f64, a: f64, b: f64) -> Value {
        json!({"type":"choice","choice":"a","confidence":confidence,"probabilities":{"a":a,"b":b}})
    }

    #[test]
    fn probability_rules_choice_boundaries() {
        assert!(rule_check(choice_question(), choice(0.0, 1.0, 0.0)).is_ok());
        assert!(rule_check(choice_question(), choice(1.0, 0.0, 1.0)).is_ok());
        assert!(rule_check(choice_question(), choice(0.5, 0.6, 0.41)).is_ok());
        assert!(rule_check(choice_question(), choice(-0.01, 0.5, 0.5)).is_err());
        assert!(rule_check(choice_question(), choice(1.01, 0.5, 0.5)).is_err());
        assert!(rule_check(choice_question(), choice(0.5, 1.5, -0.5)).is_err());
        assert!(rule_check(choice_question(), choice(0.5, 0.6, 0.45)).is_err());
        assert!(rule_check(choice_question(), choice(0.5, 0.4, 0.4)).is_err());
    }

    #[test]
    fn probability_rules_score_noul_and_box() {
        let question = json!({"type":"score","criteria":["x","y"]});
        let score = |confidence: f64, p0: f64| json!({"type":"score","score":2,"confidence":confidence,"legend":{"0":"l","1":"m"},"probabilities":{"0":p0,"1":0.5}});
        assert!(rule_check(question.clone(), score(0.0, 0.0)).is_ok());
        assert!(rule_check(question.clone(), score(1.0, 1.0)).is_ok());
        assert!(rule_check(question.clone(), score(1.01, 0.5)).is_err());
        assert!(rule_check(question.clone(), score(0.5, -0.01)).is_err());
        assert!(rule_check(question, score(0.5, 1.01)).is_err());
        let noul = json!({"type":"noul"});
        assert!(rule_check(noul.clone(), json!({"type":"noul","noul":0.0})).is_ok());
        assert!(rule_check(noul.clone(), json!({"type":"noul","noul":1.0})).is_ok());
        assert!(rule_check(noul.clone(), json!({"type":"noul","noul":1.01})).is_err());
        assert!(rule_check(noul, json!({"type":"noul","noul":-0.01})).is_err());
        let bounds = json!({"type":"box"});
        let sides = json!({"top":1,"bottom":2,"left":3,"right":4});
        for confidence in [json!(0.0), json!(1.0), json!(null)] {
            assert!(
                rule_check(
                    bounds.clone(),
                    json!({"type":"box","box":sides,"confidence":confidence})
                )
                .is_ok()
            );
        }
        assert!(
            rule_check(
                bounds.clone(),
                json!({"type":"box","box":null,"confidence":null})
            )
            .is_ok()
        );
        assert!(rule_check(bounds, json!({"type":"box","box":sides,"confidence":1.01})).is_err());
    }
}

#[cfg(test)]
mod error_id_coverage;
