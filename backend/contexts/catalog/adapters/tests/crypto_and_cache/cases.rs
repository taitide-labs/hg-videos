//! Tests for `dx150-edge-v1` cryptography, session expiry, and disk-backed SWR metadata cache.

use std::sync::Arc;

use hg_backend_core::FixedClock;
use hg_catalog_adapters::{
    CatalogService, EDGE_PROTOCOL_VERSION, EdgeCryptoError, EdgeSession, EphemeralKeypair,
    HelloResponse, MAX_SESSION_SEQ, SwrLookup, SwrMetadataCache, UpstreamConfig, UpstreamTransport,
    b64url_encode, build_aad, build_nonce, validate_hello,
};
use hg_contracts_catalog::PreviewBatchQuery;
use hg_contracts_core::ContractError;
use serde::{Deserialize, Serialize};

fn sample_hello(server_pub_b64: String, server_time: i64, expires_at: i64) -> HelloResponse {
    HelloResponse {
        v: EDGE_PROTOCOL_VERSION,
        msg_type: "hello".to_owned(),
        kid: "kid-2026-01".to_owned(),
        sid: "sid-abc-123".to_owned(),
        site: "hg-desktop".to_owned(),
        server_time,
        expires_at,
        salt: b64url_encode(&[0x5Au8; 32]),
        server_pub: server_pub_b64,
    }
}

#[test]
fn edge_v1_ecdh_roundtrip_encrypt_and_decrypt() {
    let client_kp = EphemeralKeypair::from_seed([0x11u8; 32]).expect("client keypair");
    let server_kp = EphemeralKeypair::from_seed([0x22u8; 32]).expect("server keypair");

    let client_pub = client_kp.public_key_bytes().expect("client pub");
    let server_pub = server_kp.public_key_bytes().expect("server pub");
    assert_eq!(client_pub.first(), Some(&0x04));
    assert_eq!(server_pub.first(), Some(&0x04));

    let hello = sample_hello(b64url_encode(&server_pub), 1_700_000_100, 1_700_000_400);
    let mut client_session =
        EdgeSession::derive("dynamic", &hello, &client_kp, 1_700_000_090).expect("client session");

    let server_shared = server_kp
        .diffie_hellman(&client_pub)
        .expect("server shared secret");
    let server_session = EdgeSession::from_shared_secret(
        "dynamic",
        &hello,
        &[0x5Au8; 32],
        &server_shared,
        1_700_000_100,
    )
    .expect("server session");

    assert_eq!(client_session.clock_offset_secs, 10);
    assert_eq!(
        client_session.adjusted_timestamp(1_700_000_090),
        1_700_000_100
    );

    let req_plain = br#"{"method":"GET","path":"/api/videos/117"}"#;
    let envelope = client_session
        .encrypt_request(req_plain, 1_700_000_095)
        .expect("encrypt request");
    assert_eq!(envelope.seq, 1);
    assert_eq!(envelope.ts, 1_700_000_105);

    let decrypted_req = server_session
        .decrypt_request_for_test(&envelope)
        .expect("server decrypt request");
    assert_eq!(decrypted_req, req_plain);

    let res_plain = br#"{"status":1,"data":{"id":117}}"#;
    let res_env = server_session
        .encrypt_response_for_test(envelope.seq, envelope.ts, res_plain)
        .expect("server encrypt response");
    let decrypted_res = client_session
        .decrypt_response(res_env.seq, res_env.ts, &res_env.ct)
        .expect("client decrypt response");
    assert_eq!(decrypted_res, res_plain);
}

#[test]
fn edge_v1_nonce_and_aad_binding_rejects_tampering() {
    let nonce = build_nonce(42);
    assert_eq!(nonce, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 42]);

    let aad = build_aad("dx150-edge-v1\npublic\nsite\nkid\nsid", "req", 7, 12345);
    assert_eq!(aad, "dx150-edge-v1\npublic\nsite\nkid\nsid\nreq\n7\n12345");

    let client_kp = EphemeralKeypair::from_seed([0x33u8; 32]).expect("client keypair");
    let server_kp = EphemeralKeypair::from_seed([0x44u8; 32]).expect("server keypair");
    let hello = sample_hello(
        server_kp.public_key_b64url().expect("server pub"),
        1_700_000_000,
        1_700_000_300,
    );
    let mut session =
        EdgeSession::derive("public", &hello, &client_kp, 1_700_000_000).expect("session");

    let res_env = session
        .encrypt_response_for_test(1, 1_700_000_010, b"payload")
        .expect("encrypt");

    assert_eq!(
        session.decrypt_response(2, res_env.ts, &res_env.ct),
        Err(EdgeCryptoError::DecryptFailed)
    );
    assert_eq!(
        session.decrypt_response(res_env.seq, res_env.ts + 1, &res_env.ct),
        Err(EdgeCryptoError::DecryptFailed)
    );

    let req_env = session
        .encrypt_request(b"payload", 1_700_000_010)
        .expect("encrypt req");
    assert_eq!(
        session.decrypt_response(req_env.seq, req_env.ts, &req_env.ct),
        Err(EdgeCryptoError::DecryptFailed)
    );
}

