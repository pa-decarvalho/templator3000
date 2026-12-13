//! Pure planning core of tpl3k: no I/O here (no `std::fs`, no `std::process`, no terminal).

pub mod error;
pub mod model;

pub use error::Error;
