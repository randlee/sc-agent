m-24: sc-agent-log behavior

Migrate live repository session writes and shared logger setup through the SessionLog port and SQLite driven adapter.

## Deliverables
1. Implement the owned behavior and its real deterministic tests.
2. Preserve the future integration criteria and remove the replaced implementation.

Future scope requiring its own plan review; no dispatch or implementation completion is claimed.

sc-agent-log owns shared general logger/setup. sc-agent-sqlite owns the driven adapter implementing sc-agent-types::SessionLog. Consume the approved ADR-SAG-0023 schema/typed rows from m-20, generic executor from m-16 and the actual production canonical request/selected-provider/reply handoff from m-25.

Keep one caller-owned sc-observability Logger instance: flush after each call and exit, never shut down a borrowed logger (ADR-SAG-0021). Resolve the existing root/identity once with m-22. Preserve the original provider error if reporting fails. Do not create a second logging bridge or configurable session sink.

Replace legacy SESSION_APPEND and sessions.jsonl with repository SQLite writes through the injected SessionLog port, implemented using Db and schema-owned SQL. Write runs(run_id,tool,mode) once at Rust Run creation, with ULID minted in Rust. No separate run_starts: runs is the start record; insert run_ends(run_id) only on successful finalization after the last entry commits. Absence means incomplete. A successful call atomically writes the canonical message, successful response and ordered run entry. Persist selected provider, reported model_answered/usage when present, and the original query identity/tool version. A cache hit writes only a run entry to the existing answer, preserving its original identity; current run tool/mode identify the new use. Submission order, including batch input order, determines entry_seq, not reply-completion order. Failed calls create no answer/entry and go to the general log.

Match the cache only by request SHA and requested model, choosing the greatest insert_seq as specified in the ADR. Tool result tables remain tool-owned/versioned and relate to run_id; no definitions enter the wheel. Readers use only the current owner version and refuse mismatches before reading tables; they never upgrade or fall back. Tool writer registration may first convert a store through supplied forward steps. Remove tests for deleted compatibility readers. Stored decision/LLM request+reply support the later m-10 resume path without a parent_session_id column. Live wiring and controlled real-DB tests are part of this bead, not a claim based on an unused executor.

Preserve setup/setup_from_options with one LogContext containing the borrowed logger, cancellation and Arc<dyn SessionLog>, and the deliberate RepositoryLocation/log_root/default_logger contracts. Use controlled discovery inputs. Refuse missing/invalid complete query identity and non-slug project/agent role before sending or writing any row. Keep the exact injected logger settings/instance and explicit ownership. If recording or flush fails after a successful call, retain the successful result with typed log failure context and its session ID; if reporting an existing provider failure also fails, the original provider error remains. Default/nonempty log-root override and empty fallback retain their existing behavior.

Implement the five approved SessionLog operations in sc-agent-sqlite, using the generic executor from m-16, rows/SQL from m-20 and contracts from m-21. Expose a factory returning Arc<dyn SessionLog>; keep concrete SQLite state private. decidr::main and native PyRun::new are the composition roots: resolve the existing repository location, construct the SQLite adapter and inject it into core Run/LogContext. Neither core Run nor sc-agent-log constructs or imports a concrete SQLite adapter or calls configuration for it. The official CLI/Python API exposes no session sink override. The public Rust port remains open for composition and controlled tests; this is the approved departure from the previous absolute sink-replacement prohibition. Add schema/types and root-to-SQLite Cargo/boundary edges only where these imports exist, keeping service peers independent. The only schema additions are the approved run_ends row and reverse-lookup index; the database path and anchors are unchanged.

Own the deferred repository() correction from m-17: preserve Git spawn failures and stderr through the existing typed error contract (REQ-SAG-0002). Review the existing local-identity fallback against that contract in this behavior bead; do not silently discard the lower error. The unchanged m-17 relocation does not certify this behavior.

