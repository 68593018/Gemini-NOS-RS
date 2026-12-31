set -eo pipefail
source ~/.cargo/env
mkdir -p target/t31/"$1"
cargo build --release --locked -p nos-interface --example interface-check
cargo build --release --locked -p nos-router --bin nos-router
cp --remove-destination target/release/{examples/interface-check,nos-router} target/t31/"$1"/
