#!/usr/bin/env bash
# Pin both sides of the shared CRC/unpack and atomic replacement extraction.
set -eu
file=crates/platform/src/config/persistence.rs
test "$(git rev-parse "$1:$file")" = d99d2e31cea98f21d3d7804986092a41867c1dc7
test "$(git hash-object "$file")" = bd3d3ea8df62f866830f716fd524864ee7f14194
