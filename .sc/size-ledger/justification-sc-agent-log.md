# sc-agent-log size justification

Consumer: Rand. This note gates review of shared logging code after an observed 336 production-line baseline in agt-zngk; the current count is 336, and `sc-lint lint line-counts` reports no active limit. Delete it when Rand retires this size review.

| Required feature | Why it remains | Source |
| --- | --- | --- |
| Repository identity | Supplies the stable repository value used by run/session setup. | REQ-SAG-0004; ADR-SAG-0023; callers in `decidr` and `sc-agent-py` |
| Log root and logger lifecycle | Resolves caller environment and supports owned and borrowed logger cleanup. | REQ-SAG-0003; ADR-SAG-0021; REQ-SAG-0008 |
| Shared event and error logging | Gives Rust and Python callers a common envelope and writes failures through the selected logger. | ADR-SAG-0021; REQ-SAG-0002; callers in `sitr`, `decidr`, and `sc-agent-py` |
| Python logger registration and response conversion | Registers wheel functions and preserves tool error IDs when converting Python results. | REQ-SAG-0002; REQ-SAG-0016; current wheel callers |

Critical review found no accepted cut in the named log module: F10's proposed helper was declined because it added three lines for two call sites. `respond_with_logger` is shared by the Rust and Python response paths and must remain. Delete this note when Rand retires this size review.
