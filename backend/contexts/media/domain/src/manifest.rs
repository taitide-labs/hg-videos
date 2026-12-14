//! Obfuscated `.v1` manifest decoding, M3U8 URI rewriting, CDN auth headers, and stream selection.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use hg_contracts_media::VideoCodec;
use url::Url;
use url::form_urlencoded;

use crate::error::MediaDomainError;

const FORMAT_A_MAX_ROUNDS: usize = 4;
const MIN_BASE64_PREFIX_LEN: usize = 8;
const MAX_XOR_PERIOD: usize = 33;
const PLAYBACK_AUTH_MAX_AGE_SECS: i64 = 3600;
const PLAYBACK_TICKET_MARGIN_SECS: i64 = 60;
const KNOWN_HLS_PREFIX: &[u8] =
    b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://tp";
const ENDLIST_MARKER: &str = "#EXT-X-ENDLIST";

/// CDN authorization header configuration for manifest and media segment requests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CdnAuthConfig {
    /// Custom authorization header name.
    pub auth_key: String,
    /// Custom authorization header value.
    pub auth_value: String,
    /// Value attached to `x-cdn-app`.
    pub app: String,
    /// Whether to attach headers to `.m3u8` manifest requests.
    pub m3u8_enabled: bool,
    /// Whether to attach headers to `.ts`, `.m4s`, and `.key` requests.
    pub other_enabled: bool,
}

/// Parsed fMP4 HLS playlist segments for progressive concatenation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fmp4Playlist {
    /// Resolved `#EXT-X-MAP` initialization segment URL.
    pub map_url: String,
    /// Ordered list of resolved media segment URLs.
    pub segment_urls: Vec<String>,
}

/// Strips ASCII whitespace, extracts the leading valid base64 prefix, normalizes padding, and decodes it.
#[must_use]
pub fn decode_base64_prefix(input: &str) -> Option<Vec<u8>> {
    let mut prefix = String::new();
    let mut eq_count: usize = 0;

    for ch in input.chars() {
        if ch.is_ascii_whitespace() {
            continue;
        }
        if eq_count == 0 && (ch.is_ascii_alphanumeric() || ch == '+' || ch == '/') {
            prefix.push(ch);
        } else if ch == '=' && !prefix.is_empty() && eq_count < 2 {
            prefix.push(ch);
            eq_count += 1;
        } else {
            break;
        }
    }

    if prefix.len() < MIN_BASE64_PREFIX_LEN {
        return None;
    }

    match prefix.len() % 4 {
        1 => {
            let _ = prefix.pop();
        }
        2 => prefix.push_str("=="),
        3 => prefix.push('='),
        _ => {}
    }

    BASE64_STANDARD.decode(prefix.as_bytes()).ok()
}

/// Decodes a plaintext or `.v1` obfuscated manifest (Format A multi-round base64 or Format B periodic XOR).
pub fn decode_v1_manifest(raw: &str) -> Result<String, MediaDomainError> {
    if raw.trim().starts_with("#EXTM3U") {
        return Ok(raw.to_owned());
    }

    if let Some(decoded) = try_decode_format_a(raw) {
        return Ok(decoded);
    }

    if let Some(decoded) = try_decode_format_b(raw) {
        return Ok(decoded);
    }

    Err(MediaDomainError::InvalidManifest)
}

fn try_decode_format_a(raw: &str) -> Option<String> {
    let mut current = raw.to_owned();
    for _ in 0..FORMAT_A_MAX_ROUNDS {
        let bytes = decode_base64_prefix(&current)?;
        let text = bytes_to_utf8_lossy(bytes);
        if text.trim_start().starts_with("#EXTM3U") {
            return Some(text);
        }
        current = text;
    }
    None
}

