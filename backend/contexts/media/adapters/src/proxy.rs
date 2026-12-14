//! Local loopback HTTP media proxy serving rewritten HLS manifests, memory-only media segments,
//! progressive fMP4 streams, and decrypted/cached cover images.

use std::collections::HashMap;
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use hg_contracts_media::CoverVariant;
use hg_media_domain::{
    CdnAuthConfig, CoverFetchPlan, cdn_headers_for_url, decode_v1_manifest, decrypt_cover_bytes,
    parse_fmp4_playlist, rewrite_m3u8_uris,
};
use parking_lot::{Mutex, RwLock};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tracing::warn;
use url::Url;

use crate::cover_cache::CoverCache;
use crate::error::MediaAdapterError;

/// Async callback used to refresh an expired upstream manifest URL on HTTP 401/403.
pub type RefreshUrlFn = Arc<
    dyn Fn() -> Pin<Box<dyn Future<Output = Result<String, MediaAdapterError>> + Send>>
        + Send
        + Sync,
>;

/// Configuration for registering a local playback proxy session.
pub struct PlaybackSessionConfig {
    /// Upstream HLS manifest URL (`.m3u8` or `.v1`).
    pub manifest_url: String,
    /// CDN authorization header policy.
    pub cdn_auth: CdnAuthConfig,
    /// Optional async callback to obtain a fresh manifest URL when upstream rejects with 401/403.
    pub refresh_url: Option<RefreshUrlFn>,
}

struct PlaybackSession {
    manifest_url: String,
    cdn_auth: CdnAuthConfig,
    refresh_url: Option<RefreshUrlFn>,
}

struct ProxyState {
    base_url: String,
    http: reqwest::Client,
    cover_cache: Arc<CoverCache>,
    sessions: RwLock<HashMap<String, PlaybackSession>>,
    next_session_id: AtomicU64,
}

/// Loopback HTTP server bound to `127.0.0.1:0` for HLS proxying and cover decryption/caching.
pub struct MediaProxyServer {
    addr: SocketAddr,
    state: Arc<ProxyState>,
    shutdown_tx: Mutex<Option<oneshot::Sender<()>>>,
}

impl MediaProxyServer {
    /// Binds to `127.0.0.1:0` and spawns the loopback Axum server in the background.
    pub async fn bind(
        http: reqwest::Client,
        cover_cache: Arc<CoverCache>,
    ) -> Result<Self, MediaAdapterError> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let base_url = format!("http://{addr}");

        let state = Arc::new(ProxyState {
            base_url,
            http,
            cover_cache,
            sessions: RwLock::new(HashMap::new()),
            next_session_id: AtomicU64::new(1),
        });

        let router = Router::new()
            .route("/hls/manifest/{file}", get(handle_hls_manifest))
            .route("/hls/fmp4/{file}", get(handle_hls_fmp4))
            .route("/hls/resource", get(handle_hls_resource))
            .route("/cover", get(handle_cover))
            .with_state(Arc::clone(&state));

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let server = axum::serve(listener, router).with_graceful_shutdown(async move {
                drop(shutdown_rx.await);
            });
            if let Err(err) = server.await {
                warn!(error = %err, "media proxy server exited with error");
            }
        });

        Ok(Self {
            addr,
            state,
            shutdown_tx: Mutex::new(Some(shutdown_tx)),
        })
    }

    /// Returns the bound loopback socket address.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Returns the loopback base URL (`http://127.0.0.1:<port>`).
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.state.base_url
    }

    /// Returns the shared dual-layer cover cache.
    #[must_use]
    pub fn cover_cache(&self) -> &Arc<CoverCache> {
        &self.state.cover_cache
    }

    /// Registers a playback session and returns the local HLS manifest URL
    /// (`http://127.0.0.1:<port>/hls/manifest/{session_id}.m3u8`).
    pub fn register_playback_session(&self, config: PlaybackSessionConfig) -> String {
        let session_id = self.insert_session(config);
        format!("{}/hls/manifest/{session_id}.m3u8", self.state.base_url)
    }

    /// Registers a playback session and returns the progressive fMP4 concat URL
    /// (`http://127.0.0.1:<port>/hls/fmp4/{session_id}.mp4`) for Windows `IMFMediaEngine`.
    pub fn register_fmp4_session(&self, config: PlaybackSessionConfig) -> String {
        let session_id = self.insert_session(config);
        format!("{}/hls/fmp4/{session_id}.mp4", self.state.base_url)
    }

    /// Builds the local cover proxy URL for `raw_url` and `variant`.
    #[must_use]
    pub fn cover_proxy_url(&self, raw_url: &str, variant: CoverVariant) -> String {
        let encoded = utf8_percent_encode(raw_url, NON_ALPHANUMERIC).to_string();
        let variant_str = match variant {
            CoverVariant::Full => "full",
            CoverVariant::Thumb => "thumb",
        };
        format!(
            "{}/cover?url={encoded}&variant={variant_str}",
            self.state.base_url
        )
    }

    fn insert_session(&self, config: PlaybackSessionConfig) -> String {
        let id = self.state.next_session_id.fetch_add(1, Ordering::Relaxed);
        let session_id = format!("s{id}");
        let session = PlaybackSession {
            manifest_url: config.manifest_url,
            cdn_auth: config.cdn_auth,
            refresh_url: config.refresh_url,
        };
        let mut guard = self.state.sessions.write();
        guard.insert(session_id.clone(), session);
        session_id
    }
}

