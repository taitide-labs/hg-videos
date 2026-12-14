//! `dx150-edge-v1` ECDH P-256 + HKDF-SHA256 + AES-256-GCM edge cryptography.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hkdf::Hkdf;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{PublicKey, SecretKey};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;

/// Protocol version identifier for `dx150-edge-v1`.
pub const EDGE_PROTOCOL_VERSION: u8 = 1;

/// Protocol domain separation prefix.
pub const EDGE_PROTOCOL_NAME: &str = "dx150-edge-v1";

/// Maximum allowed handshake session TTL in seconds.
pub const MAX_SESSION_TTL_SECS: i64 = 600;

/// Expiry safety margin in seconds before triggering re-handshake.
pub const SESSION_EXPIRY_MARGIN_SECS: i64 = 5;

/// Maximum sequence counter allowed per session.
pub const MAX_SESSION_SEQ: u32 = 16_384;

/// Required handshake salt length in bytes.
pub const HANDSHAKE_SALT_LEN: usize = 32;

/// Uncompressed SEC1 P-256 public key length (`0x04 || X || Y`).
pub const SEC1_UNCOMPRESSED_LEN: usize = 65;

/// Errors produced by `dx150-edge-v1` key exchange, validation, or AEAD operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EdgeCryptoError {
    /// Failed to obtain OS randomness.
    #[error("无法获取系统随机数: {0}")]
    RandomFailed(String),
    /// Base64url decoding failed.
    #[error("Base64url 解码失败: {0}")]
    Base64Decode(String),
    /// Handshake payload failed protocol invariants.
    #[error("握手响应校验失败: {0}")]
    InvalidHandshake(String),
    /// Peer P-256 public key is malformed.
    #[error("无效的 P-256 公钥: {0}")]
    InvalidPublicKey(String),
    /// HKDF key derivation failed.
    #[error("HKDF 密钥派生失败")]
    KeyDerivationFailed,
    /// Session has expired or exhausted sequence budget.
    #[error("加密会话已过期或序号耗尽")]
    SessionExpired,
    /// AES-256-GCM encryption failed.
    #[error("AES-256-GCM 加密失败")]
    EncryptFailed,
    /// AES-256-GCM decryption or authentication tag verification failed.
    #[error("AES-256-GCM 解密或认证失败")]
    DecryptFailed,
}

/// Encodes raw bytes using base64url without padding.
#[must_use]
pub fn b64url_encode(data: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(data)
}

/// Decodes base64url without padding into raw bytes.
pub fn b64url_decode(input: &str) -> Result<Vec<u8>, EdgeCryptoError> {
    URL_SAFE_NO_PAD
        .decode(input)
        .map_err(|err| EdgeCryptoError::Base64Decode(err.to_string()))
}

/// Ephemeral P-256 ECDH keypair for a single handshake.
pub struct EphemeralKeypair {
    secret: SecretKey,
}

impl std::fmt::Debug for EphemeralKeypair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EphemeralKeypair").finish_non_exhaustive()
    }
}

