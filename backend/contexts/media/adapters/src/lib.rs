//! Media loopback proxy and dual-layer decrypted cover LRU cache.

pub mod cover_cache;
pub mod error;
pub mod proxy;

pub use cover_cache::CoverCache;
pub use error::MediaAdapterError;
pub use proxy::{MediaProxyServer, PlaybackSessionConfig, RefreshUrlFn};
