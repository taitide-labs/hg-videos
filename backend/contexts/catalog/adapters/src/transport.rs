//! Upstream HTTP/2 transport with direct GET bypass, public plaintext fast path,
//! `dx150-edge-v1` encrypted sessions, transient retry, and RFC 9457 normalization.

use std::sync::Arc;
use std::time::Duration;

use hg_backend_core::Clock;
use hg_catalog_domain::{
    UpstreamEnvelope, canonicalize_public_path, is_direct_public_get_eligible,
    requires_dynamic_channel_for_sort,
};
use hg_contracts_core::{ContractError, ProblemDetails};
use reqwest::{Client, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::edge_crypto::{
    EDGE_PROTOCOL_VERSION, EdgeCryptoError, EdgeSession, EncryptedEnvelope, EphemeralKeypair,
    HelloResponse,
};

/// Maximum transient retries for idempotent upstream requests (`ECONNRESET`, broken pipe).
const MAX_TRANSIENT_RETRIES: u32 = 2;

/// Base backoff duration in milliseconds for transient connection retries.
const RETRY_BASE_BACKOFF_MS: u64 = 80;

/// Header enabling the public plaintext JSON fast path.
const PUBLIC_JSON_HEADER: &str = "X-HG-Public-JSON";

/// Upstream gateway channel scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EdgeScope {
    /// Public catalog reads (`/api/public/*`).
    Public,
    /// Dynamic personalized or detail/comment/search reads (`/api/dynamic/*`).
    Dynamic,
    /// Playback ticket & preview endpoints (`/api/playback/*`).
    Playback,
    /// User-scoped endpoints such as `/api/videos/{id}/rating` (`/api/user/*`).
    User,
}

impl EdgeScope {
    /// Canonical lowercase scope string embedded in `dx150-edge-v1` HKDF info.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Dynamic => "dynamic",
            Self::Playback => "playback",
            Self::User => "user",
        }
    }

    /// Handshake endpoint path for this scope.
    #[must_use]
    pub fn hello_path(self) -> String {
        format!("/api/{}/hello", self.as_str())
    }

    /// Encrypted request endpoint path for this scope.
    #[must_use]
    pub fn request_path(self) -> String {
        format!("/api/{}/request", self.as_str())
    }

    const fn slot_index(self) -> usize {
        match self {
            Self::Public => 0,
            Self::Dynamic => 1,
            Self::Playback => 2,
            Self::User => 3,
        }
    }
}

/// Configuration for `UpstreamTransport`.
#[derive(Debug, Clone)]
pub struct UpstreamConfig {
    /// Upstream origin without trailing slash (e.g. `https://example.com`).
    pub base_url: String,
    /// HTTP User-Agent string.
    pub user_agent: String,
    /// Per-request timeout in seconds.
    pub timeout_secs: u64,
}

impl Default for UpstreamConfig {
    fn default() -> Self {
        Self {
            base_url: "https://hg.local".to_owned(),
            user_agent: "hg-videos-desktop/0.2.0".to_owned(),
            timeout_secs: 15,
        }
    }
}

#[derive(Debug, Serialize)]
struct HelloRequest<'a> {
    v: u8,
    #[serde(rename = "type")]
    msg_type: &'a str,
    client_pub: String,
}

#[derive(Debug, Serialize)]
struct PublicPlaintextRequest<'a> {
    method: &'a str,
    path: &'a str,
}

#[derive(Debug, Serialize)]
struct InnerEdgeRequest<'a> {
    method: &'a str,
    path: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<&'a serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct EncryptedResponseBody {
    seq: u32,
    ts: i64,
    ct: String,
}

/// HTTP/2 upstream transport implementing direct GET, public JSON fast path, and `dx150-edge-v1`.
pub struct UpstreamTransport {
    client: Client,
    base_url: String,
    clock: Arc<dyn Clock>,
    sessions: [Mutex<Option<EdgeSession>>; 4],
}