impl Drop for MediaProxyServer {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown_tx.lock().take()
            && tx.send(()).is_err()
        {
            warn!("media proxy shutdown receiver already dropped");
        }
    }
}

async fn handle_hls_manifest(
    State(state): State<Arc<ProxyState>>,
    Path(file): Path<String>,
) -> Response {
    let Some(session_id) = file.strip_suffix(".m3u8") else {
        return StatusCode::NOT_FOUND.into_response();
    };

    match fetch_and_decode_manifest(&state, session_id).await {
        Ok((decoded, manifest_url)) => {
            let rewritten = rewrite_m3u8_uris(&decoded, &manifest_url, &state.base_url, session_id);
            build_bytes_response(
                StatusCode::OK,
                "application/vnd.apple.mpegurl",
                "no-store",
                rewritten.into_bytes(),
            )
        }
        Err(err) => error_to_response(&err),
    }
}

async fn handle_hls_fmp4(
    State(state): State<Arc<ProxyState>>,
    Path(file): Path<String>,
) -> Response {
    let Some(session_id) = file.strip_suffix(".mp4") else {
        return StatusCode::NOT_FOUND.into_response();
    };

    match build_fmp4_concat(&state, session_id).await {
        Ok(bytes) => build_bytes_response(StatusCode::OK, "video/mp4", "no-store", bytes),
        Err(err) => error_to_response(&err),
    }
}

