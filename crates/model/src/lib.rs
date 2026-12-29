//! Public configuration and state models, table specifications and validation rules.
//! Private business state belongs to its owner.

/// Test fixture enabled only for cross-crate verification.
#[cfg(feature = "test-model")]
pub mod fixture {
    use nos_contract::{TableSpec, Validate};

    #[derive(Clone)]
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
}

#[cfg(feature = "interface")]
pub mod interface;

#[cfg(feature = "route")]
pub mod route;

#[cfg(feature = "forwarding")]
pub mod forwarding;
