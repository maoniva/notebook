/// The limits the server keeps, always the deployed ones: nothing changes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerSettings {
    /// How long a deleted record's tombstone is kept, in milliseconds.
    pub tombstone_retention_ms: u64,
    /// The most bytes of payloads one library holds.
    pub quota_bytes: u64,
    /// The most signed requests one device makes in a window.
    pub rate_limit_requests: u64,
    /// The window, in milliseconds.
    pub rate_limit_window_ms: u64,
}

impl ServerSettings {
    /// The settings the Worker is deployed with, in the `[vars]` of `services/sync/wrangler.toml`.
    pub const DEPLOYED: Self = Self {
        tombstone_retention_ms: 7_776_000_000,
        quota_bytes: 500_000_000,
        rate_limit_requests: 1_200,
        rate_limit_window_ms: 60_000,
    };
}
