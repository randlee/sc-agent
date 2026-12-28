//! Literal schema text. Source: ADR-SAG-0023 and the phase-n contract sheet.

pub const CORE_OWNER: &str = "sc-agent";
pub const CORE_SCHEMA_VERSION: &str = "0.1.0";

/// The session database file name: one database per computer, in the user's global sc-agent folder.
pub const SESSION_DB_FILE: &str = "sessions.sqlite3";

pub const SCHEMA_VERSIONS_TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS schema_versions (
  owner          TEXT NOT NULL PRIMARY KEY,
  schema_version TEXT NOT NULL
);";

pub const MESSAGES_TABLE_SQL: &str = "CREATE TABLE messages (
  request_sha256 TEXT NOT NULL PRIMARY KEY,
  request_json   TEXT NOT NULL
);";

pub const RESPONSES_TABLE_SQL: &str = "CREATE TABLE responses (
  insert_seq      INTEGER NOT NULL PRIMARY KEY,
  session_id      TEXT NOT NULL UNIQUE,
  request_sha256  TEXT NOT NULL REFERENCES messages(request_sha256),
  model_requested TEXT NOT NULL,
  model_answered  TEXT,
  provider        TEXT NOT NULL,
  repo            TEXT NOT NULL,
  project         TEXT NOT NULL,
  agent_role      TEXT NOT NULL,
  tool            TEXT NOT NULL,
  tool_version    TEXT NOT NULL,
  usage_json      TEXT,
  result_json     TEXT NOT NULL,
  UNIQUE (session_id, request_sha256)
);";

pub const RUNS_TABLE_SQL: &str = "CREATE TABLE runs (
  run_id TEXT NOT NULL PRIMARY KEY,
  tool   TEXT NOT NULL,
  mode   TEXT NOT NULL
);";

pub const RUN_ENDS_TABLE_SQL: &str = "CREATE TABLE run_ends (
  run_id TEXT NOT NULL PRIMARY KEY REFERENCES runs(run_id)
);";

pub const RUN_ENTRIES_TABLE_SQL: &str = "CREATE TABLE run_entries (
  run_id         TEXT NOT NULL REFERENCES runs(run_id),
  entry_seq      INTEGER NOT NULL,
  request_sha256 TEXT NOT NULL,
  session_id     TEXT NOT NULL,
  cached         INTEGER NOT NULL CHECK (cached IN (0, 1)),
  PRIMARY KEY (run_id, entry_seq),
  FOREIGN KEY (session_id, request_sha256) REFERENCES responses(session_id, request_sha256)
);";

pub const RESPONSES_CACHE_INDEX_SQL: &str = "CREATE INDEX responses_cache_idx ON responses(request_sha256, model_requested, insert_seq DESC);";

pub const RUN_ENTRIES_SESSION_INDEX_SQL: &str =
    "CREATE INDEX run_entries_session_idx ON run_entries(session_id, request_sha256);";

/// Read one owner's version from the shared version catalog.
pub const READ_VERSION_SQL: &str = "SELECT schema_version FROM schema_versions WHERE owner = ?1";
/// Register one owner's version.
pub const WRITE_VERSION_SQL: &str =
    "INSERT INTO schema_versions(owner, schema_version) VALUES(?1, ?2)";
/// Move one owner from `?3` to `?2`; changes no row when the stored version is not `?3`.
pub const UPDATE_VERSION_SQL: &str =
    "UPDATE schema_versions SET schema_version = ?2 WHERE owner = ?1 AND schema_version = ?3";

/// One request per digest.
pub const INSERT_MESSAGE_SQL: &str =
    "INSERT OR IGNORE INTO messages(request_sha256, request_json) VALUES(?1, ?2)";
