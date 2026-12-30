#!/usr/bin/env bash
set -eo pipefail
source ~/.cargo/env
runner="CARGO_TARGET_$(rustc -vV | sed -n 's/^host: //p' | tr '[:lower:]-' '[:upper:]_')_RUNNER"
env "$runner=$PWD/scripts/forwarding-probe.sh" cargo test --locked -p nos-forwarding --lib r2_ack -- --ignored --nocapture
