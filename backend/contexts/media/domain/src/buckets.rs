//! Time bucket computation and playback ticket freshness predicates.

const BUCKET_5MIN_MS: i64 = 300_000;
const BUCKET_30MIN_MS: i64 = 1_800_000;
const TICKET_SAFETY_MARGIN_MS: i64 = 60_000;

/// Computes the 5-minute Euclidean time bucket for `now_ms`.
#[must_use]
pub const fn compute_bucket_5min(now_ms: i64) -> i64 {
    now_ms.div_euclid(BUCKET_5MIN_MS)
}

/// Computes the 30-minute Euclidean time bucket for `now_ms`.
#[must_use]
pub const fn compute_bucket_30min(now_ms: i64) -> i64 {
    now_ms.div_euclid(BUCKET_30MIN_MS)
}

/// Returns `true` when the ticket expiry (`timestamp_secs`) is more than 60s ahead of `now_ms`.
#[must_use]
pub const fn is_ticket_fresh(timestamp_secs: i64, now_ms: i64) -> bool {
    timestamp_secs.saturating_mul(1000) > now_ms.saturating_add(TICKET_SAFETY_MARGIN_MS)
}
