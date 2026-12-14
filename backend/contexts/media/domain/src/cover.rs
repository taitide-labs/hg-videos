//! Encrypted cover image decryption, RIFF WebP truncation, fetch routing, and renewal detection.

use aes::Aes128;
use cbc::Decryptor;
use cbc::cipher::{BlockModeDecrypt, KeyIvInit};
use sha2::{Digest as _, Sha256};
use url::Url;

use crate::error::MediaDomainError;

/// Default image origin for relative cover paths.
pub const DEFAULT_IMAGE_ORIGIN: &str = "https://pic.hfdqcn.cn";

/// AES-128-CBC key for encrypted cover assets.
pub const COVER_AES_KEY: &[u8; 16] = b"f5d965df75336270";

/// AES-128-CBC IV for encrypted cover assets.
pub const COVER_AES_IV: &[u8; 16] = b"97b60394abc2fbe1";

const WEBP_CANDIDATE_ORIGIN: &str = "https://new2.hfdqcn.cn";
const IMAGE_RENEWAL_MARGIN_SECS: i64 = 300;
const WEBP_ALLOWED_HOSTS: [&str; 5] = [
    "pic.hfdqcn.cn",
    "new.hfdqcn.cn",
    "image.hfdqcn.cn",
    "pic.aluxvl.cn",
    "huangguoai.com",
];

/// Ordered upstream fetch plan for a cover image URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverFetchPlan {
    /// First URL to attempt (may be a WebP CDN candidate).
    pub primary_url: String,
    /// Optional fallback origin URL when `primary_url` is a WebP candidate.
    pub fallback_url: Option<String>,
}

impl CoverFetchPlan {
    /// Builds a fetch plan for `raw_url`: `.jpg`/`.jpeg` go direct to origin; `.png`/`.bmp` try the
    /// whitelisted WebP candidate first with fallback to origin.
    pub fn from_url(raw_url: &str) -> Result<Self, MediaDomainError> {
        let parsed =
            Url::parse(raw_url).map_err(|_| MediaDomainError::InvalidUrl(raw_url.to_owned()))?;
        let lower_path = parsed.path().to_ascii_lowercase();

        if lower_path.ends_with(".jpg") || lower_path.ends_with(".jpeg") {
            return Ok(Self {
                primary_url: raw_url.to_owned(),
                fallback_url: None,
            });
        }

        if (lower_path.ends_with(".png") || lower_path.ends_with(".bmp"))
            && is_webp_candidate_eligible(&parsed)
        {
            let webp_url = format!("{WEBP_CANDIDATE_ORIGIN}{}.webp", parsed.path());
            return Ok(Self {
                primary_url: webp_url,
                fallback_url: Some(raw_url.to_owned()),
            });
        }

        Ok(Self {
            primary_url: raw_url.to_owned(),
            fallback_url: None,
        })
    }
}

fn is_webp_candidate_eligible(parsed: &Url) -> bool {
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }

    let Some(host) = parsed.host_str() else {
        return false;
    };
    let lower_host = host.to_ascii_lowercase();
    if !WEBP_ALLOWED_HOSTS.contains(&lower_host.as_str()) {
        return false;
    }

    let path = parsed.path();
    if path.starts_with("/static/") || path.contains("/static/") {
        return false;
    }
    if lower_host == "huangguoai.com" && path.starts_with("/upload/") {
        return false;
    }

    true
}

/// Sniffs plaintext image MIME types (WebP, PNG, GIF). Deliberately skips JPEG to avoid false positives on ciphertext.
#[must_use]
pub fn sniff_plain_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() < 12 {
        return None;
    }
    if bytes.get(0..4) == Some(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some("image/webp");
    }
    if bytes.get(0..8) == Some(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.get(0..6) == Some(b"GIF87a") || bytes.get(0..6) == Some(b"GIF89a") {
        return Some("image/gif");
    }
    None
}

/// Detects decrypted image MIME types including JPEG.
#[must_use]
pub fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if let Some(mime) = sniff_plain_image_mime(bytes) {
        return Some(mime);
    }
    if bytes.get(0..3) == Some(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    None
}