impl EphemeralKeypair {
    /// Generates a fresh P-256 ephemeral keypair using OS CSPRNG.
    pub fn generate() -> Result<Self, EdgeCryptoError> {
        for _ in 0..8 {
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed)
                .map_err(|err| EdgeCryptoError::RandomFailed(err.to_string()))?;
            if let Ok(secret) = SecretKey::from_slice(&seed) {
                return Ok(Self { secret });
            }
        }
        Err(EdgeCryptoError::RandomFailed(
            "failed to sample non-zero P-256 scalar".to_owned(),
        ))
    }

    /// Constructs a deterministic keypair from a 32-byte scalar seed (for tests).
    pub fn from_seed(seed: [u8; 32]) -> Result<Self, EdgeCryptoError> {
        let secret = SecretKey::from_slice(&seed)
            .map_err(|err| EdgeCryptoError::InvalidPublicKey(err.to_string()))?;
        Ok(Self { secret })
    }

    /// Returns the 65-byte uncompressed SEC1 public key (`0x04 || X || Y`).
    pub fn public_key_bytes(&self) -> Result<[u8; SEC1_UNCOMPRESSED_LEN], EdgeCryptoError> {
        let point = self.secret.public_key().to_sec1_point(false);
        let bytes = point.as_bytes();
        bytes
            .try_into()
            .map_err(|_| EdgeCryptoError::InvalidPublicKey("unexpected SEC1 length".to_owned()))
    }

    /// Returns the base64url no-padding encoded uncompressed public key.
    pub fn public_key_b64url(&self) -> Result<String, EdgeCryptoError> {
        let bytes = self.public_key_bytes()?;
        Ok(b64url_encode(&bytes))
    }

    /// Computes the 32-byte raw ECDH shared secret against an uncompressed SEC1 peer key.
    pub fn diffie_hellman(
        &self,
        peer_uncompressed_sec1: &[u8],
    ) -> Result<[u8; 32], EdgeCryptoError> {
        if peer_uncompressed_sec1.len() != SEC1_UNCOMPRESSED_LEN
            || peer_uncompressed_sec1.first() != Some(&0x04)
        {
            return Err(EdgeCryptoError::InvalidPublicKey(
                "peer key must be 65-byte uncompressed SEC1 point".to_owned(),
            ));
        }

        let peer_pub = PublicKey::from_sec1_bytes(peer_uncompressed_sec1)
            .map_err(|err| EdgeCryptoError::InvalidPublicKey(err.to_string()))?;
        let shared =
            p256::ecdh::diffie_hellman(self.secret.to_nonzero_scalar(), peer_pub.as_affine());
        let raw_bytes: [u8; 32] = shared
            .raw_secret_bytes()
            .as_slice()
            .try_into()
            .map_err(|_| EdgeCryptoError::KeyDerivationFailed)?;
        Ok(raw_bytes)
    }
}

/// Handshake hello response returned by `/api/{scope}/hello`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HelloResponse {
    /// Protocol version (must equal `1`).
    pub v: u8,
    /// Message type (must equal `"hello"`).
    #[serde(rename = "type")]
    pub msg_type: String,
    /// Server key identifier.
    pub kid: String,
    /// Session identifier.
    pub sid: String,
    /// Site identifier.
    pub site: String,
    /// Server Unix timestamp in seconds.
    pub server_time: i64,
    /// Session expiry Unix timestamp in seconds.
    pub expires_at: i64,
    /// Base64url-encoded 32-byte HKDF salt.
    pub salt: String,
    /// Base64url-encoded 65-byte uncompressed SEC1 server public key.
    #[serde(alias = "pub", alias = "public_key", alias = "epk")]
    pub server_pub: String,
}

/// Validated handshake material extracted from `HelloResponse`.
#[derive(Debug, Clone)]
pub struct ValidatedHello {
    /// Decoded 32-byte HKDF salt.
    pub salt: [u8; HANDSHAKE_SALT_LEN],
    /// Decoded 65-byte uncompressed server SEC1 public key.
    pub server_pub: [u8; SEC1_UNCOMPRESSED_LEN],
}

/// Validates all `dx150-edge-v1` handshake invariants.
pub fn validate_hello(hello: &HelloResponse) -> Result<ValidatedHello, EdgeCryptoError> {
    if hello.v != EDGE_PROTOCOL_VERSION {
        return Err(EdgeCryptoError::InvalidHandshake(format!(
            "unsupported version {}",
            hello.v
        )));
    }
    if hello.msg_type != "hello" {
        return Err(EdgeCryptoError::InvalidHandshake(format!(
            "unexpected type {}",
            hello.msg_type
        )));
    }
    if !is_valid_identifier(&hello.kid)
        || !is_valid_identifier(&hello.sid)
        || !is_valid_identifier(&hello.site)
    {
        return Err(EdgeCryptoError::InvalidHandshake(
            "kid, sid, and site must be non-empty ASCII tokens without whitespace".to_owned(),
        ));
    }
    if hello.expires_at <= hello.server_time {
        return Err(EdgeCryptoError::InvalidHandshake(
            "expires_at must be greater than server_time".to_owned(),
        ));
    }
    let ttl = hello.expires_at.saturating_sub(hello.server_time);
    if ttl > MAX_SESSION_TTL_SECS {
        return Err(EdgeCryptoError::InvalidHandshake(format!(
            "session ttl {ttl}s exceeds {MAX_SESSION_TTL_SECS}s"
        )));
    }

    let decoded_salt = b64url_decode(&hello.salt)?;
    let salt: [u8; HANDSHAKE_SALT_LEN] = decoded_salt.try_into().map_err(|_| {
        EdgeCryptoError::InvalidHandshake("decoded salt must be 32 bytes".to_owned())
    })?;

    let decoded_pub = b64url_decode(&hello.server_pub)?;
    if decoded_pub.len() != SEC1_UNCOMPRESSED_LEN || decoded_pub.first() != Some(&0x04) {
        return Err(EdgeCryptoError::InvalidHandshake(
            "server_pub must be 65-byte uncompressed SEC1 point".to_owned(),
        ));
    }
    let server_pub: [u8; SEC1_UNCOMPRESSED_LEN] = decoded_pub
        .try_into()
        .map_err(|_| EdgeCryptoError::InvalidHandshake("server_pub length mismatch".to_owned()))?;

    Ok(ValidatedHello { salt, server_pub })
}

