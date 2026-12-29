//! Network business logic and direct query APIs.

#[cfg(all(target_os = "linux", feature = "interface"))]
pub mod interface;
