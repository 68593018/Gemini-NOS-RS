/// One transaction across the configured management domains.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Running {
    #[cfg(feature = "interface")]
    pub interfaces: nos_model_interface::Interfaces,
    #[cfg(feature = "route")]
    pub routes: nos_model_route::Routes,
}
impl nos_contract::Validate for Running {
    type Error = String;
    fn validate(&self) -> Result<(), String> {
        #[cfg(feature = "interface")]
        self.interfaces.validate()?;
        #[cfg(feature = "route")]
        self.routes.validate()?;
        Ok(())
    }
}
