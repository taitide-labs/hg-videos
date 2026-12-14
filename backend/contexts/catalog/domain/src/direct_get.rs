//! Direct public GET whitelist, canonicalization, and dynamic-channel sort detection.

use std::collections::HashSet;

use url::form_urlencoded;

/// Exact static paths eligible for direct public GET without gateway wrapping.
const DIRECT_GET_EXACT_PATHS: [&str; 4] = [
    "/api/search/hot",
    "/api/search/tags/hot",
    "/api/search/suggest",
    "/api/videos",
];

/// Prefix for category routes eligible for direct public GET.
const CATEGORY_ROUTE_PREFIX: &str = "/api/videos/category/";

/// Maximum character length allowed for `q` query parameter on direct public GET.
const MAX_QUERY_TEXT_CHARS: usize = 200;

/// Returns true if `path_with_query` is eligible for direct unencrypted public GET.
#[must_use]
pub fn is_direct_public_get_eligible(path_with_query: &str) -> bool {
    if path_with_query.contains(';') {
        return false;
    }

    let (path, query) = split_path_and_query(path_with_query);
    if !is_whitelisted_path(path) {
        return false;
    }

    match query {
        None | Some("") => true,
        Some(raw_query) => validate_query_params(raw_query),
    }
}

/// Canonicalizes a public API path by sorting query parameters ascending by key name.
#[must_use]
pub fn canonicalize_public_path(path_with_query: &str) -> String {
    let (path, query) = split_path_and_query(path_with_query);
    let Some(raw_query) = query else {
        return path.to_owned();
    };
    if raw_query.is_empty() {
        return path.to_owned();
    }

    let mut pairs: Vec<(&str, &str)> = raw_query
        .split('&')
        .filter(|segment| !segment.is_empty())
        .map(|segment| match segment.split_once('=') {
            Some((key, _)) => (key, segment),
            None => (segment, segment),
        })
        .collect();

    if pairs.is_empty() {
        return path.to_owned();
    }

    pairs.sort_by(|left, right| left.0.cmp(right.0).then_with(|| left.1.cmp(right.1)));

    let sorted_query: Vec<&str> = pairs.into_iter().map(|(_, segment)| segment).collect();
    format!("{path}?{}", sorted_query.join("&"))
}

/// Returns true when the query requests a non-deterministic sort (`random` or `rand`)
/// that must route through the dynamic encrypted channel.
#[must_use]
pub fn requires_dynamic_channel_for_sort(path_with_query: &str) -> bool {
    let (_, query) = split_path_and_query(path_with_query);
    let Some(raw_query) = query else {
        return false;
    };

    form_urlencoded::parse(raw_query.as_bytes())
        .any(|(key, value)| key == "sort" && matches!(value.as_ref(), "random" | "rand"))
}

fn split_path_and_query(path_with_query: &str) -> (&str, Option<&str>) {
    match path_with_query.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (path_with_query, None),
    }
}

fn is_whitelisted_path(path: &str) -> bool {
    if DIRECT_GET_EXACT_PATHS.contains(&path) {
        return true;
    }

    let Some(slug) = path.strip_prefix(CATEGORY_ROUTE_PREFIX) else {
        return false;
    };

    !slug.is_empty()
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn validate_query_params(raw_query: &str) -> bool {
    let mut seen_keys = HashSet::new();

    for segment in raw_query.split('&') {
        let Some((key, raw_value)) = segment.split_once('=') else {
            return false;
        };
        if key.is_empty() || !seen_keys.insert(key) {
            return false;
        }
        if !validate_single_param(key, raw_value) {
            return false;
        }
    }

    true
}

fn validate_single_param(key: &str, raw_value: &str) -> bool {
    match key {
        "type" => is_valid_token(raw_value),
        "sort" => is_valid_token(raw_value) && !matches!(raw_value, "popular" | "random" | "rand"),
        "page" | "size" | "cate_id" | "user_id" => is_positive_int_1_to_10_digits(raw_value),
        "is_original" => matches!(raw_value, "0" | "1"),
        "q" => is_valid_search_query(raw_value),
        _ => false,
    }
}

fn is_valid_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn is_positive_int_1_to_10_digits(value: &str) -> bool {
    let bytes = value.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    if bytes.len() > 10 || !matches!(first, b'1'..=b'9') {
        return false;
    }
    bytes.iter().all(u8::is_ascii_digit)
}

fn is_valid_search_query(raw_value: &str) -> bool {
    let decoded: String = form_urlencoded::parse(format!("q={raw_value}").as_bytes())
        .next()
        .map_or_else(|| raw_value.to_owned(), |(_, val)| val.into_owned());

    decoded.chars().count() <= MAX_QUERY_TEXT_CHARS && !decoded.chars().any(char::is_control)
}
