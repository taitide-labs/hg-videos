//! Golden fixture replay and property-based test cases for `hg-media-domain`.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use hg_contracts_media::VideoCodec;
use hg_media_domain::{
    COVER_AES_IV, COVER_AES_KEY, CdnAuthConfig, CoverFetchPlan, DEFAULT_IMAGE_ORIGIN,
    cdn_headers_for_url, compute_bucket_5min, compute_bucket_30min, decode_base64_prefix,
    decode_v1_manifest, decrypt_aes128_cbc_nopadding, decrypt_cover_bytes,
    extract_auth_key_issued_at, is_playback_url_stale, is_ticket_fresh, needs_image_renewal,
    parse_fmp4_playlist, rewrite_m3u8_uris, select_codec_stream, sha256_hex,
    sniff_plain_image_mime, truncate_riff_webp,
};
use proptest::prelude::*;

const MANIFEST_JSON: &str = include_str!("../../../../../fixtures/upstream/manifest.json");
const COVER_WEBP_ENC: &[u8] = include_bytes!("../../../../../fixtures/upstream/cover.webp.enc");
const TS_SEGMENT_HEAD_ENC: &[u8] =
    include_bytes!("../../../../../fixtures/upstream/ts-segment-head.enc");
const PLAYLIST_SAMPLE: &str = include_str!("../../../../../fixtures/upstream/playlist-sample.m3u8");
const HEVC_PLAYLIST_SAMPLE: &str =
    include_str!("../../../../../fixtures/upstream/hevc-playlist-sample.m3u8");

fn extract_json_string_field<'a>(json: &'a str, field: &str) -> &'a str {
    let needle = format!("\"{field}\": \"");
    let start = json.find(&needle).expect("json field missing") + needle.len();
    let rest = json.get(start..).expect("json slice out of bounds");
    let end = rest.find('"').expect("closing quote missing");
    rest.get(..end).expect("field value out of bounds")
}

#[test]
fn golden_cover_webp_decryption_and_riff_truncation() {
    let expected_mime = extract_json_string_field(MANIFEST_JSON, "expectedMime");
    let expected_sha = extract_json_string_field(MANIFEST_JSON, "expectedPlainSha256");

    assert_eq!(expected_mime, "image/webp");
    assert_eq!(
        expected_sha,
        "a081860ee2295dfbfbf97e9c4ad359728290d1d100118e98a4c600147628079b"
    );
    assert_eq!(sniff_plain_image_mime(COVER_WEBP_ENC), None);

    let raw_plain = decrypt_aes128_cbc_nopadding(COVER_WEBP_ENC, COVER_AES_KEY, COVER_AES_IV)
        .expect("raw aes decrypt must succeed");
    assert_eq!(raw_plain.len(), COVER_WEBP_ENC.len());
    assert_eq!(sha256_hex(&raw_plain), expected_sha);

    let (plain, mime) = decrypt_cover_bytes(COVER_WEBP_ENC).expect("cover decrypt must succeed");
    assert_eq!(mime, expected_mime);
    assert_eq!(plain, truncate_riff_webp(&raw_plain));

    let riff_size_bytes =
        <[u8; 4]>::try_from(plain.get(4..8).expect("riff size bytes")).expect("4-byte riff size");
    let riff_end = usize::try_from(u32::from_le_bytes(riff_size_bytes)).expect("usize") + 8;
    assert_eq!(plain.len(), riff_end);
    assert_eq!(plain.len(), 180_428);
    assert!(plain.len() < COVER_WEBP_ENC.len());
}

#[test]
fn golden_ts_segment_head_decryption_and_sync_bytes() {
    let key_b64 = extract_json_string_field(MANIFEST_JSON, "keyBase64");
    let iv_hex = extract_json_string_field(MANIFEST_JSON, "ivHex");
    let expected_sha = "fec93cc81ee491ecd585c5424d630c2130e35fdf2ed77f502c53225a4f31df42";
    assert!(MANIFEST_JSON.contains(expected_sha));

    let key_vec = BASE64_STANDARD.decode(key_b64).expect("key base64");
    let key = <[u8; 16]>::try_from(key_vec.as_slice()).expect("16-byte key");
    let iv_vec = hex::decode(iv_hex).expect("iv hex");
    let iv = <[u8; 16]>::try_from(iv_vec.as_slice()).expect("16-byte iv");

    let plain = decrypt_aes128_cbc_nopadding(TS_SEGMENT_HEAD_ENC, &key, &iv)
        .expect("ts segment decrypt must succeed");
    assert_eq!(sha256_hex(&plain), expected_sha);

    for offset in [0usize, 188, 376, 564] {
        assert_eq!(
            plain.get(offset).copied(),
            Some(0x47),
            "MPEG-TS sync byte missing at offset {offset}"
        );
    }
}

