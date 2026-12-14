//! Gateway transport adapters: production in-process runtime and deterministic fake gateway.

pub mod inproc;

pub use hg_gateway_fakes::{FakeGateway, FakeSeed};
pub use inproc::{InProcConfig, InProcGateway};
