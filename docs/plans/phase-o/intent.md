# Intent - phase-o

Phase o closes the gaps in `sitr` reported in issues #738 and #739, so an agent can use the command line to find code by structure without writing Python or opening whole files.

- Any query: the CLI runs any tree-sitter query, given as text or from a file, as well as the built-in ones.
- Useful answers: each match says which file it is in, which lines it covers and what the text is.
- Many files at once: a query takes files and directories. The file extension decides the language.
- Discoverable: the built-in queries describe themselves and state what they cannot see.
- Wider built-ins: common Rust and Python items get built-in queries, and C is added as a language.
- Nothing breaks: the Python `query()` output that judge-jev reads stays as it is.

C# and Go are added as languages too, and the built-in queries for structs, enums and classes return the whole definition, attributes included, so that a page can show it to an approver. Added on 2026-12-24 at Rand's request: "we should add c# (and go if it doesn't take too much effort)".

Rand also said on 2026-12-24 what the queries are for:

- Approval pages: "query should be able to extract a struct, enum are the main things we want so the rust/python code can be displayed on a html page for users to approve/lock down."
- Comparing types: "we will also be comparing the same types in rust, python, c#, c". This is why C and C# get member queries too.
- Functions: "I would want similar behavior for methods", and later "methods is not immediate concern, but we will need that for judge-jev". Issue #738 already asks for function queries.
- Tracking: "what I want is to identify code accurately for long term tracking". This is why the README gets a section on queries that keep working.

Definitions also include the comments before them. That is the architect's decision, not a request.

The phase also upgrades `sc-config` to 0.5.2 from crates.io, at Rand's request on 2026-12-24: "can you add upgrade of sc-config to the phase we are planning?" The first plan said 0.7.2. Rand changed it to 0.5.2 on 2026-12-25, because later versions change the order of JSON keys, and the reply cache depends on that order.

The phase is a hot-fix: one phase branch cut from `develop` and one PR back into `develop`.

Approved by Rand Lee, 2026-12-23: 'Yes'

## Anchors

Anchors for this plan live in `anchors.json` (record of truth) and are rendered to `anchors.md`: ANC-001 to ANC-014. ANC-008 is retired. Rand approved ANC-011 to ANC-013 and the limit in ANC-003 on 2026-12-24: 'ok, finalize the plan'. Rand approved ANC-014 the same day: 'anchor wording is approved'.
