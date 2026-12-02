use sc_agent_types::{BackoffSettings, ProviderErrorKind};
use std::time::Duration;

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

pub(crate) const AUTH_STATUSES: &[u16] = &[401];
pub(crate) const QUOTA_STATUSES: &[u16] = &[402];
pub(crate) const TRANSIENT_STATUSES: &[(u16, ProviderErrorKind)] = &[
    (429, ProviderErrorKind::RateLimited),
    (502, ProviderErrorKind::ServerError),
    (503, ProviderErrorKind::ServerError),
    (504, ProviderErrorKind::ServerError),
    (529, ProviderErrorKind::Overloaded),
];
