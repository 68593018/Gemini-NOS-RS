//! Typed transactional configuration tables and startup integrity.
mod persistence;
pub use nos_contract::Validate;
pub use persistence::{StartupError, checksum};
pub mod tables;
