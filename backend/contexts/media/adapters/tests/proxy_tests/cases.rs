//! End-to-end loopback proxy tests for encrypted cover decryption, manifest rewriting,
//! fMP4 concatenation, and zero-video-disk-cache invariants.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use hg_contracts_media::CoverVariant;
use hg_media_adapters::{CoverCache, MediaProxyServer, PlaybackSessionConfig, RefreshUrlFn};
use hg_media_domain::{CdnAuthConfig, decrypt_cover_bytes};
use tokio::net::TcpListener;

const COVER_WEBP_ENC: &[u8] = include_bytes!("../../../../../fixtures/upstream/cover.webp.enc");

static TEST_DIR_SEQ: AtomicUsize = AtomicUsize::new(1);

fn unique_cache_dir(label: &str) -> PathBuf {
    let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "hg-media-adapters-{label}-{}-{seq}",
        std::process::id()
    ))
}

async fn spawn_mock_upstream(router: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock upstream");
    let addr = listener.local_addr().expect("mock local addr");
    tokio::spawn(async move {
        drop(axum::serve(listener, router).await);
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn proxy_serves_decrypted_golden_cover_and_caches_full_and_thumb() {
    let upstream_router = Router::new().route(
        "/poster.jpg",
        get(|| async { (StatusCode::OK, COVER_WEBP_ENC.to_vec()) }),
    );
    let upstream = spawn_mock_upstream(upstream_router).await;

    let cache_dir = unique_cache_dir("cover");
    let cache = Arc::new(CoverCache::new(cache_dir.clone(), 10 * 1024 * 1024));
    let client = reqwest::Client::new();
    let proxy = MediaProxyServer::bind(client.clone(), Arc::clone(&cache))
        .await
        .expect("bind proxy");

    let raw_cover_url = format!("{upstream}/poster.jpg");
    let full_url = proxy.cover_proxy_url(&raw_cover_url, CoverVariant::Full);
    let resp = client.get(&full_url).send().await.expect("get full cover");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("image/webp")
    );
    let full_bytes = resp.bytes().await.expect("full bytes").to_vec();
    let (expected_plain, _) = decrypt_cover_bytes(COVER_WEBP_ENC).expect("expected plain");
    assert_eq!(full_bytes, expected_plain);

    let thumb_url = proxy.cover_proxy_url(&raw_cover_url, CoverVariant::Thumb);
    let thumb_resp = client
        .get(&thumb_url)
        .send()
        .await
        .expect("get thumb cover");
    assert_eq!(thumb_resp.status(), reqwest::StatusCode::OK);
    let thumb_bytes = thumb_resp.bytes().await.expect("thumb bytes").to_vec();
    let thumb_img = image::load_from_memory(&thumb_bytes).expect("decode thumb image");
    assert!(thumb_img.width() <= 360);

    let stats = cache.stats();
    assert_eq!(stats.cover_entries, 1);
    assert_eq!(stats.cover_full_bytes, expected_plain.len() as u64);
    assert!(stats.cover_thumb_bytes > 0);

    cache.clear().await.expect("clear cache");
    assert_eq!(cache.stats().total_bytes(), 0);
    drop(tokio::fs::remove_dir_all(&cache_dir).await);
}

#[tokio::test]
async fn proxy_rewrites_manifest_proxies_segments_in_memory_and_writes_zero_video_files() {
    let manifest_body = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-KEY:METHOD=AES-128,URI=\"crypt.key\"\n#EXTINF:5.0,\nseg0.ts\n#EXT-X-ENDLIST\n";
    let key_bytes = b"0123456789abcdef".to_vec();
    let seg_bytes = vec![0x47u8; 376];

    let upstream_router = Router::new()
        .route(
            "/hls/index.m3u8",
            get({
                move |headers: HeaderMap| async move {
                    let has_auth =
                        headers.get("x-cdn-auth").and_then(|v| v.to_str().ok()) == Some("tok-123");
                    let has_app =
                        headers.get("x-cdn-app").and_then(|v| v.to_str().ok()) == Some("hg-test");
                    if !has_auth || !has_app {
                        return StatusCode::FORBIDDEN.into_response();
                    }
                    (StatusCode::OK, manifest_body).into_response()
                }
            }),
        )
        .route(
            "/hls/crypt.key",
            get({
                let kb = key_bytes.clone();
                move || async move { (StatusCode::OK, kb) }
            }),
        )
        .route(
            "/hls/seg0.ts",
            get({
                let sb = seg_bytes.clone();
                move || async move { (StatusCode::OK, sb) }
            }),
        );
    let upstream = spawn_mock_upstream(upstream_router).await;

    let cache_dir = unique_cache_dir("hls");
    let cache = Arc::new(CoverCache::new(cache_dir.clone(), 4 * 1024 * 1024));
    let client = reqwest::Client::new();
    let proxy = MediaProxyServer::bind(client.clone(), Arc::clone(&cache))
        .await
        .expect("bind proxy");

    let local_manifest_url = proxy.register_playback_session(PlaybackSessionConfig {
        manifest_url: format!("{upstream}/hls/index.m3u8"),
        cdn_auth: CdnAuthConfig {
            auth_key: "x-cdn-auth".to_owned(),
            auth_value: "tok-123".to_owned(),
            app: "hg-test".to_owned(),
            m3u8_enabled: true,
            other_enabled: true,
        },
        refresh_url: None,
    });

    let manifest_resp = client
        .get(&local_manifest_url)
        .send()
        .await
        .expect("fetch rewritten manifest");
    assert_eq!(manifest_resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        manifest_resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("application/vnd.apple.mpegurl")
    );
    let rewritten = manifest_resp.text().await.expect("manifest text");

    let seg_line = rewritten
        .lines()
        .find(|line| line.contains("/hls/resource?") && line.contains("seg0.ts"))
        .expect("rewritten seg0.ts line");
    let seg_resp = client
        .get(seg_line)
        .send()
        .await
        .expect("fetch proxied segment");
    assert_eq!(seg_resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        seg_resp.bytes().await.expect("seg bytes").to_vec(),
        seg_bytes
    );

    assert!(
        !cache_dir.exists(),
        "video manifest and segments must never write to cache dir"
    );
}

#[tokio::test]
async fn proxy_concatenates_fmp4_and_refreshes_expired_manifest_url() {
    let fmp4_playlist = "#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-MAP:URI=\"init.m4s\"\n#EXTINF:6,\nseg1.m4s\n#EXTINF:6,\nseg2.m4s\n#EXT-X-ENDLIST\n";
    let upstream_router = Router::new()
        .route("/stale.m3u8", get(|| async { StatusCode::FORBIDDEN }))
        .route(
            "/fresh.m3u8",
            get(move || async move { (StatusCode::OK, fmp4_playlist) }),
        )
        .route(
            "/init.m4s",
            get(|| async { (StatusCode::OK, b"INIT".to_vec()) }),
        )
        .route(
            "/seg1.m4s",
            get(|| async { (StatusCode::OK, b"SEG1".to_vec()) }),
        )
        .route(
            "/seg2.m4s",
            get(|| async { (StatusCode::OK, b"SEG2".to_vec()) }),
        );
    let upstream = spawn_mock_upstream(upstream_router).await;

    let cache_dir = unique_cache_dir("fmp4");
    let cache = Arc::new(CoverCache::new(cache_dir.clone(), 4 * 1024 * 1024));
    let client = reqwest::Client::new();
    let proxy = MediaProxyServer::bind(client.clone(), Arc::clone(&cache))
        .await
        .expect("bind proxy");

    let fresh_url = format!("{upstream}/fresh.m3u8");
    let refresh: RefreshUrlFn = Arc::new(move || {
        let u = fresh_url.clone();
        Box::pin(async move { Ok(u) })
    });

    let fmp4_url = proxy.register_fmp4_session(PlaybackSessionConfig {
        manifest_url: format!("{upstream}/stale.m3u8"),
        cdn_auth: CdnAuthConfig::default(),
        refresh_url: Some(refresh),
    });

    let resp = client.get(&fmp4_url).send().await.expect("get fmp4");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("video/mp4")
    );
    let body = resp.bytes().await.expect("fmp4 bytes").to_vec();
    assert_eq!(body, b"INITSEG1SEG2");
    assert!(!cache_dir.exists());
}
