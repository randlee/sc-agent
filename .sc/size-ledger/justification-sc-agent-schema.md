# sc-agent-schema size review

The F10 migration increased production code from 153 to 290 lines under `sc-lint lint line-counts`, 30 above the approved 260-line limit. Rand’s 09:10 ruling limits this pass to the named changes. Delete this ledger once the crate fits the approved limit.

| Required feature | Why it stays | Source |
| --- | --- | --- |
| Shared schema contracts | Keeps the Rust decision answer, request, row and identifier shapes available without the Python feature. | ADR-SAG-0004 (schema layer), ADR-SAG-0023 (session schema) |
| Session storage schema | Declares the store location and tables for messages, responses, run entries and completed runs. | ADR-SAG-0023 |
| Read projections and record types | Reconstructs the session and run records returned by reader queries, including entries for a run and joined message and response rows. | ADR-SAG-0023, ADR-SAG-0019 |
| Feature-gated answer classes | Exposes the existing Python answer names, field order, matching, equality and representations from the Rust schema. | rulings-0906 F10, ADR-SAG-0019 |
| Feature-gated row getters | Preserves Python string IDs, native JSON values and the flat Python shape of the nested response row. | rulings-0906 F10, ADR-SAG-0019 |
