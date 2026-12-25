# agt-m-1-sc-agent-sqlite: sc-agent-sqlite layer-1 work

Implement the real SQLite backend in its one boundary against m-1's frozen row/SQL/Db contracts.

## Deliverables
1. M8-1 Transactional session/run/cache operations and generic execute/query on the single repository database.
2. M8-2 Owner-specific ordered schema upgrades and current-schema-only reads, with typed errors.
3. M8-3 Real SQLite tests for rollback, cache identity, append-only rows and independent tool schema versions.

## This Sprint Does Not Close
Production session writer replacement, public cache/recording/Database/resume and CLI/wheel behavior close in m-6; actual consumer result storage closes in m-11.

## Design

### SQLite public contract

```rust
impl Db {
    pub fn open(path: &Path, schemas: &[Schema<'_>]) -> Result<Db,Error>;
    pub fn start_run(&self, row: &RunStartRow) -> Result<(),Error>;
    pub fn finish_run(&self, row: &RunEndRow) -> Result<(),Error>;
    pub fn insert_session(&self, message: &MessageRow, response: &ResponseRow,
        questions: &[QuestionRow], link: &RunResponseRow) -> Result<(),Error>;
    pub fn link_cached(&self, row: &RunResponseRow) -> Result<(),Error>;
    pub fn cached(&self, digest: &RequestDigest, model: &str) -> Result<Option<ResponseRow>,Error>;
    pub fn response(&self, session: &SessionId) -> Result<Option<(MessageRow,ResponseRow)>,Error>;
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<usize,Error>;
    pub fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Vec<Value>>,Error>;
}
```

Db and history reads accept only the current record schema they write; before SQLite schema 1.0 there is no reader for an older schema version.

Implement m-1 Db/row/SQL contracts in sc-agent-sqlite only. Consume the already committed schema SQL and registry/dependency setup; do not redefine rows, SQL or signatures. rusqlite and allowed boundary dependencies were registered by m-1.

These are the core row shapes; every digest/session/run field uses its matching newtype. IDs are minted once in Rust at context/call creation, not by Python. A response, its request/questions and run link commit in one transaction; failures roll back all of them and retain the original provider error plus storage failure context. Run start/end are separate append events, including runs with no responses. UPDATE/DELETE fail for append-only core event/data tables; schema-version updates remain migration work.

Cache key is request digest plus requested model only, never run ID. Return the latest successful inserted matching response whose answered model matches requested model; failed/mismatched rows are not hits. A hit writes only a cached run link. Every received outcome is recorded, including errors; tools do not duplicate query/reply content in their result rows.

Each schema owner has its own version. Db applies that owner's ordered SQL upgrades transactionally and then reads only the current schema it writes; no legacy JSONL/backward reader. Missing response and unsupported schema return typed errors without network activity. Parent links support immutable decision history and a new LLM continuation; m-10 implements history orchestration, m-6 supplies Db composition. Generic execute/query and independently versioned tool Schema registration are real backend operations here; the thin Database binding closes in m-6, consumer result migration in m-11. No schema, logger, runner, binding, root manifest/lock or gate file is owned here. All backend session insertion goes through sc-agent-sqlite Db into the supplied repository SQLite database; this backend never writes sessions.jsonl.

All changes land in sc-agent-sqlite, architectural layer 1: both callers and the logging/tools layer use this one storage backend, so database effects live at their lowest shared legal layer.

insert_session stores each request once in messages keyed by sha256; each model reply is a responses row referencing that request digest.

### Governing records (Raptor-served)

### ADR-SAG-0002: Session logs load into SQLite

The owner builds tools that read session logs to tune consumer code, analysing 10,000 to 20,000 or more decisions at a time. One task produced 40,000 sessions, each a single Jev query with its own ULID and question digest.

Session logs load into a local SQLite database.

## Acceptance

## Acceptance Criteria
boundary:sc-agent-sqlite — real isolated SQLite tests with controlled IDs/inputs prove one request/two replies, digest+model cache identity, latest successful actual-model match, errors/mismatches excluded, hit links only, start/end events, rollback, foreign keys, append-only UPDATE/DELETE rejection and independent owner upgrades. Missing/current-version errors remain typed. Target crate tests/lints, workspace build and boundary validation pass without edits outside the crate.

## Validation
- cargo test --workspace --all-features
- cargo fmt --check --all
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- sc-lint lint sc-boundary --config sc-lint.toml
- python3 scripts/gate/rewrite.py while retained


## Notes

Dilution-test candidate for the sc-agent-sqlite work currently carried by m-1; not a new bead or a claim of implementation completion. The same layer-1 contract has no ownership of other crates.