#[test]
fn golden_playlists_rewriting_and_fmp4_parsing() {
    let decoded = decode_v1_manifest(PLAYLIST_SAMPLE).expect("plaintext playlist");
    assert_eq!(decoded, PLAYLIST_SAMPLE);

    let rewritten = rewrite_m3u8_uris(
        PLAYLIST_SAMPLE,
        "https://tp1.hfdqcn.cn/videos5/079c/index.m3u8",
        "http://127.0.0.1:8080",
        "sess-1",
    );
    assert!(rewritten.contains(
        "#EXT-X-KEY:METHOD=AES-128,URI=\"http://127.0.0.1:8080/hls/resource?session=sess-1&url=https%3A%2F%2Ftp1.hfdqcn.cn%2Fvideos5%2F079c5056c5c6da0409ad654cc691ccfd%2Fcrypt.key"
    ));
    assert!(rewritten.contains(
        "http://127.0.0.1:8080/hls/resource?session=sess-1&url=https%3A%2F%2Ftp1.hfdqcn.cn%2Fvideos5%2F079c5056c5c6da0409ad654cc691ccfd%2F079c5056c5c6da0409ad654cc691ccfd0.ts"
    ));

    let hevc_rewritten = rewrite_m3u8_uris(
        HEVC_PLAYLIST_SAMPLE,
        "https://tp1.hfdqcn.cn/hc230/m3u8-v5/187/index.m3u8",
        "http://127.0.0.1:8080",
        "sess-2",
    );
    assert!(hevc_rewritten.contains(
        "#EXT-X-MAP:URI=\"http://127.0.0.1:8080/hls/resource?session=sess-2&url=https%3A%2F%2Ftp1.hfdqcn.cn%2Fhc230%2Fm3u8-v5%2F187%2F187705998f3015da6f49e613dda4016b%2F82be_0.m4s"
    ));

    let parsed = parse_fmp4_playlist(
        HEVC_PLAYLIST_SAMPLE,
        "https://tp1.hfdqcn.cn/hc230/m3u8-v5/187/index.m3u8",
    )
    .expect("fmp4 playlist must parse");
    assert!(parsed.map_url.contains("82be_0.m4s"));
    assert_eq!(parsed.segment_urls.len(), 137);

    let first_seg = parsed.segment_urls.first().expect("first segment");
    assert_eq!(extract_auth_key_issued_at(first_seg), Some(1_797_009_011));
    assert!(!is_playback_url_stale(
        first_seg,
        None,
        1_797_009_011 + 3600
    ));
    assert!(is_playback_url_stale(first_seg, None, 1_797_009_011 + 3601));
    assert!(is_playback_url_stale(
        first_seg,
        Some(1_797_009_100),
        1_797_009_040
    ));
}

#[test]
fn buckets_cdn_headers_codec_and_renewal_rules() {
    assert_eq!(compute_bucket_5min(0), 0);
    assert_eq!(compute_bucket_5min(299_999), 0);
    assert_eq!(compute_bucket_5min(300_000), 1);
    assert_eq!(compute_bucket_5min(-1), -1);

    assert_eq!(compute_bucket_30min(1_799_999), 0);
    assert_eq!(compute_bucket_30min(1_800_000), 1);

    assert!(is_ticket_fresh(1_000, 939_999));
    assert!(!is_ticket_fresh(1_000, 940_000));

    let cfg = CdnAuthConfig {
        auth_key: "x-cdn-auth".to_owned(),
        auth_value: "secret-val".to_owned(),
        app: "hg-desktop".to_owned(),
        m3u8_enabled: true,
        other_enabled: false,
    };
    assert_eq!(
        cdn_headers_for_url("https://cdn.example/a.m3u8?k=1#frag", &cfg),
        vec![
            ("x-cdn-auth".to_owned(), "secret-val".to_owned()),
            ("x-cdn-app".to_owned(), "hg-desktop".to_owned()),
        ]
    );
    assert!(cdn_headers_for_url("https://cdn.example/a.ts?k=1", &cfg).is_empty());

    assert_eq!(
        select_codec_stream("https://a/hevc.m3u8", "https://a/main.m3u8", true),
        Some((VideoCodec::HevcFmp4, "https://a/hevc.m3u8".to_owned()))
    );
    assert_eq!(
        select_codec_stream("https://a/hevc.m3u8", "https://a/main.m3u8", false),
        Some((VideoCodec::H264Ts, "https://a/main.m3u8".to_owned()))
    );
    assert_eq!(
        select_codec_stream("   ", "https://a/main.m3u8", true),
        Some((VideoCodec::H264Ts, "https://a/main.m3u8".to_owned()))
    );

    assert_eq!(
        sniff_plain_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0, 0, 0, 0, 0]),
        None
    );

    let url = format!(
        "{DEFAULT_IMAGE_ORIGIN}/img/1.jpg?auth_key=2000-0-0-0123456789abcdef0123456789abcdef"
    );
    assert!(!needs_image_renewal(&url, DEFAULT_IMAGE_ORIGIN, 1699));
    assert!(needs_image_renewal(&url, DEFAULT_IMAGE_ORIGIN, 1700));
    assert!(!needs_image_renewal(
        &url,
        "https://other.example.com",
        1900
    ));
}

