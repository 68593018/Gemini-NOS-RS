#!/usr/bin/env bash
set -euo pipefail
# Cargo test runner. Keep the synthetic RIB and rejected paths isolated.
exec sudo -n unshare -n sh -ec 'ip link add t12probe type dummy; exec "$@"' probe "$@"
