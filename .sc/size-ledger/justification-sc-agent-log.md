# sc-agent-log size justification

Consumer: Rand. The crate is at 336 production lines against the 320-line limit, 16 over, measured with `sc-lint lint line-counts`. This note gates review of the shared logging behavior. Delete it when the crate fits the limit or Rand replaces the limit.

| Required feature | Why it remains | Source |
| --- | --- | --- |
| Repository identity | Supplies the stable repository value used by run/session setup. | REQ-SAG-0004; ADR-SAG-0023; callers in `decidr` and `sc-agent-py` |
| Log root and logger lifecycle | Resolves caller environment and supports owned and borrowed logger cleanup. | REQ-SAG-0003; ADR-SAG-0021; REQ-SAG-0008 |
| Shared event and error logging | Gives Rust and Python callers a common envelope and writes failures through the selected logger. | ADR-SAG-0021; REQ-SAG-0002; callers in `sitr`, `decidr`, and `sc-agent-py` |
| Python logger registration and response conversion | Registers wheel functions and preserves tool error IDs when converting Python results. | REQ-SAG-0002; REQ-SAG-0016; current wheel callers |

Critical review found no safe cut in the named log module: `respond_with_logger` is shared by the Rust and Python response paths and must remain. No other production change was made.
