use nos_platform::{config, data};

// Both directions must compile for arbitrary implementors, including unsized ones.
#[test]
fn legacy_and_contract_paths_are_interchangeable() {
    fn contract<T: nos_contract::TableSpec + nos_contract::Validate + ?Sized>() {}
    fn legacy<T: data::TableSpec + config::Validate + ?Sized>() {}
    fn from_legacy<T: data::TableSpec + config::Validate + ?Sized>() {
        contract::<T>();
    }
    fn from_contract<T: nos_contract::TableSpec + nos_contract::Validate + ?Sized>() {
        legacy::<T>();
    }

    struct Sample;
    impl data::TableSpec for Sample {
        type Key = u8;
        type Entry = ();
        const NAME: &'static str = "sample";
    }
    impl config::Validate for Sample {
        type Error = ();
        fn validate(&self) -> Result<(), Self::Error> {
            Ok(())
        }
    }
    from_legacy::<Sample>();
    from_contract::<Sample>();
    assert_eq!(<Sample as nos_contract::TableSpec>::NAME, "sample");
    assert_eq!(nos_contract::Validate::validate(&Sample), Ok(()));
}
