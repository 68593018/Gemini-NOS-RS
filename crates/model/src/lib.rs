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

/// One transaction across the configured management domains.
#[cfg(feature = "running")]
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Running {
    #[cfg(feature = "running-interface")]
    pub interfaces: interface::Interfaces,
    #[cfg(feature = "running-route")]
    pub routes: route::Routes,
}
#[cfg(feature = "running")]
impl nos_contract::Validate for Running {
    type Error = String;
    fn validate(&self) -> Result<(), String> {
        #[cfg(feature = "running-interface")]
        self.interfaces.validate()?;
        #[cfg(feature = "running-route")]
        self.routes.validate()?;
        Ok(())
    }
}
