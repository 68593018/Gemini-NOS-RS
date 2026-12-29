mod fixture;
use fixture::{Number, Numbers};
use nos_platform::config::{CommitError, Config};
use nos_platform::data::Table;

#[test]
fn model_contracts_work_with_platform() {
    let config = Config::new(Number(7)).unwrap();
    let mut tx = config.begin();
    tx.edit().0 = 0;
    assert!(matches!(
        config.commit(tx),
        Err(CommitError::Invalid("zero"))
    ));
    let mut table = Table::<Numbers>::new();
    table.upsert(1, config.snapshot().value().clone());
    assert_eq!(table.get(&1).unwrap().0, 7);
}