fn try_decode_format_b(raw: &str) -> Option<String> {
    let single = decode_base64_prefix(raw)?;
    let single_prefix = single.get(..KNOWN_HLS_PREFIX.len())?;

    let keystream: Vec<u8> = single_prefix
        .iter()
        .zip(KNOWN_HLS_PREFIX.iter())
        .map(|(&cipher_byte, &plain_byte)| cipher_byte ^ plain_byte)
        .collect();

    let period = find_minimal_period(&keystream)?;
    let key = keystream.get(..period)?;
    let decoded_bytes: Vec<u8> = single
        .iter()
        .zip(key.iter().cycle())
        .map(|(&b, &k)| b ^ k)
        .collect();

    let text = bytes_to_utf8_lossy(decoded_bytes);
    if !text.starts_with("#EXTM3U") {
        return None;
    }

    if let Some(end_pos) = text.find(ENDLIST_MARKER)
        && let Some(truncated) = text.get(..end_pos.saturating_add(ENDLIST_MARKER.len()))
    {
        let mut out = String::with_capacity(truncated.len().saturating_add(1));
        out.push_str(truncated);
        out.push('\n');
        return Some(out);
    }

    Some(text)
}

fn find_minimal_period(keystream: &[u8]) -> Option<usize> {
    let max_period = MAX_XOR_PERIOD.min(keystream.len());
    for period in 1..=max_period {
        let matches = keystream
            .iter()
            .skip(period)
            .zip(keystream.iter())
            .all(|(a, b)| a == b);
        if matches {
            return Some(period);
        }
    }
    None
}

fn bytes_to_utf8_lossy(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(valid) => valid,
        Err(err) => String::from_utf8_lossy(err.as_bytes()).into_owned(),
    }
}

/// Resolves relative URIs against `base_url` and rewrites `#EXT-X-KEY`, `#EXT-X-MAP`, and media segment lines
/// to `{proxy_base}/hls/resource?session={session_id}&url={encoded}`.
#[must_use]
pub fn rewrite_m3u8_uris(m3u8: &str, base_url: &str, proxy_base: &str, session_id: &str) -> String {
    let parsed_base = Url::parse(base_url).ok();
    let trimmed_proxy = proxy_base.trim_end_matches('/');
    let mut out = String::with_capacity(m3u8.len().saturating_mul(2));

    for line in m3u8.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }
        if trimmed.starts_with("#EXT-X-KEY:") || trimmed.starts_with("#EXT-X-MAP:") {
            out.push_str(&rewrite_tag_uri_attr(
                trimmed,
                parsed_base.as_ref(),
                trimmed_proxy,
                session_id,
            ));
        } else if trimmed.starts_with('#') {
            out.push_str(trimmed);
        } else {
            let resolved = resolve_uri(trimmed, parsed_base.as_ref());
            out.push_str(&build_proxy_resource_url(
                trimmed_proxy,
                session_id,
                &resolved,
            ));
        }
        out.push('\n');
    }

    out
}

fn rewrite_tag_uri_attr(
    line: &str,
    base: Option<&Url>,
    proxy_base: &str,
    session_id: &str,
) -> String {
    let Some(uri_start_marker) = line.find("URI=\"") else {
        return line.to_owned();
    };
    let value_start = uri_start_marker.saturating_add(5);
    let Some(rest) = line.get(value_start..) else {
        return line.to_owned();
    };
    let Some(rel_end) = rest.find('"') else {
        return line.to_owned();
    };
    let Some(raw_uri) = rest.get(..rel_end) else {
        return line.to_owned();
    };
    let Some(prefix) = line.get(..value_start) else {
        return line.to_owned();
    };
    let Some(suffix) = rest.get(rel_end..) else {
        return line.to_owned();
    };

    let resolved = resolve_uri(raw_uri, base);
    let proxied = build_proxy_resource_url(proxy_base, session_id, &resolved);
    let mut rebuilt = String::with_capacity(prefix.len() + proxied.len() + suffix.len());
    rebuilt.push_str(prefix);
    rebuilt.push_str(&proxied);
    rebuilt.push_str(suffix);
    rebuilt
}

fn resolve_uri(uri: &str, base: Option<&Url>) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_owned();
    }
    if let Some(base_url) = base
        && let Ok(joined) = base_url.join(uri)
    {
        return joined.into();
    }
    uri.to_owned()
}

