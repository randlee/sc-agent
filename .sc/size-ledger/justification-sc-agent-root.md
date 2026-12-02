# sc-agent-root size justification

Consumer: Rand. This note gates review of runtime code after an observed 817 production-line baseline in agt-zngk; the current count is 807, and `sc-lint lint line-counts` reports no active limit. Delete it when Rand retires this size review.

| Required feature | Why it remains | Source |
| --- | --- | --- |
| Run planning and provider selection | Preserves model ordering, keyless selection, timeout/retry behavior, and typed errors. | REQ-SAG-0102; REQ-SAG-0103; REQ-SAG-0812; REQ-SAG-0815; REQ-SAG-0601 |
| Credential lookup and cancellation | Resolves environment, dotenv, and keyring values in order and can stop a pending keyring read on cancellation. The 15-second wait bound was removed. | REQ-SAG-0401; REQ-SAG-0103 |
| Doctor settings, files, keys, and model warnings | Reports configuration and key provenance, checks keyed providers, names models missing from the catalog, and provides the `log_root` required by contract tests. | REQ-SAG-0019; REQ-SAG-0503; `tests/contract/test_contract.py` |
| Runtime assembly and logger/session lifecycle | Keeps concrete adapters and store construction behind the composition root and closes owned loggers. | ADR-SAG-0004; ADR-SAG-0021; ADR-SAG-0023; REQ-SAG-0021 |
