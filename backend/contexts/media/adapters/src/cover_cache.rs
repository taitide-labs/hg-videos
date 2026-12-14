//! Dual-layer disk-backed quota LRU cache for decrypted cover images (never stores video files).

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use hg_backend_core::QuotaLruIndex;
use hg_contracts_media::{CacheStats, CoverVariant};
use hg_media_domain::detect_image_mime;
use image::ImageFormat;
use image::imageops::FilterType;
use parking_lot::Mutex;
use sha2::{Digest as _, Sha256};

use crate::error::MediaAdapterError;

const FULL_SUBDIR: &str = "full";
const THUMB_SUBDIR: &str = "thumb";
const THUMB_MAX_WIDTH: u32 = 360;

#[derive(Debug)]
struct CoverCacheState {
    index: QuotaLruIndex,
    entry_sizes: HashMap<String, u64>,
    full_bytes: u64,
    thumb_bytes: u64,
    full_entries: usize,
}

impl CoverCacheState {
    fn new(max_quota_bytes: u64) -> Self {
        Self {
            index: QuotaLruIndex::new(max_quota_bytes),
            entry_sizes: HashMap::new(),
            full_bytes: 0,
            thumb_bytes: 0,
            full_entries: 0,
        }
    }

    fn record_entry(&mut self, entry_key: String, bytes: u64) -> Vec<String> {
        if let Some(prev) = self.entry_sizes.insert(entry_key.clone(), bytes) {
            self.subtract_size(&entry_key, prev);
        } else if entry_key.starts_with("full/") {
            self.full_entries = self.full_entries.saturating_add(1);
        }
        self.add_size(&entry_key, bytes);

        let evicted = self.index.upsert(entry_key, bytes);
        for old_key in &evicted {
            if let Some(old_size) = self.entry_sizes.remove(old_key) {
                self.subtract_size(old_key, old_size);
                if old_key.starts_with("full/") {
                    self.full_entries = self.full_entries.saturating_sub(1);
                }
            }
        }
        evicted
    }

    fn add_size(&mut self, entry_key: &str, bytes: u64) {
        if entry_key.starts_with("full/") {
            self.full_bytes = self.full_bytes.saturating_add(bytes);
        } else {
            self.thumb_bytes = self.thumb_bytes.saturating_add(bytes);
        }
    }

    fn subtract_size(&mut self, entry_key: &str, bytes: u64) {
        if entry_key.starts_with("full/") {
            self.full_bytes = self.full_bytes.saturating_sub(bytes);
        } else {
            self.thumb_bytes = self.thumb_bytes.saturating_sub(bytes);
        }
    }

    fn clear(&mut self) {
        drop(self.index.clear());
        self.entry_sizes.clear();
        self.full_bytes = 0;
        self.thumb_bytes = 0;
        self.full_entries = 0;
    }
}

/// Dual-layer quota-bounded LRU cache storing decrypted full covers (`full/<sha256>`) and
/// on-demand 360px-wide thumbnails (`thumb/<sha256>`). Never stores any video files.
#[derive(Debug)]
pub struct CoverCache {
    root_dir: PathBuf,
    state: Mutex<CoverCacheState>,
}

impl CoverCache {
    /// Creates a new cover cache rooted at `root_dir` with the given byte quota.
    #[must_use]
    pub fn new(root_dir: PathBuf, max_quota_bytes: u64) -> Self {
        Self {
            root_dir,
            state: Mutex::new(CoverCacheState::new(max_quota_bytes)),
        }
    }

    /// Returns the root cache directory.
    #[must_use]
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    /// Computes the deterministic SHA-256 hex key for a cover URL.
    #[must_use]
    pub fn cache_key_for_url(url: &str) -> String {
        let digest = Sha256::digest(url.as_bytes());
        hex::encode(digest)
    }

    /// Looks up a cached cover variant on disk and refreshes its LRU recency.
    pub async fn get(&self, key: &str, variant: CoverVariant) -> Option<(Vec<u8>, &'static str)> {
        let entry_key = format_entry_key(variant, key);
        let path = self.path_for_entry(&entry_key);
        let bytes = tokio::fs::read(&path).await.ok()?;
        let mime = detect_image_mime(&bytes)?;

        {
            let mut guard = self.state.lock();
            let _ = guard.index.touch(&entry_key);
        }

        Some((bytes, mime))
    }

