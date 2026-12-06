//! Inventory bounded context: on-hand stock, holds (reservations) and their lifecycle.
//! Public surface for other domains: `contract` only.
pub mod contract;
pub mod model;
pub mod repository;
pub mod service;
