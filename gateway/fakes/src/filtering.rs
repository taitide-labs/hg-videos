//! Local dislike matching and bounded filter-refill pagination helpers.

use hg_contracts_catalog::{CatalogFeedPage, DramaCard};
use hg_contracts_core::{PageInfo, PageRequest};
use hg_contracts_library::DislikeRules;

/// Returns `true` if `card` should be hidden by explicit drama dislike or tag-combo rules.
#[must_use]
pub fn matches_dislikes(card: &DramaCard, rules: &DislikeRules) -> bool {
    if rules.drama_ids.contains(&card.id) {
        return true;
    }
    rules.tag_filters.iter().any(|filter| {
        !filter.tags.is_empty()
            && filter
                .tags
                .iter()
                .all(|required| card.tags.iter().any(|tag| tag == required))
    })
}

/// Paginates an ordered slice of cards while applying local dislike filtering and bounded refill.
#[must_use]
pub fn paginate_and_filter(
    source: &[DramaCard],
    rules: &DislikeRules,
    page: PageRequest,
    target_visible_count: usize,
    max_refill_pages: u32,
) -> CatalogFeedPage {
    let page_size_usize = usize::try_from(page.size.max(1)).unwrap_or(24);
    let total = u64::try_from(source.len()).unwrap_or(u64::MAX);
    let total_pages = if source.is_empty() {
        0
    } else {
        u32::try_from(source.len().div_ceil(page_size_usize)).unwrap_or(u32::MAX)
    };

    if total_pages == 0 || page.page > total_pages {
        return CatalogFeedPage {
            items: Vec::new(),
            page_info: PageInfo {
                page: page.page.max(1),
                pages: total_pages,
                size: page.size.max(1),
                total,
            },
            fetched_pages: 0,
            exhausted: true,
            filtered_out_count: 0,
        };
    }

    let mut current_page = page.page.max(1);
    let refill_budget = max_refill_pages.max(1);
    let mut visible = Vec::new();
    let mut filtered_out_count = 0_usize;
    let mut fetched_pages = 0_u32;
    let mut last_page_info = PageInfo {
        page: current_page,
        pages: total_pages,
        size: page.size.max(1),
        total,
    };

    while fetched_pages < refill_budget && current_page <= total_pages {
        let start = usize::try_from(current_page.saturating_sub(1))
            .unwrap_or(0)
            .saturating_mul(page_size_usize);
        let end = start.saturating_add(page_size_usize).min(source.len());
        let slice = source.get(start..end).unwrap_or(&[]);

        for card in slice {
            if matches_dislikes(card, rules) {
                filtered_out_count = filtered_out_count.saturating_add(1);
            } else {
                visible.push(card.clone());
            }
        }

        fetched_pages = fetched_pages.saturating_add(1);
        last_page_info = PageInfo {
            page: current_page,
            pages: total_pages,
            size: page.size.max(1),
            total,
        };

        if visible.len() >= target_visible_count || !last_page_info.has_more() {
            break;
        }
        current_page = current_page.saturating_add(1);
    }

    let exhausted = !last_page_info.has_more()
        || (target_visible_count > 0 && visible.len() < target_visible_count);

    CatalogFeedPage {
        items: visible,
        page_info: last_page_info,
        fetched_pages,
        exhausted,
        filtered_out_count,
    }
}
