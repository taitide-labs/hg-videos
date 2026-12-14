//! Reactive local library store bridging `GatewayHandle` to client UI signals.

use hg_contracts_catalog::DramaCard;
use hg_contracts_library::{
    AppPreferences, FollowedDrama, LibrarySnapshot, RecordProgressInput, WatchProgress,
};
use hg_gateway_port::GatewayHandle;
use nsh_core::prelude::*;

/// Undoable action payload carried by a transient toast banner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoKind {
    /// Undo a single-drama dislike rule.
    DislikeDrama {
        /// Disliked drama identifier.
        drama_id: i64,
    },
    /// Undo a tag-combination exclusion filter.
    DislikeTagFilter {
        /// Rule identifier assigned by the gateway.
        filter_id: String,
    },
}

/// Transient toast banner with optional undo capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastBanner {
    /// Human-readable status text.
    pub message: String,
    /// Optional undo action for reversible mutations.
    pub undo_kind: Option<UndoKind>,
}

/// Reactive client-side store for follows, dislikes, watch progress, and preferences.
#[derive(Clone)]
pub struct LibraryStore {
    /// Gateway port handle for persistence and queries.
    pub gateway: GatewayHandle,
    /// Latest local library snapshot.
    pub snapshot: Signal<LibrarySnapshot>,
    /// Active toast banner, if any.
    pub toast: Signal<Option<ToastBanner>>,
    /// Drama currently targeted by the tag-combination dislike sheet.
    pub tag_filter_target: Signal<Option<DramaCard>>,
    /// Monotonic counter incremented whenever dislike rules mutate so pages re-filter/refetch.
    pub version: Signal<u64>,
}

impl LibraryStore {
    /// Creates a new reactive library store bound to `gateway`.
    #[must_use]
    pub fn new(gateway: GatewayHandle) -> Self {
        Self {
            gateway,
            snapshot: signal(LibrarySnapshot::default()),
            toast: signal(None),
            tag_filter_target: signal(None),
            version: signal(0),
        }
    }

    /// Reloads the full local library snapshot from the gateway.
    pub fn refresh(&self) {
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        drop(spawn(async move {
            if let Ok(next) = gateway.api().get_library_snapshot().await {
                snapshot.set(next);
            }
        }));
    }

    /// Returns whether `drama_id` is currently followed.
    #[must_use]
    pub fn is_followed(&self, drama_id: i64) -> bool {
        self.snapshot
            .with(|snap| snap.followed.iter().any(|item| item.drama_id == drama_id))
    }

    /// Returns the dual-track watch progress record for `drama_id`, if present.
    #[must_use]
    pub fn progress_for(&self, drama_id: i64) -> Option<WatchProgress> {
        self.snapshot.with(|snap| {
            snap.progress
                .iter()
                .find(|item| item.drama_id == drama_id)
                .cloned()
        })
    }

    /// Toggles follow status for `card` and refreshes the snapshot.
    pub fn toggle_follow(&self, card: &DramaCard) {
        let followed = FollowedDrama {
            drama_id: card.id,
            title: card.title.clone(),
            cover_url: card.cover_url.clone(),
            followed_at_ms: 0,
            known_episode_count: card.episode_count,
        };
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        let toast = self.toast;
        let title = card.title.clone();
        drop(spawn(async move {
            if let Ok(is_now_followed) = gateway.api().toggle_follow(followed).await {
                if let Ok(next) = gateway.api().get_library_snapshot().await {
                    snapshot.set(next);
                }
                let message = if is_now_followed {
                    format!("已追剧《{title}》")
                } else {
                    format!("已取消追剧《{title}》")
                };
                toast.set(Some(ToastBanner {
                    message,
                    undo_kind: None,
                }));
            }
        }));
    }

