//! Stateful in-memory fakes and test seeds for headless verification.

pub mod catalog_data;
pub mod faults;
pub mod filtering;
pub mod gateway_impl;
pub mod seeds;

pub use gateway_impl::FakeGateway;
pub use seeds::FakeSeed;
