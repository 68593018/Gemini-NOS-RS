#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../../.."
./scripts/verify.sh
for name in linux interface route forwarding management; do
    log="target/verification/t17-$name.log"
    "./scripts/$name-test.sh" functional 2>&1 | tee "$log"
    if [[ $name == forwarding || $name == management ]]; then
        python3 "scripts/check-$name.py" "$log"
    fi
done
./scripts/verify-router.sh functional
sudo -n python3 -Bu scripts/m2_accept.py
for mode in current 1 2 4 auto; do
    sudo -n python3 -Bu scripts/runtime_lab.py smoke "$mode"
done
./scripts/verify-perf.sh --profile quick --only core,route,interface,product,management,config
echo 'PASS M0-M2 local'