    /// Dislikes a single drama, bumps `version`, and shows an undoable toast.
    pub fn dislike_drama(&self, card: &DramaCard) {
        let drama_id = card.id;
        let title = card.title.clone();
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        let toast = self.toast;
        let version = self.version;
        drop(spawn(async move {
            if let Ok(next) = gateway.api().add_dislike_drama(drama_id).await {
                snapshot.set(next);
                bump_version(version);
                toast.set(Some(ToastBanner {
                    message: format!("已屏蔽《{title}》"),
                    undo_kind: Some(UndoKind::DislikeDrama { drama_id }),
                }));
            }
        }));
    }

    /// Adds an inclusion-based tag combination filter, bumps `version`, and shows an undoable toast.
    pub fn dislike_tag_combo(&self, tags: Vec<String>) {
        if tags.is_empty() {
            return;
        }
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        let toast = self.toast;
        let target = self.tag_filter_target;
        let version = self.version;
        drop(spawn(async move {
            if let Ok(filter) = gateway.api().add_dislike_tag_filter(tags).await {
                if let Ok(next) = gateway.api().get_library_snapshot().await {
                    snapshot.set(next);
                }
                target.set(None);
                bump_version(version);
                toast.set(Some(ToastBanner {
                    message: format!("已屏蔽标签组合：{}", filter.tags.join(" + ")),
                    undo_kind: Some(UndoKind::DislikeTagFilter {
                        filter_id: filter.id,
                    }),
                }));
            }
        }));
    }

    /// Removes a single-drama dislike rule and bumps `version`.
    pub fn remove_dislike_drama(&self, drama_id: i64) {
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        let version = self.version;
        drop(spawn(async move {
            if let Ok(next) = gateway.api().remove_dislike_drama(drama_id).await {
                snapshot.set(next);
                bump_version(version);
            }
        }));
    }

    /// Removes a tag-combination exclusion filter and bumps `version`.
    pub fn remove_dislike_tag_filter(&self, filter_id: String) {
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        let version = self.version;
        drop(spawn(async move {
            if let Ok(next) = gateway.api().remove_dislike_tag_filter(filter_id).await {
                snapshot.set(next);
                bump_version(version);
            }
        }));
    }

    /// Executes the undo action of the current toast banner, if present, and dismisses it.
    pub fn undo_toast(&self) {
        let current = self.toast.get();
        self.toast.set(None);
        let Some(banner) = current else {
            return;
        };
        let Some(undo_kind) = banner.undo_kind else {
            return;
        };
        match undo_kind {
            UndoKind::DislikeDrama { drama_id } => self.remove_dislike_drama(drama_id),
            UndoKind::DislikeTagFilter { filter_id } => self.remove_dislike_tag_filter(filter_id),
        }
    }

    /// Dismisses the active toast banner without undoing.
    pub fn dismiss_toast(&self) {
        self.toast.set(None);
    }

    /// Opens the tag-combination dislike sheet for `card`.
    pub fn open_tag_filter(&self, card: DramaCard) {
        self.tag_filter_target.set(Some(card));
    }

    /// Closes the tag-combination dislike sheet.
    pub fn close_tag_filter(&self) {
        self.tag_filter_target.set(None);
    }

    /// Records dual-track watch progress and updates the local snapshot in place.
    pub fn record_progress(&self, input: RecordProgressInput) {
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        drop(spawn(async move {
            if let Ok(updated) = gateway.api().record_watch_progress(input).await {
                snapshot.update(|snap| {
                    if let Some(existing) = snap
                        .progress
                        .iter_mut()
                        .find(|item| item.drama_id == updated.drama_id)
                    {
                        *existing = updated;
                    } else {
                        snap.progress.push(updated);
                    }
                });
            }
        }));
    }

    /// Persists user preferences and syncs the local snapshot.
    pub fn save_preferences(&self, prefs: AppPreferences) {
        let gateway = self.gateway.clone();
        let snapshot = self.snapshot;
        drop(spawn(async move {
            if let Ok(saved) = gateway.api().save_preferences(prefs).await {
                snapshot.update(|snap| {
                    snap.preferences = saved;
                });
            }
        }));
    }
}

fn bump_version(version: Signal<u64>) {
    version.update(|v| {
        *v = v.saturating_add(1);
    });
}