/// Encrypted request/response wire envelope for `dx150-edge-v1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    /// Protocol version (`1`).
    pub v: u8,
    /// Session identifier.
    pub sid: String,
    /// Server key identifier.
    pub kid: String,
    /// Monotonic sequence counter.
    pub seq: u32,
    /// Clock-adjusted Unix timestamp in seconds.
    pub ts: i64,
    /// Base64url no-padding AES-256-GCM ciphertext + 16-byte authentication tag.
    pub ct: String,
}

/// Established `dx150-edge-v1` symmetric session state for a single scope.
#[derive(Debug, Clone)]
pub struct EdgeSession {
    /// Gateway scope (`public`, `dynamic`, `playback`, `user`).
    pub scope: String,
    /// Site identifier.
    pub site: String,
    /// Key identifier.
    pub kid: String,
    /// Session identifier.
    pub sid: String,
    /// Canonical `dx150-edge-v1\n{scope}\n{site}\n{kid}\n{sid}` context string.
    pub session_info: String,
    req_key: [u8; 32],
    res_key: [u8; 32],
    /// Session expiry timestamp in server Unix seconds.
    pub expires_at_secs: i64,
    /// `server_time - local_secs` clock skew offset.
    pub clock_offset_secs: i64,
    /// Next sequence counter to assign.
    pub next_seq: u32,
}

impl EdgeSession {
    /// Derives a new `EdgeSession` from a validated hello response and client keypair.
    pub fn derive(
        scope: &str,
        hello: &HelloResponse,
        keypair: &EphemeralKeypair,
        local_secs: i64,
    ) -> Result<Self, EdgeCryptoError> {
        let validated = validate_hello(hello)?;
        let shared_secret = keypair.diffie_hellman(&validated.server_pub)?;
        Self::from_shared_secret(scope, hello, &validated.salt, &shared_secret, local_secs)
    }

    /// Derives an `EdgeSession` directly from raw ECDH shared secret and salt.
    pub fn from_shared_secret(
        scope: &str,
        hello: &HelloResponse,
        salt: &[u8; HANDSHAKE_SALT_LEN],
        shared_secret: &[u8; 32],
        local_secs: i64,
    ) -> Result<Self, EdgeCryptoError> {
        let session_info = format!(
            "{EDGE_PROTOCOL_NAME}\n{scope}\n{}\n{}\n{}",
            hello.site, hello.kid, hello.sid
        );
        let hkdf = Hkdf::<Sha256>::new(Some(salt), shared_secret);

        let mut req_key = [0u8; 32];
        let req_info = format!("{session_info}\nreq");
        hkdf.expand(req_info.as_bytes(), &mut req_key)
            .map_err(|_| EdgeCryptoError::KeyDerivationFailed)?;

        let mut res_key = [0u8; 32];
        let res_info = format!("{session_info}\nres");
        hkdf.expand(res_info.as_bytes(), &mut res_key)
            .map_err(|_| EdgeCryptoError::KeyDerivationFailed)?;

        Ok(Self {
            scope: scope.to_owned(),
            site: hello.site.clone(),
            kid: hello.kid.clone(),
            sid: hello.sid.clone(),
            session_info,
            req_key,
            res_key,
            expires_at_secs: hello.expires_at,
            clock_offset_secs: hello.server_time.saturating_sub(local_secs),
            next_seq: 1,
        })
    }

    /// Returns true if the session still has expiry margin (> 5s) and sequence budget (< 16384).
    #[must_use]
    pub const fn can_reuse(&self, now_secs: i64) -> bool {
        let adjusted_now = now_secs.saturating_add(self.clock_offset_secs);
        self.expires_at_secs > adjusted_now.saturating_add(SESSION_EXPIRY_MARGIN_SECS)
            && self.next_seq < MAX_SESSION_SEQ
    }