async fn handle_hls_resource(
    State(state): State<Arc<ProxyState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let Some(session_id) = params.get("session") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(target_url) = params.get("url") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !is_http_url(target_url) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let cdn_auth = {
        let guard = state.sessions.read();
        let Some(session) = guard.get(session_id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        session.cdn_auth.clone()
    };

    match fetch_upstream_bytes(&state.http, target_url, &cdn_auth).await {
        Ok((bytes, content_type)) => {
            let mime = content_type.unwrap_or_else(|| "application/octet-stream".to_owned());
            build_bytes_response(StatusCode::OK, &mime, "no-store", bytes)
        }
        Err(err) => error_to_response(&err),
    }
}

async fn handle_cover(
    State(state): State<Arc<ProxyState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let Some(raw_url) = params.get("url") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !is_http_url(raw_url) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let variant = match params.get("variant").map(String::as_str) {
        Some("full") => CoverVariant::Full,
        Some("thumb") | None => CoverVariant::Thumb,
        Some(_) => return StatusCode::BAD_REQUEST.into_response(),
    };

    match resolve_cover(&state, raw_url, variant).await {
        Ok((bytes, mime)) => {
            build_bytes_response(StatusCode::OK, mime, "public, max-age=86400", bytes)
        }
        Err(err) => error_to_response(&err),
    }
}

async fn fetch_and_decode_manifest(
    state: &ProxyState,
    session_id: &str,
) -> Result<(String, String), MediaAdapterError> {
    let (manifest_url, cdn_auth, refresh_fn) = {
        let guard = state.sessions.read();
        let session = guard
            .get(session_id)
            .ok_or_else(|| MediaAdapterError::SessionNotFound(session_id.to_owned()))?;
        (
            session.manifest_url.clone(),
            session.cdn_auth.clone(),
            session.refresh_url.as_ref().map(Arc::clone),
        )
    };

    let (raw_bytes, effective_url) =
        match fetch_upstream_bytes(&state.http, &manifest_url, &cdn_auth).await {
            Ok((bytes, _)) => (bytes, manifest_url),
            Err(MediaAdapterError::UpstreamStatus {
                status: 401 | 403, ..
            }) if refresh_fn.is_some() => {
                if let Some(refresher) = refresh_fn {
                    let fresh_url = refresher().await?;
                    {
                        let mut guard = state.sessions.write();
                        if let Some(session) = guard.get_mut(session_id) {
                            session.manifest_url.clone_from(&fresh_url);
                        }
                    }
                    let (bytes, _) =
                        fetch_upstream_bytes(&state.http, &fresh_url, &cdn_auth).await?;
                    (bytes, fresh_url)
                } else {
                    return Err(MediaAdapterError::SessionNotFound(session_id.to_owned()));
                }
            }
            Err(err) => return Err(err),
        };

    let raw_text = String::from_utf8_lossy(&raw_bytes);
    let decoded = decode_v1_manifest(&raw_text)?;
    Ok((decoded, effective_url))
}

async fn build_fmp4_concat(
    state: &ProxyState,
    session_id: &str,
) -> Result<Vec<u8>, MediaAdapterError> {
    let (decoded, manifest_url) = fetch_and_decode_manifest(state, session_id).await?;
    let cdn_auth = {
        let guard = state.sessions.read();
        guard
            .get(session_id)
            .map(|s| s.cdn_auth.clone())
            .ok_or_else(|| MediaAdapterError::SessionNotFound(session_id.to_owned()))?
    };

    let playlist =
        parse_fmp4_playlist(&decoded, &manifest_url).ok_or(MediaAdapterError::NotFmp4Playlist)?;

    let (init_bytes, _) = fetch_upstream_bytes(&state.http, &playlist.map_url, &cdn_auth).await?;
    let mut output = init_bytes;

    for seg_url in &playlist.segment_urls {
        let (seg_bytes, _) = fetch_upstream_bytes(&state.http, seg_url, &cdn_auth).await?;
        output.extend_from_slice(&seg_bytes);
    }

    Ok(output)
}

async fn resolve_cover(
    state: &ProxyState,
    raw_url: &str,
    variant: CoverVariant,
) -> Result<(Vec<u8>, &'static str), MediaAdapterError> {
    let key = CoverCache::cache_key_for_url(raw_url);

    if let Some(cached) = state.cover_cache.get(&key, variant).await {
        return Ok(cached);
    }

    if variant == CoverVariant::Thumb
        && let Some(thumb) = state.cover_cache.get_or_create_thumb(&key).await?
    {
        return Ok(thumb);
    }

    let plan = CoverFetchPlan::from_url(raw_url)?;
    let (plain, mime) = fetch_and_decrypt_cover(&state.http, &plan).await?;
    state.cover_cache.put_full(&key, &plain).await?;

    match variant {
        CoverVariant::Full => Ok((plain, mime)),
        CoverVariant::Thumb => match state.cover_cache.get_or_create_thumb(&key).await? {
            Some(thumb) => Ok(thumb),
            None => Ok((plain, mime)),
        },
    }
}

async fn fetch_and_decrypt_cover(
    http: &reqwest::Client,
    plan: &CoverFetchPlan,
) -> Result<(Vec<u8>, &'static str), MediaAdapterError> {
    let empty_cfg = CdnAuthConfig::default();
    match fetch_upstream_bytes(http, &plan.primary_url, &empty_cfg).await {
        Ok((bytes, _)) => match decrypt_cover_bytes(&bytes) {
            Ok(decoded) => return Ok(decoded),
            Err(err) if plan.fallback_url.is_some() => {
                warn!(url = %plan.primary_url, error = %err, "primary cover decode failed, falling back");
            }
            Err(err) => return Err(MediaAdapterError::Domain(err)),
        },
        Err(err) if plan.fallback_url.is_some() => {
            warn!(url = %plan.primary_url, error = %err, "primary cover fetch failed, falling back");
        }
        Err(err) => return Err(err),
    }

    if let Some(fallback) = &plan.fallback_url {
        let (bytes, _) = fetch_upstream_bytes(http, fallback, &empty_cfg).await?;
        let decoded = decrypt_cover_bytes(&bytes)?;
        return Ok(decoded);
    }

    Err(MediaAdapterError::InvalidUrl(plan.primary_url.clone()))
}

async fn fetch_upstream_bytes(
    http: &reqwest::Client,
    url: &str,
    cdn_auth: &CdnAuthConfig,
) -> Result<(Vec<u8>, Option<String>), MediaAdapterError> {
    let mut req = http.get(url);
    for (name, value) in cdn_headers_for_url(url, cdn_auth) {
        req = req.header(name, value);
    }

    let resp = req.send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(MediaAdapterError::UpstreamStatus {
            url: url.to_owned(),
            status: status.as_u16(),
        });
    }

    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = resp.bytes().await?.to_vec();
    Ok((bytes, content_type))
}

fn is_http_url(raw: &str) -> bool {
    Url::parse(raw)
        .map(|u| u.scheme() == "http" || u.scheme() == "https")
        .unwrap_or(false)
}

fn build_bytes_response(
    status: StatusCode,
    content_type: &str,
    cache_control: &str,
    body: Vec<u8>,
) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(ct) = HeaderValue::from_str(content_type) {
        headers.insert(HeaderName::from_static("content-type"), ct);
    }
    if let Ok(cc) = HeaderValue::from_str(cache_control) {
        headers.insert(HeaderName::from_static("cache-control"), cc);
    }
    (status, headers, body).into_response()
}

fn error_to_response(err: &MediaAdapterError) -> Response {
    let status = match err {
        MediaAdapterError::SessionNotFound(_) => StatusCode::NOT_FOUND,
        MediaAdapterError::InvalidUrl(_) => StatusCode::BAD_REQUEST,
        MediaAdapterError::UpstreamStatus { status, .. } => {
            StatusCode::from_u16(*status).unwrap_or(StatusCode::BAD_GATEWAY)
        }
        MediaAdapterError::Domain(_)
        | MediaAdapterError::Http(_)
        | MediaAdapterError::Io(_)
        | MediaAdapterError::Image(_)
        | MediaAdapterError::NotFmp4Playlist => StatusCode::BAD_GATEWAY,
    };
    (status, err.to_string()).into_response()
}
