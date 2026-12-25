# Anchors - phase-o

Constraints captured during planning. Each anchor is a testable statement written by the orchestrator and approved by the user; the user's verbatim words are kept beneath it as provenance. Every anchor is judged at the planning gate and again at the development gate. Edit `anchors.json`, not this file; this file is rendered.

Intent: `docs/plans/phase-o/intent.md`

| ID | Status | Summary | Stated |
| --- | --- | --- | --- |
| ANC-001 | locked | CLI result schema per match | 2026-12-23 |
| ANC-002 | locked | Language comes from the file extension | 2026-12-23 |
| ANC-003 | locked | CLI runs any tree-sitter query | 2026-12-23 |
| ANC-004 | locked | Python query() output unchanged | 2026-12-23 |
| ANC-005 | locked | queries() describes each built-in | 2026-12-23 |
| ANC-006 | locked | Directory search skips gitignored files | 2026-12-23 |
| ANC-007 | locked | C grammar added | 2026-12-23 |
| ANC-008 | retired | C# left for a later phase | 2026-12-23 |
| ANC-009 | locked | Crate size limits 300 and 180 | 2026-12-23 |
| ANC-010 | locked | Hot-fix: one PR into develop | 2026-12-23 |
| ANC-011 | locked | Built-ins return whole definitions | 2026-12-24 |
| ANC-012 | locked | C# grammar added | 2026-12-24 |
| ANC-013 | locked | Go grammar added | 2026-12-24 |
| ANC-014 | locked | sc-config upgraded to 0.5.2 | 2026-12-24 |

## ANC-001

Anchor: `sitr query` must print one record per match with the fields `path`, `lines` as [start, end], `text` as a list of strings, and `captures`.

> I would expect that a query would return a struct[]/tuple[] w/ file path (either absolute or relative to base), line # span [start,end] or [start,length], and string[] of text/content.

Said by Rand Lee, Rand asked for this shape as a recommendation, then confirmed the final schema (decision 3). Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: CLI result schema per match

Scope: changes the output of the sitr query command

Deterministic check to pair with the development gate: CLI test asserts the exact JSON of one match

## ANC-002

Anchor: `sitr query` must infer the language of each file from its extension, with `--language` as an optional filter.

> What does —language signify?  Is *.rs or *.py or *.cs not signify language already?

Said by Rand Lee, Rand questioned the flag, then confirmed decision 6. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: Language comes from the file extension

Scope: adds or changes sitr query arguments or language lookup

Deterministic check to pair with the development gate: CLI test runs a query on .rs, .py and .c files without --language

## ANC-003

Anchor: The `sitr query` command must accept any tree-sitter query whose matches have a capture, as text through `--query` or from a file through `--query-file`.

> Confirm

Said by Rand Lee, Rand replied 'Confirm' to the numbered list of eight decisions; this is decision 1 (amend REQ-SAG-0303). Rand approved locking it with 'Yes' on 2026-12-23. The limit to queries whose matches have a capture was put to Rand as a decision; Rand answered 'ok, finalize the plan' on 2026-12-24., 2026-12-23. Status: locked. Version 2.

Summary: CLI runs any tree-sitter query

Scope: adds or changes sitr query arguments, or edits REQ-SAG-0303

Deterministic check to pair with the development gate: CLI tests run a query that is not built in, through each option

## ANC-004

Anchor: The output of the Python function `query()` in the `sitr` package must not change in this phase.

> Confirm

Said by Rand Lee, Rand replied 'Confirm' to the numbered list of eight decisions; this is decision 4. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: Python query() output unchanged

Scope: touches crates/sitr/src/python.rs or sc_treesitter::query

Deterministic check to pair with the development gate: existing query() tests pass with their assertions unedited

## ANC-005

Anchor: The Python function `queries()` must return the name, description and query text of each built-in query.

> Confirm

Said by Rand Lee, Rand replied 'Confirm' to the numbered list of eight decisions; this is decision 5. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: queries() describes each built-in

Scope: changes queries() in sc-treesitter or its Python binding

Deterministic check to pair with the development gate: wheel test asserts the three fields on every entry

## ANC-006

Anchor: `sitr query` must search a directory argument recursively and skip the files that `.gitignore` excludes, using the `ignore` crate.

> Confirm

Said by Rand Lee, Rand replied 'Confirm' to the numbered list of eight decisions; this is decision 7. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: Directory search skips gitignored files

Scope: adds directory search or the ignore dependency to crates/sitr

Deterministic check to pair with the development gate: test with an ignored file in a temporary git directory

## ANC-007