    /// Computes the server-aligned timestamp `now_secs + clock_offset_secs`.
    #[must_use]
    pub const fn adjusted_timestamp(&self, now_secs: i64) -> i64 {
        now_secs.saturating_add(self.clock_offset_secs)
    }

    /// Encrypts an outbound request payload, advancing the sequence counter.
    pub fn encrypt_request(
        &mut self,
        plaintext: &[u8],
        now_secs: i64,
    ) -> Result<EncryptedEnvelope, EdgeCryptoError> {
        if !self.can_reuse(now_secs) {
            return Err(EdgeCryptoError::SessionExpired);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let ts = self.adjusted_timestamp(now_secs);
        let ct_bytes = aead_encrypt(&self.req_key, &self.session_info, "req", seq, ts, plaintext)?;

        Ok(EncryptedEnvelope {
            v: EDGE_PROTOCOL_VERSION,
            sid: self.sid.clone(),
            kid: self.kid.clone(),
            seq,
            ts,
            ct: b64url_encode(&ct_bytes),
        })
    }

    /// Decrypts an inbound encrypted response using the derived `res_key`.
    pub fn decrypt_response(
        &self,
        seq: u32,
        ts: i64,
        ciphertext_b64: &str,
    ) -> Result<Vec<u8>, EdgeCryptoError> {
        let ciphertext = b64url_decode(ciphertext_b64)?;
        aead_decrypt(
            &self.res_key,
            &self.session_info,
            "res",
            seq,
            ts,
            &ciphertext,
        )
    }

    /// Decrypts a request envelope using `req_key` (useful for server simulation tests).
    pub fn decrypt_request_for_test(
        &self,
        envelope: &EncryptedEnvelope,
    ) -> Result<Vec<u8>, EdgeCryptoError> {
        let ciphertext = b64url_decode(&envelope.ct)?;
        aead_decrypt(
            &self.req_key,
            &self.session_info,
            "req",
            envelope.seq,
            envelope.ts,
            &ciphertext,
        )
    }

    /// Encrypts a response payload using `res_key` (useful for server simulation tests).
    pub fn encrypt_response_for_test(
        &self,
        seq: u32,
        ts: i64,
        plaintext: &[u8],
    ) -> Result<EncryptedEnvelope, EdgeCryptoError> {
        let ct_bytes = aead_encrypt(&self.res_key, &self.session_info, "res", seq, ts, plaintext)?;
        Ok(EncryptedEnvelope {
            v: EDGE_PROTOCOL_VERSION,
            sid: self.sid.clone(),
            kid: self.kid.clone(),
            seq,
            ts,
            ct: b64url_encode(&ct_bytes),
        })
    }
}

/// Builds the 12-byte AES-GCM nonce: `[0; 8] || seq.to_be_bytes()`.
#[must_use]
pub fn build_nonce(seq: u32) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    let seq_bytes = seq.to_be_bytes();
    if let Some(tail) = nonce.get_mut(8..12) {
        tail.copy_from_slice(&seq_bytes);
    }
    nonce
}

/// Builds the canonical AAD string: `"{session_info}\n{direction}\n{seq}\n{ts}"`.
#[must_use]
pub fn build_aad(session_info: &str, direction: &str, seq: u32, ts: i64) -> String {
    format!("{session_info}\n{direction}\n{seq}\n{ts}")
}

fn aead_encrypt(
    key: &[u8; 32],
    session_info: &str,
    direction: &str,
    seq: u32,
    ts: i64,
    plaintext: &[u8],
) -> Result<Vec<u8>, EdgeCryptoError> {
    let cipher = Aes256Gcm::new(key.into());
    let nonce_bytes = build_nonce(seq);
    let nonce = Nonce::from(nonce_bytes);
    let aad = build_aad(session_info, direction, seq, ts);
    cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| EdgeCryptoError::EncryptFailed)
}

fn aead_decrypt(
    key: &[u8; 32],
    session_info: &str,
    direction: &str,
    seq: u32,
    ts: i64,
    ciphertext: &[u8],
) -> Result<Vec<u8>, EdgeCryptoError> {
    let cipher = Aes256Gcm::new(key.into());
    let nonce_bytes = build_nonce(seq);
    let nonce = Nonce::from(nonce_bytes);
    let aad = build_aad(session_info, direction, seq, ts);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: ciphertext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| EdgeCryptoError::DecryptFailed)
}

fn is_valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'\n' && byte != b'\r')
}
