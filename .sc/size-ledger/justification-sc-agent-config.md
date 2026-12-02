# sc-agent-config size justification

Consumer: Rand. The crate is at 594 production lines against the 430-line limit, 164 over, measured with `sc-lint lint line-counts`. This note gates review of the remaining required configuration features. Delete it when the crate fits the limit or Rand replaces the limit.

| Required feature | Why it remains | Source |
| --- | --- | --- |
| Typed settings and layered resolution | Resolves file, environment, and flag values with source-aware validation and reports all candidate file paths. | ADR-SAG-0020; REQ-SAG-0019; REQ-SAG-0020 |
| Provider and model rows | Supports configured providers, per-provider model rows, release dates, and the newest-date/keyless-first selection inputs. | REQ-SAG-0019; REQ-SAG-0102 |
| Public configuration and row APIs | Keeps callers on the shared config/row interface. | F16 hold, Rand 2026-12-02, `.sc/size-ledger/review-97209e94/CLEANUP.md` |
| Model catalog | `decidr models` uses the catalog; it is built from `provider_rows` and `model_rows` so there is one listing path. | agt-jerv ruling in `~/.config/atm/share/sc-ai/rulings-0906.md`; CLI contract `test_decidr_models_lists_seed_and_configured_rows` |

The keyed-object `models` compatibility form was removed. File-layer model rows remain separately collected because sc-config's merged settings do not preserve each row's source and layer-specific replacement. No other loader behavior was changed in this review.
