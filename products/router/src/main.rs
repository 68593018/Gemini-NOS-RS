//! Product entry point. Runtime ownership and explicit assembly come later.
fn main() {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
}
