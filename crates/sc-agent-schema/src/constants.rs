//! Literal schema text. Source: ADR-SAG-0023 and the phase-n contract sheet.

pub const CORE_OWNER: &str = "sc-agent";
pub const CORE_SCHEMA_VERSION: &str = "0.1.0";

/// The session database path relative to the repository root.
pub const SESSION_DB_PATH: &str = ".sc/sc-agent/sessions.sqlite3";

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

pub const SESSION_BY_ID_SQL: &str = "SELECT r.insert_seq, r.session_id, r.request_sha256, r.model_requested, r.model_answered, r.provider, r.repo, r.project,
       r.agent_role, r.tool, r.tool_version, r.usage_json, r.result_json, m.request_json
FROM responses AS r JOIN messages AS m ON m.request_sha256 = r.request_sha256
WHERE r.session_id = ?1;";

pub const RUN_BY_ID_SQL: &str = "SELECT u.run_id, u.tool AS run_tool, u.mode, EXISTS(SELECT 1 FROM run_ends AS x WHERE x.run_id = u.run_id) AS ended,
       e.entry_seq, e.cached,
       r.insert_seq, r.session_id, r.request_sha256, r.model_requested, r.model_answered, r.provider, r.repo, r.project,
       r.agent_role, r.tool AS response_tool, r.tool_version, r.usage_json, r.result_json, m.request_json
FROM runs AS u
LEFT JOIN run_entries AS e ON e.run_id = u.run_id
LEFT JOIN responses AS r ON r.session_id = e.session_id AND r.request_sha256 = e.request_sha256
LEFT JOIN messages AS m ON m.request_sha256 = e.request_sha256
WHERE u.run_id = ?1
ORDER BY e.entry_seq;";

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
/// The cached reply with the greatest insert_seq for a request digest and requested model.
pub const LOOKUP_CACHED_SQL: &str = "SELECT insert_seq, session_id, request_sha256, model_requested, model_answered, provider, repo, project, agent_role, tool, tool_version, usage_json, result_json FROM responses WHERE request_sha256 = ?1 AND model_requested = ?2 ORDER BY insert_seq DESC LIMIT 1";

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
