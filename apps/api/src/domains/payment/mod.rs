//! Payment context.
//! - `gateway` + `checkout`: real card payments through Shaparak redirect gateways (persistent, ADR-0006).
//! - `service`/`model`/`handler`: escrow and installment simulations (Phase 2, in-memory; not money movement).
pub mod checkout;
pub mod gateway;
pub mod handler;
pub mod model;
pub mod service;
