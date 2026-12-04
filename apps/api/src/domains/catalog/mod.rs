//! Catalog bounded context: products, seller offers, price history.
//! Public surface for other domains: `contract` only.
pub mod contract;
pub mod handler;
pub mod model;
pub mod repository;
pub mod service;
