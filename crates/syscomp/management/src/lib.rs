//! Local management. The client shares only the wire format with the server.
#[cfg(feature = "server")]
mod cli;
#[cfg(feature = "server")]
pub mod server;
#[cfg(feature = "server")]
mod session;
#[cfg(any(feature = "server", feature = "client"))]
pub mod transport;

#[cfg(feature = "server")]
mod running;
#[cfg(feature = "server")]
pub use running::Configuration;
