mod fixture;
use fixture::{Number, Numbers};
use nos_platform::config::{Validate, tables::*};
use nos_platform::data::Table;

#[test]
fn model_contracts_work_with_platform() {
    let mut b = ConfigTables::default();
    let r = b
        .register::<Numbers, _>(
            std::collections::BTreeMap::from([(1, Number(7))]),
            |_, v| v.map_or(Ok(()), Validate::validate),
        )
        .unwrap();
    let config = b.freeze().unwrap();
    let t = config.table(&r).unwrap();
    let mut tx = config.begin();
    assert_eq!(
        tx.edit(&t, 1, Some(Number(0))),
        Err(ConfigError::Invalid("zero"))
    );
    let mut table = Table::<Numbers>::new();
    table.upsert(1, t.with_entry(&1, |v| v.unwrap().clone()).unwrap());
    assert_eq!(table.get(&1).unwrap().0, 7);
}
