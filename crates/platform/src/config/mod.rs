//! Typed transactional configuration tables and startup integrity.
mod persistence;
pub use persistence::{StartupError,checksum};
pub use nos_contract::Validate;
pub mod tables;
