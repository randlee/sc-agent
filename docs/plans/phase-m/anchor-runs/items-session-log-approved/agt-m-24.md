m-24: sc-agent-log behavior

Migrate live repository session writes and shared logger setup through the SessionLog port and SQLite driven adapter.

## Deliverables
1. Implement the owned behavior and its real deterministic tests.
2. Preserve the future integration criteria and remove the replaced implementation.

Future scope requiring its own plan review; no dispatch or implementation completion is claimed.

sc-agent-log owns shared general logger/setup. sc-agent-sqlite owns the driven adapter implementing sc-agent-types::SessionLog. Consume the approved ADR-SAG-0023 schema/typed rows from m-20, generic executor from m-16 and the actual production canonical request/selected-provider/reply handoff from m-25.

Keep one caller-owned sc-observability Logger instance: flush after each call and exit, never shut down a borrowed logger (ADR-SAG-0021). Resolve the existing root/identity once with m-22. Preserve the original provider error if reporting fails. Do not create a second logging bridge or configurable session sink.

Replace legacy SESSION_APPEND and sessions.jsonl with repository SQLite writes through the injected SessionLog port, implemented using Db and schema-owned SQL. Write runs(run_id,tool,mode) once at Rust Run creation, with ULID minted in Rust. No separate run_starts/run_ends or durable end marker. A successful call atomically writes the canonical message, successful response and ordered run entry. Persist selected provider, reported model_answered/usage when present, and the original query identity/tool version. A cache hit writes only a run entry to the existing answer, preserving its original identity; current run tool/mode identify the new use. Submission order, including batch input order, determines entry_seq, not reply-completion order. Failed calls create no answer/entry and go to the general log.

Match the cache only by request SHA and requested model, choosing the greatest insert_seq as specified in the ADR. Tool result tables remain tool-owned/versioned and relate to run_id; no definitions enter the wheel. Use only the current owner version, refuse mismatches before using tables, no upgrade/fallback reader, and remove tests for deleted compatibility readers. Stored decision/LLM request+reply support the later m-10 resume path without a parent_session_id column. Live wiring and controlled real-DB tests are part of this bead, not a claim based on an unused executor.

Preserve setup/setup_from_options with one LogContext containing the borrowed logger, cancellation and Arc<dyn SessionLog>, and the deliberate RepositoryLocation/log_root/default_logger contracts. Use controlled discovery inputs. Refuse missing/invalid complete query identity and non-slug project/agent role before sending or writing any row. Keep the exact injected logger settings/instance and explicit ownership. If recording or flush fails after a successful call, retain the successful result with typed log failure context and its session ID; if reporting an existing provider failure also fails, the original provider error remains. Default/nonempty log-root override and empty fallback retain their existing behavior.

Implement the four approved SessionLog operations in sc-agent-sqlite, using the generic executor from m-16, rows/SQL from m-20 and contracts from m-21. Expose a factory returning Arc<dyn SessionLog>; keep concrete SQLite state private. decidr::main and native PyRun::new are the composition roots: resolve the existing repository location, construct the SQLite adapter and inject it into core Run/LogContext. Neither core Run nor sc-agent-log constructs or imports a concrete SQLite adapter or calls configuration for it. The official CLI/Python API exposes no session sink override. The public Rust port remains open for composition and controlled tests; this is the approved departure from the previous absolute sink-replacement prohibition. Add schema/types and root-to-SQLite Cargo/boundary edges only where these imports exist, keeping service peers independent. No SQL table, database path or anchor changes.

boundary:sc-agent-log — Real temporary DB composition verifies a durable empty run, ordered repeated and cached uses, message deduplication, atomic rollback, original vs current tool identity, restored provider/model_answered/usage, exact cache key, version refusal and success-only rows. Controlled error/logger tests preserve original failures and borrowed flush/no-shutdown. No thread scheduling or elapsed clock decides test results. Public CLI/wheel and consumer acceptance remains with m-6/m-10/m-11; this behavior bead still requires its own plan review. Controlled tests prove invalid identity refuses before send/row, exact borrowed logger instance/settings, flush after call/exit without shutdown, default/nonempty root and empty fallback, and preservation of the successful value or original provider error when recording/flush fails.

Future behavior plan, not in the move-only dispatch index. No group poured or QA pass claimed.

Metadata:
{
  "adrs": [
    "ADR-SAG-0002",
    "ADR-SAG-0004",
    "ADR-SAG-0019",
    "ADR-SAG-0021",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-24-log-behavior",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 24,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-log/",
    "crates/sc-agent/src/lib.rs",
    "crates/sc-agent/tests/records.rs",
    "crates/sc-agent/tests/support/mod.rs",
    "crates/decidr/src/main.rs",
    "crates/sitr/src/main.rs",
    "crates/sc-agent-py/src/lib.rs",
    "crates/sc-agent-sqlite/",
    "crates/decidr/Cargo.toml",
    "crates/sc-agent-py/Cargo.toml",
    "boundaries/sc-agent-sqlite/sc-agent-sqlite.toml",
    "boundaries/sc-agent-schema/sc-agent-schema.toml",
    "boundaries/sc-agent-log/sc-agent-log.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-20-schema-behavior",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0003",
    "REQ-SAG-0004",
    "REQ-SAG-0005",
    "REQ-SAG-0008",
    "REQ-SAG-0009",
    "REQ-SAG-0010",
    "REQ-SAG-0011",
    "REQ-SAG-0021"
  ],
  "sprint": "m-24",
  "stack": "phase-m",
  "target_boundary": "sc-agent-log",
  "worktree": "../sc-agent-worktrees/sprint/m-24-log-behavior"
}