impl std::fmt::Debug for UpstreamTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpstreamTransport")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl UpstreamTransport {
    /// Builds a new HTTP/2 `UpstreamTransport`.
    pub fn new(config: UpstreamConfig, clock: Arc<dyn Clock>) -> Result<Self, ContractError> {
        let client = Client::builder()
            .user_agent(config.user_agent)
            .timeout(Duration::from_secs(config.timeout_secs))
            .http2_adaptive_window(true)
            .build()
            .map_err(|err| {
                ContractError::problem(ProblemDetails::network(
                    "upstream.init",
                    format!("初始化 HTTP/2 客户端失败: {err}"),
                ))
            })?;

        Ok(Self {
            client,
            base_url: config.base_url.trim_end_matches('/').to_owned(),
            clock,
            sessions: [
                Mutex::new(None),
                Mutex::new(None),
                Mutex::new(None),
                Mutex::new(None),
            ],
        })
    }

    /// Returns the configured upstream base URL.
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Executes an upstream API call and decodes its `UpstreamEnvelope<T>` data payload.
    pub async fn request_json<T: DeserializeOwned>(
        &self,
        scope: EdgeScope,
        method: &str,
        path_with_query: &str,
        body: Option<serde_json::Value>,
    ) -> Result<T, ContractError> {
        let effective_scope =
            if scope == EdgeScope::Public && requires_dynamic_channel_for_sort(path_with_query) {
                EdgeScope::Dynamic
            } else {
                scope
            };

        let raw_bytes = if effective_scope == EdgeScope::Public
            && method == "GET"
            && body.is_none()
            && is_direct_public_get_eligible(path_with_query)
        {
            let canonical = canonicalize_public_path(path_with_query);
            self.send_direct_get(&canonical).await?
        } else if effective_scope == EdgeScope::Public && method == "GET" && body.is_none() {
            let canonical = canonicalize_public_path(path_with_query);
            self.send_public_fast_path_or_fallback(&canonical).await?
        } else {
            self.send_encrypted(effective_scope, method, path_with_query, body.as_ref())
                .await?
        };

        decode_envelope(&raw_bytes, effective_scope, path_with_query)
    }

    /// Fetches a raw JSON document directly from the upstream origin (used for `/m3m/*` buckets).
    pub async fn get_raw_json<T: DeserializeOwned>(
        &self,
        path_with_query: &str,
    ) -> Result<T, ContractError> {
        let raw_bytes = self.send_direct_get(path_with_query).await?;
        serde_json::from_slice(&raw_bytes).map_err(|err| {
            ContractError::problem(ProblemDetails::contract_drift(
                path_with_query,
                format!("解析静态分桶 JSON 失败: {err}"),
            ))
        })
    }

    async fn send_direct_get(&self, path: &str) -> Result<Vec<u8>, ContractError> {
        let url = format!("{}{path}", self.base_url);
        let response = self
            .send_with_transient_retry(path, || self.client.get(&url))
            .await?;

        let status = response.status();
        let bytes = response.bytes().await.map_err(|err| {
            ContractError::problem(ProblemDetails::network(path, err.to_string()))
        })?;

        if !status.is_success() {
            return Err(http_status_problem(path, EdgeScope::Public, status, &bytes));
        }

        Ok(bytes.to_vec())
    }

    async fn send_public_fast_path_or_fallback(
        &self,
        canonical_path: &str,
    ) -> Result<Vec<u8>, ContractError> {
        let url = format!("{}{}", self.base_url, EdgeScope::Public.request_path());
        let payload = PublicPlaintextRequest {
            method: "GET",
            path: canonical_path,
        };

        let response = self
            .send_with_transient_retry(canonical_path, || {
                self.client
                    .post(&url)
                    .header(PUBLIC_JSON_HEADER, "1")
                    .json(&payload)
            })
            .await?;

        let status = response.status();
        let bytes = response.bytes().await.map_err(|err| {
            ContractError::problem(ProblemDetails::network(canonical_path, err.to_string()))
        })?;

        if status == StatusCode::BAD_REQUEST && should_fallback_to_encrypted(&bytes) {
            tracing::debug!(
                path = canonical_path,
                "public plaintext fast path rejected, falling back to dx150-edge-v1"
            );
            return self
                .send_encrypted(EdgeScope::Public, "GET", canonical_path, None)
                .await;
        }

        if !status.is_success() {
            return Err(http_status_problem(
                canonical_path,
                EdgeScope::Public,
                status,
                &bytes,
            ));
        }

        Ok(bytes.to_vec())
    }

    async fn send_encrypted(
        &self,
        scope: EdgeScope,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<Vec<u8>, ContractError> {
        match self
            .send_encrypted_once(scope, method, path, body, false)
            .await
        {
            Ok(bytes) => Ok(bytes),
            Err(EncryptedAttemptError::SessionExpired) => self
                .send_encrypted_once(scope, method, path, body, true)
                .await
                .map_err(|err| err.into_contract_error(scope, path)),
            Err(other) => Err(other.into_contract_error(scope, path)),
        }
    }

    async fn send_encrypted_once(
        &self,
        scope: EdgeScope,
        method: &str,
        path: &str,
        body: Option<&serde_json::Value>,
        force_rehandshake: bool,
    ) -> Result<Vec<u8>, EncryptedAttemptError> {
        let inner = InnerEdgeRequest { method, path, body };
        let plaintext = serde_json::to_vec(&inner).map_err(|err| {
            EncryptedAttemptError::Contract(ContractError::problem(ProblemDetails::contract_drift(
                path,
                format!("序列化请求失败: {err}"),
            )))
        })?;

        let (envelope, session_snapshot) = self
            .prepare_encrypted_envelope(scope, path, &plaintext, force_rehandshake)
            .await?;

        let url = format!("{}{}", self.base_url, scope.request_path());
        let response = self
            .send_with_transient_retry(path, || self.client.post(&url).json(&envelope))
            .await
            .map_err(EncryptedAttemptError::Contract)?;

        let status = response.status();
        let bytes = response.bytes().await.map_err(|err| {
            EncryptedAttemptError::Contract(ContractError::problem(ProblemDetails::network(
                path,
                err.to_string(),
            )))
        })?;

        if !status.is_success() {
            if is_session_expired_body(&bytes) {
                self.invalidate_session(scope).await;
                return Err(EncryptedAttemptError::SessionExpired);
            }
            return Err(EncryptedAttemptError::Contract(http_status_problem(
                path, scope, status, &bytes,
            )));
        }

        let encrypted_resp: EncryptedResponseBody =
            serde_json::from_slice(&bytes).map_err(|err| {
                EncryptedAttemptError::Contract(ContractError::problem(
                    ProblemDetails::contract_drift(path, format!("解析加密响应外层失败: {err}")),
                ))
            })?;

        session_snapshot
            .decrypt_response(encrypted_resp.seq, encrypted_resp.ts, &encrypted_resp.ct)
            .map_err(EncryptedAttemptError::Crypto)
    }

    async fn prepare_encrypted_envelope(
        &self,
        scope: EdgeScope,
        path: &str,
        plaintext: &[u8],
        force_rehandshake: bool,
    ) -> Result<(EncryptedEnvelope, EdgeSession), EncryptedAttemptError> {
        let slot = self.sessions.get(scope.slot_index()).ok_or_else(|| {
            EncryptedAttemptError::Contract(ContractError::problem(ProblemDetails::contract_drift(
                path,
                "invalid scope slot",
            )))
        })?;

        let mut guard = slot.lock().await;
        let now_secs = self.clock.now_secs();
        let needs_handshake = force_rehandshake
            || guard
                .as_ref()
                .is_none_or(|session| !session.can_reuse(now_secs));

        if needs_handshake {
            let fresh = self.perform_handshake(scope).await?;
            *guard = Some(fresh);
        }

        let session = guard
            .as_mut()
            .ok_or(EncryptedAttemptError::SessionExpired)?;
        let envelope = session
            .encrypt_request(plaintext, self.clock.now_secs())
            .map_err(EncryptedAttemptError::Crypto)?;
        let snapshot = session.clone();
        drop(guard);

        Ok((envelope, snapshot))
    }

    async fn perform_handshake(
        &self,
        scope: EdgeScope,
    ) -> Result<EdgeSession, EncryptedAttemptError> {
        let keypair = EphemeralKeypair::generate().map_err(EncryptedAttemptError::Crypto)?;
        let client_pub = keypair
            .public_key_b64url()
            .map_err(EncryptedAttemptError::Crypto)?;
        let hello_path = scope.hello_path();
        let url = format!("{}{hello_path}", self.base_url);
        let req_body = HelloRequest {
            v: EDGE_PROTOCOL_VERSION,
            msg_type: "hello",
            client_pub,
        };

        let response = self
            .send_with_transient_retry(&hello_path, || self.client.post(&url).json(&req_body))
            .await
            .map_err(EncryptedAttemptError::Contract)?;

        let status = response.status();
        let bytes = response.bytes().await.map_err(|err| {
            EncryptedAttemptError::Contract(ContractError::problem(ProblemDetails::network(
                &hello_path,
                err.to_string(),
            )))
        })?;

        if !status.is_success() {
            return Err(EncryptedAttemptError::Handshake(format!(
                "HTTP {} during handshake",
                status.as_u16()
            )));
        }

        let hello: HelloResponse = serde_json::from_slice(&bytes).map_err(|err| {
            EncryptedAttemptError::Handshake(format!("invalid hello payload: {err}"))
        })?;

        EdgeSession::derive(scope.as_str(), &hello, &keypair, self.clock.now_secs())
            .map_err(EncryptedAttemptError::Crypto)
    }

    async fn invalidate_session(&self, scope: EdgeScope) {
        if let Some(slot) = self.sessions.get(scope.slot_index()) {
            let mut guard = slot.lock().await;
            *guard = None;
        }
    }

    async fn send_with_transient_retry<F>(
        &self,
        instance: &str,
        mut build_request: F,
    ) -> Result<reqwest::Response, ContractError>
    where
        F: FnMut() -> reqwest::RequestBuilder,
    {
        let mut attempt = 0u32;
        loop {
            match build_request().send().await {
                Ok(response) => return Ok(response),
                Err(err) if attempt < MAX_TRANSIENT_RETRIES && is_transient_network_error(&err) => {
                    attempt = attempt.saturating_add(1);
                    let delay_ms = RETRY_BASE_BACKOFF_MS.saturating_mul(u64::from(attempt));
                    tracing::warn!(
                        instance,
                        attempt,
                        delay_ms,
                        error = %err,
                        "transient connection reset, retrying upstream request"
                    );
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                Err(err) => {
                    return Err(ContractError::problem(ProblemDetails::network(
                        instance,
                        err.to_string(),
                    )));
                }
            }
        }
    }
}

enum EncryptedAttemptError {
    SessionExpired,
    Handshake(String),
    Crypto(EdgeCryptoError),
    Contract(ContractError),
}

impl EncryptedAttemptError {
    fn into_contract_error(self, scope: EdgeScope, path: &str) -> ContractError {
        match self {
            Self::SessionExpired => ContractError::problem(ProblemDetails {
                problem_type: "urn:hg:upstream:handshake".to_owned(),
                title: "加密会话已过期".to_owned(),
                status: 502,
                detail: "上游加密会话重建后仍失效".to_owned(),
                instance: path.to_owned(),
                retryable: true,
                scope: Some(scope.as_str().to_owned()),
                upstream_status: None,
                upstream_code: None,
            }),
            Self::Handshake(detail) => ContractError::problem(ProblemDetails {
                problem_type: "urn:hg:upstream:handshake".to_owned(),
                title: "上游安全握手失败".to_owned(),
                status: 502,
                detail,
                instance: path.to_owned(),
                retryable: true,
                scope: Some(scope.as_str().to_owned()),
                upstream_status: None,
                upstream_code: None,
            }),
            Self::Crypto(err) => ContractError::problem(ProblemDetails {
                problem_type: "urn:hg:upstream:crypto".to_owned(),
                title: "上游加解密校验失败".to_owned(),
                status: 502,
                detail: err.to_string(),
                instance: path.to_owned(),
                retryable: false,
                scope: Some(scope.as_str().to_owned()),
                upstream_status: None,
                upstream_code: None,
            }),
            Self::Contract(err) => err,
        }
    }
}

fn decode_envelope<T: DeserializeOwned>(
    raw_bytes: &[u8],
    scope: EdgeScope,
    path: &str,
) -> Result<T, ContractError> {
    let envelope: UpstreamEnvelope<T> = serde_json::from_slice(raw_bytes).map_err(|err| {
        ContractError::problem(ProblemDetails {
            problem_type: "urn:hg:upstream:contract_drift".to_owned(),
            title: "上游数据格式异常".to_owned(),
            status: 502,
            detail: format!("JSON 解码失败: {err}"),
            instance: path.to_owned(),
            retryable: false,
            scope: Some(scope.as_str().to_owned()),
            upstream_status: None,
            upstream_code: None,
        })
    })?;

    if envelope.status != 1 {
        let http_status = if envelope.status == 404 { 404 } else { 422 };
        let detail = if envelope.msg.is_empty() {
            format!("上游业务状态码异常: {}", envelope.status)
        } else {
            envelope.msg
        };
        return Err(ContractError::problem(ProblemDetails {
            problem_type: "urn:hg:upstream:business".to_owned(),
            title: "上游业务请求失败".to_owned(),
            status: http_status,
            detail,
            instance: path.to_owned(),
            retryable: false,
            scope: Some(scope.as_str().to_owned()),
            upstream_status: None,
            upstream_code: Some(envelope.status),
        }));
    }

    envelope.data.ok_or_else(|| {
        ContractError::problem(ProblemDetails::contract_drift(
            path,
            "上游响应缺少 data 字段",
        ))
    })
}

fn http_status_problem(
    path: &str,
    scope: EdgeScope,
    status: StatusCode,
    bytes: &[u8],
) -> ContractError {
    if status == StatusCode::NOT_FOUND {
        return ContractError::problem(ProblemDetails::not_found(path, "请求内容不存在"));
    }
    let body_preview = String::from_utf8_lossy(bytes);
    let snippet: String = body_preview.chars().take(160).collect();
    ContractError::problem(ProblemDetails {
        problem_type: "urn:hg:upstream:http".to_owned(),
        title: "上游服务返回错误".to_owned(),
        status: status.as_u16(),
        detail: format!("HTTP {}: {snippet}", status.as_u16()),
        instance: path.to_owned(),
        retryable: status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS,
        scope: Some(scope.as_str().to_owned()),
        upstream_status: Some(status.as_u16()),
        upstream_code: None,
    })
}

fn should_fallback_to_encrypted(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    text.contains("invalid_request") || text.contains("unsupported_version")
}

fn is_session_expired_body(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes).contains("session_expired")
}

fn is_transient_network_error(err: &reqwest::Error) -> bool {
    if err.is_connect() || err.is_timeout() {
        return true;
    }
    let msg = err.to_string().to_ascii_lowercase();
    msg.contains("connection reset")
        || msg.contains("econnreset")
        || msg.contains("broken pipe")
        || msg.contains("unexpected eof")
}
