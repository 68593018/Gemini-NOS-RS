use nos_platform::config::{Config, Validate};
use std::collections::HashMap;
#[derive(Clone)]
pub struct Whole(pub HashMap<u64, u64>);
impl Validate for Whole {
    type Error = ();
    fn validate(&self) -> Result<(), ()> {
        self.0
            .iter()
            .all(|(&k, &v)| k > 0 && v > 0)
            .then_some(())
            .ok_or(())
    }
}
pub fn baseline(n: u64) -> Config<Whole> {
    Config::new(Whole((1..=n).map(|k| (k, k)).collect())).unwrap()
}
