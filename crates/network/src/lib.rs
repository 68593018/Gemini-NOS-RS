//! Network business logic and direct query APIs.

#[cfg(all(target_os = "linux", feature = "interface"))]
pub mod interface;

#[cfg(all(target_os = "linux", any(feature = "interface", feature = "route")))]
pub mod interface_status;

#[cfg(all(target_os = "linux", feature = "route"))]
pub mod route;

#[cfg(all(target_os = "linux", feature = "forwarding"))]
pub mod forwarding;
