//! Shared data contracts. No storage, runtime or business model dependencies.

/// Associates a table identity with its key and entry types.
pub trait TableSpec {
    /// Exact lookup key.
    type Key;
    /// Owned value associated with one key.
    type Entry;
    /// Diagnostic label for private tables. Unique within a public directory.
    const NAME: &'static str;
}

/// Implement on value-like models. Shared references must be immutable and
/// clones independently editable. Validation must be read-only and deterministic.
pub trait Validate {
    type Error;
    fn validate(&self) -> Result<(), Self::Error>;
}

/// Canonical fixed-width network prefix. Use distinct key types for distinct
/// families. Bit 0 is the most significant address bit. Host bits must be zero.
/// Constructors must reject invalid lengths and normalize or reject host bits
/// before keys enter a table. Equality and hashing must include the length.
pub trait PrefixKey {
    const MAX_BITS: u16;
    fn prefix_len(&self) -> u16;

    /// All address bits, including zero host bits. None outside the address.
    fn bit_at(&self, index: u16) -> Option<bool>;

    /// Validation helper for model constructors and backend conformance tests.
    fn is_canonical(&self) -> bool {
        let len = self.prefix_len();
        len <= Self::MAX_BITS
            && (0..len).all(|i| self.bit_at(i).is_some())
            && (len..Self::MAX_BITS).all(|i| self.bit_at(i) == Some(false))
            && self.bit_at(Self::MAX_BITS).is_none()
    }
}
