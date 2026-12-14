//! Media pure domain decoders for v1 manifests, covers, and buckets.

pub mod buckets;
pub mod cover;
pub mod error;
pub mod manifest;

pub use buckets::{compute_bucket_5min, compute_bucket_30min, is_ticket_fresh};
pub use cover::{
    COVER_AES_IV, COVER_AES_KEY, CoverFetchPlan, DEFAULT_IMAGE_ORIGIN,
    decrypt_aes128_cbc_nopadding, decrypt_cover_bytes, detect_image_mime, needs_image_renewal,
    sha256_hex, sniff_plain_image_mime, truncate_riff_webp,
};
pub use error::MediaDomainError;
pub use manifest::{
    CdnAuthConfig, Fmp4Playlist, cdn_headers_for_url, decode_base64_prefix, decode_v1_manifest,
    extract_auth_key_issued_at, is_playback_url_stale, parse_fmp4_playlist, rewrite_m3u8_uris,
    select_codec_stream,
};