Storage and general-log implementations are tier 3 peers. Implement SessionLogReader in sc-agent-sqlite beside the writer, never in sc-agent-log. decidr::main and native PyRun::new construct separate writer and reader objects and inject the ports; core Run/sc-llm/log have no concrete SQLite adapter. Resolve configuration in sc-agent-config and repository/general-log values in sc-agent-log independently at those roots; pass resolved values to log setup, never config objects or calls across service peers.

The reader opens SQLite read-only and installs the SQLite authorizer to deny writes, attachment and write-capable connection commands. It validates the pinned core/joined-tool versions before a query and never registers or upgrades schemas. Use SQLite's own statement/authorization facilities, no SQL parser. Enable only the required rusqlite authorization feature in this crate's manifest. Typed binding decoders use schema-owned fixed projections; caller read SQL is data, not a second shipped core-statement implementation.

Choose operation-local connections for writer and reader operations. About 100 entries/run is typical and 1,000 is huge; 10,000 is not a design case. A stateless adapter owning path/controls satisfies the shared port without a shared connection mutex. Connection/setup cost is unmeasured; this choice is for simpler correct ownership. The existing bounded/cancellable context governs open, version checks and work under one operation deadline. The connection strategy belongs only in this bead, not the ADR/port.

Add tool-owned forward registration on the existing private SQLite transaction/version machinery, reusing it rather than duplicating registration or contention loops. The currently dispatchable m-16 public executor contract stays unchanged. m-24's behavior review owns any needed adapter entrypoint/DTO extension consumed by m-6. Tools supply an ordered contiguous chain of from_version/to_version/statements; validate the complete needed path before mutation. Each step's DDL and version update commit atomically after checking its from-version under the write transaction. A missing path refuses with the existing version-mismatch error without changes. A new store installs current DDL/version directly. Before 1.0 there is no automatic drop/recreate fallback, compatibility reader or core upgrade chain. Only tool-owned Python data supplies steps; schema owns catalog SQL and contains no upgrade implementation.

Successful command finalization writes RunEndRow(run_id) after model entries and associated tool-result writes commit; cleanup alone is not completion. Entry/model errors remain in the general log and preserve their existing typed outcome. Public roots and consumer wrappers must select successful versus aborted finalization explicitly so a typed error return cannot be mistaken for successful completion.

boundary:sc-agent-log — Real temporary DB composition verifies a durable empty run, ordered repeated and cached uses, message deduplication, atomic rollback, original vs current tool identity, restored provider/model_answered/usage, exact cache key, version refusal and success-only rows. Controlled error/logger tests preserve original failures and borrowed flush/no-shutdown. No thread scheduling or elapsed clock decides test results. Public CLI/wheel and consumer acceptance remains with m-6/m-10/m-11; this behavior bead still requires its own plan review. Controlled tests prove invalid identity refuses before send/row, exact borrowed logger instance/settings, flush after call/exit without shutdown, default/nonempty root and empty fallback, and preservation of the successful value or original provider error when recording/flush fails. Controlled real-DB cases verify successful/empty-run end, missing end on aborted finalization, separate read-only objects with write/ATTACH refusal, version-pinned joins and reverse lookup. Tool upgrade tests cover new-store direct registration, one/two forward steps, missing-path refusal without mutation, rollback with unchanged version per failed step and cancellation. Core version mismatch still refuses with no upgrade.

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
    "boundaries/sc-agent-log/sc-agent-log.toml",
    "Cargo.lock",
    "crates/sc-agent-sqlite/Cargo.toml"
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
    "REQ-SAG-0010",
    "REQ-SAG-0011",
    "REQ-SAG-0021"
  ],
  "sprint": "m-24",
  "stack": "phase-m",
  "target_boundary": "sc-agent-log",
  "vertical_rationale": "The SQLite implementation of both ports, tool-registration extension and their composition roots close the one session-storage feature; shared row/port contracts stay below them.",
  "worktree": "../sc-agent-worktrees/sprint/m-24-log-behavior"
}