    /// Stores decrypted full-resolution cover bytes under `full/<key>`, enforcing the LRU byte quota.
    pub async fn put_full(&self, key: &str, bytes: &[u8]) -> Result<(), MediaAdapterError> {
        let entry_key = format_entry_key(CoverVariant::Full, key);
        self.write_entry(&entry_key, bytes).await
    }

    /// Returns a cached thumbnail for `key`, or derives and caches a 360px-max-width WebP thumbnail
    /// from the cached full-resolution image if present.
    pub async fn get_or_create_thumb(
        &self,
        key: &str,
    ) -> Result<Option<(Vec<u8>, &'static str)>, MediaAdapterError> {
        if let Some(cached) = self.get(key, CoverVariant::Thumb).await {
            return Ok(Some(cached));
        }

        let Some((full_bytes, full_mime)) = self.get(key, CoverVariant::Full).await else {
            return Ok(None);
        };

        let (thumb_bytes, thumb_mime) =
            tokio::task::spawn_blocking(move || build_thumbnail(&full_bytes, full_mime))
                .await
                .map_err(|err| MediaAdapterError::Image(err.to_string()))??;

        let entry_key = format_entry_key(CoverVariant::Thumb, key);
        self.write_entry(&entry_key, &thumb_bytes).await?;

        Ok(Some((thumb_bytes, thumb_mime)))
    }

    /// Reports current cover cache disk usage and quota statistics.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        let guard = self.state.lock();
        CacheStats {
            metadata_bytes: 0,
            cover_full_bytes: guard.full_bytes,
            cover_thumb_bytes: guard.thumb_bytes,
            metadata_entries: 0,
            cover_entries: guard.full_entries,
            max_quota_bytes: guard.index.max_bytes(),
        }
    }

    /// Removes all cached full covers and thumbnails from disk and resets accounting.
    pub async fn clear(&self) -> Result<(), MediaAdapterError> {
        {
            let mut guard = self.state.lock();
            guard.clear();
        }

        for subdir in [FULL_SUBDIR, THUMB_SUBDIR] {
            let dir_path = self.root_dir.join(subdir);
            match tokio::fs::remove_dir_all(&dir_path).await {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(MediaAdapterError::Io(err)),
            }
        }

        Ok(())
    }

    async fn write_entry(&self, entry_key: &str, bytes: &[u8]) -> Result<(), MediaAdapterError> {
        let path = self.path_for_entry(entry_key);
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&path, bytes).await?;

        let evicted = {
            let mut guard = self.state.lock();
            guard.record_entry(
                entry_key.to_owned(),
                u64::try_from(bytes.len()).unwrap_or(0),
            )
        };

        for old_key in evicted {
            let old_path = self.path_for_entry(&old_key);
            if let Err(err) = tokio::fs::remove_file(&old_path).await
                && err.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!(path = %old_path.display(), error = %err, "failed to remove evicted cover");
            }
        }

        Ok(())
    }

    fn path_for_entry(&self, entry_key: &str) -> PathBuf {
        self.root_dir.join(entry_key)
    }
}

fn format_entry_key(variant: CoverVariant, key: &str) -> String {
    match variant {
        CoverVariant::Full => format!("{FULL_SUBDIR}/{key}"),
        CoverVariant::Thumb => format!("{THUMB_SUBDIR}/{key}"),
    }
}

fn build_thumbnail(
    full_bytes: &[u8],
    full_mime: &'static str,
) -> Result<(Vec<u8>, &'static str), MediaAdapterError> {
    let decoded = image::load_from_memory(full_bytes)
        .map_err(|err| MediaAdapterError::Image(err.to_string()))?;

    if decoded.width() <= THUMB_MAX_WIDTH {
        return Ok((full_bytes.to_vec(), full_mime));
    }

    let resized = decoded.resize(THUMB_MAX_WIDTH, u32::MAX, FilterType::Triangle);
    let mut cursor = Cursor::new(Vec::new());
    resized
        .write_to(&mut cursor, ImageFormat::WebP)
        .map_err(|err| MediaAdapterError::Image(err.to_string()))?;

    Ok((cursor.into_inner(), "image/webp"))
}
