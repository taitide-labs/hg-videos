//! Disk-backed Stale-While-Revalidate (SWR) metadata LRU cache.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use hg_backend_core::{Clock, QuotaLruIndex};
use hg_contracts_core::{ContractError, ProblemDetails};
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Result of an SWR metadata cache lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwrLookup<T> {
    /// Entry is within its fresh TTL window.
    Fresh(T),
    /// Entry is past fresh TTL but still within stale-while-revalidate window.
    Stale(T),
    /// Entry is absent or expired beyond stale TTL.
    Miss,
}

/// Snapshot of SWR metadata cache usage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SwrCacheStats {
    /// Total bytes tracked on disk.
    pub bytes: u64,
    /// Total cached entry count.
    pub entries: usize,
    /// Configured byte quota.
    pub max_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct SwrDiskEnvelope {
    stored_at_ms: i64,
    fresh_ttl_ms: i64,
    stale_ttl_ms: i64,
    payload: serde_json::Value,
}

/// Disk-backed SWR metadata cache governed by `QuotaLruIndex` and injectable `Clock`.
pub struct SwrMetadataCache {
    cache_dir: PathBuf,
    clock: Arc<dyn Clock>,
    index: Mutex<QuotaLruIndex>,
}

impl std::fmt::Debug for SwrMetadataCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SwrMetadataCache")
            .field("cache_dir", &self.cache_dir)
            .field("stats", &self.stats())
            .finish_non_exhaustive()
    }
}

impl SwrMetadataCache {
    /// Creates a new SWR metadata cache rooted at `cache_dir` with `max_bytes` quota.
    #[must_use]
    pub fn new(cache_dir: PathBuf, max_bytes: u64, clock: Arc<dyn Clock>) -> Self {
        Self {
            cache_dir,
            clock,
            index: Mutex::new(QuotaLruIndex::new(max_bytes)),
        }
    }

    /// Returns current byte footprint and entry counts.
    #[must_use]
    pub fn stats(&self) -> SwrCacheStats {
        let guard = self.index.lock();
        SwrCacheStats {
            bytes: guard.total_bytes(),
            entries: guard.len(),
            max_bytes: guard.max_bytes(),
        }
    }

    /// Looks up a cached metadata value, returning `Fresh`, `Stale`, or `Miss`.
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> SwrLookup<T> {
        let file_key = hash_cache_key(key);
        let path = self.entry_path(&file_key);
        let Ok(raw_bytes) = tokio::fs::read(&path).await else {
            return SwrLookup::Miss;
        };

        let Ok(envelope) = serde_json::from_slice::<SwrDiskEnvelope>(&raw_bytes) else {
            self.evict_single(&file_key, &path).await;
            return SwrLookup::Miss;
        };

        let age_ms = self.clock.now_ms().saturating_sub(envelope.stored_at_ms);
        if age_ms > envelope.stale_ttl_ms {
            self.evict_single(&file_key, &path).await;
            return SwrLookup::Miss;
        }

        let Ok(value) = serde_json::from_value::<T>(envelope.payload) else {
            self.evict_single(&file_key, &path).await;
            return SwrLookup::Miss;
        };

        {
            let mut guard = self.index.lock();
            if !guard.touch(&file_key) {
                drop(guard.upsert(file_key, u64::try_from(raw_bytes.len()).unwrap_or(0)));
            }
        }

        if age_ms <= envelope.fresh_ttl_ms {
            SwrLookup::Fresh(value)
        } else {
            SwrLookup::Stale(value)
        }
    }

    /// Writes a metadata entry to disk and evicts oldest entries exceeding the byte quota.
    pub async fn put<T: Serialize>(
        &self,
        key: &str,
        value: &T,
        fresh_ttl_ms: i64,
        stale_ttl_ms: i64,
    ) -> Result<(), ContractError> {
        tokio::fs::create_dir_all(&self.cache_dir)
            .await
            .map_err(|err| cache_io_problem("swr_cache.put", &err))?;

        let payload = serde_json::to_value(value).map_err(|err| {
            ContractError::problem(ProblemDetails::contract_drift(
                "swr_cache.put",
                format!("序列化缓存负载失败: {err}"),
            ))
        })?;

        let envelope = SwrDiskEnvelope {
            stored_at_ms: self.clock.now_ms(),
            fresh_ttl_ms,
            stale_ttl_ms: stale_ttl_ms.max(fresh_ttl_ms),
            payload,
        };

        let bytes = serde_json::to_vec(&envelope).map_err(|err| {
            ContractError::problem(ProblemDetails::contract_drift(
                "swr_cache.put",
                format!("编码缓存文件失败: {err}"),
            ))
        })?;

        let file_key = hash_cache_key(key);
        let path = self.entry_path(&file_key);
        tokio::fs::write(&path, &bytes)
            .await
            .map_err(|err| cache_io_problem("swr_cache.put", &err))?;

        let byte_len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let evicted = {
            let mut guard = self.index.lock();
            guard.upsert(file_key, byte_len)
        };

        for old_key in evicted {
            let old_path = self.entry_path(&old_key);
            drop(tokio::fs::remove_file(&old_path).await);
        }

        Ok(())
    }

    /// Clears all tracked entries from memory and removes their files from disk.
    pub async fn clear(&self) -> Result<SwrCacheStats, ContractError> {
        let removed_keys = {
            let mut guard = self.index.lock();
            guard.clear()
        };

        for key in removed_keys {
            let path = self.entry_path(&key);
            drop(tokio::fs::remove_file(&path).await);
        }

        if let Ok(mut entries) = tokio::fs::read_dir(&self.cache_dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                    drop(tokio::fs::remove_file(&path).await);
                }
            }
        }

        Ok(self.stats())
    }

    fn entry_path(&self, file_key: &str) -> PathBuf {
        self.cache_dir.join(format!("{file_key}.json"))
    }

    async fn evict_single(&self, file_key: &str, path: &Path) {
        {
            let mut guard = self.index.lock();
            let _ = guard.remove(file_key);
        }
        drop(tokio::fs::remove_file(path).await);
    }
}

fn hash_cache_key(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    hex::encode(hasher.finalize())
}

fn cache_io_problem(instance: &str, err: &std::io::Error) -> ContractError {
    ContractError::problem(ProblemDetails {
        problem_type: "urn:hg:local:cache_io".to_owned(),
        title: "本地元数据缓存读写失败".to_owned(),
        status: 500,
        detail: err.to_string(),
        instance: instance.to_owned(),
        retryable: true,
        scope: None,
        upstream_status: None,
        upstream_code: None,
    })
}