#[test]
fn edge_v1_handshake_validation_and_session_expiry() {
    let server_kp = EphemeralKeypair::from_seed([0x55u8; 32]).expect("server keypair");
    let pub_b64 = server_kp.public_key_b64url().expect("pub");

    let mut bad_ver = sample_hello(pub_b64.clone(), 1000, 1300);
    bad_ver.v = 2;
    assert!(matches!(
        validate_hello(&bad_ver),
        Err(EdgeCryptoError::InvalidHandshake(_))
    ));

    let mut bad_ttl = sample_hello(pub_b64.clone(), 1000, 1601);
    bad_ttl.msg_type = "hello".to_owned();
    assert!(matches!(
        validate_hello(&bad_ttl),
        Err(EdgeCryptoError::InvalidHandshake(_))
    ));

    let mut bad_salt = sample_hello(pub_b64.clone(), 1000, 1300);
    bad_salt.salt = b64url_encode(&[1u8; 16]);
    assert!(matches!(
        validate_hello(&bad_salt),
        Err(EdgeCryptoError::InvalidHandshake(_))
    ));

    let client_kp = EphemeralKeypair::from_seed([0x66u8; 32]).expect("client keypair");
    let valid_hello = sample_hello(pub_b64, 1000, 1100);
    let mut session =
        EdgeSession::derive("playback", &valid_hello, &client_kp, 1000).expect("session");

    assert!(session.can_reuse(1094));
    assert!(!session.can_reuse(1095));

    session.next_seq = MAX_SESSION_SEQ;
    assert!(!session.can_reuse(1010));
    assert_eq!(
        session.encrypt_request(b"hi", 1010),
        Err(EdgeCryptoError::SessionExpired)
    );
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CachedSample {
    label: String,
    payload: String,
}

#[tokio::test]
async fn swr_cache_fresh_stale_quota_eviction_and_clear() {
    let clock = Arc::new(FixedClock::new(10_000));
    let dir = std::env::temp_dir().join(format!("hg-swr-test-{}", std::process::id()));
    drop(tokio::fs::remove_dir_all(&dir).await);

    let cache = SwrMetadataCache::new(
        dir.clone(),
        350,
        Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>,
    );

    let first = CachedSample {
        label: "one".to_owned(),
        payload: "a".repeat(120),
    };
    cache.put("k1", &first, 1_000, 5_000).await.expect("put k1");
    assert_eq!(
        cache.get::<CachedSample>("k1").await,
        SwrLookup::Fresh(first.clone())
    );

    clock.advance_ms(2_000);
    assert_eq!(
        cache.get::<CachedSample>("k1").await,
        SwrLookup::Stale(first.clone())
    );

    let second = CachedSample {
        label: "two".to_owned(),
        payload: "b".repeat(120),
    };
    cache
        .put("k2", &second, 1_000, 5_000)
        .await
        .expect("put k2");
    assert_eq!(cache.stats().entries, 1);
    assert!(cache.stats().bytes <= 350);
    assert_eq!(cache.get::<CachedSample>("k1").await, SwrLookup::Miss);
    assert_eq!(
        cache.get::<CachedSample>("k2").await,
        SwrLookup::Fresh(second)
    );

    clock.advance_ms(6_000);
    assert_eq!(cache.get::<CachedSample>("k2").await, SwrLookup::Miss);

    cache.put("k3", &first, 1_000, 5_000).await.expect("put k3");
    assert_eq!(cache.stats().entries, 1);
    let cleared = cache.clear().await.expect("clear");
    assert_eq!(cleared.entries, 0);
    assert_eq!(cleared.bytes, 0);

    drop(tokio::fs::remove_dir_all(&dir).await);
}

#[tokio::test]
async fn preview_batch_enforces_max_twenty_ids() {
    let clock = Arc::new(FixedClock::new(10_000));
    let transport = Arc::new(
        UpstreamTransport::new(
            UpstreamConfig::default(),
            Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>,
        )
        .expect("transport"),
    );
    let dir = std::env::temp_dir().join(format!("hg-preview-test-{}", std::process::id()));
    let cache = Arc::new(SwrMetadataCache::new(
        dir,
        1024,
        Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>,
    ));
    let service = CatalogService::new(
        transport,
        cache,
        Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>,
    );

    let too_many = PreviewBatchQuery {
        drama_ids: (1..=21).collect(),
    };
    let result = service.resolve_preview_batch(&too_many).await;
    assert!(matches!(result, Err(ContractError::InvalidInput(_))));
}