Anchor: `sc-treesitter` must support C through the `tree-sitter-c` grammar for the extensions `.c` and `.h`.

> Confirm

Said by Rand Lee, Rand replied 'Confirm' to the numbered list of eight decisions; this is decision 8; Rand had asked "What is different w/ c?" Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: C grammar added

Scope: adds a grammar or language to crates/sc-treesitter

Deterministic check to pair with the development gate: test queries a C source file

## ANC-008

Anchor: The phase must not add a C# grammar to any crate.

> Confirm

Said by Rand Lee, Rand replied 'Confirm' to the numbered list of eight decisions; this is decision 8. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: retired. Version 2.

Summary: C# left for a later phase

Scope: adds a grammar or language to crates/sc-treesitter

Deterministic check to pair with the development gate: grep: no tree-sitter-c-sharp in any Cargo.toml

## ANC-009

Anchor: The `sc-lint.toml` size limits are 300 for `sitr` and 180 for `sc-treesitter`, with `crates/sc-treesitter/src/constants.rs` excluded from the count.

> There should be a 10%-20% margin

Said by Rand Lee, Rand pointed to the planning margin rule, then confirmed decision 2 with these numbers. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: Crate size limits 300 and 180

Scope: edits sc-lint.toml

Deterministic check to pair with the development gate: read the limits and exclusion in sc-lint.toml; the size gate passes

## ANC-010

Anchor: The phase must land as one pull request from its phase branch into `develop`, with no integrate branch.

> it can be a hotfix if the changes are straitforward

Said by Rand Lee, Phase request; the changes were then judged straightforward. Rand approved locking it with 'Yes' on 2026-12-23., 2026-12-23. Status: locked. Version 1.

Summary: Hot-fix: one PR into develop

Scope: sets the branch or PR base of a bead

Deterministic check to pair with the development gate: the phase has one code PR and its base is develop

## ANC-011

Anchor: The built-in queries for Rust and C# structs and enums and for Python classes must return the whole definition, including its attributes or decorators.

> i.e. query should be able to extract a struct, enum are the main things we want so the rust/python code can be displayed on a html page for users to approve/lock down.

Said by Rand Lee, Said about the trus app, which shows definitions to approvers. Rand approved the plan that holds it with 'ok, finalize the plan' on 2026-12-24., 2026-12-24. Status: locked. Version 2.

Summary: Built-ins return whole definitions

Scope: adds or changes a built-in query for structs, enums or classes

Deterministic check to pair with the development gate: test compares the text of a definition with attributes, for each language

## ANC-012

Anchor: `sc-treesitter` must support C# through the `tree-sitter-c-sharp` grammar for the extension `.cs`.

> we should add c# (and go if it doesn't take too much effort)

Said by Rand Lee, Said while reviewing the phase-o overview; replaces ANC-008. Rand approved the plan that holds it with 'ok, finalize the plan' on 2026-12-24., 2026-12-24. Status: locked. Version 2.

Summary: C# grammar added

Scope: adds a grammar or language to crates/sc-treesitter

Deterministic check to pair with the development gate: test queries a C# source file

## ANC-013

Anchor: `sc-treesitter` must support Go through the `tree-sitter-go` grammar for the extension `.go`.

> we should add c# (and go if it doesn't take too much effort)

Said by Rand Lee, Said with the C# request; measured effort is one table row and one dependency. Rand approved the plan that holds it with 'ok, finalize the plan' on 2026-12-24., 2026-12-24. Status: locked. Version 2.

Summary: Go grammar added

Scope: adds a grammar or language to crates/sc-treesitter

Deterministic check to pair with the development gate: test queries a Go source file

## ANC-014

Anchor: `sc-agent-config` must depend on `sc-config` version 0.5.2 from crates.io, with no git dependency on `sc-runtime`.

> can you add upgrade of sc-config to the phase we are planning?

Said by Rand Lee, Said to ai-lead, who had reported that sc-agent-config pins sc-config to git tag sc-config-v0.4.0-rc.2 while the latest release is 0.7.2; ai-lead relayed the exact words. Rand approved this wording on 2026-12-24: 'anchor wording is approved'. On 2026-12-25 Rand answered 'yes' to changing the version to 0.5.2, because 0.6.0 and later change JSON key order, which the reply cache depends on., 2026-12-24. Status: locked. Version 3.

Summary: sc-config upgraded to 0.5.2

Scope: changes the sc-config dependency in crates/sc-agent-config/Cargo.toml

Deterministic check to pair with the development gate: read the sc-config source and version in Cargo.lock; grep finds no sc-runtime git URL in any Cargo.toml