/// Decrypts AES-128-CBC ciphertext block-by-block with no padding removal.
pub fn decrypt_aes128_cbc_nopadding(
    cipher: &[u8],
    key: &[u8; 16],
    iv: &[u8; 16],
) -> Result<Vec<u8>, MediaDomainError> {
    if cipher.is_empty() || !cipher.len().is_multiple_of(16) {
        return Err(MediaDomainError::InvalidCiphertextLength(cipher.len()));
    }

    let mut decryptor = Decryptor::<Aes128>::new(key.into(), iv.into());
    let mut output = Vec::with_capacity(cipher.len());

    let (blocks, _) = cipher.as_chunks::<16>();
    for chunk in blocks {
        let mut block = (*chunk).into();
        decryptor.decrypt_block(&mut block);
        output.extend_from_slice(block.as_slice());
    }

    Ok(output)
}

/// Truncates trailing AES block padding from a RIFF WebP buffer according to the RIFF payload length header.
#[must_use]
pub fn truncate_riff_webp(bytes: &[u8]) -> Vec<u8> {
    if bytes.get(0..4) == Some(b"RIFF")
        && bytes.get(8..12) == Some(b"WEBP")
        && let Some(size_slice) = bytes.get(4..8)
        && let Ok(size_arr) = <[u8; 4]>::try_from(size_slice)
    {
        let payload = usize::try_from(u32::from_le_bytes(size_arr)).unwrap_or(usize::MAX);
        if let Some(end) = payload.checked_add(8)
            && end <= bytes.len()
            && let Some(trimmed) = bytes.get(..end)
        {
            return trimmed.to_vec();
        }
    }
    bytes.to_vec()
}

/// Returns decrypted cover bytes and detected MIME type, passing through plaintext WebP/PNG/GIF directly.
pub fn decrypt_cover_bytes(raw: &[u8]) -> Result<(Vec<u8>, &'static str), MediaDomainError> {
    if let Some(mime) = sniff_plain_image_mime(raw) {
        return Ok((raw.to_vec(), mime));
    }

    let plain = decrypt_aes128_cbc_nopadding(raw, COVER_AES_KEY, COVER_AES_IV)?;
    let mime = detect_image_mime(&plain).ok_or(MediaDomainError::UnknownImageFormat)?;
    let normalized = if mime == "image/webp" {
        truncate_riff_webp(&plain)
    } else {
        plain
    };

    Ok((normalized, mime))
}

/// Computes the deterministic lowercase SHA-256 hex digest for a payload or cache key.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

/// Returns `true` if `url` belongs to `image_origin`, carries an `auth_key` matching `^(\d+)-0-0-[a-f0-9]{32}$`,
/// and is within 300s of expiry relative to `now_secs`.
#[must_use]
pub fn needs_image_renewal(url: &str, image_origin: &str, now_secs: i64) -> bool {
    let Ok(parsed_url) = Url::parse(url) else {
        return false;
    };
    let Ok(parsed_origin) = Url::parse(image_origin) else {
        return false;
    };
    if parsed_url.origin() != parsed_origin.origin() {
        return false;
    }

    let Some((_, auth_key)) = parsed_url.query_pairs().find(|(k, _)| k == "auth_key") else {
        return false;
    };

    let Some(expiry_secs) = parse_image_auth_key_expiry(&auth_key) else {
        return false;
    };

    now_secs.saturating_add(IMAGE_RENEWAL_MARGIN_SECS) >= expiry_secs
}

fn parse_image_auth_key_expiry(auth_key: &str) -> Option<i64> {
    let mut parts = auth_key.split('-');
    let ts_str = parts.next()?;
    let zero_a = parts.next()?;
    let zero_b = parts.next()?;
    let hash = parts.next()?;
    if parts.next().is_some() {
        return None;
    }

    if zero_a != "0" || zero_b != "0" || ts_str.is_empty() || hash.len() != 32 {
        return None;
    }
    if !ts_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !hash
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }

    ts_str.parse::<i64>().ok()
}
