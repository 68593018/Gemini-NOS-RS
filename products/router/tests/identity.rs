use std::process::Command;

#[test]
fn router_prints_identity_and_exits() {
    let output = Command::new(env!("CARGO_BIN_EXE_nos-router"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("nos-router {}\n", env!("CARGO_PKG_VERSION"))
    );
}
