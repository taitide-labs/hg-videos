//! Pure dislike rules and tag-combination filter domain operations.

use hg_contracts_core::ContractError;
use hg_contracts_library::{DislikeRules, DislikeTagFilter};

const FNV1A_128_OFFSET_BASIS: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const FNV1A_128_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

/// Trims whitespace, drops empty entries, sorts deterministically, and deduplicates tags.
#[must_use]
pub fn normalize_tag_combo(tags: Vec<String>) -> Vec<String> {
    let mut normalized: Vec<String> = tags
        .into_iter()
        .map(|tag| tag.trim().to_owned())
        .filter(|tag| !tag.is_empty())
        .collect();
    normalized.sort();
    normalized.dedup();
    normalized
}

/// Computes a deterministic, collision-resistant rule ID from a normalized tag list.
#[must_use]
pub fn make_tag_filter_id(normalized_tags: &[String]) -> String {
    let mut hash = FNV1A_128_OFFSET_BASIS;
    for tag in normalized_tags {
        let len_bytes = (tag.len() as u64).to_le_bytes();
        for byte in len_bytes {
            hash ^= u128::from(byte);
            hash = hash.wrapping_mul(FNV1A_128_PRIME);
        }
        for byte in tag.as_bytes() {
            hash ^= u128::from(*byte);
            hash = hash.wrapping_mul(FNV1A_128_PRIME);
        }
    }
    format!("tf-{hash:032x}")
}

/// Returns a new `DislikeRules` with `drama_id` added idempotently.
#[must_use]
pub fn add_drama_dislike(rules: &DislikeRules, drama_id: i64) -> DislikeRules {
    let mut next = rules.clone();
    if !next.drama_ids.contains(&drama_id) {
        next.drama_ids.push(drama_id);
    }
    next
}

/// Returns a new `DislikeRules` with `drama_id` removed.
#[must_use]
pub fn remove_drama_dislike(rules: &DislikeRules, drama_id: i64) -> DislikeRules {
    let mut next = rules.clone();
    next.drama_ids.retain(|id| *id != drama_id);
    next
}

/// Adds a normalized single-tag or multi-tag combination filter idempotently.
///
/// Returns `ContractError::InvalidInput` if no non-empty tags remain after normalization.
pub fn add_tag_filter(
    rules: &DislikeRules,
    tags: Vec<String>,
) -> Result<(DislikeRules, DislikeTagFilter), ContractError> {
    let normalized = normalize_tag_combo(tags);
    if normalized.is_empty() {
        return Err(ContractError::InvalidInput(
            "屏蔽标签组合不能为空".to_owned(),
        ));
    }

    let id = make_tag_filter_id(&normalized);
    if let Some(existing) = rules
        .tag_filters
        .iter()
        .find(|filter| filter.id == id || filter.tags == normalized)
    {
        return Ok((rules.clone(), existing.clone()));
    }

    let filter = DislikeTagFilter {
        id,
        tags: normalized,
    };
    let mut next = rules.clone();
    next.tag_filters.push(filter.clone());
    Ok((next, filter))
}

/// Returns a new `DislikeRules` with the matching tag filter removed.
#[must_use]
pub fn remove_tag_filter(rules: &DislikeRules, filter_id: &str) -> DislikeRules {
    let mut next = rules.clone();
    next.tag_filters.retain(|filter| filter.id != filter_id);
    next
}
