// Cargo exposes this marker to direct dependants of a links package only.
fn main() {
    println!("cargo::rerun-if-changed=Cargo.toml");
    println!(
        "cargo::metadata=t17_path={}",
        std::env::var("CARGO_MANIFEST_DIR").unwrap()
    );
}
