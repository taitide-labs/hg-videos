//! Backend zero-IO primitives: injectable Clock abstraction and quota-bounded LRU accounting.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, Ordering};

/// Injectable clock abstraction (satisfies `clippy.toml` ban on `SystemTime::now`).
pub trait Clock: Send + Sync + 'static {
    /// Returns current Unix timestamp in milliseconds.
    fn now_ms(&self) -> i64;

    /// Returns current Unix timestamp in whole seconds.
    fn now_secs(&self) -> i64 {
        self.now_ms().div_euclid(1000)
    }
}

/// Production clock backed by `std::time::UNIX_EPOCH` via monotonic offset.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    #[expect(
        clippy::disallowed_methods,
        reason = "SystemClock is the sole sanctioned production implementation of the Clock trait"
    )]
    fn now_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    }
}

/// Deterministic manual clock for offline tests and replay verification.
#[derive(Debug)]
pub struct FixedClock {
    now_ms: AtomicI64,
}

impl FixedClock {
    /// Creates a fixed clock starting at `now_ms`.
    #[must_use]
    pub const fn new(now_ms: i64) -> Self {
        Self {
            now_ms: AtomicI64::new(now_ms),
        }
    }

    /// Advances the clock by `delta_ms`.
    pub fn advance_ms(&self, delta_ms: i64) {
        self.now_ms.fetch_add(delta_ms, Ordering::SeqCst);
    }

    /// Sets the clock to an exact timestamp.
    pub fn set_ms(&self, value: i64) {
        self.now_ms.store(value, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

/// Entry tracked by `QuotaLruIndex`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LruEntry {
    /// Unique cache key.
    pub key: String,
    /// Footprint in bytes.
    pub bytes: u64,
}

/// Pure in-memory byte-quota LRU eviction index.
#[derive(Debug, Clone)]
pub struct QuotaLruIndex {
    max_bytes: u64,
    total_bytes: u64,
    entries: VecDeque<LruEntry>,
}

impl QuotaLruIndex {
    /// Creates an index with the given byte quota.
    #[must_use]
    pub const fn new(max_bytes: u64) -> Self {
        Self {
            max_bytes,
            total_bytes: 0,
            entries: VecDeque::new(),
        }
    }

    /// Returns current total tracked bytes.
    #[must_use]
    pub const fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Returns configured maximum quota in bytes.
    #[must_use]
    pub const fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// Returns tracked entry count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if no entries are tracked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Marks `key` as most-recently used if present.
    pub fn touch(&mut self, key: &str) -> bool {
        if let Some(pos) = self.entries.iter().position(|e| e.key == key)
            && let Some(entry) = self.entries.remove(pos)
        {
            self.entries.push_back(entry);
            return true;
        }
        false
    }

    /// Inserts or updates `key` with `bytes`, returning any keys evicted to stay under `max_bytes`.
    pub fn upsert(&mut self, key: String, bytes: u64) -> Vec<String> {
        if let Some(pos) = self.entries.iter().position(|e| e.key == key)
            && let Some(existing) = self.entries.remove(pos)
        {
            self.total_bytes = self.total_bytes.saturating_sub(existing.bytes);
        }
        self.entries.push_back(LruEntry { key, bytes });
        self.total_bytes = self.total_bytes.saturating_add(bytes);

        let mut evicted = Vec::new();
        while self.total_bytes > self.max_bytes && self.entries.len() > 1 {
            if let Some(oldest) = self.entries.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(oldest.bytes);
                evicted.push(oldest.key);
            }
        }
        evicted
    }

    /// Removes a specific key from tracking.
    pub fn remove(&mut self, key: &str) -> Option<u64> {
        let pos = self.entries.iter().position(|e| e.key == key)?;
        let entry = self.entries.remove(pos)?;
        self.total_bytes = self.total_bytes.saturating_sub(entry.bytes);
        Some(entry.bytes)
    }

    /// Clears all tracked entries, returning all removed keys.
    pub fn clear(&mut self) -> Vec<String> {
        self.total_bytes = 0;
        self.entries.drain(..).map(|e| e.key).collect()
    }
}
