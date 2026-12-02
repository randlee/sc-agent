# sc-agent-root size justification

Consumer: Rand. The crate is at 817 production lines against the 760-line limit, 57 over, measured with `sc-lint lint line-counts`. This note gates review of the remaining required runtime features. Delete it when the crate fits the limit or Rand replaces the limit.

| Required feature | Why it remains | Source |
| --- | --- | --- |
| Run planning and provider selection | Preserves model ordering, keyless selection, timeout/retry behavior, and typed errors. | REQ-SAG-0102; REQ-SAG-0103; REQ-SAG-0812; REQ-SAG-0815; REQ-SAG-0601 |
| Credential lookup and cancellation | Resolves environment, dotenv, and keyring values in order and can stop a pending keyring read on cancellation. The 15-second wait bound was removed. | REQ-SAG-0401; REQ-SAG-0103 |
| Doctor settings, files, keys, and model warnings | Reports configuration and key provenance, checks keyed providers, and names models missing from the catalog. The unrequired `unchecked` and `log_root` fields were removed. | REQ-SAG-0019; REQ-SAG-0503 |
| Runtime assembly and logger/session lifecycle | Keeps concrete adapters and store construction behind the composition root and closes owned loggers. | ADR-SAG-0004; ADR-SAG-0021; ADR-SAG-0023; REQ-SAG-0021 |
