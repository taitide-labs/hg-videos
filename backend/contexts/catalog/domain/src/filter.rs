//! Local dislike filtering and bounded filter-refill state machine.

use hg_contracts_catalog::{CatalogFeedPage, DramaCard};
use hg_contracts_core::PageInfo;
use hg_contracts_library::DislikeRules;

/// Returns true if a drama should be hidden by local dislike rules.
///
/// A drama is hidden when its `drama_id` is explicitly disliked OR when ANY
/// non-empty `DislikeTagFilter` has EVERY tag present in `tags`.
#[must_use]
pub fn is_drama_hidden(drama_id: i64, tags: &[String], rules: &DislikeRules) -> bool {
    if rules.drama_ids.contains(&drama_id) {
        return true;
    }

    rules.tag_filters.iter().any(|filter| {
        !filter.tags.is_empty()
            && filter
                .tags
                .iter()
                .all(|required| tags.iter().any(|candidate| candidate == required))
    })
}

/// Pure bounded filter-refill state machine for paginated catalog feeds.
#[derive(Debug, Clone)]
pub struct FilterRefillAccumulator {
    /// Target minimum number of visible cards to collect.
    pub target_visible_count: usize,
    /// Maximum upstream pages allowed to fetch in one refill cycle.
    pub max_refill_pages: u32,
    /// Count of upstream pages fetched so far.
    pub fetched_pages: u32,
    /// Count of drama cards filtered out across fetched pages.
    pub filtered_out_count: usize,
    /// Accumulated visible drama cards.
    pub visible: Vec<DramaCard>,
    last_page_info: PageInfo,
}

impl FilterRefillAccumulator {
    /// Creates a new bounded filter-refill accumulator.
    #[must_use]
    pub fn new(target_visible_count: usize, max_refill_pages: u32) -> Self {
        Self {
            target_visible_count,
            max_refill_pages,
            fetched_pages: 0,
            filtered_out_count: 0,
            visible: Vec::new(),
            last_page_info: PageInfo::default(),
        }
    }

    /// Ingests one upstream page, applying local dislike rules and updating counters.
    pub fn ingest_page(
        &mut self,
        items: Vec<DramaCard>,
        page_info: PageInfo,
        rules: &DislikeRules,
    ) {
        self.fetched_pages = self.fetched_pages.saturating_add(1);
        self.last_page_info = page_info;

        for card in items {
            if is_drama_hidden(card.id, &card.tags, rules) {
                self.filtered_out_count = self.filtered_out_count.saturating_add(1);
            } else {
                self.visible.push(card);
            }
        }
    }

    /// Returns true if another upstream page should be fetched.
    ///
    /// Stops when `visible.len() >= target_visible_count`, when
    /// `fetched_pages >= max_refill_pages`, or when `!page_info.has_more()`.
    #[must_use]
    pub fn should_fetch_next(&self, page_info: PageInfo) -> bool {
        self.visible.len() < self.target_visible_count
            && self.fetched_pages < self.max_refill_pages
            && page_info.has_more()
    }

    /// Consumes the accumulator into a `CatalogFeedPage` contract payload.
    #[must_use]
    pub fn into_feed_page(self) -> CatalogFeedPage {
        let exhausted = !self.last_page_info.has_more()
            || (self.fetched_pages >= self.max_refill_pages
                && self.visible.len() < self.target_visible_count);

        CatalogFeedPage {
            items: self.visible,
            page_info: self.last_page_info,
            fetched_pages: self.fetched_pages,
            exhausted,
            filtered_out_count: self.filtered_out_count,
        }
    }
}