fn build_proxy_resource_url(proxy_base: &str, session_id: &str, resolved_url: &str) -> String {
    let encoded_session: String = form_urlencoded::byte_serialize(session_id.as_bytes()).collect();
    let encoded_url: String = form_urlencoded::byte_serialize(resolved_url.as_bytes()).collect();
    format!("{proxy_base}/hls/resource?session={encoded_session}&url={encoded_url}")
}

/// Extracts `#EXT-X-MAP` and media segment URLs from an fMP4 HLS playlist.
#[must_use]
pub fn parse_fmp4_playlist(m3u8: &str, base_url: &str) -> Option<Fmp4Playlist> {
    let parsed_base = Url::parse(base_url).ok();
    let mut map_url: Option<String> = None;
    let mut segment_urls = Vec::new();

    for line in m3u8.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("#EXT-X-MAP:") {
            if let Some(raw_uri) = extract_quoted_uri(trimmed) {
                map_url = Some(resolve_uri(raw_uri, parsed_base.as_ref()));
            }
        } else if !trimmed.starts_with('#') {
            segment_urls.push(resolve_uri(trimmed, parsed_base.as_ref()));
        }
    }

    let resolved_map = map_url?;
    if segment_urls.is_empty() {
        return None;
    }

    Some(Fmp4Playlist {
        map_url: resolved_map,
        segment_urls,
    })
}

fn extract_quoted_uri(line: &str) -> Option<&str> {
    let marker = line.find("URI=\"")?;
    let rest = line.get(marker.saturating_add(5)..)?;
    let end = rest.find('"')?;
    rest.get(..end)
}

/// Computes CDN authorization headers for `url` based on its extension and `cfg`.
#[must_use]
pub fn cdn_headers_for_url(url: &str, cfg: &CdnAuthConfig) -> Vec<(String, String)> {
    let path_only = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();

    let enabled = if path_only.ends_with(".m3u8") {
        cfg.m3u8_enabled
    } else if path_only.ends_with(".ts")
        || path_only.ends_with(".m4s")
        || path_only.ends_with(".key")
    {
        cfg.other_enabled
    } else {
        false
    };

    if !enabled {
        return Vec::new();
    }

    let mut headers = Vec::with_capacity(2);
    if !cfg.auth_key.is_empty() {
        headers.push((cfg.auth_key.clone(), cfg.auth_value.clone()));
    }
    if !cfg.app.is_empty() {
        headers.push(("x-cdn-app".to_owned(), cfg.app.clone()));
    }
    headers
}

/// Extracts the 9..=11 digit Unix timestamp issued-at value after `auth_key=` and before `-`.
#[must_use]
pub fn extract_auth_key_issued_at(url: &str) -> Option<i64> {
    let marker = url.find("auth_key=")?;
    let after = url.get(marker.saturating_add(9)..)?;
    let dash = after.find('-')?;
    let digits = after.get(..dash)?;
    if !(9..=11).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i64>().ok()
}

/// Returns `true` if `url` is older than 3600s or within 60s of `ticket_ts_secs`.
#[must_use]
pub fn is_playback_url_stale(url: &str, ticket_ts_secs: Option<i64>, now_secs: i64) -> bool {
    if let Some(issued_at) = extract_auth_key_issued_at(url)
        && now_secs.saturating_sub(issued_at) > PLAYBACK_AUTH_MAX_AGE_SECS
    {
        return true;
    }
    if let Some(ticket_ts) = ticket_ts_secs
        && now_secs.saturating_add(PLAYBACK_TICKET_MARGIN_SECS) >= ticket_ts
    {
        return true;
    }
    false
}

/// Selects the preferred playback stream: HEVC fMP4 when supported and non-empty, otherwise H.264 TS.
#[must_use]
pub fn select_codec_stream(
    hevc_url: &str,
    main_url: &str,
    supports_hevc: bool,
) -> Option<(VideoCodec, String)> {
    let hevc = hevc_url.trim();
    let main = main_url.trim();

    if supports_hevc && !hevc.is_empty() {
        return Some((VideoCodec::HevcFmp4, hevc.to_owned()));
    }
    if !main.is_empty() {
        return Some((VideoCodec::H264Ts, main.to_owned()));
    }
    None
}
