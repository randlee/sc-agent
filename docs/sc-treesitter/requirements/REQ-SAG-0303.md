# Requirement: PyO3 and CLI query surfaces

**Status:** Approved  
**Version:** 0.3.0  
**Created:** 2026-11-09  
**Last Updated:** 2026-12-23  
**Owner:** Rand Lee  

---

## REQ-SAG-0303: PyO3 and CLI query surfaces

**Status:** Approved  

### Requirement Statement

Definitions: CLI means command-line interface. A loaded grammar is a tree-sitter grammar loaded by `sc-treesitter`. The sitr Python API `sc_agent.sitr` exposes the Python query interface to `sc-treesitter`.

**MUST statements:**

- The sitr Python API `sc_agent.sitr` MUST accept any tree-sitter query for any loaded tree-sitter grammar.
- The `sitr` CLI MUST provide the `languages` subcommand.
- The `sitr` CLI MUST provide the `queries` subcommand.
- The `sitr` CLI MUST provide a `--version` flag.

### Rationale

Python callers and CLI users both need full query access. REQ-SAG-0304 covers what the CLI `query` subcommand accepts and prints.

Owner ruling (2026-12-23), Rand Lee: the CLI accepts any tree-sitter query. This removes the earlier sentence that let the CLI expose a subset.

Owner ruling (2026-11-21), Rand Lee: every CLI has `--version`.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Success Criteria

**Acceptance Criteria:**

- [ ] A query written by the caller runs through the PyO3 bindings and returns its matches.
- [ ] `languages` lists the loaded grammars and `queries` lists the predefined queries.
- [ ] `sitr --version` prints the version.

### Dependencies

**Related:**

- REQ-SAG-0304
