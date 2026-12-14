//! Atomic JSON-backed and in-memory `LibraryService` implementation.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use hg_backend_core::Clock;
use hg_contracts_library::{
    AppPreferences, DislikeTagFilter, FollowedDrama, LibrarySnapshot, RecordProgressInput,
    WatchProgress,
};
use hg_library_domain::{
    add_drama_dislike, add_tag_filter, apply_toggle_follow, clamp_preferences,
    remove_drama_dislike, remove_tag_filter, upsert_watch_progress,
};
use parking_lot::RwLock;

use crate::error::LibraryStorageError;

#[derive(Debug)]
enum StorageBackend {
    Memory,
    File {
        data_dir: PathBuf,
        target_path: PathBuf,
        temp_path: PathBuf,
    },
}

impl StorageBackend {
    fn persist(&self, snapshot: &LibrarySnapshot) -> Result<(), LibraryStorageError> {
        match self {
            Self::Memory => Ok(()),
            Self::File {
                data_dir,
                target_path,
                temp_path,
            } => {
                std::fs::create_dir_all(data_dir)?;
                let bytes = serde_json::to_vec_pretty(snapshot)?;
                let mut file = std::fs::File::create(temp_path)?;
                file.write_all(&bytes)?;
                file.sync_all()?;
                drop(file);
                std::fs::rename(temp_path, target_path)?;
                Ok(())
            }
        }
    }
}

/// Thread-safe local library service backed by atomic `library.json` persistence or memory.
pub struct LibraryService {
    backend: StorageBackend,
    clock: Arc<dyn Clock>,
    state: RwLock<LibrarySnapshot>,
}

impl std::fmt::Debug for LibraryService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryService")
            .field("backend", &self.backend)
            .finish_non_exhaustive()
    }
}

impl LibraryService {
    /// Creates an isolated in-memory `LibraryService` for deterministic tests.
    #[must_use]
    pub fn in_memory(clock: Arc<dyn Clock>) -> Self {
        Self {
            backend: StorageBackend::Memory,
            clock,
            state: RwLock::new(LibrarySnapshot::default()),
        }
    }

    /// Opens or initializes `data_dir/library.json` with atomic write-then-rename durability.
    pub fn open(
        data_dir: impl AsRef<Path>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, LibraryStorageError> {
        let dir = data_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir)?;
        let target_path = dir.join("library.json");
        let temp_path = dir.join("library.json.tmp");

        let mut snapshot = match std::fs::read(&target_path) {
            Ok(bytes) => serde_json::from_slice::<LibrarySnapshot>(&bytes)?,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => LibrarySnapshot::default(),
            Err(err) => return Err(LibraryStorageError::Io(err)),
        };
        snapshot.preferences = clamp_preferences(snapshot.preferences);

        Ok(Self {
            backend: StorageBackend::File {
                data_dir: dir,
                target_path,
                temp_path,
            },
            clock,
            state: RwLock::new(snapshot),
        })
    }

    /// Returns a consistent clone of the current library snapshot.
    #[must_use]
    pub fn snapshot(&self) -> LibrarySnapshot {
        self.state.read().clone()
    }

    /// Toggles follow state for `drama`, returning `true` if now followed.
    pub fn toggle_follow(&self, mut drama: FollowedDrama) -> Result<bool, LibraryStorageError> {
        if drama.followed_at_ms <= 0 {
            drama.followed_at_ms = self.clock.now_ms();
        }
        self.commit_mutation(|current| {
            let mut next = current.clone();
            let (updated_followed, is_followed) = apply_toggle_follow(&current.followed, drama);
            next.followed = updated_followed;
            Ok((next, is_followed))
        })
    }

    /// Adds `drama_id` to local dislikes idempotently.
    pub fn add_dislike_drama(&self, drama_id: i64) -> Result<LibrarySnapshot, LibraryStorageError> {
        self.commit_mutation(|current| {
            let mut next = current.clone();
            next.dislikes = add_drama_dislike(&current.dislikes, drama_id);
            let out = next.clone();
            Ok((next, out))
        })
    }

    /// Removes `drama_id` from local dislikes.
    pub fn remove_dislike_drama(
        &self,
        drama_id: i64,
    ) -> Result<LibrarySnapshot, LibraryStorageError> {
        self.commit_mutation(|current| {
            let mut next = current.clone();
            next.dislikes = remove_drama_dislike(&current.dislikes, drama_id);
            let out = next.clone();
            Ok((next, out))
        })
    }

    /// Normalizes and adds a single-tag or multi-tag combination filter.
    pub fn add_dislike_tag_filter(
        &self,
        tags: Vec<String>,
    ) -> Result<DislikeTagFilter, LibraryStorageError> {
        self.commit_mutation(|current| {
            let mut next = current.clone();
            let (updated_rules, filter) = add_tag_filter(&current.dislikes, tags)?;
            next.dislikes = updated_rules;
            Ok((next, filter))
        })
    }

    /// Removes a tag combination filter by ID.
    pub fn remove_dislike_tag_filter(
        &self,
        filter_id: &str,
    ) -> Result<LibrarySnapshot, LibraryStorageError> {
        self.commit_mutation(|current| {
            let mut next = current.clone();
            next.dislikes = remove_tag_filter(&current.dislikes, filter_id);
            let out = next.clone();
            Ok((next, out))
        })
    }

    /// Records dual-track watch progress using the injected clock.
    pub fn record_watch_progress(
        &self,
        input: &RecordProgressInput,
    ) -> Result<WatchProgress, LibraryStorageError> {
        let now_ms = self.clock.now_ms();
        self.commit_mutation(|current| {
            let mut next = current.clone();
            let (updated_progress, record) =
                upsert_watch_progress(&current.progress, input, now_ms);
            next.progress = updated_progress;
            Ok((next, record))
        })
    }

    /// Clamps and persists application preferences.
    pub fn save_preferences(
        &self,
        preferences: AppPreferences,
    ) -> Result<AppPreferences, LibraryStorageError> {
        self.commit_mutation(|current| {
            let mut next = current.clone();
            let clamped = clamp_preferences(preferences);
            next.preferences = clamped.clone();
            Ok((next, clamped))
        })
    }

    fn commit_mutation<T>(
        &self,
        mutator: impl FnOnce(&LibrarySnapshot) -> Result<(LibrarySnapshot, T), LibraryStorageError>,
    ) -> Result<T, LibraryStorageError> {
        let mut guard = self.state.write();
        let (next_snapshot, output) = mutator(&guard)?;
        self.backend.persist(&next_snapshot)?;
        *guard = next_snapshot;
        Ok(output)
    }
}
