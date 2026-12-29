//! Shared infrastructure for Gemini-NOS-RS, independent of network models.

pub mod config;
pub mod data;

/// Package version embedded by Cargo at build time.
///
/// ```
/// assert_eq!(nos_platform::VERSION, env!("CARGO_PKG_VERSION"));
/// ```
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_includes_cargo_release_components() {
        let release = concat!(
            env!("CARGO_PKG_VERSION_MAJOR"),
            ".",
            env!("CARGO_PKG_VERSION_MINOR"),
            ".",
            env!("CARGO_PKG_VERSION_PATCH")
        );
        assert_eq!(VERSION.split(['-', '+']).next(), Some(release));
    }
}

#[cfg(all(target_os = "linux", feature = "linux-access"))]
pub mod linux;
