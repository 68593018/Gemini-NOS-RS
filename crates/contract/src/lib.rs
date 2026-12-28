//! Shared data contracts. No storage, runtime or business model dependencies.

/// Associates a table identity with its key and entry types.
pub trait TableSpec {
    /// Exact lookup key.
    type Key;
    /// Owned value associated with one key.
    type Entry;
    /// Diagnostic label only.
    const NAME: &'static str;
}

/// Implement on value-like models. Shared references must be immutable and
/// clones independently editable. Validation must be read-only and deterministic.
pub trait Validate {
    type Error;
    fn validate(&self) -> Result<(), Self::Error>;
}
