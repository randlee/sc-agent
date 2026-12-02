# sc-agent-config size justification

Consumer: Rand. This note gates review of configuration code after an observed 594 production-line baseline in agt-zngk; the current count is 566, and `sc-lint lint line-counts` reports no active limit. Delete it when Rand retires this size review.

| Required feature | Why it remains | Source |
| --- | --- | --- |
| Typed settings and layered resolution | Resolves file, environment, and flag values with source-aware validation and reports all candidate file paths. | ADR-SAG-0020; REQ-SAG-0019; REQ-SAG-0020 |
| Provider and model rows | Supports configured providers, per-provider model rows, release dates, and the newest-date/keyless-first selection inputs. | REQ-SAG-0019; REQ-SAG-0102 |
| Shared configuration and model rows | Loads layered provider and model settings for the CLI and doctor callers; `model_rows` supplies the common model listing. | F16 hold, Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md`; CLI contract `test_decidr_models_lists_seed_and_configured_rows` |

The keyed-object `models` compatibility form was removed. File-layer model rows remain separately collected because sc-config's merged settings do not preserve each row's source and layer-specific replacement. `provider_rows` and `parse_models` were removed; catalog rows now come from the shared configuration and `model_rows` path.
