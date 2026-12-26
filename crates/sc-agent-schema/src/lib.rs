use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

mod constants;
pub use constants::*;

/// Read a session as one serialized `SessionRecord` in the `record` column.
pub const SESSION_BY_ID_SQL: &str = concat!(
    "SELECT ",
    include_str!("session_record.sql"),
    " AS record
     FROM responses AS r JOIN messages AS m ON m.request_sha256 = r.request_sha256
     WHERE r.session_id = ?1;"
);

/// Read a run and its ordered entries as one serialized `RunRecord`.
pub const RUN_BY_ID_SQL: &str = concat!(
    "SELECT json_object(
        'run', json_object('run_id', u.run_id, 'tool', u.tool, 'mode', u.mode),
        'ended', json(CASE WHEN EXISTS(SELECT 1 FROM run_ends AS x WHERE x.run_id = u.run_id)
                           THEN 'true' ELSE 'false' END),
        'entries', json((
            SELECT json_group_array(json_object(
                'entry', json_object(
                    'run_id', e.run_id, 'entry_seq', e.entry_seq, 'request_sha256', e.request_sha256,
                    'session_id', e.session_id,
                    'cached', json(CASE e.cached WHEN 0 THEN 'false' WHEN 1 THEN 'true' END)
                ),
                'session', ",
    include_str!("session_record.sql"),
    "        ) ORDER BY e.entry_seq)
            FROM run_entries AS e
            LEFT JOIN responses AS r ON r.session_id = e.session_id AND r.request_sha256 = e.request_sha256
            LEFT JOIN messages AS m ON m.request_sha256 = e.request_sha256
            WHERE e.run_id = u.run_id
        ))
     ) AS record FROM runs AS u WHERE u.run_id = ?1;"
);

#[cfg(feature = "python")]
pub mod python;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "python", pyo3::pyclass(frozen, eq, get_all, from_py_object))]
pub struct Bounds {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
#[cfg_attr(feature = "python", pyo3::pyclass(frozen, eq, skip_from_py_object))]
pub enum Answer {
    Choice {
        choice: String,
        confidence: f64,
        probabilities: BTreeMap<String, f64>,
    },
    Score {
        score: f64,
        confidence: f64,
        legend: BTreeMap<String, String>,
        probabilities: BTreeMap<String, f64>,
    },
    Noul {
        noul: f64,
    },
    Box {
        r#box: Option<Bounds>,
        confidence: Option<f64>,
    },
}

pub type DecisionRequest = Value;
pub type DecisionResult = Value;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LlmRequest {
    pub system: Option<String>,
    pub messages: Value,
    pub schema: Option<Value>,
}

/// The request digest string produced by sc-agent-types.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RequestDigest(pub String);
/// A session id (ULID).
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SessionId(pub String);
/// A run id (ULID).
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RunId(pub String);

/// `schema_versions`: one row per owner (core and each tool).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SchemaVersionRow {
    pub owner: String,
    pub schema_version: String,
}
/// `messages`: one row per distinct request.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(feature = "python", pyo3::pyclass(frozen, skip_from_py_object))]
pub struct MessageRow {
    pub request_sha256: RequestDigest,
    pub request_json: Value,
}
/// `responses` as written.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct NewResponseRow {
    pub session_id: SessionId,
    pub request_sha256: RequestDigest,
    pub model_requested: String,
    pub model_answered: Option<String>,
    pub provider: String,
    pub repo: String,
    pub project: String,
    pub agent_role: String,
    pub tool: String,
    pub tool_version: String,
    pub usage_json: Option<Value>,
    pub result_json: Value,
}
/// `responses` as read: `NewResponseRow` plus the generated `insert_seq`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(feature = "python", pyo3::pyclass(frozen, skip_from_py_object))]
pub struct ResponseRow {
    pub insert_seq: i64,
    pub row: NewResponseRow,
}
/// `runs`: one row at run start.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "python", pyo3::pyclass(frozen, skip_from_py_object))]
pub struct RunRow {
    pub run_id: RunId,
    pub tool: String,
    pub mode: String,
}
/// `run_ends`: present only for a run that completed successfully.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RunEndRow {
    pub run_id: RunId,
}
/// `run_entries`: one row per question use, in submission order.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "python", pyo3::pyclass(frozen, skip_from_py_object))]
pub struct RunEntryRow {
    pub run_id: RunId,
    pub entry_seq: i64,
    pub request_sha256: RequestDigest,
    pub session_id: SessionId,
    pub cached: bool,
}
/// One successful provider query: its request, response and run entry.
#[derive(Clone, Copy, Debug)]
pub struct SuccessfulQuery<'a> {
    pub request: &'a MessageRow,
    pub response: &'a NewResponseRow,
    pub entry: &'a RunEntryRow,
}
/// The cache lookup key.
#[derive(Clone, Copy, Debug)]
pub struct CacheKey<'a> {
    pub request_sha256: &'a RequestDigest,
    pub model_requested: &'a str,
    pub provider: &'a str,
}
/// A session read back by id.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(
    feature = "python",
    pyo3::pyclass(frozen, get_all, skip_from_py_object)
)]
pub struct SessionRecord {
    pub message: MessageRow,
    pub response: ResponseRow,
}
/// One run entry with its session.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(
    feature = "python",
    pyo3::pyclass(frozen, get_all, skip_from_py_object)
)]
pub struct RunEntryRecord {
    pub entry: RunEntryRow,
    pub session: SessionRecord,
}
/// A run read back by id.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(
    feature = "python",
    pyo3::pyclass(frozen, get_all, skip_from_py_object)
)]
pub struct RunRecord {
    pub run: RunRow,
    pub ended: bool,
    pub entries: Vec<RunEntryRecord>,
}
