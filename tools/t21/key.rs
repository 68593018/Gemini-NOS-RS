use nos_contract::PrefixKey;
use nos_contract::TableSpec;
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Net<const W: u16>(pub u128, pub u16);
impl<const W: u16> Net<W> {
    // Left-align both widths for a common synthetic workload.
    pub fn new(bits: u128, len: u16) -> Self {
        assert!(len <= W);
        Self(
            bits & (u128::MAX.checked_shl((128 - len) as u32).unwrap_or(0)),
            len,
        )
    }
    pub fn host(i: u128) -> Self {
        Self(i << (128 - W), W)
    }
    pub fn last(self) -> Self {
        Self::new(
            self.0 | u128::MAX.checked_shr(self.1 as u32).unwrap_or(0),
            W,
        )
    }
}
impl<const W: u16> PrefixKey for Net<W> {
    const MAX_BITS: u16 = W;
    fn prefix_len(&self) -> u16 {
        self.1
    }
    fn bit_at(&self, i: u16) -> Option<bool> {
        (i < W).then(|| self.0 & (1 << (127 - i)) != 0)
    }
}
pub struct Nets<const W: u16>;
impl<const W: u16> TableSpec for Nets<W> {
    type Key = Net<W>;
    type Entry = u64;
    const NAME: &'static str = if W == 32 { "v4" } else { "v6" };
}
