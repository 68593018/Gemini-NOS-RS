use nos_contract::{TableSpec, Validate};

#[derive(Clone, PartialEq)]
pub struct Number(pub u32);

impl Validate for Number {
    type Error = &'static str;

    fn validate(&self) -> Result<(), Self::Error> {
        if self.0 == 0 { Err("zero") } else { Ok(()) }
    }
}

pub struct Numbers;

impl TableSpec for Numbers {
    type Key = u32;
    type Entry = Number;
    const NAME: &'static str = "test-numbers";
}
