//! Pure planning core of tpl3k: no I/O here (no `std::fs`, no `std::process`, no terminal).

pub mod deep_merge;
pub mod error;
pub mod model;
pub mod plan;
pub mod render;
pub mod resolve;

pub use error::Error;
