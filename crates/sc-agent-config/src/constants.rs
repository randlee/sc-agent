//! Seed provider and model rows and default retry values. Configuration adds rows and
//! overrides any seed by name.
use crate::TYPESAFE;
use sc_agent_types::{BackoffSettings, ProviderErrorKind, Wire};
use std::time::Duration;

pub(crate) const DEFAULT_MAX_SENDS: u32 = 5;
/// Providers that host open-weight models (the catalog's `open` flag).
pub(crate) const OPEN_PROVIDERS: [&str; 3] = ["openrouter", "together", "nous"];
pub(crate) const DEFAULT_REQUEST_TIMEOUT_SECS: f64 = 120.0;
pub(crate) const DEFAULT_BACKOFF: BackoffSettings = BackoffSettings {
    initial: Duration::from_secs(1),
    factor: 2.0,
    jitter: false,
};
pub(crate) const QUOTA_MARKERS: [&str; 4] = [
    "insufficient_quota",
    "quota_exhausted",
    "credit balance",
    "spend limit",
];

/// (name, base url, wire, key variable); an empty base url is a local runner set by `<name>.host` and `<name>.port`.
type SeedProvider = (&'static str, &'static str, Wire, &'static str);
pub(crate) const SEED_PROVIDERS: &[SeedProvider] = &[
    (
        TYPESAFE,
        "https://api.typesafe.ai/v1",
        Wire::Jev,
        "TYPESAFE_API_KEY",
    ),
    (
        "anthropic",
        "https://api.anthropic.com/v1",
        Wire::Messages,
        "ANTHROPIC_API_KEY",
    ),
    (
        "openai",
        "https://api.openai.com/v1",
        Wire::Chat,
        "OPENAI_API_KEY",
    ),
    (
        "openrouter",
        "https://openrouter.ai/api/v1",
        Wire::Chat,
        "OPENROUTER_API_KEY",
    ),
    (
        "together",
        "https://api.together.ai/v1",
        Wire::Chat,
        "TOGETHER_API_KEY",
    ),
    (
        "nous",
        "https://inference-api.nousresearch.com/v1",
        Wire::Chat,
        "NOUS_API_KEY",
    ),
    ("laya", "", Wire::Jev, ""),
    ("decider_4b", "", Wire::Jev, ""),
    ("decider_2b", "", Wire::Jev, ""),
];

/// (provider, short name, model id, release date), grouped by provider in table order.
pub(crate) const SEED_MODELS: &[(&str, &str, &str, &str)] = &[
    (TYPESAFE, "jev", "jev-latest", "2026-10-14"),
    ("anthropic", "fable", "claude-fable-5-2", "2026-11-09"),
    ("anthropic", "haiku", "claude-haiku-5-5", "2026-10-07"),
    ("anthropic", "sonnet", "claude-sonnet-5-5", "2026-09-28"),
    ("anthropic", "opus", "claude-opus-5-5", "2026-09-22"),
    ("openai", "terra", "gpt-6.1-terra", "2026-10-26"),
    ("openai", "sol", "gpt-6.1-sol", "2026-09-29"),
    ("openai", "luna", "gpt-6-luna", "2026-09-22"),
    ("openai", "astra", "gpt-6-astra", "2026-09-03"),
    (
        "openrouter",
        "fable",
        "anthropic/claude-fable-5.2",
        "2026-11-09",
    ),
    ("openrouter", "terra", "openai/gpt-6.1-terra", "2026-10-26"),
    (
        "openrouter",
        "haiku",
        "anthropic/claude-haiku-5.5",
        "2026-10-07",
    ),
    ("openrouter", "sol", "openai/gpt-6.1-sol", "2026-09-29"),
    (
        "openrouter",
        "sonnet",
        "anthropic/claude-sonnet-5.5",
        "2026-09-28",
    ),
    (
        "openrouter",
        "opus",
        "anthropic/claude-opus-5.5",
        "2026-09-22",
    ),
    ("openrouter", "luna", "openai/gpt-6-luna", "2026-09-22"),
    ("openrouter", "astra", "openai/gpt-6-astra", "2026-09-03"),
    (
        "together",
        "fable",
        "anthropic/claude-fable-5-2",
        "2026-11-09",
    ),
    ("together", "terra", "openai/gpt-6.1-terra", "2026-10-26"),
    (
        "together",
        "haiku",
        "anthropic/claude-haiku-5-5",
        "2026-10-07",
    ),
    ("together", "sol", "openai/gpt-6.1-sol", "2026-09-29"),
    (
        "together",
        "sonnet",
        "anthropic/claude-sonnet-5-5",
        "2026-09-28",
    ),
    (
        "together",
        "opus",
        "anthropic/claude-opus-5-5",
        "2026-09-22",
    ),
    ("together", "luna", "openai/gpt-6-luna", "2026-09-22"),
    ("together", "astra", "openai/gpt-6-astra", "2026-09-03"),
    ("nous", "haiku", "anthropic/claude-haiku-5.5", "2026-10-07"),
    ("nous", "luna", "openai/gpt-6-luna", "2026-09-22"),
    ("laya", "laya", "laya:en", "2026-09-23"),
    ("decider_4b", "decider", "decider-4b-v2.1", "2026-09-24"),
    ("decider_2b", "decider", "decider-2b-v11", "2026-09-24"),
];

pub(crate) const AUTH_STATUSES: &[u16] = &[401];
pub(crate) const QUOTA_STATUSES: &[u16] = &[402];
pub(crate) const TRANSIENT_STATUSES: &[(u16, ProviderErrorKind)] = &[
    (429, ProviderErrorKind::RateLimited),
    (502, ProviderErrorKind::ServerError),
    (503, ProviderErrorKind::ServerError),
    (504, ProviderErrorKind::ServerError),
    (529, ProviderErrorKind::Overloaded),
];
