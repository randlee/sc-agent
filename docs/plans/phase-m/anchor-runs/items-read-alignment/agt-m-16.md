m-16: sqlite

Build the layer-3 sc-agent-sqlite executor; existing production callers remain unchanged.

## Deliverables
1. Open file databases with WAL/foreign keys and cancellable bounded lock handling (ADR-SAG-0023, REQ-SAG-0010).
2. Execute/query bound scalar values, commit atomic batches, and atomically register an owner's supplied schema/version SQL; keep rusqlite private and return typed errors (ADR-SAG-0023, ANC-002/026/032, REQ-SAG-0002).
3. Prove the boundary with deterministic temporary-database tests and a tokio-free default dependency graph (ANC-017).

## Does Not Close
m-20 supplies core table/version-catalog SQL. m-24 owns production registration/session writes and supplies Instant::now plus m-21's Cancel-aware check/wait; m-11 owns tool result callers. This executor has no database-location policy, old-schema reader, upgrade logic, or dependency on Cancel/m-21.

Layer-3 sc-agent-sqlite is the lowest shared executor; it consumes only m-14 Error. Db owns one private rusqlite Connection, is Send and not Sync, and operations serialize through &mut self. No reverse legacy dependency, core table literal or public rusqlite type. Statement groups SQL with its bound values; Context groups cancellation, deadline, interval, time and wait controls shared by every Db method; RegisterSchema groups owner, version and registration SQL. Methods take these groups rather than repeating their fields as separate parameters.

Public signature contract (Value is serde_json::Value):
```rust
Statement { sql: String, params: Vec<Value> }
Context<'a> { cancelled: &'a dyn Fn() -> bool, deadline: Instant,
    interval: Duration, now: &'a dyn Fn() -> Instant,
    wait: &'a dyn Fn(Duration) -> Result<(), Error> }
RegisterSchema<'a> { owner: &'a str, version: &'a str,
    bootstrap: &'a [Statement], read_version_sql: &'a str,
    create: &'a [Statement], write_version_sql: &'a str }
Db::open(path: &Path, ctx: &Context<'_>) -> Result<Db, Error>
Db::execute(&mut self, stmt: &Statement, ctx: &Context<'_>) -> Result<usize, Error>
Db::query(&mut self, stmt: &Statement, ctx: &Context<'_>) -> Result<Vec<Vec<Value>>, Error>
Db::execute_batch(&mut self, stmts: &[Statement], ctx: &Context<'_>) -> Result<(), Error>
Db::register_schema(&mut self, spec: &RegisterSchema<'_>, ctx: &Context<'_>) -> Result<(), Error>
```
Each operation, including open, takes its contention-wait controls from the caller through Context: ctx.deadline, ctx.interval, ctx.now and ctx.wait. ADR-SAG-0023 separately fixes the maximum database lock wait at five seconds, so the effective deadline is min(ctx.deadline, start + SQLITE_LOCK_WAIT_LIMIT), with that sole safety-ceiling constant in this crate. The caller can shorten the wait with its supplied deadline and interval; no provider busy/quota, host or status-code policy is embedded here. The injected wait receives only the remaining budget, bounded by ctx.interval; check cancellation and expiry before another attempt. No sleep function or Clock trait. Immediately after connection creation set the built-in busy timeout to zero, before any SQL/PRAGMA. Apply/read back foreign_keys=ON and journal_mode=WAL; contended open/PRAGMAs and every busy result use the same controlled wait, never rusqlite's default timed wait.

Batch and registration share one private BEGIN IMMEDIATE transaction helper and one operation deadline for begin/statements/commit. Check cancel before commit. A retryable lock result after begin requires a successful rollback before waiting and restarting the whole transaction; never replay a partial transaction, failed rollback or unknown commit outcome. Failure, cancel or expiry leaves no partial rows.

Registration receives every SQL literal from the caller, including version-catalog bootstrap (core/catalog SQL in m-20; tool DDL in its tool). Bind spec.owner to read_version_sql ?1 and spec.owner/spec.version to write_version_sql ?1/?2. Under BEGIN IMMEDIATE, bootstrap then require zero rows or one TEXT version. Match: commit without owner DDL/version rewrite. Mismatch or invalid version result: rollback/refuse before owner use. Absent: execute create and insert that same owner/version atomically. Callers register before using owner tables. No compatibility reader or migration.

