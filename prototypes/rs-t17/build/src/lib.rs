//! This build dependency never invokes Cargo.
pub fn generate() {
    let generator = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("generate.py");
    println!("cargo::rerun-if-changed={}", generator.display());
    let ok = std::process::Command::new("python3")
        .arg("-I")
        .arg(generator)
        .status()
        .expect("python3.11+");
    assert!(ok.success(), "assembly generation failed");
}