#[test]
fn base64_prefix_handles_whitespace_and_mod4_normalization() {
    let raw = "  SGVsbG8gd29ybGQ  !trailing";
    let decoded = decode_base64_prefix(raw).expect("base64 prefix");
    assert_eq!(decoded, b"Hello world");

    let mod4_eq_1 = "QUJDREVGR0hJ";
    assert!(decode_base64_prefix(&format!("{mod4_eq_1}X")).is_some());
}

proptest! {
    #[test]
    fn prop_v1_format_a_roundtrip(
        rounds in 1usize..=4usize,
        body in "[a-zA-Z0-9/:._=?&\\n-]{10,120}",
        junk in "[!@#$%^&*()]{0,8}",
    ) {
        let m3u8 = format!("#EXTM3U\n#EXT-X-VERSION:3\n{body}\n#EXT-X-ENDLIST\n");
        let mut encoded = m3u8.clone();
        for _ in 0..rounds {
            encoded = BASE64_STANDARD.encode(encoded.as_bytes());
        }
        encoded.push_str(&junk);

        let decoded = decode_v1_manifest(&encoded).expect("format A roundtrip must succeed");
        prop_assert_eq!(decoded, m3u8);
    }

    #[test]
    fn prop_v1_format_b_periodic_xor_roundtrip(
        key in prop::collection::vec(1u8..=255u8, 1..=33),
        tail in "[a-zA-Z0-9/._-]{1,40}",
        trailing_junk in "[a-zA-Z0-9]{0,16}",
    ) {
        let mut m3u8 = String::from(
            "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://tp1.hfdqcn.cn/k.key\"\n#EXTINF:5.0,\nhttps://tp1.hfdqcn.cn/",
        );
        m3u8.push_str(&tail);
        m3u8.push_str(".ts\n#EXT-X-ENDLIST\n");

        let mut payload = m3u8.clone();
        payload.push_str(&trailing_junk);

        let xored: Vec<u8> = payload
            .as_bytes()
            .iter()
            .zip(key.iter().cycle())
            .map(|(&b, &k)| b ^ k)
            .collect();
        let encoded = BASE64_STANDARD.encode(&xored);

        let decoded = decode_v1_manifest(&encoded).expect("format B roundtrip must succeed");
        prop_assert_eq!(decoded, m3u8);
    }

    #[test]
    fn prop_riff_truncation_respects_bounds(
        payload_len in 4u32..=256u32,
        extra_bytes in prop::collection::vec(any::<u8>(), 0..=32),
    ) {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&payload_len.to_le_bytes());
        buf.extend_from_slice(b"WEBP");
        let body_needed = usize::try_from(payload_len).expect("usize").saturating_sub(4);
        buf.resize(12 + body_needed, 0xAB);
        let expected_len = buf.len();
        buf.extend_from_slice(&extra_bytes);

        let truncated = truncate_riff_webp(&buf);
        prop_assert_eq!(truncated.len(), expected_len);
        prop_assert!(truncated.len() <= buf.len());
    }

    #[test]
    fn prop_cover_routing_rules(
        host in prop_oneof![
            Just("pic.hfdqcn.cn"),
            Just("new.hfdqcn.cn"),
            Just("image.hfdqcn.cn"),
            Just("pic.aluxvl.cn"),
            Just("huangguoai.com"),
            Just("other.example.com"),
        ],
        dir in prop_oneof![Just("covers"), Just("static"), Just("upload")],
        ext in prop_oneof![Just("jpg"), Just("jpeg"), Just("png"), Just("bmp")],
        with_creds in any::<bool>(),
    ) {
        let creds = if with_creds { "user:pass@" } else { "" };
        let raw_url = format!("https://{creds}{host}/{dir}/poster.{ext}");
        let plan = CoverFetchPlan::from_url(&raw_url).expect("valid url");

        let is_whitelisted = host != "other.example.com";
        let is_png_or_bmp = ext == "png" || ext == "bmp";
        let is_excluded_path = dir == "static" || (host == "huangguoai.com" && dir == "upload");

        if is_png_or_bmp && is_whitelisted && !with_creds && !is_excluded_path {
            prop_assert_eq!(
                plan.primary_url,
                format!("https://new2.hfdqcn.cn/{dir}/poster.{ext}.webp")
            );
            prop_assert_eq!(plan.fallback_url, Some(raw_url));
        } else {
            prop_assert_eq!(plan.primary_url, raw_url);
            prop_assert_eq!(plan.fallback_url, None);
        }
    }
}
