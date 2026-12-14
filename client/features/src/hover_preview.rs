//! Global single-instance desktop hover preview state machine and reactive controller.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use hg_client_shared::ui::motion::HOVER_INTENT_DELAY_MS;
use hg_contracts_catalog::{DramaCard, PreviewBatchQuery, PreviewStreamItem};
use hg_gateway_port::GatewayHandle;
use nsh_core::prelude::*;

/// Upstream contract upper bound for a single hover-preview batch resolution request.
pub const MAX_PREVIEW_BATCH_SIZE: usize = 20;

/// Currently playing muted hover preview descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivePreview {
    /// Active drama identifier.
    pub drama_id: i64,
    /// Local loopback proxy HLS URL.
    pub proxy_url: String,
}

/// Pure, UI-independent state machine governing hover intent, scroll suppression, and preview URL caching.
#[derive(Debug, Clone, Default)]
pub struct HoverPreviewMachine {
    scroll_suppressed: bool,
    pending_drama_id: Option<i64>,
    active_drama_id: Option<i64>,
    cached_urls: HashMap<i64, String>,
    intent_generation: u64,
}

impl HoverPreviewMachine {
    /// Creates an idle hover preview machine.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Deduplicates `ids` in encounter order and splits them into batches of at most 20 items.
    #[must_use]
    pub fn chunk_preview_ids(ids: &[i64]) -> Vec<Vec<i64>> {
        let mut seen = HashSet::with_capacity(ids.len());
        let unique: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
        unique
            .chunks(MAX_PREVIEW_BATCH_SIZE)
            .map(<[i64]>::to_vec)
            .collect()
    }

    /// Stores resolved preview stream URLs into the in-memory cache.
    pub fn cache_urls(&mut self, items: &[PreviewStreamItem]) {
        for item in items {
            if !item.proxy_url.is_empty() {
                self.cached_urls
                    .insert(item.drama_id, item.proxy_url.clone());
            }
        }
    }

    /// Returns a cached preview URL for `drama_id`, if already resolved.
    #[must_use]
    pub fn cached_url(&self, drama_id: i64) -> Option<&str> {
        self.cached_urls.get(&drama_id).map(String::as_str)
    }

    /// Returns whether scroll suppression is currently active.
    #[must_use]
    pub const fn is_scroll_suppressed(&self) -> bool {
        self.scroll_suppressed
    }

    /// Returns the drama ID waiting for its hover-intent delay to elapse.
    #[must_use]
    pub const fn pending_drama_id(&self) -> Option<i64> {
        self.pending_drama_id
    }

    /// Returns the drama ID currently playing a muted preview.
    #[must_use]
    pub const fn active_drama_id(&self) -> Option<i64> {
        self.active_drama_id
    }

    /// Records hover entry on `drama_id` and returns an intent token unless suppressed by scrolling.
    pub fn begin_hover(&mut self, drama_id: i64) -> Option<u64> {
        if self.scroll_suppressed {
            return None;
        }
        self.intent_generation = self.intent_generation.saturating_add(1);
        self.pending_drama_id = Some(drama_id);
        Some(self.intent_generation)
    }

    /// Commits a pending hover intent if the token still matches and scrolling has not suppressed it.
    pub fn commit_hover(&mut self, drama_id: i64, generation: u64) -> Option<ActivePreview> {
        if self.scroll_suppressed
            || self.pending_drama_id != Some(drama_id)
            || self.intent_generation != generation
        {
            return None;
        }
        self.active_drama_id = Some(drama_id);
        self.cached_urls.get(&drama_id).map(|url| ActivePreview {
            drama_id,
            proxy_url: url.clone(),
        })
    }

    /// Activates an already-committed drama once its lazy single-item URL resolution returns.
    pub fn activate_if_current(&mut self, drama_id: i64, generation: u64) -> Option<ActivePreview> {
        if self.scroll_suppressed
            || self.intent_generation != generation
            || self.active_drama_id != Some(drama_id)
        {
            return None;
        }
        self.cached_urls.get(&drama_id).map(|url| ActivePreview {
            drama_id,
            proxy_url: url.clone(),
        })
    }

    /// Cancels pending or active preview state when the pointer leaves `drama_id`.
    pub fn end_hover(&mut self, drama_id: i64) -> bool {
        let mut cleared_active = false;
        if self.pending_drama_id == Some(drama_id) {
            self.pending_drama_id = None;
            self.intent_generation = self.intent_generation.saturating_add(1);
        }
        if self.active_drama_id == Some(drama_id) {
            self.active_drama_id = None;
            cleared_active = true;
        }
        cleared_active
    }