Map null/bool/signed integer/finite real/string to SQLite scalars; reject arrays/objects/out-of-range parameters and blob/nonfinite results. Bool writes INTEGER; INTEGER queries return JSON numbers. Preserve complete SQLite failure text. Use unchanged error(): cancellation decision.cancelled -> cancelled / 'Fix the named input or provider response.'; expiry log.sqlite_lock, open log.sqlite_open, SQL log.sqlite, rejected values log.sqlite_value, version/cardinality failure log.sqlite_schema -> log / the same action. A lock failure carries its last SQLite detail and expiry context. Until m-21 supplies a lock-specific action, these database failures remain log-category and do not advise retry (Q3-03 fix-smaller).

m-16 and m-17 independently follow m-14. m-19 owns the shared workspace Cargo.toml/Cargo.lock, boundaries and publish closure.

Before the guard run, the execution stack must contain the approved per-crate reporting/rusqlite-allowance changes, preserving m-0's package/trait/data-only checks. This bead edits no gates. Per-crate limit:166, source docs/plans/phase-m/anchor-tuning/per-crate-size-table.txt.

Own crates/sc-agent-sqlite/Cargo.toml for this crate’s dependencies. SQLite uses rusqlite =0.43.0 with bundled, serde_json and sc-agent-types only. Reuse existing manifest versions/features and locked resolutions. m-19 made the first registration of the six core crate manifests (third-party deps, publish metadata) at 9245ac11; from then on each crate's sprint owns its own Cargo.toml.

Remove the unused sc-agent-sqlite -> sc-agent-schema Cargo edge and its reciprocal boundary grants in this sprint. The generic executor imports no schema DTOs. m-24 adds a schema edge only when its adapter imports the typed rows. Update this boundary and the reciprocal schema manifest; m-19 initial registration is already landed and is not rewritten.

The owned SQLite boundary comment/name uses tier3, core services. The generic executor contract here remains the initial registration/current-version refusal interface; m-24 owns later tool upgrade adaptation without changing this dispatch contract.

boundary:sc-agent-sqlite — Real temporary file databases verify WAL/FK readback, scalar round trips/rejections, and a batch inserting a row then violating a foreign key leaves neither row. Controlled now/wait/cancel callbacks drive a second connection's held lock during open, controlled release/retry, expiry and cancellation without elapsed-time assertions. Verify cancellation/expiry roll back all batch/registration changes, one shared deadline across retries, existing-version match skips DDL, mismatch refuses before owner DDL, and failed new-owner DDL leaves no owner/version row. Assert the named error IDs/categories/actions and original SQLite message. No timing race, sleep, provider or fake production proof.

Run crate tests, cargo fmt/clippy, workspace build and boundary/architecture guards. `cargo tree -p sc-agent-sqlite -e normal,build` with default features lists no tokio. No production cutover is claimed. At sprint end, report the per-crate count and overage; list unresolved overage at wave/phase close. It never blocks this sprint.



Metadata:
{
  "adrs": [
    "ADR-SAG-0004",
    "ADR-SAG-0023"
  ],
  "branch": "sprint/m-16-sqlite",
  "closure_type": "boundary",
  "difficulty": "hard",
  "layer": 6,
  "model_class": "",
  "owned_paths": [
    "crates/sc-agent-sqlite/",
    "boundaries/sc-agent-sqlite/sc-agent-sqlite.toml",
    "boundaries/sc-agent-schema/sc-agent-schema.toml"
  ],
  "phase": "m",
  "pr_target": "sprint/m-14-types",
  "relation": "must_follow",
  "release_train": "",
  "requirements": [
    "REQ-SAG-0002",
    "REQ-SAG-0010"
  ],
  "sprint": "m-16",
  "stack": "phase-m",
  "target_boundary": "sc-agent-sqlite",
  "worktree": "../sc-agent-worktrees/sprint/m-16-sqlite"
}