/// One successful reply.
pub const INSERT_RESPONSE_SQL: &str = "INSERT INTO responses(session_id, request_sha256, model_requested, model_answered, provider, repo, project, agent_role, tool, tool_version, usage_json, result_json) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)";
/// One run start.
pub const INSERT_RUN_SQL: &str = "INSERT INTO runs(run_id, tool, mode) VALUES(?1, ?2, ?3)";
/// One run entry.
pub const INSERT_ENTRY_SQL: &str = "INSERT INTO run_entries(run_id, entry_seq, request_sha256, session_id, cached) VALUES(?1, ?2, ?3, ?4, ?5)";
/// One successful run end.
pub const INSERT_RUN_END_SQL: &str = "INSERT INTO run_ends(run_id) VALUES(?1)";
/// The cached reply with the greatest insert_seq for a request digest, requested model and provider.
pub const LOOKUP_CACHED_SQL: &str = "SELECT CASE WHEN json_valid(result_json) THEN json_object('insert_seq', insert_seq, 'row', json_object('session_id', session_id, 'request_sha256', request_sha256, 'model_requested', model_requested, 'model_answered', model_answered, 'provider', provider, 'repo', repo, 'project', project, 'agent_role', agent_role, 'tool', tool, 'tool_version', tool_version, 'usage_json', usage_json, 'result_json', json(result_json))) END AS record FROM responses WHERE request_sha256 = ?1 AND model_requested = ?2 AND provider = ?3 ORDER BY insert_seq DESC LIMIT 1";

/// The core schema, in creation order: tables first, then indexes.
pub const CORE_CREATE_SQL: [&str; 8] = [
    SCHEMA_VERSIONS_TABLE_SQL,
    MESSAGES_TABLE_SQL,
    RESPONSES_TABLE_SQL,
    RUNS_TABLE_SQL,
    RUN_ENDS_TABLE_SQL,
    RUN_ENTRIES_TABLE_SQL,
    RESPONSES_CACHE_INDEX_SQL,
    RUN_ENTRIES_SESSION_INDEX_SQL,
];

/// Shared, tool-independent judging result storage.
pub const RESULTS_OWNER: &str = "sc-agent-results";
pub const RESULTS_SCHEMA_VERSION: &str = "0.1.0";
pub const RESULT_COLUMNS: [&str; 18] = [
    "item_id",
    "anchor_id",
    "candidate_id",
    "repeat",
    "questions_id",
    "questions_sha256",
    "question_set_version",
    "gate",
    "attempts",
    "path_json",
    "threshold",
    "verdict",
    "min_confidence",
    "leaning",
    "error_json",
    "detail_json",
    "run_id",
    "seq",
];
pub const RESULT_RUNS_TABLE_SQL: &str = "CREATE TABLE result_runs (
  insert_seq INTEGER PRIMARY KEY,
  run_id TEXT NOT NULL UNIQUE,
  repo TEXT NOT NULL,
  project TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('complete', 'failed', 'canceled')),
  summary_json TEXT NOT NULL
) STRICT";
pub const RESULTS_TABLE_SQL: &str = "CREATE TABLE results (
  item_id TEXT NOT NULL, anchor_id TEXT, candidate_id TEXT, repeat INTEGER NOT NULL,
  questions_id TEXT, questions_sha256 TEXT, question_set_version TEXT, gate TEXT,
  attempts INTEGER, path_json TEXT, threshold REAL, verdict TEXT, min_confidence REAL,
  leaning TEXT, error_json TEXT, detail_json TEXT NOT NULL, run_id TEXT NOT NULL,
  seq INTEGER NOT NULL, PRIMARY KEY (run_id, seq)
) STRICT";
pub const RESULT_SESSIONS_TABLE_SQL: &str = "CREATE TABLE result_sessions (
  run_id TEXT NOT NULL, seq INTEGER NOT NULL, ordinal INTEGER NOT NULL,
  session_id TEXT NOT NULL, role TEXT NOT NULL, PRIMARY KEY (run_id, seq, ordinal)
) STRICT";
pub const RESULTS_CREATE_SQL: [&str; 3] = [
    RESULT_RUNS_TABLE_SQL,
    RESULTS_TABLE_SQL,
    RESULT_SESSIONS_TABLE_SQL,
];
pub const INSERT_RESULT_RUN_SQL: &str = "INSERT INTO result_runs (run_id, repo, project, status, summary_json) VALUES (?1, ?2, ?3, ?4, ?5)";
pub const INSERT_RESULT_SQL: &str = "INSERT INTO results (item_id, anchor_id, candidate_id, repeat, questions_id, questions_sha256, question_set_version, gate, attempts, path_json, threshold, verdict, min_confidence, leaning, error_json, detail_json, run_id, seq) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)";
pub const INSERT_RESULT_SESSION_SQL: &str = "INSERT INTO result_sessions (run_id, seq, ordinal, session_id, role) VALUES (?1, ?2, ?3, ?4, ?5)";