    /// Immediately clears active/pending previews and suppresses new hovers while scrolling.
    pub fn on_scroll_start(&mut self) {
        self.scroll_suppressed = true;
        self.pending_drama_id = None;
        self.active_drama_id = None;
        self.intent_generation = self.intent_generation.saturating_add(1);
    }

    /// Re-enables hover preview after scroll settles.
    pub fn on_scroll_end(&mut self) {
        self.scroll_suppressed = false;
    }

    /// Filters `ids` to only those missing from the URL cache, chunked into `<= 20` batches.
    #[must_use]
    pub fn uncached_batches(&self, ids: &[i64]) -> Vec<Vec<i64>> {
        let missing: Vec<i64> = ids
            .iter()
            .copied()
            .filter(|id| !self.cached_urls.contains_key(id))
            .collect();
        Self::chunk_preview_ids(&missing)
    }
}

/// Reactive desktop hover-preview controller enforcing a single active preview across the page.
#[derive(Clone)]
pub struct HoverPreviewController {
    gateway: GatewayHandle,
    machine: Rc<RefCell<HoverPreviewMachine>>,
    active: Signal<Option<ActivePreview>>,
}

impl HoverPreviewController {
    /// Creates a new hover-preview controller bound to `gateway`.
    #[must_use]
    pub fn new(gateway: GatewayHandle) -> Self {
        Self {
            gateway,
            machine: Rc::new(RefCell::new(HoverPreviewMachine::new())),
            active: signal(None),
        }
    }

    /// Returns the reactive signal holding the single active preview, if any.
    #[must_use]
    pub const fn active_preview(&self) -> Signal<Option<ActivePreview>> {
        self.active
    }

    /// Returns the active preview URL for `drama_id` if it is currently the single active card.
    #[must_use]
    pub fn active_url_for(&self, drama_id: i64) -> Option<String> {
        self.active.with(|slot| {
            slot.as_ref()
                .filter(|item| item.drama_id == drama_id)
                .map(|item| item.proxy_url.clone())
        })
    }

    /// Starts the hover-intent timer for `card` on desktop platforms.
    pub fn on_hover_enter(&self, card: &DramaCard) {
        if !is_desktop() {
            return;
        }
        let drama_id = card.id;
        let Some(generation) = self.machine.borrow_mut().begin_hover(drama_id) else {
            return;
        };

        let controller = self.clone();
        drop(set_timeout(
            Duration::from_millis(HOVER_INTENT_DELAY_MS),
            move || {
                controller.commit_or_resolve(drama_id, generation);
            },
        ));
    }

    /// Cancels pending or active preview when the pointer leaves `drama_id`.
    pub fn on_hover_leave(&self, drama_id: i64) {
        let cleared = self.machine.borrow_mut().end_hover(drama_id);
        if cleared {
            self.active.set(None);
        }
    }

    /// Immediately stops any playing preview and suppresses hover triggers during scrolling.
    pub fn on_scroll_start(&self) {
        self.machine.borrow_mut().on_scroll_start();
        self.active.set(None);
    }

    /// Releases scroll suppression so hover previews can resume.
    pub fn on_scroll_end(&self) {
        self.machine.borrow_mut().on_scroll_end();
    }

    /// Prefetches preview URLs for visible cards in strictly `<= 20` ID batches.
    pub fn prefetch_batch(&self, drama_ids: &[i64]) {
        if !is_desktop() {
            return;
        }
        let batches = self.machine.borrow().uncached_batches(drama_ids);
        for batch in batches {
            let gateway = self.gateway.clone();
            let machine = Rc::clone(&self.machine);
            drop(spawn(async move {
                let query = PreviewBatchQuery { drama_ids: batch };
                if let Ok(items) = gateway.api().resolve_previews(query).await {
                    machine.borrow_mut().cache_urls(&items);
                }
            }));
        }
    }

    fn commit_or_resolve(&self, drama_id: i64, generation: u64) {
        let committed = self.machine.borrow_mut().commit_hover(drama_id, generation);
        if let Some(preview) = committed {
            self.active.set(Some(preview));
            return;
        }

        let still_active = self.machine.borrow().active_drama_id() == Some(drama_id);
        if !still_active {
            return;
        }

        let gateway = self.gateway.clone();
        let machine = Rc::clone(&self.machine);
        let active = self.active;
        drop(spawn(async move {
            let query = PreviewBatchQuery {
                drama_ids: vec![drama_id],
            };
            if let Ok(items) = gateway.api().resolve_previews(query).await {
                let resolved = {
                    let mut state = machine.borrow_mut();
                    state.cache_urls(&items);
                    state.activate_if_current(drama_id, generation)
                };
                if let Some(preview) = resolved {
                    active.set(Some(preview));
                }
            }
        }));
    }
}
