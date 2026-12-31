#![cfg(feature = "server")]

use nos_management::Configuration;
use std::fs;

#[test]
fn selected_startup_tables_only() {
    let dir = std::env::temp_dir().join(format!("nos-selection-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("startup");
    let config = Configuration::product(&path, Default::default()).unwrap();
    assert!(!path.exists());
    config.center.save(&path).unwrap();
    let bytes = fs::read(&path).unwrap();
    let restored = Configuration::product(&path, Default::default()).unwrap();
    fs::remove_file(&path).unwrap();
    fs::remove_dir(dir).unwrap();
    assert_eq!(restored.display().unwrap(), config.display().unwrap());
    // Format 2 stores the table headers between the version and CRC.
    let headers = std::str::from_utf8(&bytes[12..bytes.len() - 4]).unwrap();
    let expected = [
        ("interface.config", cfg!(feature = "interface")),
        ("route.static", cfg!(feature = "route")),
    ]
    .into_iter()
    .filter(|(_, enabled)| *enabled)
    .map(|(name, _)| format!("[\"{name}\",0]\n"))
    .collect::<String>();
    assert_eq!(headers, expected);
}
